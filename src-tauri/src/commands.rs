//! IPC commands for the game library and Steam launching.
//!
//! These are thin wrappers: every rule (which ticks are allowed, how a scan is merged, what a launch
//! does) lives in `sul-core` where it is tested without a window. The commands only move data
//! between the webview and the core, and run slow or blocking work off the UI thread.
//!
//! Errors reach the webview as plain text, which the UI shows as is.

use std::collections::BTreeMap;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::{Arc, LazyLock};
use std::time::Duration;

use sul_app::manager::{
    BuildSource, BuilderView, BuiltView, CatalogueView, Deployed, Edited, GameRef, LaunchView,
    ManagerService, ManagerView, ModFileList, ModSource, ModVerified, ModsView, ProfileEdit,
    Purged, PurgedAndDeployed, RecipeRan, Refreshed, STATE_FOLDER, Started, ToolChecked,
    ToolPolled, ToolRegisterRequest, ToolRunRequest, ToolStarted, ToolsView, Undone, VerifiedView,
    WorkspaceRef,
};
use sul_builds::adapters::AdapterRegistry;
use sul_builds::catalogue::GameDetail;
use sul_builds::process::{ProcessLauncher, StdLauncher};
use sul_builds::roots::{DiskSpace, RootKind, SystemDiskSpace};
use sul_core::Error;
use sul_core::drive::{self, Kind};
use sul_launcher::achievements::{AchievementsService, Tally};
use sul_launcher::crashes::{self, GameCrashes, crash_notes};
use sul_launcher::fast_drive::{FastDrive, advise};
use sul_launcher::fsys::StdFs;
use sul_launcher::hours::{Clock, HoursService, HoursView};
use sul_launcher::own_pictures::OwnPictures;
use sul_launcher::pictures::{self, SteamPictures};
use sul_launcher::play::{Played, Player};
use sul_launcher::registry::{
    AchievementSet, GameScanner, NewestHere, NoHours, SteamAchievements, SteamHours, SteamLibrary,
    SteamStore, StorePage, newest_here, paths, system_achievements, system_hours, system_libraries,
    system_pictures, system_scanner, system_store,
};
use sul_launcher::service::{
    FolderView, GameView, LibraryService, MatrixView, ProgramsView, ScanView,
};
use sul_launcher::steam::{SteamManager, SteamPage};
use sul_launcher::versions::Version;
use sul_launcher::warm::{WarmView, Warmer, Why, helps};
use sul_mod::builder::recipe::{Recipe, RunPlan, RunRecord};
use sul_mod::builder::tools::{StoredRunRecords, ToolRunPlan};
use sul_mod::mods::deploy::{DeployPlan, PurgePlan};
use sul_net::Online;
use sul_trust::manifest::{Variant, VerifyReport};
use tauri::State;
use tauri::ipc::Response;

/// A part of SUL, or why it could not be opened. It is opened once, by whoever needs it first; everyone else waits for that.
type Opened<T> = Arc<LazyLock<Result<T, String>, Box<dyn FnOnce() -> Result<T, String> + Send>>>;

/// What Steam counted, or why that is not known.
type HoursOf = Arc<dyn Fn() -> Result<SteamHours, NoHours> + Send + Sync>;

/// Where Steam keeps the achievements of the account that is signed in now, if both are known.
type AchievementsIn = Arc<dyn Fn() -> Option<SteamAchievements> + Send + Sync>;

/// What Steam keeps of its store on this PC, if there is a Steam.
type StoreIn = Arc<dyn Fn() -> Option<SteamStore> + Send + Sync>;

/// What has to be asked about the PC to tell which games are worth the fast drive.
pub(crate) struct Drives {
    pub libraries: Box<dyn Fn() -> Vec<SteamLibrary> + Send + Sync>,
    pub kind_of: OfDrive<Kind>,
    /// How many bytes are free.
    pub free: OfDrive<Option<u64>>,
}

/// A question about the drive that a folder is on.
type OfDrive<T> = Box<dyn Fn(&Path) -> T + Send + Sync>;

impl Drives {
    fn system() -> Self {
        Self {
            libraries: Box::new(system_libraries),
            kind_of: Box::new(drive::kind_of),
            free: Box::new(|folder| SystemDiskSpace.free_bytes(folder).ok()),
        }
    }
}

/// How often SUL looks which games run when no page asks for it.
const LOOK_EVERY: Duration = Duration::from_secs(15);

/// What the commands share, built once at startup. Cloning is cheap and every clone shares the
/// same library and Steam manager, which is how a command hands it to the blocking thread pool.
#[derive(Clone)]
pub struct AppState {
    /// The library, or why it could not be opened. The app still starts without it, and each
    /// command then reports the reason instead of the whole app failing.
    library: Opened<LibraryService>,
    /// Library folders and managed builds (old spec Module 1; no counterpart in the new spec, `docs/decisions/0009` row B), kept in `managed/` beside the library file.
    manager: Opened<ManagerService>,
    steam: SteamManager,
    /// Starts the games that no store starts.
    pub(crate) player: Player,
    warmer: Warmer,
    /// The hours the owner played, kept beside the library file.
    hours: Opened<HoursService>,
    /// Asks Steam's files on this PC.
    hours_of: HoursOf,
    /// The achievements the owner unlocked, kept beside the library file.
    achievements: Opened<AchievementsService>,
    achievements_in: AchievementsIn,
    store_in: StoreIn,
    /// Steam's own pictures on this PC, or why there are none.
    pictures: Opened<SteamPictures>,
    /// The pictures that the owner gave their games, kept beside the library file.
    pub(crate) own_pictures: OwnPictures,
    drives: Arc<Drives>,
    /// Asks Windows what it wrote down about programs that crashed.
    crash_notes: Arc<dyn Fn() -> io::Result<Vec<String>> + Send + Sync>,
    /// What SUL found on the internet, kept beside the library file. Only the app itself can go there ([`open`](Self::open)).
    online: Opened<Online>,
}

impl AppState {
    /// Open the library stored at `library_file` and wire Steam to the live system.
    pub fn open(library_file: &Path) -> Self {
        Self {
            online: online(library_file, sul_net::system),
            ..Self::with_steam(library_file, SteamManager::system())
        }
    }

    /// As [`open`](Self::open), with the given Steam manager (tests). The tools the owner records are started
    /// with the real launcher: this is the one constructor, with `open`, that can start a program.
    pub fn with_steam(library_file: &Path, steam: SteamManager) -> Self {
        Self::with_parts_and_launcher(
            library_file,
            steam,
            Box::new(SystemDiskSpace),
            AdapterRegistry::new(),
            Box::new(StdLauncher),
        )
    }

    /// As [`with_steam`](Self::with_steam), with the given free-space reader (tests; the real one needs Windows), the
    /// game adapters this build knows and what starts the programs of the Tools tab. The app registers no adapter:
    /// no adapter for a real game exists yet, so no mod is deployed for any game.
    pub fn with_parts_and_launcher(
        library_file: &Path,
        steam: SteamManager,
        disk: Box<dyn DiskSpace + Send>,
        adapters: AdapterRegistry,
        launcher: Box<dyn ProcessLauncher + Send>,
    ) -> Self {
        Self::assemble(library_file, steam, |dir| {
            ManagerService::with_parts_and_launcher(dir, disk, adapters, launcher)
        })
    }

