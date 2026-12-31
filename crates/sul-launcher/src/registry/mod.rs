//! Registry scanner (new-spec home: Ch. 3 §2.1 and §2.14, `launcher.steam_library_parsing`, R0; `docs/decisions/0009` row A1):
//! discovers installed games across all drives.
//!
//! "Across all drives" works through six independent sources, merged and
//! de-duplicated by install folder:
//!
//! | Source              | Finds                                            | Module          |
//! |---------------------|--------------------------------------------------|-----------------|
//! | Steam libraries     | every library in `libraryfolders.vdf`, any drive | `steam_library` |
//! | GOG Galaxy keys     | GOG installs, wherever the path points           | `gog`           |
//! | Uninstall keys      | registered installers, wherever the path points  | `uninstall`     |
//! | Launchers' lists    | what Epic and Ubisoft list, wherever it is       | `launchers`     |
//! | Drive probing       | games in "Games"-style folders on each fixed drive | `drives`      |
//! | Chosen folders      | games anywhere in the folders the owner added    | `search`        |
//!
//! Everything reads through two seams, [`RegistryAccess`] and [`crate::fsys::FileSystem`],
//! so it runs against in-memory fakes in tests. The only code that touches Windows
//! APIs is [`WindowsRegistry`] and [`FixedDrives`], both thin adapters.

mod access;
mod drives;
mod gog;
mod launchers;
pub mod paths;
mod program;
mod search;
mod steam_achievements;
mod steam_apps;
mod steam_binary;
mod steam_hours;
mod steam_library;
mod steam_store;
mod title;
mod uninstall;
mod vdf;

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

pub use access::{Hive, KeyPath, RawKey, RegValue, RegistryAccess, View};
pub use drives::{DriveLister, StaticDrives};
pub(crate) use program::only_helps;
pub use program::{program, programs};
pub use steam_achievements::{Achievement, AchievementSet, SteamAchievements};
pub use steam_apps::{SteamApp, SteamApps};
pub use steam_hours::{
    NoHours, SteamHours, system_achievements, system_hours, system_libraries, system_pictures,
    system_store,
};
pub use steam_library::{NewestHere, SteamLibrary, newest_here};
pub use steam_store::{SteamStore, StorePage};

#[cfg(windows)]
pub use access::WindowsRegistry;
#[cfg(windows)]
pub use drives::FixedDrives;

use crate::folders::GameFolder;
use crate::fsys::FileSystem;
use crate::steam::SteamAppInfo;
use sul_core::{Error, Result};

/// Every Steam library folder (any drive) that the registry and `libraryfolders.vdf` lead to,
/// each listed once. Feed the result to [`crate::steam::is_inside_steam_library`] to keep a
/// managed build outside Steam's update reach.
pub fn steam_library_roots<R, F>(registry: &R, fs: &F) -> Result<Vec<PathBuf>>
where
    R: RegistryAccess + ?Sized,
    F: FileSystem + ?Sized,
{
    steam_library::library_roots(registry, fs)
}

/// Where a game entry was discovered or how it is run.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GameSource {
    Steam,
    Gog,
    /// A generic installer entry in the Uninstall registry keys.
    Registry,
    /// Found only by looking inside a conventional library folder on a drive.
    DriveScan,
    /// Found only by searching a folder the owner added ([`crate::folders`]).
    Folder,
    Emulated,
    Manual,
}

impl GameSource {
    /// Lower wins when two sources report the same install folder.
    fn precedence(self) -> u8 {
        match self {
            Self::Steam => 0,
            Self::Gog => 1,
            Self::Registry => 2,
            Self::DriveScan => 3,
            Self::Folder => 4,
            Self::Emulated => 5,
            Self::Manual => 6,
        }
    }

    /// Whether it says where a game was found and nothing more. Steam and GOG have an id and a name of their own for each game.
    pub(crate) fn is_only_a_place(self) -> bool {
        matches!(self, Self::Registry | Self::DriveScan | Self::Folder)
    }

    /// Scans never create or remove these; the user does.
    pub fn is_user_managed(self) -> bool {
        matches!(self, Self::Emulated | Self::Manual)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct InstalledGame {
    /// Stable id; satisfies [`sul_core::storage::validate_game_id`].
    pub id: String,
    pub name: String,
    pub install_dir: PathBuf,
    pub source: GameSource,
    /// The launcher's own identifier (Steam app id, GOG game id).
    #[serde(default)]
    pub store_id: Option<String>,
    #[serde(default)]
    pub publisher: Option<String>,
    /// The name of the launcher it belongs to. Steam and GOG are a [`GameSource`] of their own, so their games have none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub launcher: Option<String>,
    /// The version that is installed, as the launcher, the installer or the folder calls it. Steam counts builds instead
    /// ([`SteamAppInfo::build_id`]).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub version: Option<String>,
    /// What Steam's files say about it. Steam games only; recorded, never edited.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub steam: Option<SteamAppInfo>,
}

impl InstalledGame {
    /// A game that no more is known of than where it is.
    pub fn new(
        id: impl Into<String>,
        name: impl Into<String>,
        install_dir: impl Into<PathBuf>,
        source: GameSource,
    ) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            install_dir: install_dir.into(),
            source,
            store_id: None,
            publisher: None,
            launcher: None,
            version: None,
            steam: None,
        }
    }