    /// Opens the library and then the manager on a thread of their own and returns at once, so nothing here holds up the window:
    /// protecting the games' folders can wait seconds for a hard disk that first has to start turning.
    pub(crate) fn assemble(
        library_file: &Path,
        steam: SteamManager,
        open_manager: impl FnOnce(&Path) -> sul_core::Result<ManagerService> + Send + 'static,
    ) -> Self {
        let state_dir = library_file
            .parent()
            .unwrap_or_else(|| Path::new("."))
            .join(STATE_FOLDER);
        let hours_file = library_file.with_file_name("play-time.json");
        let achievements_file = library_file.with_file_name("achievements.json");
        let own_pictures = OwnPictures::new(&library_file.with_file_name(""));
        let online = online(library_file, sul_net::offline);
        let library_file = library_file.to_owned();
        let library: Opened<LibraryService> = Arc::new(LazyLock::new(Box::new(move || {
            LibraryService::open(library_file)
                .map_err(|e| format!("the game library could not be opened: {e}"))
        })));
        let games = library.clone();
        let manager: Opened<ManagerService> = Arc::new(LazyLock::new(Box::new(move || {
            let manager = open_manager(&state_dir)
                .map_err(|e| format!("the build manager could not be opened: {e}"))?;
            // Before anyone can use the manager.
            if let Ok(library) = &**games {
                protect_installs(library, &manager);
            }
            Ok(manager)
        })));
        let player = Player::system();
        let state = Self {
            library,
            manager,
            warmer: warmer(&steam, &player),
            player,
            steam,
            hours: Arc::new(LazyLock::new(Box::new(move || {
                HoursService::open(hours_file)
                    .map_err(|e| format!("the saved hours could not be opened: {e}"))
            }))),
            hours_of: Arc::new(system_hours),
            achievements: Arc::new(LazyLock::new(Box::new(move || {
                AchievementsService::open(achievements_file)
                    .map_err(|e| format!("the saved achievements could not be opened: {e}"))
            }))),
            achievements_in: Arc::new(system_achievements),
            store_in: Arc::new(system_store),
            pictures: Arc::new(LazyLock::new(Box::new(|| {
                system_pictures().ok_or_else(|| NoHours::NoSteam.to_string())
            }))),
            own_pictures,
            drives: Arc::new(Drives::system()),
            crash_notes: Arc::new(crash_notes),
            online,
        };
        let opening = state.clone();
        std::thread::spawn(move || {
            LazyLock::force(&opening.library);
            tracing::info!("the library is open");
            LazyLock::force(&opening.manager);
            tracing::info!("the build manager is open");
        });
        state
    }

    /// As it was, but Steam's files are not asked: `hours_of` answers for them.
    #[cfg(test)]
    pub(crate) fn with_hours_of(
        self,
        hours_of: impl Fn() -> Result<SteamHours, NoHours> + Send + Sync + 'static,
    ) -> Self {
        Self {
            hours_of: Arc::new(hours_of),
            ..self
        }
    }

    /// As it was, but `player` starts the games.
    #[cfg(test)]
    pub(crate) fn with_player(self, player: Player) -> Self {
        Self {
            warmer: warmer(&self.steam, &player),
            player,
            ..self
        }
    }

    /// As it was, but the pictures are looked for in `pictures` and not in the Steam of this PC.
    #[cfg(test)]
    pub(crate) fn with_pictures(self, pictures: SteamPictures) -> Self {
        Self {
            pictures: Arc::new(LazyLock::new(Box::new(|| Ok(pictures)))),
            ..self
        }
    }

    /// As it was, but the achievements are looked for in `achievements` and not in the Steam of this PC.
    #[cfg(test)]
    pub(crate) fn with_achievements(self, achievements: SteamAchievements) -> Self {
        Self {
            achievements_in: Arc::new(move || Some(achievements.clone())),
            ..self
        }
    }

    /// As it was, but `store` answers for the Steam of this PC.
    #[cfg(test)]
    pub(crate) fn with_store(self, store: SteamStore) -> Self {
        Self {
            store_in: Arc::new(move || Some(store.clone())),
            ..self
        }
    }

    /// As it was, but `drives` answers for the drives of this PC and for Steam's list of its libraries.
    #[cfg(test)]
    pub(crate) fn with_drives(self, drives: Drives) -> Self {
        Self {
            drives: Arc::new(drives),
            ..self
        }
    }

    /// As it was, but Windows is not asked about crashes: `notes` answers for it.
    #[cfg(test)]
    pub(crate) fn with_crash_notes(
        self,
        notes: impl Fn() -> io::Result<Vec<String>> + Send + Sync + 'static,
    ) -> Self {
        Self {
            crash_notes: Arc::new(notes),
            ..self
        }
    }

    /// As it was, but `online` answers for the internet.
    #[cfg(test)]
    pub(crate) fn with_online(self, online: Online) -> Self {
        Self {
            online: Arc::new(LazyLock::new(Box::new(|| Ok(online)))),
            ..self
        }
    }

    pub(crate) fn online(&self) -> Result<&Online, String> {
        (**self.online).as_ref().map_err(Clone::clone)
    }

    /// Look the games of the library up on the internet: those that SUL does not know yet, or all of them.
    pub(crate) fn look_up(&self, again: bool) -> Result<(), String> {
        let now = Clock::here().unix;
        self.online()?
            .look_up(self.clone(), self.games()?, again, now);
        Ok(())
    }

    fn library(&self) -> Result<&LibraryService, String> {
        (**self.library).as_ref().map_err(Clone::clone)
    }

    /// Waits while the manager is still being opened, so call it on the blocking pool.
    pub(crate) fn manager(&self) -> Result<&ManagerService, String> {
        (**self.manager).as_ref().map_err(Clone::clone)
    }

    pub(crate) fn game(&self, game_id: &str) -> Result<GameView, String> {
        self.games()?
            .into_iter()
            .find(|g| g.id == game_id)
            .ok_or_else(|| format!("the library has no game {game_id:?}"))
    }

    /// A game the last scan found. One it did not find is refused, because its folder may be gone or may now be something else.
    fn present_game(&self, game_id: &str) -> Result<GameView, String> {
        let game = self.game(game_id)?;
        if !game.present {
            return Err(format!(
                "the last scan did not find {}; scan again before using its folder",
                game.name
            ));
        }
        Ok(game)
    }

    /// The folder and name of a game the last scan found: what an import or a register-in-place is given.
    fn build_source(
        &self,
        game_id: &str,
        variant: Variant,
        base_version: String,
        source_description: String,
    ) -> Result<BuildSource, String> {
        let game = self.present_game(game_id)?;
        Ok(BuildSource {
            game_id: game.id,
            display_name: game.name,
            install_dir: PathBuf::from(game.install_dir),
            variant,
            base_version,
            source_description,
        })
    }

    pub(crate) fn games(&self) -> Result<Vec<GameView>, String> {
        Ok(self.library()?.games())
    }

    /// The games the library lists as `(id, name)`: what the catalogue is told, so the names on its pages are the
    /// library's and never the page's.
    fn game_refs(&self) -> Result<Vec<GameRef>, String> {
        Ok(self.games()?.into_iter().map(|g| (g.id, g.name)).collect())
    }

    /// One game the library lists. A game the library does not list is refused, so no catalogue entry is ever made
    /// for a name nobody has seen.
    fn game_ref(&self, game_id: &str) -> Result<GameRef, String> {
        self.game_refs()?
            .into_iter()
            .find(|(id, _)| id == game_id)
            .ok_or_else(|| format!("the library has no game {game_id:?}"))
    }

    /// What looks through this PC for games, and through the folders the owner added.
    fn scanner(&self) -> Result<Box<dyn GameScanner>, String> {
        let options = self.library()?.scan_options();
        system_scanner(options).map_err(|e| e.to_string())
    }

    /// Scan with `scanner`, then protect every install folder the library now lists (a game found by this scan
    /// is protected before anything is built near it). The real one is [`scanner`](Self::scanner); tests give their own.
    pub(crate) fn scan_with(&self, scanner: &dyn GameScanner) -> Result<ScanView, String> {
        let library = self.library()?;
        let scan = library.scan(scanner).map_err(|e| e.to_string())?;
        if let Ok(manager) = self.manager() {
            protect_installs(library, manager);
        }
        Ok(scan)
    }

    /// As [`scan_with`](Self::scan_with), but SUL does it by itself. Gives the ids of the games that are new, or `None` when nothing
    /// changed. The drives belong to a game that runs: then the next look finds what is new.
    pub(crate) fn look_with(
        &self,
        scanner: &dyn GameScanner,
    ) -> Result<Option<Vec<String>>, String> {
        if somebody_plays(&self.steam, &self.player) {
            return Ok(None);
        }
        let library = self.library()?;
        let new = library.look(scanner).map_err(|e| e.to_string())?;
        if new.is_some()
            && let Ok(manager) = self.manager()
        {
            protect_installs(library, manager);
        }
        Ok(new)
    }

    fn matrix(&self, game_id: &str) -> Result<MatrixView, String> {
        self.library()?.matrix(game_id).map_err(|e| e.to_string())
    }

    fn tick(&self, game_id: &str, feature: &str, enabled: bool) -> Result<MatrixView, String> {
        self.library()?
            .set_tick(game_id, feature, enabled)
            .map_err(|e| e.to_string())
    }