    /// The app id that Steam starts it with. `None` for a game that is not from Steam.
    pub fn steam_app_id(&self) -> Option<u32> {
        let id = self.store_id.as_ref()?;
        (self.source == GameSource::Steam)
            .then(|| id.parse().ok())
            .flatten()
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ScanOptions {
    /// Also return installed programs with no sign of being a game, so a UI can
    /// offer them. Updates, redistributables and launchers stay excluded.
    pub include_unclassified: bool,
    /// Keep entries whose install folder no longer exists (stale registry entries,
    /// disconnected drives).
    pub keep_missing: bool,
    /// Folders the owner told SUL to search as well.
    pub folders: Vec<GameFolder>,
}

pub trait GameScanner {
    fn scan(&self) -> Result<Vec<InstalledGame>>;
}

/// Case-, separator- and repeated-separator-insensitive key for comparing install folders.
pub(crate) fn path_key(path: &Path) -> String {
    let key = paths::normalize_key(&path.to_string_lossy());
    let (unc, rest) = match key.strip_prefix("\\\\") {
        Some(rest) => ("\\\\", rest),
        None => ("", key.as_str()),
    };

    let mut out = String::from(unc);
    let mut previous_was_separator = false;
    for c in rest.chars() {
        let is_separator = c == '\\';
        if !(is_separator && previous_was_separator) {
            out.push(c);
        }
        previous_was_separator = is_separator;
    }
    out
}

/// Whether `dir` is `folder` or lies in it, however the two are written.
pub(crate) fn is_inside(dir: &Path, folder: &Path) -> bool {
    path_key(dir)
        .strip_prefix(&path_key(folder))
        .is_some_and(|rest| rest.is_empty() || rest.starts_with('\\'))
}

/// Expand `%NAME%` references in a registry string (REG_EXPAND_SZ is returned unexpanded).
pub(crate) fn expand_env(value: &str) -> String {
    paths::expand_env_vars(value, |name| std::env::var(name).ok())
}

/// The version that a file or the registry names, unless the text cannot be one: no version is that long, or two lines.
fn version_text(text: &str) -> Option<String> {
    let text = text.trim();
    let is_one = !text.is_empty() && text.chars().count() <= 80 && !text.contains(char::is_control);
    is_one.then(|| text.to_owned())
}

/// `"Foo.EXE"` -> `Some("Foo")`; the name of anything that is not a program -> `None`.
pub(crate) fn program_name(file: &str) -> Option<&str> {
    let (name, ending) = file.rsplit_once('.')?;
    ending.eq_ignore_ascii_case("exe").then_some(name)
}

/// What two names have in common however they are written: `Some_Game` and `SomeGame` are the same.
fn letters_and_digits(text: &str) -> String {
    text.chars()
        .filter(|c| c.is_alphanumeric())
        .flat_map(char::to_lowercase)
        .collect()
}

/// How deep in its folder a game's program may be. Unreal games that start without a helper need all
/// four: `Fortnite\FortniteGame\Binaries\Win64\*.exe`.
const PROGRAM_DEPTH: usize = 4;

/// Whether there is a program in `dir`, at most [`PROGRAM_DEPTH`] folders deep.
///
/// A folder that cannot be opened counts as a yes: a stray entry in the list is better than a game
/// that vanishes from it. The search goes level by level, because most games keep the program near the
/// top and are then settled after one or two folders.
pub(crate) fn holds_a_program<F: FileSystem + ?Sized>(fs: &F, dir: &Path) -> bool {
    let mut level = vec![dir.to_path_buf()];
    for _ in 0..PROGRAM_DEPTH {
        let mut deeper = Vec::new();
        for folder in &level {
            let Ok(entries) = fs.list_dir(folder) else {
                return true;
            };
            for entry in entries {
                if entry.is_dir {
                    deeper.push(folder.join(&entry.name));
                } else if program_name(&entry.name).is_some() {
                    return true;
                }
            }
        }
        level = deeper;
    }
    false
}

/// One game per install folder and per id; the highest-precedence source wins.
fn dedupe(mut games: Vec<InstalledGame>) -> Vec<InstalledGame> {
    games.sort_by_key(|g| g.source.precedence()); // stable: keeps discovery order within a source

    let mut seen_dirs = BTreeSet::new();
    let mut seen_ids = BTreeSet::new();
    let mut kept: Vec<InstalledGame> = Vec::new();

    for game in games {
        let dir_key = path_key(&game.install_dir);
        if seen_dirs.contains(&dir_key) || seen_ids.contains(&game.id) {
            // Keep the winner but borrow from a duplicate what it lacks.
            let mut winners = kept.iter_mut();
            if let Some(winner) = winners.find(|w| path_key(&w.install_dir) == dir_key) {
                winner.publisher = winner.publisher.take().or(game.publisher);
                winner.version = winner.version.take().or(game.version);
                if winner.source.is_only_a_place() {
                    winner.launcher = winner.launcher.take().or(game.launcher);
                }
            }
            continue;
        }
        seen_dirs.insert(dir_key);
        seen_ids.insert(game.id.clone());
        kept.push(game);
    }
    kept
}

/// Collect a source's result; a failing source is logged and must not hide the others.
fn absorb(
    found: &mut Vec<InstalledGame>,
    first_error: &mut Option<Error>,
    source: &str,
    result: Result<Vec<InstalledGame>>,
) {
    match result {
        Ok(games) => found.extend(games),
        Err(error) => {
            tracing::warn!(source, %error, "game discovery source failed");
            first_error.get_or_insert(error);
        }
    }
}

/// Discovers installed games from the registry, Steam libraries and drives.
pub struct RegistryScanner<R, F, D> {
    registry: R,
    fs: F,
    drives: D,
    options: ScanOptions,
}

impl<R, F, D> RegistryScanner<R, F, D> {
    pub fn new(registry: R, fs: F, drives: D, options: ScanOptions) -> Self {
        Self {
            registry,
            fs,
            drives,
            options,
        }
    }
}

impl<R, F, D> GameScanner for RegistryScanner<R, F, D>
where
    R: RegistryAccess,
    F: FileSystem,
    D: DriveLister,
{
    fn scan(&self) -> Result<Vec<InstalledGame>> {
        let mut found = Vec::new();
        let mut first_error = None;

        absorb(
            &mut found,
            &mut first_error,
            "steam",
            steam_library::discover(&self.registry, &self.fs),
        );
        absorb(
            &mut found,
            &mut first_error,
            "gog",
            gog::discover(&self.registry),
        );
        absorb(
            &mut found,
            &mut first_error,
            "uninstall",
            uninstall::discover(&self.registry, self.options.include_unclassified),
        );
        absorb(
            &mut found,
            &mut first_error,
            "ubisoft",
            launchers::of_ubisoft(&self.registry),
        );
        // Before the drive search, which knows only the name of the folder.
        found.extend(launchers::of_epic(&self.fs, &launchers::epics_lists()));
        let roots = self.drives.fixed_drive_roots();
        let chosen = &self.options.folders;
        // The drive search takes every folder in a library for one game. Where the owner chose a folder, the closer search
        // decides: a group of games is not a game.
        found.extend(drives::probe(&self.fs, &roots).into_iter().filter(|game| {
            !chosen.iter().any(|folder| {
                folder.holds(&game.install_dir) || is_inside(&folder.path, &game.install_dir)
            })
        }));
        found.extend(search::search(&self.fs, chosen));

        // Every source failed and nothing was found: surface the error instead of
        // reporting a misleading empty library.
        if found.is_empty()
            && let Some(error) = first_error
        {
            return Err(error);
        }

        let mut games = dedupe(found);
        if !self.options.keep_missing {
            games.retain(|game| self.fs.is_dir(&game.install_dir));
        }
        // An installer's entry can outlive its program. The drive search has looked for one already, and what Steam or GOG
        // lists is a game even while it is still downloading.
        games.retain(|game| {
            game.source != GameSource::Registry || holds_a_program(&self.fs, &game.install_dir)
        });
        games.sort_by_cached_key(|g| (g.name.to_lowercase(), g.id.clone()));
        Ok(games)
    }
}

/// Looks up in Steam's lists which of the games that were found Steam marks for adults.
#[cfg(windows)]
struct Marked<S>(S);

#[cfg(windows)]
impl<S: GameScanner> GameScanner for Marked<S> {
    fn scan(&self) -> Result<Vec<InstalledGame>> {
        let mut games = self.0.scan()?;
        if let Some(apps) = steam_hours::system_apps() {
            apps.mark(&mut games);
        }
        Ok(games)
    }
}

/// A scanner wired to the live system. Windows only.
#[cfg(windows)]
pub fn system_scanner(options: ScanOptions) -> Result<Box<dyn GameScanner>> {
    Ok(Box::new(Marked(RegistryScanner::new(
        WindowsRegistry,
        crate::fsys::StdFs,
        FixedDrives,
        options,
    ))))
}

/// A scanner wired to the live system. Windows only.
#[cfg(not(windows))]
pub fn system_scanner(_options: ScanOptions) -> Result<Box<dyn GameScanner>> {
    Err(Error::Unsupported("registry scanning requires Windows"))
}

#[cfg(test)]
pub(crate) use steam_achievements::fake as fake_achievements;
#[cfg(test)]
pub(crate) use steam_apps::fake as fake_apps;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fsys::fake::FakeFs;
    use access::{MemoryRegistry, s};
    use sul_core::storage::validate_game_id;

    const UNINSTALL: &str = r"SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall";

    fn steam_root() -> PathBuf {
        PathBuf::from(r"c:\program files (x86)\steam")
    }

    fn acf(app_id: &str, name: &str) -> String {
        format!(
            "\"AppState\"\n{{\n\t\"appid\" \"{app_id}\"\n\t\"name\" \"{name}\"\n\t\"StateFlags\" \"4\"\n\t\"installdir\" \"{name}\"\n}}\n"
        )
    }

    /// A machine with Steam (two libraries), GOG, registered installers, an
    /// unregistered game on D:, and a stale registry entry.
    fn machine() -> (MemoryRegistry, FakeFs, StaticDrives) {
        let mut reg = MemoryRegistry::default();
        let lm = Hive::LocalMachine;
        let add = |reg: &mut MemoryRegistry, view, key: &str, values: &[(&str, RegValue)]| {
            reg.add(lm, view, &format!(r"{UNINSTALL}\{key}"), values);
        };

        reg.add(
            Hive::CurrentUser,
            View::Registry64,
            r"SOFTWARE\Valve\Steam",
            &[("SteamPath", s("c:/program files (x86)/steam"))],
        );
        // Same folder the Steam manifest reports: must collapse into one entry.
        add(
            &mut reg,
            View::Registry32,
            "Steam App 220",
            &[
                ("DisplayName", s("Half-Life 2")),
                (
                    "InstallLocation",
                    s(r"C:\Program Files (x86)\Steam\steamapps\common\Half-Life 2"),
                ),
                ("Publisher", s("Valve")),
            ],
        );
        // Also found by drive probing: the registry entry wins.
        add(
            &mut reg,
            View::Registry64,
            "FooGame",
            &[
                ("DisplayName", s("Foo Game")),
                ("InstallLocation", s(r"D:\Games\Foo")),
                ("Publisher", s("Foo Studio")),
            ],
        );
        add(
            &mut reg,
            View::Registry64,
            "GoneGame",
            &[
                ("DisplayName", s("Gone Game")),
                ("InstallLocation", s(r"D:\Games\Gone")),
            ],
        );
        // Its uninstaller left the folder behind, without a program in it.
        add(
            &mut reg,
            View::Registry64,
            "LeftoverGame",
            &[
                ("DisplayName", s("Leftover Game")),
                ("InstallLocation", s(r"D:\Games\Leftover")),
            ],
        );
        add(
            &mut reg,
            View::Registry64,
            "SomeEditor",
            &[
                ("DisplayName", s("Some Editor")),
                ("InstallLocation", s(r"C:\Program Files\SomeEditor")),
            ],
        );
        reg.add(
            lm,
            View::Registry32,
            r"SOFTWARE\GOG.com\Games\1207658924",
            &[
                ("gameID", s("1207658924")),
                ("gameName", s("The Witcher 3")),
                ("path", s(r"E:\GOG Games\The Witcher 3")),
            ],
        );

        let lib2 = PathBuf::from(r"D:\SteamLibrary");
        let drive_d = PathBuf::from(r"D:\");
        let drive_c = PathBuf::from(r"C:\");
        let apps1 = steam_root().join("steamapps");
        let apps2 = lib2.join("steamapps");
        let vdf = "\"libraryfolders\"\n{\n\t\"0\" { \"path\" \"c:\\\\program files (x86)\\\\steam\" }\n\t\"1\" { \"path\" \"D:\\\\SteamLibrary\" }\n}";

        let fs = FakeFs::new()
            .file(apps1.join("libraryfolders.vdf"), vdf)
            .file(
                apps1.join("appmanifest_220.acf"),
                &acf("220", "Half-Life 2"),
            )
            .file(
                apps2.join("appmanifest_359320.acf"),
                &acf("359320", "Elite Dangerous"),
            )
            .dir(apps1.join("common").join("Half-Life 2"))
            .dir(apps2.join("common").join("Elite Dangerous"))
            // Registry-supplied folders exist as plain strings...
            .file(PathBuf::from(r"D:\Games\Foo").join("foo.exe"), "")
            .file(PathBuf::from(r"D:\Games\Leftover").join("log.xml"), "")
            .dir(PathBuf::from(r"E:\GOG Games\The Witcher 3"))
            .file(
                PathBuf::from(r"C:\Program Files\SomeEditor").join("e.exe"),
                "",
            )
            // ...and the drive-probe view of D:\Games built with join.
            .file(drive_d.join("Games").join("Foo").join("foo.exe"), "")
            .file(drive_d.join("Games").join("Bar").join("bar.exe"), "")
            .dir(drive_c.join("Windows"));

        (reg, fs, StaticDrives(vec![drive_c, drive_d]))
    }

    fn scan_with(options: ScanOptions) -> Vec<InstalledGame> {
        let (reg, fs, drives) = machine();
        RegistryScanner::new(reg, fs, drives, options)
            .scan()
            .unwrap()
    }

    fn names(games: &[InstalledGame]) -> Vec<&str> {
        games.iter().map(|g| g.name.as_str()).collect()
    }

    #[test]
    fn default_scan_merges_all_sources() {
        let games = scan_with(ScanOptions::default());
        assert_eq!(
            names(&games),
            [
                "Bar",
                "Elite Dangerous",
                "Foo Game",
                "Half-Life 2",
                "The Witcher 3"
            ]
        );

        let source_of = |name: &str| games.iter().find(|g| g.name == name).unwrap().source;
        assert_eq!(source_of("Bar"), GameSource::DriveScan);
        assert_eq!(source_of("Elite Dangerous"), GameSource::Steam);
        assert_eq!(
            source_of("Foo Game"),
            GameSource::Registry,
            "registry beats drive probe"
        );
        assert_eq!(
            source_of("Half-Life 2"),
            GameSource::Steam,
            "steam beats uninstall key"
        );
        assert_eq!(source_of("The Witcher 3"), GameSource::Gog);
    }

    #[test]
    fn duplicates_keep_the_winner_and_borrow_the_publisher() {
        let games = scan_with(ScanOptions::default());
        let hl2 = games.iter().find(|g| g.name == "Half-Life 2").unwrap();
        assert_eq!(
            hl2.publisher.as_deref(),
            Some("Valve"),
            "steam manifest has none; uninstall key does"
        );
        assert_eq!(hl2.id, "steam-220");
        assert_eq!(games.iter().filter(|g| g.name == "Half-Life 2").count(), 1);
    }

    #[test]
    fn stale_entries_are_dropped_unless_kept() {
        assert!(!names(&scan_with(ScanOptions::default())).contains(&"Gone Game"));

        let kept = scan_with(ScanOptions {
            keep_missing: true,
            ..Default::default()
        });
        assert!(names(&kept).contains(&"Gone Game"));
    }

    #[test]
    fn an_installers_entry_goes_when_its_program_is_gone_but_a_stores_entry_stays() {
        let games = scan_with(ScanOptions::default());
        assert!(!names(&games).contains(&"Leftover Game"));
        // No program in these two folders either, but Steam and GOG say the game is there: it may still be downloading.
        assert!(names(&games).contains(&"Elite Dangerous"));
        assert!(names(&games).contains(&"The Witcher 3"));
    }

    #[test]
    fn unclassified_software_is_opt_in() {
        assert!(!names(&scan_with(ScanOptions::default())).contains(&"Some Editor"));

        let all = scan_with(ScanOptions {
            include_unclassified: true,
            ..Default::default()
        });
        assert!(names(&all).contains(&"Some Editor"));
    }

    #[test]
    fn ids_are_valid_unique_and_output_is_deterministic() {
        let options = ScanOptions {
            include_unclassified: true,
            keep_missing: true,
            ..Default::default()
        };
        let games = scan_with(options.clone());

        let mut ids: Vec<_> = games.iter().map(|g| g.id.as_str()).collect();
        for id in &ids {
            validate_game_id(id).unwrap();
        }
        ids.sort();
        ids.dedup();
        assert_eq!(ids.len(), games.len());

        assert_eq!(games, scan_with(options));
    }

    /// The same machine with a folder somebody filled by hand, and with one inside `D:\Games`, where the drive search takes
    /// a whole group for one game.
    fn scan_of_folders(chosen: &[&str]) -> Vec<InstalledGame> {
        let (reg, fs, drives) = machine();
        let below = |root: &str, parts: &[&str]| {
            let mut path = PathBuf::from(root);
            path.extend(parts);
            path
        };
        let mut fs = fs;
        // Every way the scanner may write these paths, because the made-up drive takes them literally.
        for (roots, parts) in [
            (
                &[r"E:\Mine"][..],
                &["Short ones", "OneGame-1.0-pc", "one.exe"][..],
            ),
            (&[r"E:\Mine"], &["Two", "two.exe"]),
            (&[r"D:\Games"], &["Foo", "foo.exe"]),
        ] {
            for root in roots {
                fs = fs.file(below(root, parts), "");
            }
        }
        for game in ["Three", "Four"] {
            fs = fs
                .file(below(r"D:\", &["Games", "Group", game, "game.exe"]), "")
                .file(below(r"D:\Games", &["Group", game, "game.exe"]), "")
                .file(below(r"D:\Games\Group", &[game, "game.exe"]), "")
                .file(below(&format!(r"D:\Games\Group\{game}"), &["game.exe"]), "");
        }
        let folders = chosen
            .iter()
            .map(|path| GameFolder::new(path, "Puzzle games", false).unwrap())
            .collect();
        let options = ScanOptions {
            folders,
            ..Default::default()
        };
        RegistryScanner::new(reg, fs, drives, options)
            .scan()
            .unwrap()
    }

    #[test]
    fn games_in_a_chosen_folder_join_the_others() {
        let without = scan_of_folders(&[]);
        assert!(!names(&without).contains(&"One Game"));

        let with = scan_of_folders(&[r"E:\Mine"]);
        let new: Vec<&InstalledGame> = with.iter().filter(|g| !without.contains(g)).collect();
        assert_eq!(
            new.iter().map(|g| g.name.as_str()).collect::<Vec<_>>(),
            ["One Game", "Two"]
        );
        assert!(new.iter().all(|g| g.source == GameSource::Folder));
        assert_eq!(with.len(), without.len() + 2, "nothing else changed");
    }

    #[test]
    fn a_chosen_folder_is_searched_instead_of_guessed_at() {
        let guessed = scan_of_folders(&[]);
        assert!(
            names(&guessed).contains(&"Group"),
            "one entry for two games"
        );

        // The group itself was chosen, the folder around it, or both games one by one.
        for chosen in [
            &[r"D:\Games\Group"][..],
            &[r"D:\Games"],
            &[r"D:\Games\Group\Three", r"D:\Games\Group\Four"],
        ] {
            let games = scan_of_folders(chosen);
            let names = names(&games);
            assert!(!names.contains(&"Group"), "{chosen:?}: {names:?}");
            for game in ["Three", "Four"] {
                assert_eq!(
                    names.iter().filter(|n| **n == game).count(),
                    1,
                    "{chosen:?}: {names:?}"
                );
            }
        }
    }

    #[test]
    fn a_game_an_installer_registered_stays_that_game_in_a_chosen_folder() {
        let games = scan_of_folders(&[r"D:\Games"]);
        let foo: Vec<&InstalledGame> = games
            .iter()
            .filter(|g| path_key(&g.install_dir) == r"d:\games\foo")
            .collect();
        assert_eq!(foo.len(), 1, "{foo:?}");
        assert_eq!(
            (foo[0].source, foo[0].name.as_str()),
            (GameSource::Registry, "Foo Game")
        );
    }

    #[test]
    fn a_game_borrows_the_name_of_its_launcher_unless_it_is_steams_or_gogs() {
        let at = |source| InstalledGame::new("a", "Foo", r"D:\Games\Foo", source);
        let from = |launcher: &str, game| InstalledGame {
            launcher: Some(launcher.into()),
            ..game
        };
        let seen = InstalledGame {
            id: "b".into(),
            ..from("Epic Games", at(GameSource::DriveScan))
        };
        for (game, launcher) in [
            (at(GameSource::Registry), Some("Epic Games")),
            (at(GameSource::Steam), None),
            (at(GameSource::Gog), None),
            // What it knows itself counts more.
            (from("EA", at(GameSource::Registry)), Some("EA")),
        ] {
            let kept = dedupe(vec![seen.clone(), game.clone()]);
            assert_eq!(kept.len(), 1);
            assert_eq!(kept[0].source, game.source);
            assert_eq!(kept[0].launcher.as_deref(), launcher, "{:?}", game.source);
        }
    }

    #[test]
    fn a_game_borrows_its_version_from_its_installer() {
        let at = |source, version: Option<&str>| InstalledGame {
            version: version.map(str::to_owned),
            ..InstalledGame::new("a", "Foo", r"D:\Games\Foo", source)
        };
        let installer = InstalledGame {
            id: "b".into(),
            ..at(GameSource::Registry, Some("1.2"))
        };
        for (game, version) in [
            (at(GameSource::Gog, None), Some("1.2")),
            // What it knows itself counts more.
            (at(GameSource::Gog, Some("1.3")), Some("1.3")),
        ] {
            let kept = dedupe(vec![installer.clone(), game.clone()]);
            assert_eq!(kept.len(), 1);
            assert_eq!(kept[0].source, game.source);
            assert_eq!(kept[0].version.as_deref(), version, "{:?}", game.source);
        }
    }

    #[test]
    fn a_version_is_a_short_text() {
        for (text, version) in [
            (" 1.0 GOG v1 ", Some("1.0 GOG v1")),
            ("Ünicorn", Some("Ünicorn")),
            ("", None),
            ("  ", None),
            ("1.0\n2.0", None),
            ("1.0\0", None),
        ] {
            assert_eq!(version_text(text).as_deref(), version, "{text:?}");
        }
        assert_eq!(version_text(&"1".repeat(80)), Some("1".repeat(80)));
        assert_eq!(version_text(&"1".repeat(81)), None);
    }

    /// The same machine, on which Epic and Ubisoft list these games, and with these folders of the owner's.
    fn scan_with_lists(
        epic: &[(&str, &str)],
        ubisoft: &[&str],
        own: &[&str],
    ) -> Vec<InstalledGame> {
        let (mut reg, mut fs, drives) = machine();
        for (name, dir) in epic {
            let item = serde_json::json!({
                "DisplayName": name, "InstallLocation": dir, "AppName": name, "AppCategories": ["games"],
            });
            let file = launchers::epics_lists().join(format!("{name}.item"));
            fs = fs.file(file, &item.to_string());
        }
        for (number, dir) in ubisoft.iter().enumerate() {
            let key = format!(r"SOFTWARE\Ubisoft\Launcher\Installs\{number}");
            let values = [("InstallDir", s(dir))];
            reg.add(Hive::LocalMachine, View::Registry32, &key, &values);
        }
        for dir in [r"E:\Mine\Two", r"D:\Games\Bar", r"E:\Far\Away"] {
            fs = fs.dir(PathBuf::from(dir));
        }
        fs = fs.file(PathBuf::from(r"E:\Mine").join("Two").join("two.exe"), "");
        let folder = |path: &&str| GameFolder::new(path, "Puzzle games", false).unwrap();
        let options = ScanOptions {
            folders: own.iter().map(folder).collect(),
            ..Default::default()
        };
        let scanner = RegistryScanner::new(reg, fs, drives, options);
        scanner.scan().unwrap()
    }

    /// The one game in this folder.
    fn the_one<'a>(games: &'a [InstalledGame], dir: &str) -> &'a InstalledGame {
        let here = |g: &&InstalledGame| path_key(&g.install_dir) == path_key(Path::new(dir));
        let found: Vec<_> = games.iter().filter(here).collect();
        assert_eq!(found.len(), 1, "{dir}: {found:?}");
        found[0]
    }

    #[test]
    fn a_launchers_list_finds_games_anywhere() {
        let games = scan_with_lists(&[("Far Quest", r"E:\Far\Away")], &["E:/Mine/Two/"], &[]);
        let quest = the_one(&games, r"E:\Far\Away");
        assert_eq!(quest.name, "Far Quest");
        assert_eq!(quest.launcher.as_deref(), Some("Epic Games"));
        let two = the_one(&games, r"E:\Mine\Two");
        assert_eq!(two.launcher.as_deref(), Some("Ubisoft"));

        // One that is not there any more is not listed.
        let gone = scan_with_lists(&[("Gone", r"E:\Gone")], &["E:/Gone too"], &[]);
        assert_eq!(gone, scan_with_lists(&[], &[], &[]));
    }

    #[test]
    fn a_game_that_was_found_before_its_launcher_was_known_stays_the_same_game() {
        let bar = r"D:\Games\Bar";
        let before = scan_with_lists(&[], &[], &[]);
        assert_eq!(the_one(&before, bar).launcher, None);
        let after = scan_with_lists(&[("The Bar", bar)], &[], &[]);
        let game = the_one(&after, bar);
        assert_eq!(game.name, "The Bar");
        assert_eq!(game.launcher.as_deref(), Some("Epic Games"));
        assert_eq!(game.id, the_one(&before, bar).id);
    }

    #[test]
    fn in_a_folder_of_the_owners_a_launchers_list_counts_and_nothing_else() {
        let (own, two) = (&[r"E:\Mine"], r"E:\Mine\Two");
        let listed = scan_with_lists(&[("Two", two)], &[], own);
        let game = the_one(&listed, two);
        assert_eq!(game.launcher.as_deref(), Some("Epic Games"));

        let alone = scan_with_lists(&[], &[], own);
        let game = the_one(&alone, two);
        assert_eq!((game.source, &game.launcher), (GameSource::Folder, &None));
        assert_eq!(game.id, the_one(&listed, two).id);
    }

    struct BrokenRegistry;

    impl RegistryAccess for BrokenRegistry {
        fn subkeys(&self, path: &KeyPath) -> Result<Vec<RawKey>> {
            self.key(path).map(|_| Vec::new())
        }

        fn key(&self, path: &KeyPath) -> Result<Option<RawKey>> {
            Err(Error::Registry {
                key: path.path.clone(),
                source: std::io::Error::other("boom"),
            })
        }
    }

    #[test]
    fn a_failing_registry_does_not_hide_drive_results() {
        let (_, fs, drives) = machine();
        let games = RegistryScanner::new(BrokenRegistry, fs, drives, ScanOptions::default())
            .scan()
            .unwrap();
        assert_eq!(names(&games), ["Bar", "Foo"]);
    }

    #[test]
    fn total_failure_is_an_error_not_an_empty_library() {
        let scanner = RegistryScanner::new(
            BrokenRegistry,
            FakeFs::new(),
            StaticDrives::default(),
            ScanOptions::default(),
        );
        assert!(matches!(scanner.scan(), Err(Error::Registry { .. })));
    }

    #[test]
    fn path_keys_ignore_case_separators_and_repeats() {
        let a = path_key(Path::new(r"D:\/Games//Foo/"));
        let b = path_key(Path::new(r"d:\games\FOO"));
        assert_eq!(a, b);
        assert_eq!(path_key(Path::new(r"\\NAS\Share\X")), r"\\nas\share\x");
    }

    #[cfg(not(windows))]
    #[test]
    fn system_scanner_is_windows_only() {
        assert!(matches!(
            system_scanner(ScanOptions::default()),
            Err(Error::Unsupported(_))
        ));
    }
}

#[cfg(test)]
mod helper_tests {
    use super::*;
    use crate::fsys::fake::FakeFs;
    use access::{MemoryRegistry, s};

    #[test]
    fn only_the_sources_the_user_adds_by_hand_are_left_alone_by_scans() {
        assert!(GameSource::Emulated.is_user_managed());
        assert!(GameSource::Manual.is_user_managed());
        for scanned in [
            GameSource::Steam,
            GameSource::Gog,
            GameSource::Registry,
            GameSource::DriveScan,
            GameSource::Folder,
        ] {
            assert!(!scanned.is_user_managed(), "{scanned:?}");
        }
    }

    #[test]
    fn steam_library_roots_lists_every_library_once_and_nothing_for_a_machine_without_steam() {
        let mut registry = MemoryRegistry::default();
        registry.add(
            Hive::CurrentUser,
            View::Registry64,
            r"SOFTWARE\Valve\Steam",
            &[("SteamPath", s("C:/Steam"))],
        );
        let main = PathBuf::from(r"C:\Steam");
        let fs = FakeFs::new().file(
            main.join("steamapps").join("libraryfolders.vdf"),
            r#""libraryfolders" { "0" { "path" "C:\\Steam" } "1" { "path" "D:\\SteamLibrary" } }"#,
        );
        assert_eq!(
            steam_library_roots(&registry, &fs).unwrap(),
            [main, PathBuf::from(r"D:\SteamLibrary")]
        );

        let none = steam_library_roots(&MemoryRegistry::default(), &FakeFs::new()).unwrap();
        assert!(none.is_empty(), "{none:?}");
    }

    #[test]
    fn registry_strings_are_expanded_from_the_environment_and_unknown_names_are_left_alone() {
        if let Ok(path) = std::env::var("PATH") {
            assert_eq!(expand_env("%PATH%"), path);
            assert_eq!(expand_env("x%PATH%y"), format!("x{path}y"));
        }
        assert_eq!(
            expand_env("%SUL_SURELY_NOT_A_VARIABLE%\\Games"),
            "%SUL_SURELY_NOT_A_VARIABLE%\\Games"
        );
        assert_eq!(expand_env("no variables here"), "no variables here");
        assert_eq!(expand_env("100%"), "100%");
    }
}