    fn launch(&self, app_id: u32) -> Result<(), String> {
        self.warmer.stop(Why::GameStarted);
        self.steam.launch_steam_game(app_id)
    }

    /// Start a game that no store starts.
    fn play(&self, game_id: &str, program: Option<&str>) -> Result<Played, String> {
        let game = self.present_game(game_id)?;
        let library = self.library()?;
        // It may have been started without SUL a moment ago.
        self.player.find_folders(std::slice::from_ref(&game));
        let _ = self.count(false);
        let played = self.player.play(library, &game, program).map_err(told)?;
        if matches!(played, Played::Started { .. }) {
            self.warmer.stop(Why::GameStarted);
        }
        Ok(played)
    }

    fn programs(&self, game_id: &str) -> Result<ProgramsView, String> {
        let game = self.present_game(game_id)?;
        self.library()?.programs(&StdFs, &game.id).map_err(told)
    }

    /// The picture of a game that is on this PC, or else the one that was fetched for it.
    fn cover(&self, game_id: &str) -> Result<Option<Vec<u8>>, String> {
        let fetched = || self.online().ok()?.cover(game_id);
        Ok(self.cover_here(game_id)?.or_else(fetched))
    }

    /// The picture the owner chose for a game, or else the one Steam has. A game from Steam need not be in the library for it.
    fn cover_here(&self, game_id: &str) -> Result<Option<Vec<u8>>, String> {
        let app = match paths::steam_app(game_id) {
            Some(app) => Some(app),
            None => self.game(game_id)?.steam_app_id,
        };
        let chosen = || pictures::read(&self.chosen_picture(game_id)?);
        let of_steam = || self.steam_pictures()?.of(app?);
        Ok(chosen().or_else(of_steam))
    }

    pub(crate) fn steam_pictures(&self) -> Option<&SteamPictures> {
        (**self.pictures).as_ref().ok()
    }

    fn hours(&self) -> Result<&HoursService, String> {
        (**self.hours).as_ref().map_err(Clone::clone)
    }

    /// Look which games run, and count them. This can wait for a drive that sleeps, because it finds out where new games really are.
    fn look_around(&self) -> Result<(), String> {
        self.player.find_folders(&self.library()?.games());
        self.count(false)
    }

    /// Look which games run, and write down how long they were played: all of it until now, or only when it is time for that.
    pub fn count(&self, all: bool) -> Result<(), String> {
        let (library, hours) = (self.library()?, self.hours());
        let now = Clock::here();
        let counted = |game: &str| hours.as_ref().ok()?.counted(game, now);
        self.player.look(library, counted);
        let played = self.player.played(all);
        let written = hours.and_then(|hours| hours.add(&played, now));
        if written.is_err() {
            self.player.give_back(played);
        }
        written
    }

    /// From now on, count the games that run, also while the page rests. Only the app does this: no test may look at what runs on
    /// a real PC.
    pub fn keep_counting(&self) {
        let app = self.clone();
        std::thread::spawn(move || {
            let mut failed = false;
            loop {
                std::thread::sleep(LOOK_EVERY);
                let counted = app.look_around();
                if let (Err(error), false) = (&counted, failed) {
                    tracing::warn!("the games that run are not counted: {error}");
                }
                failed = counted.is_err();
            }
        });
    }

    fn achievements(&self) -> Result<&AchievementsService, String> {
        (**self.achievements).as_ref().map_err(Clone::clone)
    }

    fn warm_up(&self, game_ids: &[String]) -> Result<WarmView, String> {
        if game_ids.is_empty() {
            return Err("pick a game first".into());
        }
        let folder = |id: &String| {
            let game = self.present_game(id)?;
            Ok::<_, String>((game.id, PathBuf::from(game.install_dir)))
        };
        let games = game_ids.iter().map(folder).collect::<Result<_, _>>()?;
        self.warmer.start(games);
        Ok(self.warmer.view())
    }
}

/// Whether a game runs, one of Steam or another.
fn somebody_plays(steam: &SteamManager, player: &Player) -> bool {
    steam.game_running() || !player.now().is_empty()
}

/// The warm-up, which gives way to a game that runs.
fn warmer(steam: &SteamManager, player: &Player) -> Warmer {
    let (steam, player) = (steam.clone(), player.clone());
    Warmer::system(move || somebody_plays(&steam, &player))
}

/// Tell the build manager which folders the library lists as installs, so they are protected before anything is read or written
/// near them. Done before the manager is given out, and after every scan.
fn protect_installs(library: &LibraryService, manager: &ManagerService) {
    let dirs: Vec<PathBuf> = library
        .games()
        .into_iter()
        .map(|g| PathBuf::from(g.install_dir))
        .collect();
    let _ = manager.protect_installs(&dirs);
}

impl sul_net::Library for AppState {
    fn has_picture(&self, id: &str) -> bool {
        matches!(self.cover_here(id), Ok(Some(_)))
    }

    fn mark(&self, said: &[(String, bool)]) -> Vec<String> {
        let library = self.library();
        let marked = library.and_then(|library| library.mark_adult_online(said).map_err(told));
        marked.unwrap_or_else(|error| {
            tracing::warn!("what IGDB says about games for adults could not be kept: {error}");
            // Then the page would show their pictures among the others.
            let adult = said.iter().filter(|(_, adult)| *adult);
            adult.map(|(id, _)| id.clone()).collect()
        })
    }
}

/// Run `work` on the blocking thread pool so a slow scan or a file write cannot freeze the window.
pub(crate) async fn blocking<T, F>(work: F) -> Result<T, String>
where
    T: Send + 'static,
    F: FnOnce() -> Result<T, String> + Send + 'static,
{
    let done = tauri::async_runtime::spawn_blocking(work).await;
    answer(done.unwrap_or_else(|e| Err(format!("background task failed: {e}"))))
}

/// What SUL found on the internet is kept in the folder of the library.
fn online(library_file: &Path, open: fn(&Path) -> sul_core::Result<Online>) -> Opened<Online> {
    let folder = library_file.with_file_name("");
    Arc::new(LazyLock::new(Box::new(move || {
        open(&folder)
            .map_err(|e| format!("what SUL found on the internet could not be opened: {e}"))
    })))
}

/// What the page is told. An error stays on the page only for a moment, so SUL's log gets it too.
pub fn answer<T>(said: Result<T, String>) -> Result<T, String> {
    said.inspect_err(|error| tracing::warn!("the page was told: {error}"))
}

/// The games the library already knows, without scanning. Games the last scan did not find are
/// included and marked `present: false`.
#[tauri::command]
pub async fn list_games(state: State<'_, AppState>) -> Result<Vec<GameView>, String> {
    answer(state.games())
}

/// Scan the Windows registry, every Steam library (`libraryfolders.vdf`, on any drive) and the
/// fixed drives, merge the result into the library and return the library afterwards.
/// Errors on other platforms.
#[tauri::command]
pub async fn scan_games_command(state: State<'_, AppState>) -> Result<ScanView, String> {
    let app = state.inner().clone();
    blocking(move || app.scan_with(&*app.scanner()?)).await
}

/// As [`scan_games_command`], but SUL does it by itself, so the page is told only what is new: the ids of those games, or `null` when
/// nothing changed at all. While a game runs, SUL does not look.
#[tauri::command]
pub async fn look_for_games(state: State<'_, AppState>) -> Result<Option<Vec<String>>, String> {
    let app = state.inner().clone();
    blocking(move || app.look_with(&*app.scanner()?)).await
}

/// The owner says of one game whether it is for adults, whatever its folder and Steam say. Gives the game as it is listed now.
#[tauri::command]
pub async fn library_mark_adult(
    game_id: String,
    adult: bool,
    state: State<'_, AppState>,
) -> Result<GameView, String> {
    let app = state.inner().clone();
    blocking(move || app.library()?.mark_adult(&game_id, adult).map_err(told)).await
}

/// The persisted tick-and-compatibility matrix of one game.
#[tauri::command]
pub async fn get_game_matrix(
    game_id: String,
    state: State<'_, AppState>,
) -> Result<MatrixView, String> {
    answer(state.matrix(&game_id))
}

/// Tick or untick one feature (`feature` is a feature id such as `steam_headless`) and return
/// the game's updated matrix. The core refuses ticks the matrix does not allow, for example
/// Steam headless launch on a game that is not from Steam, and nothing is changed then.
#[tauri::command]
pub async fn update_feature_tick(
    game_id: String,
    feature: String,
    enabled: bool,
    state: State<'_, AppState>,
) -> Result<MatrixView, String> {
    let app = state.inner().clone();
    blocking(move || app.tick(&game_id, &feature, enabled)).await
}

/// Ask Steam to start the game with this app id. Needs no Steam password: the request goes to the
/// running client, or starts Steam first when it is closed. This asks; it does not wait for the game.
#[tauri::command]
pub async fn launch_game_command(app_id: u32, state: State<'_, AppState>) -> Result<(), String> {
    let app = state.inner().clone();
    blocking(move || app.launch(app_id)).await
}

/// Start a game that no store starts, as a double-click on its program does. Without a `program`, SUL takes the one the owner picked
/// before, or the one that is surely the game; if there is none, the answer is the list to pick from. A `program` is a path below
/// the folder of the game, and is remembered once it was started. Windows may ask its own questions first, so this can take a while.
#[tauri::command]
pub async fn play_game(
    game_id: String,
    program: Option<String>,
    state: State<'_, AppState>,
) -> Result<Played, String> {
    let app = state.inner().clone();
    blocking(move || app.play(&game_id, program.as_deref())).await
}

/// The programs that a game can be started with: for an owner who wants another one than Play takes.
#[tauri::command]
pub async fn play_programs(
    game_id: String,
    state: State<'_, AppState>,
) -> Result<ProgramsView, String> {
    let app = state.inner().clone();
    blocking(move || app.programs(&game_id)).await
}

/// The ids of the games that run now, also those that were started without SUL. The games of Steam are not among them.
#[tauri::command]
pub async fn play_now(state: State<'_, AppState>) -> Result<Vec<String>, String> {
    let app = state.inner().clone();
    blocking(move || {
        let _ = app.look_around();
        Ok(app.player.now())
    })
    .await
}

/// The ids of the games that a warm-up helps: the last scan found them, and they are not on a solid drive.
#[tauri::command]
pub async fn warm_games(state: State<'_, AppState>) -> Result<Vec<String>, String> {
    let app = state.inner().clone();
    blocking(move || Ok(helps(&app.games()?, drive::kind_of))).await
}

/// How far the warm-up is, or how the last one ended.
#[tauri::command]
pub async fn warm_view(state: State<'_, AppState>) -> Result<WarmView, String> {
    Ok(state.warmer.view())
}

/// Read the files of these games into free memory, so they do not have to wait for their drive. Changes no file. There is one
/// warm-up at a time: this stops the one of other games.
#[tauri::command]
pub async fn warm_start(
    game_ids: Vec<String>,
    state: State<'_, AppState>,
) -> Result<WarmView, String> {
    answer(state.warm_up(&game_ids))
}

#[tauri::command]
pub async fn warm_stop(state: State<'_, AppState>) -> Result<WarmView, String> {
    state.warmer.stop(Why::Asked);
    Ok(state.warmer.view())
}

// ---------------------------------------------------------------------------------------------
// The fast drive
// ---------------------------------------------------------------------------------------------

/// Which games are worth moving to the fast drive, or nothing when there is nothing to do. SUL moves none itself: Steam does.
#[tauri::command]
pub async fn fast_drive(
    utc_offset_minutes: i32,
    state: State<'_, AppState>,
) -> Result<Option<FastDrive>, String> {
    let app = state.inner().clone();
    blocking(move || {
        let (games, now) = (app.games()?, Clock::now(utc_offset_minutes));
        let hours = app.hours()?.look((app.hours_of)(), &games, now);
        let Drives {
            libraries,
            kind_of,
            free,
        } = &*app.drives;
        Ok(advise(&games, &hours, &libraries(), now, kind_of, free))
    })
    .await
}

/// Ask Steam to show one of its pages about the game with this app id.
#[tauri::command]
pub async fn show_in_steam(
    app_id: u32,
    page: SteamPage,
    state: State<'_, AppState>,
) -> Result<(), String> {
    let app = state.inner().clone();
    blocking(move || app.steam.show(app_id, page).map_err(told)).await
}

/// Whether the newest version of a game is on this PC, or nothing when Steam's files do not say so.
#[tauri::command]
pub async fn newest_version(
    game_id: String,
    state: State<'_, AppState>,
) -> Result<Option<NewestHere>, String> {
    let app = state.inner().clone();
    blocking(move || {
        let game = app.game(&game_id)?;
        let Some(id) = game.steam_app_id else {
            return Ok(None);
        };
        let lists = (app.hours_of)().ok().map(|steam| steam.apps);
        let newest = lists.and_then(|lists| lists.newest([id]).remove(&id));
        let build = newest.map(|version| version.build);
        Ok(newest_here(&StdFs, Path::new(&game.install_dir), id, build))
    })
    .await
}

/// The versions of a game that were on this PC, as far as SUL saw them, the oldest first.
#[tauri::command]
pub async fn game_versions(
    game_id: String,
    state: State<'_, AppState>,
) -> Result<Vec<Version>, String> {
    let app = state.inner().clone();
    blocking(move || {
        let game = app.game(&game_id)?;
        app.library()?.versions(&game.id).map_err(told)
    })
    .await
}

/// Which games crashed lately, and why. Reads what Windows wrote down about it, and changes nothing.
#[tauri::command]
pub async fn crashes_view(state: State<'_, AppState>) -> Result<Vec<GameCrashes>, String> {
    let app = state.inner().clone();
    blocking(move || {
        let notes = (app.crash_notes)()
            .map_err(|e| format!("Windows did not say which programs crashed: {e}"))?;
        Ok(crashes::of_games(&notes, &app.games()?))
    })
    .await
}

// ---------------------------------------------------------------------------------------------
// The pictures of the games
// ---------------------------------------------------------------------------------------------

/// The picture for a game's card: the one the owner chose, or else the one Steam keeps on this PC. The answer is the file as it
/// is, and empty when there is none. The page says which game, never which file. Reads only.
#[tauri::command]
pub async fn game_cover(game_id: String, state: State<'_, AppState>) -> Result<Response, String> {
    let app = state.inner().clone();
    blocking(move || Ok(Response::new(app.cover(&game_id)?.unwrap_or_default()))).await
}

// ---------------------------------------------------------------------------------------------
// The hours the owner played
// ---------------------------------------------------------------------------------------------

/// How long the games were played. Asking also writes today's totals down, and the months come from those, so the page asks once at
/// every start. `utc_offset_minutes` is how far the owner's clock is ahead of UTC.
#[tauri::command]
pub async fn hours_view(
    utc_offset_minutes: i32,
    state: State<'_, AppState>,
) -> Result<HoursView, String> {
    let app = state.inner().clone();
    blocking(move || {
        let steam = (app.hours_of)();
        let now = Clock::now(utc_offset_minutes);
        let counted = app.count(true);
        let mut view = app.hours()?.look(steam, &app.games()?, now);
        if let Err(error) = counted {
            view.problem.get_or_insert(error);
        }
        Ok(view)
    })
    .await
}

/// Delete everything SUL wrote down about the hours and the achievements. Steam's own files stay as they are.
#[tauri::command]
pub async fn hours_forget(state: State<'_, AppState>) -> Result<(), String> {
    let app = state.inner().clone();
    blocking(move || {
        // Otherwise what is not written down yet would come afterwards.
        let _ = app.count(true);
        app.hours()?.forget().map_err(told)?;
        app.achievements()?.forget().map_err(told)
    })
    .await
}

/// How far the owner is with the achievements of every game that has some, by the game's id. Asking also writes down what is new.
#[tauri::command]
pub async fn achievements_view(
    state: State<'_, AppState>,
) -> Result<BTreeMap<String, Tally>, String> {
    let app = state.inner().clone();
    blocking(move || {
        let steam = (app.achievements_in)();
        Ok(app.achievements()?.look(steam.as_ref()))
    })
    .await
}

/// The achievements of one game, set by set. None when Steam has no files about them.
#[tauri::command]
pub async fn achievements_of(
    game_id: String,
    state: State<'_, AppState>,
) -> Result<Vec<AchievementSet>, String> {
    let app = state.inner().clone();
    blocking(move || {
        let sets = || (app.achievements_in)()?.of(paths::steam_app(&game_id)?);
        Ok(sets().unwrap_or_default())
    })
    .await
}

// ---------------------------------------------------------------------------------------------
// What Steam's store says
// ---------------------------------------------------------------------------------------------

/// What Steam's store says about a game, as far as Steam keeps it on this PC. Nothing for a game that is not from Steam.
#[tauri::command]
pub async fn store_page(
    game_id: String,
    state: State<'_, AppState>,
) -> Result<Option<StorePage>, String> {
    let app = state.inner().clone();
    blocking(move || Ok((app.store_in)().and_then(|store| store.page(paths::steam_app(&game_id)?))))
        .await
}

/// What kind of games the library has, in the words of Steam's players and the best word first, by the game's id.
#[tauri::command]
pub async fn steam_tags(
    state: State<'_, AppState>,
) -> Result<BTreeMap<String, Vec<String>>, String> {
    let app = state.inner().clone();
    blocking(move || {
        let games = app
            .games()?
            .into_iter()
            .filter_map(|game| game.steam_app_id);
        let tags = (app.store_in)().map(|store| store.tags(games));
        let tags = tags.unwrap_or_default().into_iter();
        Ok(tags
            .map(|(app, tags)| (paths::steam_id(app), tags))
            .collect())
    })
    .await
}

// ---------------------------------------------------------------------------------------------
// Folders the owner added to the search
// ---------------------------------------------------------------------------------------------

/// The folders the owner told SUL to search, each with the number of its games.
#[tauri::command]
pub async fn folders_view(state: State<'_, AppState>) -> Result<Vec<FolderView>, String> {
    answer(state.library().map(LibraryService::folders))
}

/// Search a folder from now on. `kind` says what games are in it, in the owner's words, and `adult` keeps them apart from
/// all others. A folder that is there already is changed. Its games come with the next scan.
#[tauri::command]
pub async fn folders_add(
    path: String,
    kind: String,
    adult: bool,
    state: State<'_, AppState>,
) -> Result<Vec<FolderView>, String> {
    let app = state.inner().clone();
    blocking(move || {
        let library = app.library()?;
        library
            .add_folder(&StdFs, &path, &kind, adult)
            .map_err(told)
    })
    .await
}

/// Search a folder no longer, and forget the games that only this search found. The folder and what is in it stay as they are.
#[tauri::command]
pub async fn folders_remove(
    id: String,
    state: State<'_, AppState>,
) -> Result<Vec<FolderView>, String> {
    let app = state.inner().clone();
    blocking(move || app.library()?.remove_folder(&id).map_err(told)).await
}

/// An error in the words made for the owner, without the core's own label in front of them.
pub(crate) fn told(error: Error) -> String {
    match error {
        Error::Invalid(why) => why,
        other => other.to_string(),
    }
}

// ---------------------------------------------------------------------------------------------
// Library folders and managed builds (old spec 1.2, 1.3, 1.5)
// ---------------------------------------------------------------------------------------------

/// The library folders, managed builds, active slots, old copies and operations that never finished.
#[tauri::command]
pub async fn manager_view(state: State<'_, AppState>) -> Result<ManagerView, String> {
    let app = state.inner().clone();
    blocking(move || app.manager()?.view().map_err(|e| e.to_string())).await
}

/// Register a folder as a library folder. `kind` is `builds` or `mods`. The folder must exist.
#[tauri::command]
pub async fn manager_add_root(
    id: String,
    label: String,
    path: String,
    kind: RootKind,
    state: State<'_, AppState>,
) -> Result<ManagerView, String> {
    let app = state.inner().clone();
    blocking(move || {
        app.manager()?
            .add_root(&id, &label, Path::new(&path), kind)
            .map_err(|e| e.to_string())
    })
    .await
}

/// Point a library folder at its place again after it moved. Only a folder with the right marker is accepted.
#[tauri::command]
pub async fn manager_relink_root(
    id: String,
    path: String,
    state: State<'_, AppState>,
) -> Result<ManagerView, String> {
    let app = state.inner().clone();
    blocking(move || {
        app.manager()?
            .relink_root(&id, Path::new(&path))
            .map_err(|e| e.to_string())
    })
    .await
}

/// Stop listing a library folder. Nothing in the folder is touched. Refused while a build is stored there.
#[tauri::command]
pub async fn manager_forget_root(
    id: String,
    state: State<'_, AppState>,
) -> Result<ManagerView, String> {
    let app = state.inner().clone();
    blocking(move || app.manager()?.forget_root(&id).map_err(|e| e.to_string())).await
}

/// Copy a library game's install into a library folder as a managed build. The original is only read.
/// This can take a long time for a large game, and nothing reports progress while it runs.
#[tauri::command]
pub async fn manager_import_build(
    game_id: String,
    variant: Variant,
    base_version: String,
    source_description: String,
    root_id: String,
    state: State<'_, AppState>,
) -> Result<BuiltView, String> {
    let app = state.inner().clone();
    blocking(move || {
        let source = app.build_source(&game_id, variant, base_version, source_description)?;
        app.manager()?
            .import_build(&source, &root_id)
            .map_err(|e| e.to_string())
    })
    .await
}

/// Record a library game's install, where it is, as a read-only baseline. Nothing is copied or written.
#[tauri::command]
pub async fn manager_register_in_place(
    game_id: String,
    variant: Variant,
    base_version: String,
    source_description: String,
    state: State<'_, AppState>,
) -> Result<BuiltView, String> {
    let app = state.inner().clone();
    blocking(move || {
        let source = app.build_source(&game_id, variant, base_version, source_description)?;
        app.manager()?
            .register_in_place(&source)
            .map_err(|e| e.to_string())
    })
    .await
}

/// Compare a build's files with its manifest. Changes nothing but the recorded result.
#[tauri::command]
pub async fn manager_verify_build(
    build_id: String,
    state: State<'_, AppState>,
) -> Result<VerifiedView, String> {
    let app = state.inner().clone();
    blocking(move || {
        app.manager()?
            .verify_build(&build_id)
            .map_err(|e| e.to_string())
    })
    .await
}

/// Make a build the active one of its slot. It is verified first and must match its manifest.
#[tauri::command]
pub async fn manager_activate_build(
    build_id: String,
    state: State<'_, AppState>,
) -> Result<ManagerView, String> {
    let app = state.inner().clone();
    blocking(move || {
        app.manager()?
            .activate_build(&build_id)
            .map_err(|e| e.to_string())
    })
    .await
}

/// Return a slot to the most recent earlier build that still verifies.
#[tauri::command]
pub async fn manager_rollback_slot(
    game_id: String,
    slot: String,
    state: State<'_, AppState>,
) -> Result<ManagerView, String> {
    let app = state.inner().clone();
    blocking(move || {
        app.manager()?
            .rollback_slot(&game_id, &slot)
            .map_err(|e| e.to_string())
    })
    .await
}

// ---- Mods (old spec 2.1) ----

/// The mod store, the profiles, and the mod state of every managed build.
#[tauri::command]
pub async fn mods_view(state: State<'_, AppState>) -> Result<ModsView, String> {
    let app = state.inner().clone();
    blocking(move || app.manager()?.mods_view().map_err(|e| e.to_string())).await
}

/// Copy a mod folder into a mod library folder as a verified copy. The folder is only read.
#[tauri::command]
pub async fn mods_import(
    source: ModSource,
    root_id: String,
    state: State<'_, AppState>,
) -> Result<ModsView, String> {
    let app = state.inner().clone();
    blocking(move || {
        app.manager()?
            .import_mod(&source, &root_id)
            .map_err(|e| e.to_string())
    })
    .await
}

/// Compare a stored mod with its own inventory. Reads only.
#[tauri::command]
pub async fn mods_verify(
    game_id: String,
    mod_id: String,
    version: String,
    state: State<'_, AppState>,
) -> Result<ModVerified, String> {
    let app = state.inner().clone();
    blocking(move || {
        app.manager()?
            .verify_mod(&game_id, &mod_id, &version)
            .map_err(|e| e.to_string())
    })
    .await
}

/// Make a profile for one game and one of its builds. It edits SUL's profile file and nothing else.
#[tauri::command]
pub async fn mods_create_profile(
    id: String,
    name: String,
    game_id: String,
    build_id: String,
    state: State<'_, AppState>,
) -> Result<ModsView, String> {
    let app = state.inner().clone();
    blocking(move || {
        app.manager()?
            .create_profile(&id, &name, &game_id, &build_id)
            .map_err(|e| e.to_string())
    })
    .await
}

/// Change one profile. Nothing is deployed or purged and no game file is touched.
#[tauri::command]
pub async fn mods_edit_profile(
    profile_id: String,
    edit: ProfileEdit,
    state: State<'_, AppState>,
) -> Result<ModsView, String> {
    let app = state.inner().clone();
    blocking(move || {
        app.manager()?
            .edit_profile(&profile_id, &edit)
            .map_err(|e| e.to_string())
    })
    .await
}

/// The dry run of a deploy. Changes nothing.
#[tauri::command]
pub async fn mods_plan_deploy(
    profile_id: String,
    state: State<'_, AppState>,
) -> Result<DeployPlan, String> {
    let app = state.inner().clone();
    blocking(move || {
        app.manager()?
            .plan_deploy(&profile_id)
            .map_err(|e| e.to_string())
    })
    .await
}

/// Put the enabled mods of a profile into its build. The core plans again first and refuses a blocked plan.
#[tauri::command]
pub async fn mods_deploy(
    profile_id: String,
    state: State<'_, AppState>,
) -> Result<Deployed, String> {
    let app = state.inner().clone();
    blocking(move || {
        app.manager()?
            .deploy(&profile_id)
            .map_err(|e| e.to_string())
    })
    .await
}

/// The dry run of a purge. Changes nothing.
#[tauri::command]
pub async fn mods_plan_purge(
    build_id: String,
    state: State<'_, AppState>,
) -> Result<PurgePlan, String> {
    let app = state.inner().clone();
    blocking(move || {
        app.manager()?
            .plan_purge(&build_id)
            .map_err(|e| e.to_string())
    })
    .await
}

/// Take what is deployed out of a build, touching only what the ownership ledger proves SUL put there.
#[tauri::command]
pub async fn mods_purge(build_id: String, state: State<'_, AppState>) -> Result<Purged, String> {
    let app = state.inner().clone();
    blocking(move || app.manager()?.purge(&build_id).map_err(|e| e.to_string())).await
}

/// Put back what the latest purge took out.
#[tauri::command]
pub async fn mods_undo_purge(
    build_id: String,
    purge_id: String,
    state: State<'_, AppState>,
) -> Result<Undone, String> {
    let app = state.inner().clone();
    blocking(move || {
        app.manager()?
            .undo_purge(&build_id, &purge_id)
            .map_err(|e| e.to_string())
    })
    .await
}

/// Purge what is deployed in the profile's build, then deploy the profile.
#[tauri::command]
pub async fn mods_purge_and_deploy(
    profile_id: String,
    state: State<'_, AppState>,
) -> Result<PurgedAndDeployed, String> {
    let app = state.inner().clone();
    blocking(move || {
        app.manager()?
            .purge_and_deploy(&profile_id)
            .map_err(|e| e.to_string())
    })
    .await
}

/// The saved recipes, the mods they can layer, the mod library folders and which games can be planned.
#[tauri::command]
pub async fn builder_view(state: State<'_, AppState>) -> Result<BuilderView, String> {
    let app = state.inner().clone();
    blocking(move || app.manager()?.builder_view().map_err(|e| e.to_string())).await
}

/// Keep a recipe: a new one (`replaces` empty) needs an unused id; a changed one names the SHA-256 of the
/// recipe it started from. Reads no mod and touches no game file.
#[tauri::command]
pub async fn builder_save_recipe(
    recipe: Recipe,
    replaces: Option<String>,
    state: State<'_, AppState>,
) -> Result<BuilderView, String> {
    let app = state.inner().clone();
    blocking(move || {
        app.manager()?
            .recipe_save(&recipe, replaces.as_deref())
            .map_err(|e| e.to_string())
    })
    .await
}

/// What a saved recipe would build. Writes nothing.
#[tauri::command]
pub async fn builder_plan_recipe(
    recipe_id: String,
    state: State<'_, AppState>,
) -> Result<RunPlan, String> {
    let app = state.inner().clone();
    blocking(move || {
        app.manager()?
            .recipe_plan(&recipe_id)
            .map_err(|e| e.to_string())
    })
    .await
}

/// Build a saved recipe into a new run folder in a mod library's workspace.
#[tauri::command]
pub async fn builder_run_recipe(
    recipe_id: String,
    root_id: String,
    state: State<'_, AppState>,
) -> Result<RecipeRan, String> {
    let app = state.inner().clone();
    blocking(move || {
        app.manager()?
            .recipe_run(&recipe_id, &root_id)
            .map_err(|e| e.to_string())
    })
    .await
}

/// The provenance record of a finished run. Reads only.
#[tauri::command]
pub async fn builder_read_run(
    recipe_id: String,
    root_id: String,
    run_id: String,
    state: State<'_, AppState>,
) -> Result<RunRecord, String> {
    let app = state.inner().clone();
    blocking(move || {
        app.manager()?
            .recipe_read_run(&recipe_id, &root_id, &run_id)
            .map_err(|e| e.to_string())
    })
    .await
}

/// Compare a finished run's files with its record. Reads only.
#[tauri::command]
pub async fn builder_verify_run(
    recipe_id: String,
    root_id: String,
    run_id: String,
    state: State<'_, AppState>,
) -> Result<VerifyReport, String> {
    let app = state.inner().clone();
    blocking(move || {
        app.manager()?
            .recipe_verify_run(&recipe_id, &root_id, &run_id)
            .map_err(|e| e.to_string())
    })
    .await
}

/// Some of a stored mod's files with their hashes, to help write a patch step. Reads only.
#[tauri::command]
pub async fn builder_mod_files(
    game_id: String,
    mod_id: String,
    version: String,
    filter: String,
    state: State<'_, AppState>,
) -> Result<ModFileList, String> {
    let app = state.inner().clone();
    blocking(move || {
        app.manager()?
            .mod_files(&game_id, &mod_id, &version, &filter)
            .map_err(|e| e.to_string())
    })
    .await
}

/// The recorded tools, what is known about the two tools that old spec 2.4 names, the finished recipe runs a tool can work
/// in, and the tools being followed. Reads no tool file.
#[tauri::command]
pub async fn tools_view(state: State<'_, AppState>) -> Result<ToolsView, String> {
    let app = state.inner().clone();
    blocking(move || app.manager()?.tools_view().map_err(|e| e.to_string())).await
}

/// Record a program the owner installed: its full path, hashed now. Nothing is copied, downloaded or started.
#[tauri::command]
pub async fn tools_register(
    request: ToolRegisterRequest,
    state: State<'_, AppState>,
) -> Result<ToolsView, String> {
    let app = state.inner().clone();
    blocking(move || {
        app.manager()?
            .tool_register(&request)
            .map_err(|e| e.to_string())
    })
    .await
}

/// Whether a tool's file is still the recorded one. Reads the file and changes nothing.
#[tauri::command]
pub async fn tools_check(id: String, state: State<'_, AppState>) -> Result<ToolChecked, String> {
    let app = state.inner().clone();
    blocking(move || app.manager()?.tool_check(&id).map_err(|e| e.to_string())).await
}

/// Accept the changed file as the tool, at a version the owner types. Names the hash the check showed.
#[tauri::command]
pub async fn tools_accept_change(
    id: String,
    new_version: String,
    seen_sha256: String,
    state: State<'_, AppState>,
) -> Result<ToolsView, String> {
    let app = state.inner().clone();
    blocking(move || {
        app.manager()?
            .tool_accept_change(&id, &new_version, &seen_sha256)
            .map_err(|e| e.to_string())
    })
    .await
}

/// Exactly what a run would start, and anything that would stop it. Starts nothing.
#[tauri::command]
pub async fn tools_plan_run(
    request: ToolRunRequest,
    state: State<'_, AppState>,
) -> Result<ToolRunPlan, String> {
    let app = state.inner().clone();
    blocking(move || {
        app.manager()?
            .tool_plan_run(&request)
            .map_err(|e| e.to_string())
    })
    .await
}

/// Start a tool on a finished recipe run's files. Returns at once; poll the run until it has finished.
#[tauri::command]
pub async fn tools_start_run(
    request: ToolRunRequest,
    state: State<'_, AppState>,
) -> Result<ToolStarted, String> {
    let app = state.inner().clone();
    blocking(move || {
        app.manager()?
            .tool_start_run(&request)
            .map_err(|e| e.to_string())
    })
    .await
}

/// Has a followed tool finished? Once it has, its record is kept beside the run.
#[tauri::command]
pub async fn tools_poll_run(run: u64, state: State<'_, AppState>) -> Result<ToolPolled, String> {
    let app = state.inner().clone();
    blocking(move || app.manager()?.tool_poll_run(run).map_err(|e| e.to_string())).await
}

/// The records kept for a finished recipe run, newest first. Reads only.
#[tauri::command]
pub async fn tools_run_records(
    workspace: WorkspaceRef,
    state: State<'_, AppState>,
) -> Result<StoredRunRecords, String> {
    let app = state.inner().clone();
    blocking(move || {
        app.manager()?
            .tool_run_records(&workspace)
            .map_err(|e| e.to_string())
    })
    .await
}

/// The builds the Play panel can offer, whether each game has an adapter, what is running and the last launches.
/// Reads only: it does not ask a running program whether it ended.
#[tauri::command]
pub async fn launch_view(state: State<'_, AppState>) -> Result<LaunchView, String> {
    let app = state.inner().clone();
    blocking(move || app.manager()?.launch_view().map_err(|e| e.to_string())).await
}

/// Start a build SUL knows, through its game's adapter. A refusal (no adapter, not ready, already running, a program
/// that no longer matches its record) comes back as a record with the reason, not as an error. `capture_output` keeps
/// the program's output, capped and with secrets masked, in a log file of its own.
#[tauri::command]
pub async fn launch_start(
    build_id: String,
    capture_output: bool,
    state: State<'_, AppState>,
) -> Result<Started, String> {
    let app = state.inner().clone();
    blocking(move || {
        app.warmer.stop(Why::GameStarted);
        app.manager()?
            .launch_start(&build_id, capture_output)
            .map_err(|e| e.to_string())
    })
    .await
}

/// Ask every running game whether it ended; returns the ones that did and the view after.
#[tauri::command]
pub async fn launch_refresh(state: State<'_, AppState>) -> Result<Refreshed, String> {
    let app = state.inner().clone();
    blocking(move || app.manager()?.launch_refresh().map_err(|e| e.to_string())).await
}

/// The categories in use and which games of the library carry them. Reads only.
#[tauri::command]
pub async fn catalogue_view(state: State<'_, AppState>) -> Result<CatalogueView, String> {
    let app = state.inner().clone();
    blocking(move || {
        app.manager()?
            .catalogue_view(&app.game_refs()?)
            .map_err(|e| e.to_string())
    })
    .await
}

/// Everything SUL knows about one game of the library: builds, adapter, capability label, launch state, categories,
/// the artwork reference and plain notes about what is missing. Reads only.
#[tauri::command]
pub async fn game_detail(
    game_id: String,
    state: State<'_, AppState>,
) -> Result<GameDetail, String> {
    let app = state.inner().clone();
    blocking(move || {
        let game = app.game_ref(&game_id)?;
        app.manager()?.game_detail(&game).map_err(|e| e.to_string())
    })
    .await
}

/// Replace a game's categories. The game must be one the library lists. Returns the game's detail and the catalogue
/// view after the change.
#[tauri::command]
pub async fn catalogue_set_categories(
    game_id: String,
    categories: Vec<String>,
    state: State<'_, AppState>,
) -> Result<Edited, String> {
    let app = state.inner().clone();
    blocking(move || {
        let game = app.game_ref(&game_id)?;
        app.manager()?
            .catalogue_set_categories(&game, &app.game_refs()?, &categories)
            .map_err(told)
    })
    .await
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::mpsc::channel;
    use std::time::Duration;

    use std::time::SystemTime;

    use sul_core::warm::Memory;
    use sul_launcher::play::{Computer, End, Running, Shown};
    use sul_launcher::registry::{GameSource, InstalledGame};
    use sul_launcher::steam::{ClientProbe, UrlOpener};
    use sul_launcher::warm::Around;

    use super::*;

    #[derive(Clone, Default)]
    struct Opened(Arc<Mutex<Vec<String>>>);

    impl UrlOpener for Opened {
        fn open(&self, url: &str) -> sul_core::Result<()> {
            self.0.lock().unwrap().push(url.to_owned());
            Ok(())
        }
    }

    struct Closed;

    impl ClientProbe for Closed {
        fn client_running(&self) -> bool {
            false
        }
    }

    fn state_with(opened: &Opened) -> (tempfile::TempDir, AppState) {
        let dir = tempfile::tempdir().unwrap();
        let steam = SteamManager::with_parts(Box::new(Closed), Box::new(opened.clone()));
        let state = AppState::with_steam(&dir.path().join("library.json"), steam);
        (dir, state)
    }

    /// No test may go to the internet, or ask the PC it runs on for the owner's key.
    #[test]
    fn what_was_found_online_is_beside_the_library_and_only_the_app_itself_goes_there() {
        let dir = tempfile::tempdir().unwrap();
        let found = r#"{ "games": { "gog-1": { "asked": 1, "found": "nothing" } } }"#;
        std::fs::write(dir.path().join("online.json"), found).unwrap();
        let steam = SteamManager::with_parts(Box::new(Closed), Box::new(Opened::default()));
        let state = AppState::with_steam(&dir.path().join("library.json"), steam);
        let view = state.online().unwrap().view();
        assert_eq!(view.unknown, 1);
        assert_eq!(
            view.problem.as_deref(),
            Some("a key can be kept only on Windows")
        );
    }

    /// The games' folders can be on a hard disk that first has to start turning, which takes seconds.
    #[test]
    fn the_games_are_there_while_the_manager_is_still_being_opened() {
        let dir = tempfile::tempdir().unwrap();
        let (go, wait) = channel::<()>();
        let turning = Arc::new(AtomicBool::new(false));
        let state = AppState::assemble(
            &dir.path().join("library.json"),
            SteamManager::with_parts(Box::new(Closed), Box::new(Opened::default())),
            {
                let turning = turning.clone();
                move |dir: &Path| {
                    let _ = wait.recv_timeout(Duration::from_secs(5));
                    turning.store(true, Ordering::SeqCst);
                    ManagerService::open(dir)
                }
            },
        );
        assert!(state.games().unwrap().is_empty());
        assert!(
            !turning.load(Ordering::SeqCst),
            "the games had to wait for the manager"
        );
        go.send(()).unwrap();
        assert!(state.manager().unwrap().view().is_ok());
    }

    #[test]
    fn a_fresh_library_is_empty_and_has_no_matrices() {
        let (_dir, state) = state_with(&Opened::default());
        assert!(state.games().unwrap().is_empty());
        let error = state.matrix("steam-553850").unwrap_err();
        assert!(error.contains("steam-553850"), "{error}");
    }

    #[test]
    fn ticks_for_unknown_games_or_features_are_refused() {
        let (_dir, state) = state_with(&Opened::default());
        assert!(state.tick("steam-553850", "mods", true).is_err());
        let error = state
            .tick("steam-553850", "no_such_feature", true)
            .unwrap_err();
        assert!(error.contains("no_such_feature"), "{error}");
    }

    #[test]
    fn launching_goes_through_the_steam_manager() {
        let opened = Opened::default();
        let (_dir, state) = state_with(&opened);

        state.launch(553850).unwrap();
        assert_eq!(*opened.0.lock().unwrap(), ["steam://run/553850"]);

        assert!(state.launch(0).is_err(), "app id 0 is not a game");
        assert_eq!(
            opened.0.lock().unwrap().len(),
            1,
            "nothing was opened for it"
        );
    }

    /// A computer on which a program that was started never ends, and on which these programs show a window.
    struct Endless(Vec<Shown>);

    impl Computer for Endless {
        fn start(&self, _program: &Path) -> sul_core::Result<End> {
            Ok(Box::new(|| {
                std::thread::park();
            }))
        }
        fn show_folder(&self, _folder: &Path) -> sul_core::Result<()> {
            Ok(())
        }
        fn running(&self, _dir: &Path, _since: SystemTime) -> Vec<Running> {
            Vec::new()
        }
        fn shown(&self) -> Vec<Shown> {
            self.0.clone()
        }
        fn awake(&self) -> Duration {
            Duration::ZERO
        }
    }

    struct Found(InstalledGame);

    impl GameScanner for Found {
        fn scan(&self) -> sul_core::Result<Vec<InstalledGame>> {
            Ok(vec![self.0.clone()])
        }
    }

    /// As [`state_with`], with the game "some-game", which has these programs, in a real folder.
    fn state_with_a_game(programs: &[&str]) -> (tempfile::TempDir, AppState) {
        let (dir, state) = state_with(&Opened::default());
        let folder = dir.path().join("Some Game");
        std::fs::create_dir(&folder).unwrap();
        for program in programs {
            std::fs::write(folder.join(program), [1; 1000]).unwrap();
        }
        let game = InstalledGame::new("some-game", "Some Game", folder, GameSource::DriveScan);
        state.scan_with(&Found(game)).unwrap();
        let player = Player::new(Endless(vec![]), [Duration::ZERO; 2]);
        (dir, state.with_player(player))
    }

    /// As [`state_with_a_game`], and the owner has been playing it for so many minutes, but did not start it with SUL.
    fn state_with_a_game_that_runs(minutes: u64) -> (tempfile::TempDir, AppState) {
        let (dir, state) = state_with_a_game(&["SomeGame.exe"]);
        let state = state.with_player(somebody_plays(dir.path(), minutes));
        (dir, state)
    }

    fn somebody_plays(dir: &Path, minutes: u64) -> Player {
        let shown = Shown {
            program: dir.join("Some Game").join("SomeGame.exe"),
            runs_for: Duration::from_secs(minutes * 60),
        };
        Player::new(Endless(vec![shown]), [Duration::ZERO; 2])
    }

    /// The minutes of "some-game" that are written down.
    fn written_down(dir: &Path, state: &AppState) -> u32 {
        let kept = HoursService::open(dir.join("play-time.json")).unwrap();
        let games = state.games().unwrap();
        let view = kept.look(Err(NoHours::NoSteam), &games, Clock::now(0));
        view.games[0].minutes
    }

    #[test]
    fn a_game_that_was_started_without_sul_is_not_started_again() {
        let (_dir, state) = state_with_a_game_that_runs(1);
        let refusal = state.play("some-game", None).unwrap_err();
        assert_eq!(refusal, "Some Game is running already");
    }

    #[test]
    fn looking_does_not_write_to_the_disk_every_time() {
        let (dir, state) = state_with_a_game_that_runs(2);
        state.look_around().unwrap();
        assert!(!dir.path().join("play-time.json").exists());
        state.count(true).unwrap();
        assert_eq!(written_down(dir.path(), &state), 2);
    }

    /// The drive may be full for a while.
    #[test]
    fn hours_that_cannot_be_written_down_yet_are_not_lost() {
        let (dir, state) = state_with_a_game_that_runs(90);
        let file = dir.path().join("play-time.json");
        state.hours().unwrap();
        std::fs::create_dir(&file).unwrap(); // So there can be no such file.
        let error = state.look_around().unwrap_err();
        assert!(error.contains("hours could not be saved"), "{error}");
        std::fs::remove_dir(&file).unwrap();
        state.look_around().unwrap();
        assert_eq!(written_down(dir.path(), &state), 90);
    }

    #[test]
    fn a_game_that_goes_on_while_sul_is_opened_again_is_not_counted_twice() {
        let (dir, state) = state_with_a_game_that_runs(90);
        state.look_around().unwrap();
        let steam = SteamManager::with_parts(Box::new(Closed), Box::new(Opened::default()));
        let again = AppState::with_steam(&dir.path().join("library.json"), steam)
            .with_player(somebody_plays(dir.path(), 90));
        again.look_around().unwrap();
        assert_eq!(written_down(dir.path(), &again), 90);
    }

    /// How the warm-up of this state ends.
    #[track_caller]
    fn end_of_the_warm_up(state: &AppState) -> WarmView {
        for _ in 0..500 {
            match state.warmer.view() {
                WarmView::Reading { .. } => std::thread::sleep(Duration::from_millis(10)),
                ended => return ended,
            }
        }
        panic!("it goes on: {:?}", state.warmer.view());
    }

    fn gave_way(end: &WarmView) -> bool {
        matches!(end, WarmView::Stopped { why, .. } if *why == Why::GameStarted)
    }

    #[test]
    fn a_warm_up_gives_way_to_a_game_that_runs() {
        let (_dir, state) = state_with_a_game(&["SomeGame.exe"]);
        state.play("some-game", None).unwrap();
        state.warm_up(&["some-game".into()]).unwrap();
        let end = end_of_the_warm_up(&state);
        assert!(gave_way(&end), "{end:?}");
    }

    /// The game that starts needs the drive.
    #[test]
    fn a_warm_up_stops_when_a_game_is_started() {
        let end = during_a_warm_up(&[], |state| state.launch(553850).unwrap());
        assert!(gave_way(&end), "{end:?}");
        let end = during_a_warm_up(&["SomeGame.exe"], |state| {
            let played = state.play("some-game", None).unwrap();
            assert!(matches!(played, Played::Started { .. }));
        });
        assert!(gave_way(&end), "{end:?}");
    }

    #[test]
    fn a_warm_up_goes_on_when_sul_has_to_ask_which_program_is_the_game() {
        let end = during_a_warm_up(&["one.exe", "two.exe"], |state| {
            let played = state.play("some-game", None).unwrap();
            assert!(matches!(played, Played::Unclear { .. }));
        });
        assert!(matches!(end, WarmView::Ready { .. }), "{end:?}");
    }

    /// How a warm-up ends that is in the middle of its work when this happens.
    #[track_caller]
    fn during_a_warm_up(programs: &[&str], happens: fn(&AppState)) -> WarmView {
        let (dir, mut state) = state_with_a_game(programs);
        std::fs::write(dir.path().join("data.pak"), [1; 1000]).unwrap();
        let (asks, asked) = channel();
        let (go, wait) = channel::<()>();
        let wait = Mutex::new(wait);
        state.warmer = Warmer::new(Around {
            memory: Box::new(|| {
                Some(Memory {
                    total: 1 << 30,
                    free: 1 << 30,
                })
            }),
            // Waits in the middle of the warm-up until it has happened.
            game_running: Box::new(move || {
                let _ = asks.send(());
                let _ = wait.lock().unwrap().recv();
                false
            }),
            every: Duration::ZERO,
        });
        state
            .warmer
            .start(vec![("steam-1".into(), dir.path().into())]);
        asked.recv().unwrap();
        happens(&state);
        drop(go);
        end_of_the_warm_up(&state)
    }

    #[test]
    fn sul_looks_for_new_games_by_itself_but_not_while_one_is_played() {
        let (dir, state) = state_with_a_game_that_runs(1);
        let folder = dir.path().join("New Game");
        let new = InstalledGame::new("new-game", "New Game", folder, GameSource::DriveScan);
        let look = |state: &AppState| state.look_with(&Found(new.clone()));
        state.look_around().unwrap();
        assert_eq!(look(&state), Ok(None), "its drive belongs to the game");
        let state = state.with_player(Player::new(Endless(vec![]), [Duration::ZERO; 2]));
        assert_eq!(look(&state), Ok(Some(vec!["new-game".to_owned()])));
        assert_eq!(look(&state), Ok(None), "nothing is new");
    }

    #[cfg(not(windows))]
    #[test]
    fn scanning_reports_that_it_needs_windows() {
        let (_dir, state) = state_with(&Opened::default());
        let error = state.scanner().err().unwrap();
        assert!(error.to_lowercase().contains("windows"), "{error}");
    }

    #[test]
    fn a_library_that_cannot_open_is_reported_by_every_command_not_a_crash() {
        let dir = tempfile::tempdir().unwrap();
        // A folder where the library file should be: it can be neither read nor replaced as a file.
        let library_file = dir.path().join("library.json");
        std::fs::create_dir(&library_file).unwrap();
        let state = AppState::with_steam(
            &library_file,
            SteamManager::with_parts(Box::new(Closed), Box::new(Opened::default())),
        );
        for error in [
            state.games().unwrap_err(),
            state.matrix("x").unwrap_err(),
            state.tick("x", "mods", true).unwrap_err(),
        ] {
            assert!(
                error.starts_with("the game library could not be opened"),
                "{error}"
            );
        }
        // Launching does not depend on the library.
        assert!(state.launch(480).is_ok());
    }
}
