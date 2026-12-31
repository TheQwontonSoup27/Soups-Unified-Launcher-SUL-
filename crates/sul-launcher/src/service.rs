//! The library as the UI uses it: scan, list, read a game's matrix, tick a feature.
//!
//! [`LibraryService`] owns the persisted [`LibraryIndex`] and the rules around it, so the Tauri
//! commands stay thin wrappers and every rule is testable without a window:
//!
//! * a scan runs **without** holding the lock (it reads the registry and every drive), then merges
//!   and saves in one step; of two that overlap, the one that began later counts;
//! * every change is applied to a copy, saved atomically, and only then becomes the live state, so
//!   a failed save never leaves memory and disk disagreeing, and concurrent changes are not lost;
//! * ticks are validated by the matrix itself (a Steam-only feature is refused for a non-Steam
//!   game), never by the UI;
//! * a library file that cannot be parsed is moved aside, not overwritten, before starting empty.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
use std::sync::{Mutex, MutexGuard};
use std::time::{SystemTime, UNIX_EPOCH};

use serde::Serialize;

use crate::capability::Status;
use crate::folders::GameFolder;
use crate::fsys::FileSystem;
use crate::library::{LibraryEntry, LibraryIndex, MergeReport};
use crate::matrix::{Compatibility, Feature};
use crate::registry::{self, GameScanner, GameSource, ScanOptions};
use crate::steam::lock;
use crate::versions::Version;
use sul_core::{Error, Result};

/// One game as the library grid shows it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct GameView {
    pub id: String,
    pub name: String,
    pub install_dir: String,
    pub source: GameSource,
    pub store_id: Option<String>,
    pub publisher: Option<String>,
    /// The name of the launcher it belongs to, unless that is its source ([`InstalledGame::launcher`]).
    pub launcher: Option<String>,
    /// For Steam games, the app id the Play button hands to Steam. `None` for every other source.
    pub steam_app_id: Option<u32>,
    /// Whether the most recent scan found the game.
    pub present: bool,
    /// The weakest label among the features that can apply to the game.
    pub headline: Status,
    /// The kind of games of the added folder it lies in.
    pub kind: Option<String>,
    /// It is for adults ([`LibraryIndex::is_adult`]). Whatever names games leaves it out until the owner asks for this kind.
    pub adult: bool,
    /// The owner said so of the game itself. Otherwise its folder, Steam or IGDB did.
    pub adult_by_owner: bool,
}

/// One of the folders the owner added.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct FolderView {
    pub id: String,
    pub path: String,
    pub kind: String,
    pub adult: bool,
    /// How many of the games in it the last scan found.
    pub games: usize,
}

/// What a game can be started with. Every program is a path below its folder.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ProgramsView {
    /// The likeliest comes first.
    pub programs: Vec<String>,
    /// The one that starts it now, if that is clear.
    pub now: Option<String>,
}

/// The result of a scan: the whole library afterwards, and what the scan changed.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ScanView {
    pub games: Vec<GameView>,
    pub added: usize,
    pub updated: usize,
    pub returned: usize,
    pub missing: usize,
}

/// One row of a game's tick-and-compatibility matrix.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct FeatureRowView {
    pub feature: Feature,
    pub label: &'static str,
    /// The user's tick.
    pub enabled: bool,
    pub compatibility: Compatibility,
    /// The capability label, derived from the verdict so it cannot overclaim.
    pub status: Status,
    /// Whether ticking is allowed. Unticking always is.
    pub can_enable: bool,
    pub note: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct MatrixView {
    pub game_id: String,
    pub game_name: String,
    pub headline: Status,
    /// In [`Feature::ALL`] order.
    pub rows: Vec<FeatureRowView>,
}

fn game_view(index: &LibraryIndex, entry: &LibraryEntry) -> GameView {
    let game = &entry.game;
    let folder = index.folder_of(&game.install_dir);
    GameView {
        id: game.id.clone(),
        name: game.name.clone(),
        install_dir: game.install_dir.to_string_lossy().into_owned(),
        source: game.source,
        store_id: game.store_id.clone(),
        publisher: game.publisher.clone(),
        launcher: game.launcher.clone(),
        steam_app_id: game.steam_app_id(),
        present: entry.present,
        headline: entry.matrix.headline(),
        kind: folder.map(|f| f.kind.clone()),
        adult: index.is_adult(entry),
        adult_by_owner: entry.adult.is_some(),
    }
}

fn folder_views(index: &LibraryIndex) -> Vec<FolderView> {
    let holds = |folder: &GameFolder, entry: &LibraryEntry| {
        let innermost = index.folder_of(&entry.game.install_dir);
        entry.present && innermost.is_some_and(|f| f.id == folder.id)
    };
    index
        .folders()
        .iter()
        .map(|folder| FolderView {
            id: folder.id.clone(),
            path: folder.path.to_string_lossy().into_owned(),
            kind: folder.kind.clone(),
            adult: folder.adult,
            games: index.iter().filter(|entry| holds(folder, entry)).count(),
        })
        .collect()
}

fn matrix_view(entry: &LibraryEntry) -> MatrixView {
    MatrixView {
        game_id: entry.game.id.clone(),
        game_name: entry.game.name.clone(),
        headline: entry.matrix.headline(),
        rows: entry
            .matrix
            .iter()
            .map(|(feature, state)| FeatureRowView {
                feature,
                label: feature.label(),
                enabled: state.enabled,
                compatibility: state.compatibility,
                status: state.status(),
                can_enable: state.compatibility.allows_enabling(),
                note: state.note.clone(),
            })
            .collect(),
    }
}

/// Games the last scan found first, then the rest; each group by name.
fn game_views(index: &LibraryIndex) -> Vec<GameView> {
    let mut games: Vec<GameView> = index.iter().map(|entry| game_view(index, entry)).collect();
    games.sort_by_cached_key(|g| (!g.present, g.name.to_lowercase(), g.id.clone()));
    games
}

fn scan_view(index: &LibraryIndex, report: &MergeReport) -> ScanView {
    ScanView {
        games: game_views(index),
        added: report.added.len(),
        updated: report.updated.len(),
        returned: report.returned.len(),
        missing: report.missing.len(),
    }
}

/// The clock, in seconds since 1970 (UTC).
pub(crate) fn unix_now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

/// Move an unreadable file of SUL's own out of the way, keeping its bytes.
pub(crate) fn quarantine(path: &Path) -> Result<PathBuf> {
    let mut aside = path.as_os_str().to_owned();
    aside.push(format!(".corrupt-{}", unix_now()));
    let aside = PathBuf::from(aside);
    std::fs::rename(path, &aside).map_err(|e| Error::io(path, e))?;
    Ok(aside)
}

/// The persisted library plus the operations the UI needs. Share it behind an `Arc`.
#[derive(Debug)]
pub struct LibraryService {
    path: PathBuf,
    index: Mutex<LibraryIndex>,
    /// How many scans have begun.
    begun: AtomicU64,
    /// The last one to begin of those that were merged. Changed only while `index` is locked.
    merged: AtomicU64,
}

impl LibraryService {
    /// Open the library stored at `path`. A missing file starts an empty library; a file that
    /// cannot be parsed is renamed to `<name>.corrupt-<unix time>` and an empty library starts, so
    /// the next save cannot destroy what might still be recoverable.
    pub fn open(path: impl Into<PathBuf>) -> Result<Self> {
        let path = path.into();
        let index = match LibraryIndex::load(&path) {
            Ok(index) => index,
            Err(Error::Json { source, .. }) => {
                let aside = quarantine(&path)?;
                tracing::warn!(
                    path = %path.display(),
                    moved_to = %aside.display(),
                    error = %source,
                    "library file could not be read; kept a copy and started empty"
                );
                LibraryIndex::new()
            }
            Err(other) => return Err(other),
        };
        Ok(Self {
            path,
            index: Mutex::new(index),
            begun: AtomicU64::new(0),
            merged: AtomicU64::new(0),
        })
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Every known game, including ones the last scan did not find (marked `present: false`).
    pub fn games(&self) -> Vec<GameView> {
        game_views(&lock(&self.index))
    }

    /// Scan with `scanner` and merge the result into the library.
    ///
    /// If the scan fails, or the result cannot be saved, the library is left exactly as it was.
    pub fn scan(&self, scanner: &dyn GameScanner) -> Result<ScanView> {
        let (live, report) = self.merge(scanner)?;
        Ok(scan_view(&live, &report))
    }

    /// A scan for a page that has the list already: the ids of the games that are new, or `None` when nothing changed.
    pub fn look(&self, scanner: &dyn GameScanner) -> Result<Option<Vec<String>>> {
        let report = self.merge(scanner)?.1;
        Ok((report != MergeReport::default()).then_some(report.added))
    }

    fn merge(
        &self,
        scanner: &dyn GameScanner,
    ) -> Result<(MutexGuard<'_, LibraryIndex>, MergeReport)> {
        let began = self.begun.fetch_add(1, Relaxed) + 1;
        let scanned = scanner.scan()?; // slow: the lock is not held

        let mut report = MergeReport::default();
        let live = self.change(|index| {
            // Otherwise a game that was installed after this one had begun would be missing again.
            if self.merged.load(Relaxed) < began {
                report = index.merge_scan(scanned);
                index.note_versions(unix_now());
            }
            Ok(())
        })?;
        self.merged.fetch_max(began, Relaxed);
        Ok((live, report))
    }

    /// Scan this machine: the Windows registry, every Steam library and the fixed drives.
    /// Unsupported on other platforms.
    pub fn scan_system(&self) -> Result<ScanView> {
        let scanner = crate::registry::system_scanner(self.scan_options())?;
        self.scan(scanner.as_ref())
    }

    /// What the next scan has to look at: everything it finds by itself, and the added folders.
    pub fn scan_options(&self) -> ScanOptions {
        ScanOptions {
            folders: lock(&self.index).folders().to_vec(),
            ..Default::default()
        }
    }

    /// The folders the owner added.
    pub fn folders(&self) -> Vec<FolderView> {
        folder_views(&lock(&self.index))
    }

    /// Add a folder to search, or change the kind of one that is there already. Its games come with the next scan.
    pub fn add_folder(
        &self,
        fs: &dyn FileSystem,
        path: &str,
        kind: &str,
        adult: bool,
    ) -> Result<Vec<FolderView>> {
        let folder = GameFolder::new(path, kind, adult)?;
        if !fs.is_dir(&folder.path) {
            return Err(Error::Invalid(format!(
                "there is no folder {}",
                folder.path.display()
            )));
        }
        let live = self.change(|index| {
            index.set_folder(folder);
            Ok(())
        })?;
        Ok(folder_views(&live))
    }

    /// Take a folder out, and with it the games that only its search found. Nothing on the disk is touched.
    pub fn remove_folder(&self, id: &str) -> Result<Vec<FolderView>> {
        let live = self.change(|index| index.remove_folder(id))?;
        Ok(folder_views(&live))
    }

    /// Apply a change to a copy, save it, and only then make it the live library.
    fn change(
        &self,
        change: impl FnOnce(&mut LibraryIndex) -> Result<()>,
    ) -> Result<MutexGuard<'_, LibraryIndex>> {
        let mut live = lock(&self.index);
        let mut next = live.clone();
        change(&mut next)?;
        if next != *live {
            next.save(&self.path)?;
            *live = next;
        }
        Ok(live)
    }

    /// The program that starts a game, as a path below its folder: the one the owner picked, or else the one that is surely it.
    pub fn program(&self, fs: &dyn FileSystem, game_id: &str) -> Result<Option<String>> {
        let entry = self.entry(game_id)?;
        let dir = &entry.game.install_dir;
        let is_there = |program: &String| {
            let mut path = dir.clone();
            path.extend(program.split('/'));
            fs.is_file(&path)
        };
        let picked = entry.program.filter(is_there);
        Ok(picked.or_else(|| registry::program(fs, dir, &entry.game.name)))
    }

    pub fn programs(&self, fs: &dyn FileSystem, game_id: &str) -> Result<ProgramsView> {
        let game = self.entry(game_id)?.game;
        let (dir, name) = (&game.install_dir, &game.name);
        if !fs.is_dir(dir) {
            return Err(Error::Invalid(format!(
                "SUL cannot reach the folder of {name}. Is its drive connected?"
            )));
        }
        let programs = registry::programs(fs, dir, name);
        if programs.is_empty() {
            return Err(Error::Invalid(format!(
                "there is no program (.exe) in the folder of {name}"
            )));
        }
        let now = self.program(fs, game_id)?;
        Ok(ProgramsView { programs, now })
    }

    /// The versions of a game that were on this PC, as far as SUL saw them, the oldest first.
    pub fn versions(&self, game_id: &str) -> Result<Vec<Version>> {
        Ok(self.entry(game_id)?.versions)
    }

    /// From now on this program starts the game.
    pub fn remember_program(&self, game_id: &str, program: &str) -> Result<()> {
        self.change(|index| index.set_program(game_id, program))
            .map(drop)
    }

    /// The owner says of one game whether it is for adults.
    pub fn mark_adult(&self, game_id: &str, adult: bool) -> Result<GameView> {
        let live = self.change(|index| index.set_adult(game_id, adult))?;
        live.get(game_id)
            .map(|entry| game_view(&live, entry))
            .ok_or_else(|| Error::UnknownGame(game_id.to_owned()))
    }

    /// What IGDB says of these games: whether they are for adults. Gives those that the library counts among them only since now.
    pub fn mark_adult_online(&self, said: &[(String, bool)]) -> Result<Vec<String>> {
        let adults = |index: &LibraryIndex| -> BTreeSet<String> {
            let adults = index.iter().filter(|entry| index.is_adult(entry));
            adults.map(|entry| entry.game.id.clone()).collect()
        };
        let before = {
            let index = lock(&self.index);
            let is_new = |(id, adult): &(String, bool)| {
                index.get(id).is_some_and(|e| e.adult_online != *adult)
            };
            if !said.iter().any(is_new) {
                return Ok(Vec::new());
            }
            adults(&index)
        };
        let live = self.change(|index| {
            for (id, adult) in said {
                index.set_adult_online(id, *adult);
            }
            Ok(())
        })?;
        Ok(adults(&live).difference(&before).cloned().collect())
    }

    /// A copy, so nothing waits for the library while the drive is asked.
    fn entry(&self, game_id: &str) -> Result<LibraryEntry> {
        lock(&self.index)
            .get(game_id)
            .cloned()
            .ok_or_else(|| Error::UnknownGame(game_id.to_owned()))
    }

    /// One game's matrix as the UI shows it.
    pub fn matrix(&self, game_id: &str) -> Result<MatrixView> {
        lock(&self.index)
            .get(game_id)
            .map(matrix_view)
            .ok_or_else(|| Error::UnknownGame(game_id.to_owned()))
    }

    /// Tick or untick a feature for a game and save. `feature` is a [`Feature::id`].
    ///
    /// Refused, with nothing changed, for an unknown game or feature, and for a tick the matrix
    /// does not allow (for example `steam_headless` on a game that is not from Steam).
    pub fn set_tick(&self, game_id: &str, feature: &str, enabled: bool) -> Result<MatrixView> {
        let feature = Feature::from_id(feature)
            .ok_or_else(|| Error::Invalid(format!("unknown feature {feature:?}")))?;

        let live = self.change(|index| index.set_feature_enabled(game_id, feature, enabled))?;
        live.get(game_id)
            .map(matrix_view)
            .ok_or_else(|| Error::UnknownGame(game_id.to_owned()))
    }
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::sync::Arc;

    use super::*;
    use crate::fsys::fake::FakeFs;
    use crate::registry::InstalledGame;
    use crate::steam::SteamAppInfo;

    struct Fixed(Vec<InstalledGame>);

    impl GameScanner for Fixed {
        fn scan(&self) -> Result<Vec<InstalledGame>> {
            Ok(self.0.clone())
        }
    }

    struct Failing;

    impl GameScanner for Failing {
        fn scan(&self) -> Result<Vec<InstalledGame>> {
            Err(Error::Unsupported("scanner unavailable"))
        }
    }

    fn game(id: &str, name: &str, source: GameSource, store_id: Option<&str>) -> InstalledGame {
        InstalledGame {
            store_id: store_id.map(str::to_owned),
            ..InstalledGame::new(id, name, format!(r"D:\Games\{id}"), source)
        }
    }

    fn two_games() -> Fixed {
        Fixed(vec![
            game(
                "steam-553850",
                "Helldivers 2",
                GameSource::Steam,
                Some("553850"),
            ),
            game("gog-1", "Alpha", GameSource::Gog, Some("1")),
        ])
    }

    fn fresh() -> (tempfile::TempDir, LibraryService) {
        let dir = tempfile::tempdir().unwrap();
        let service = LibraryService::open(dir.path().join("library.json")).unwrap();
        (dir, service)
    }

    fn row(matrix: &MatrixView, feature: Feature) -> &FeatureRowView {
        matrix.rows.iter().find(|r| r.feature == feature).unwrap()
    }

    // --- opening ---------------------------------------------------------

    #[test]
    fn a_missing_file_starts_an_empty_library() {
        let (_dir, service) = fresh();
        assert!(service.games().is_empty());
        assert!(!service.path().exists(), "opening must not write");
    }

    #[test]
    fn a_corrupt_file_is_moved_aside_not_overwritten() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("library.json");
        fs::write(&path, "{ this is not json").unwrap();

        let service = LibraryService::open(&path).unwrap();
        assert!(service.games().is_empty());
        assert!(!path.exists(), "the bad file was moved away");

        let kept: Vec<_> = fs::read_dir(dir.path())
            .unwrap()
            .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
            .filter(|n| n.starts_with("library.json.corrupt-"))
            .collect();
        assert_eq!(kept.len(), 1, "{kept:?}");
        assert_eq!(
            fs::read_to_string(dir.path().join(&kept[0])).unwrap(),
            "{ this is not json"
        );
    }

    // --- scanning --------------------------------------------------------

    #[test]
    fn a_scan_lists_games_and_persists_them() {
        let (dir, service) = fresh();
        let scan = service.scan(&two_games()).unwrap();
        assert_eq!(
            (scan.added, scan.updated, scan.returned, scan.missing),
            (2, 0, 0, 0)
        );
        assert_eq!(scan.games.len(), 2);

        let reopened = LibraryService::open(dir.path().join("library.json")).unwrap();
        assert_eq!(reopened.games(), service.games());
    }

    #[test]
    fn a_game_says_which_launcher_it_belongs_to() {
        let (_dir, service) = fresh();
        let found = |id: &str| game(id, id, GameSource::DriveScan, None);
        let epics = InstalledGame {
            launcher: Some("Epic Games".into()),
            ..found("bar")
        };
        service.scan(&Fixed(vec![epics, found("foo")])).unwrap();
        let said = |games: Vec<GameView>| -> Vec<_> {
            games.into_iter().map(|g| (g.id, g.launcher)).collect()
        };
        let expected = [
            ("bar".to_owned(), Some("Epic Games".to_owned())),
            ("foo".to_owned(), None),
        ];
        assert_eq!(said(service.games()), expected);

        // The file says nothing about it for the other game, like one that was written before SUL knew of this.
        let text = fs::read_to_string(service.path()).unwrap();
        assert_eq!(text.matches("launcher").count(), 1, "{text}");
        let reopened = LibraryService::open(service.path()).unwrap();
        assert_eq!(said(reopened.games()), expected);
    }

    #[test]
    fn games_are_listed_present_first_then_by_name() {
        let (_dir, service) = fresh();
        service
            .scan(&Fixed(vec![
                game("b", "beta", GameSource::Gog, None),
                game("a", "Alpha", GameSource::Gog, None),
                game("z", "Zulu", GameSource::Gog, None),
            ]))
            .unwrap();
        // Zulu disappears from the next scan.
        let scan = service
            .scan(&Fixed(vec![
                game("b", "beta", GameSource::Gog, None),
                game("a", "Alpha", GameSource::Gog, None),
            ]))
            .unwrap();
        assert_eq!(scan.missing, 1);
        let order: Vec<_> = scan
            .games
            .iter()
            .map(|g| (g.name.as_str(), g.present))
            .collect();
        assert_eq!(order, [("Alpha", true), ("beta", true), ("Zulu", false)]);
    }

    #[test]
    fn only_steam_games_get_a_steam_app_id() {
        let (_dir, service) = fresh();
        let games = service.scan(&two_games()).unwrap().games;
        let by_id = |id: &str| games.iter().find(|g| g.id == id).unwrap();
        assert_eq!(by_id("steam-553850").steam_app_id, Some(553850));
        assert_eq!(
            by_id("gog-1").steam_app_id,
            None,
            "a GOG id is not a Steam app id"
        );

        // A Steam entry whose id is not a number gets no Play target rather than a wrong one.
        let (_dir, service) = fresh();
        let odd = Fixed(vec![game("s", "Odd", GameSource::Steam, Some("12x"))]);
        assert_eq!(service.scan(&odd).unwrap().games[0].steam_app_id, None);
    }

    #[test]
    fn a_scan_writes_down_which_version_is_there() {
        let (dir, service) = fresh();
        let with = |version: Option<&str>, build: &str, updated| {
            let mut games = two_games();
            games.0[0].steam = Some(SteamAppInfo {
                build_id: Some(build.into()),
                updated: Some(updated),
                ..Default::default()
            });
            games.0[1].version = version.map(str::to_owned);
            games
        };
        let names = |service: &LibraryService, id: &str| -> Vec<String> {
            let versions = service.versions(id).unwrap();
            versions.into_iter().map(|version| version.name).collect()
        };
        service.scan(&two_games()).unwrap();
        assert_eq!(service.versions("gog-1").unwrap(), []);

        let before = unix_now();
        service
            .scan(&with(Some("1.0"), "7", 1_700_000_000))
            .unwrap();
        let first = service.versions("gog-1").unwrap().remove(0);
        assert!((before..=unix_now()).contains(&first.since), "{first:?}");
        let steams = service.versions("steam-553850").unwrap();
        assert_eq!(
            (steams[0].name.as_str(), steams[0].since),
            ("7", 1_700_000_000)
        );

        // Nothing new, and nothing is written again.
        let file = fs::read_to_string(service.path()).unwrap();
        assert_eq!(
            service
                .look(&with(Some("1.0"), "7", 1_700_000_000))
                .unwrap(),
            None
        );
        assert_eq!(fs::read_to_string(service.path()).unwrap(), file);

        service
            .look(&with(Some("1.1"), "7", 1_700_000_000))
            .unwrap();
        // A game that is not there now keeps what is known of it.
        service.scan(&Fixed(vec![])).unwrap();
        let again = LibraryService::open(dir.path().join("library.json")).unwrap();
        assert_eq!(names(&again, "gog-1"), ["1.0", "1.1"]);
        assert_eq!(names(&again, "steam-553850"), ["7"]);
        assert!(matches!(again.versions("nope"), Err(Error::UnknownGame(_))));
    }

    #[test]
    fn a_failed_scan_leaves_the_library_alone() {
        let (_dir, service) = fresh();
        service.scan(&two_games()).unwrap();
        let before = service.games();
        assert!(matches!(service.scan(&Failing), Err(Error::Unsupported(_))));
        assert_eq!(service.games(), before);
    }

    #[test]
    fn a_scan_that_changes_nothing_writes_nothing() {
        let (_dir, service) = fresh();
        service.scan(&two_games()).unwrap();
        fs::write(service.path(), "as it was").unwrap();
        service.scan(&two_games()).unwrap();
        assert_eq!(fs::read_to_string(service.path()).unwrap(), "as it was");
    }

    #[test]
    fn a_look_names_the_new_games_and_says_nothing_when_nothing_changed() {
        let (_dir, service) = fresh();
        let look = |found: &Fixed| service.look(found).unwrap();
        let new = |ids: &[&str]| Some(ids.iter().map(|&id| id.to_owned()).collect());
        assert_eq!(look(&Fixed(vec![])), None);
        assert_eq!(look(&two_games()), new(&["steam-553850", "gog-1"]));
        assert_eq!(look(&two_games()), None);
        assert_eq!(service.games().len(), 2);

        let mut found = two_games();
        found.0[1].name = "Alpha 2".into();
        assert_eq!(look(&found), new(&[]), "one has another name, none is new");
        found.0.push(game("gog-2", "Beta", GameSource::Gog, None));
        assert_eq!(look(&found), new(&["gog-2"]));
        found.0.pop();
        assert_eq!(look(&found), new(&[]), "one is gone");
        found.0.push(game("gog-2", "Beta", GameSource::Gog, None));
        assert_eq!(look(&found), new(&[]), "it is back, and not new");
        assert!(service.look(&Failing).is_err());
    }

    /// Finds the first games, but only after another scan has begun and ended, which found the second ones.
    struct Overtaken<'a>(&'a LibraryService, Fixed, Fixed);

    impl GameScanner for Overtaken<'_> {
        fn scan(&self) -> Result<Vec<InstalledGame>> {
            self.0.scan(&self.2)?;
            self.1.scan()
        }
    }

    #[test]
    fn a_scan_cannot_undo_one_that_began_after_it() {
        let (_dir, service) = fresh();
        let all_there = || service.games().iter().filter(|g| g.present).count() == 2;
        let old = Overtaken(&service, Fixed(vec![]), two_games());
        assert_eq!(service.look(&old).unwrap(), None);
        assert!(
            all_there(),
            "both were found after the first scan had begun"
        );
        let scan = service.scan(&old).unwrap();
        assert_eq!((scan.games.len(), scan.missing), (2, 0));
        assert!(all_there());
        assert_eq!(service.scan(&Fixed(vec![])).unwrap().missing, 2);
    }

    #[cfg(not(windows))]
    #[test]
    fn scanning_the_system_is_unsupported_off_windows() {
        let (_dir, service) = fresh();
        assert!(matches!(service.scan_system(), Err(Error::Unsupported(_))));
    }

    // --- programs --------------------------------------------------------

    /// The library with the game "Alpha", and its folder with these programs.
    fn alpha_with(programs: &[&str]) -> (tempfile::TempDir, LibraryService, FakeFs) {
        let (dir, service) = fresh();
        service.scan(&two_games()).unwrap();
        let folder = PathBuf::from(r"D:\Games\gog-1");
        let fs = programs.iter().fold(FakeFs::new(), |fs, program| {
            let mut path = folder.clone();
            path.extend(program.split('/'));
            fs.file(path, "")
        });
        (dir, service, fs)
    }

    #[test]
    fn a_game_starts_with_the_program_that_is_surely_its_own() {
        let (_dir, service, fs) = alpha_with(&["setup.exe", "bin/Alpha.exe"]);
        let program = service.program(&fs, "gog-1").unwrap();
        assert_eq!(program.as_deref(), Some("bin/Alpha.exe"));
        let ProgramsView { programs, now } = service.programs(&fs, "gog-1").unwrap();
        assert_eq!(programs, ["bin/Alpha.exe", "setup.exe"]);
        assert_eq!(now, program);
        for unknown in [
            service.program(&fs, "nope").map(|_| ()),
            service.programs(&fs, "nope").map(|_| ()),
            service.remember_program("nope", "x.exe"),
        ] {
            assert!(matches!(unknown, Err(Error::UnknownGame(_))));
        }
    }

    #[test]
    fn the_program_the_owner_picked_comes_first() {
        let (dir, service, fs) = alpha_with(&["one.exe", "sub/two.exe", "sub/three.exe"]);
        assert_eq!(
            service.program(&fs, "gog-1").unwrap().as_deref(),
            Some("one.exe")
        );
        service.remember_program("gog-1", "sub/two.exe").unwrap();
        let again = LibraryService::open(dir.path().join("library.json")).unwrap();
        assert_eq!(
            again.program(&fs, "gog-1").unwrap().as_deref(),
            Some("sub/two.exe")
        );
    }

    #[test]
    fn a_picked_program_that_is_gone_no_longer_counts() {
        let (_dir, service, fs) = alpha_with(&["Alpha.exe", "other.exe"]);
        service.remember_program("gog-1", "old/Alpha.exe").unwrap();
        assert_eq!(
            service.program(&fs, "gog-1").unwrap().as_deref(),
            Some("Alpha.exe")
        );
    }

    #[test]
    fn it_says_why_there_is_no_program_to_choose_from() {
        let (_dir, service, fs) = alpha_with(&["readme.txt"]);
        assert_eq!(service.program(&fs, "gog-1").unwrap(), None);
        let why = service.programs(&fs, "gog-1").unwrap_err().to_string();
        assert!(
            why.contains("no program (.exe)") && why.contains("Alpha"),
            "{why}"
        );

        let unplugged = FakeFs::new();
        assert_eq!(service.program(&unplugged, "gog-1").unwrap(), None);
        let why = service
            .programs(&unplugged, "gog-1")
            .unwrap_err()
            .to_string();
        assert!(why.contains("cannot reach the folder of Alpha"), "{why}");
    }

    // --- added folders ---------------------------------------------------

    /// Drives with these folders on them.
    fn with_folders(paths: &[&str]) -> FakeFs {
        paths.iter().fold(FakeFs::new(), |fs, path| fs.dir(path))
    }

    /// `D:\Games` is where [`game`] puts its games.
    fn in_games(id: &str) -> InstalledGame {
        game(id, id, GameSource::Folder, None)
    }

    #[test]
    fn the_games_of_an_added_folder_have_its_kind() {
        let (_dir, service) = fresh();
        let fs = with_folders(&[r"D:\Games", r"D:\Games\grown-up"]);
        service
            .add_folder(&fs, r"D:\Games", "Puzzle games", false)
            .unwrap();
        let folders = service
            .add_folder(&fs, r"D:\Games\grown-up", "Card games", true)
            .unwrap();
        assert_eq!(
            folders.iter().map(|f| f.games).collect::<Vec<_>>(),
            [0, 0],
            "not searched yet"
        );

        let mut elsewhere = game("elsewhere", "Elsewhere", GameSource::Gog, None);
        elsewhere.install_dir = PathBuf::from(r"E:\Elsewhere");
        let games = service
            .scan(&Fixed(vec![
                in_games("one"),
                in_games("two"),
                in_games("grown-up"),
                elsewhere,
            ]))
            .unwrap()
            .games;
        let kinds: Vec<_> = games
            .iter()
            .map(|g| (g.id.as_str(), g.kind.as_deref(), g.adult))
            .collect();
        assert_eq!(
            kinds,
            [
                ("elsewhere", None, false),
                ("grown-up", Some("Card games"), true),
                ("one", Some("Puzzle games"), false),
                ("two", Some("Puzzle games"), false),
            ]
        );

        // A game counts for one folder only, and only while it is there.
        service
            .scan(&Fixed(vec![in_games("one"), in_games("grown-up")]))
            .unwrap();
        let folders = service.folders();
        assert_eq!(
            folders
                .iter()
                .map(|f| (f.kind.as_str(), f.adult, f.games))
                .collect::<Vec<_>>(),
            [("Puzzle games", false, 1), ("Card games", true, 1)]
        );
        assert_eq!(folders[0].path, r"D:\Games");
    }

    #[test]
    fn a_folder_that_is_not_there_is_not_added() {
        let (_dir, service) = fresh();
        let fs = with_folders(&[r"D:\Games"]);
        for (path, reason) in [(r"D:\Gamse", "there is no folder"), (r"D:\", "whole drive")] {
            let error = service
                .add_folder(&fs, path, "Puzzle games", false)
                .unwrap_err()
                .to_string();
            assert!(error.contains(reason), "{path}: {error}");
        }
        assert!(service.folders().is_empty());
        assert!(!service.path().exists(), "nothing to save");
    }

    #[test]
    fn the_next_scan_searches_the_added_folders_also_after_a_restart() {
        let (dir, service) = fresh();
        assert_eq!(service.scan_options(), ScanOptions::default());
        let added = service
            .add_folder(
                &with_folders(&[r"d:\Games"]),
                "d:/Games/",
                "Puzzle games",
                true,
            )
            .unwrap();

        let reopened = LibraryService::open(dir.path().join("library.json")).unwrap();
        for service in [&service, &reopened] {
            assert_eq!(service.folders(), added);
            let searched: Vec<_> = service
                .scan_options()
                .folders
                .into_iter()
                .map(|f| f.path)
                .collect();
            assert_eq!(searched, [PathBuf::from(r"d:\Games")]);
        }
    }

    #[test]
    fn a_folder_can_be_taken_out_with_its_games() {
        let (dir, service) = fresh();
        let folders = service
            .add_folder(
                &with_folders(&[r"D:\Games"]),
                r"D:\Games",
                "Puzzle games",
                false,
            )
            .unwrap();
        service
            .scan(&Fixed(vec![in_games("one"), two_games().0.remove(0)]))
            .unwrap();

        assert_eq!(service.remove_folder(&folders[0].id).unwrap(), []);
        let reopened = LibraryService::open(dir.path().join("library.json")).unwrap();
        for service in [&service, &reopened] {
            let names: Vec<_> = service.games().into_iter().map(|g| g.name).collect();
            assert_eq!(names, ["Helldivers 2"]);
        }
        assert!(matches!(
            service.remove_folder(&folders[0].id),
            Err(Error::Invalid(_))
        ));
    }

    #[test]
    fn a_folder_that_cannot_be_saved_is_not_there_either() {
        let (dir, service) = fresh();
        fs::create_dir(dir.path().join("library.json")).unwrap();
        fs::write(dir.path().join("library.json").join("keep"), "x").unwrap();
        let fs = with_folders(&[r"D:\Games"]);
        assert!(
            service
                .add_folder(&fs, r"D:\Games", "Puzzle games", false)
                .is_err()
        );
        assert!(service.folders().is_empty());
    }

    // --- games for adults ------------------------------------------------

    #[test]
    fn the_owner_can_mark_one_game_for_adults_and_take_that_back() {
        let (dir, service) = fresh();
        service.scan(&two_games()).unwrap();
        let says = |service: &LibraryService| -> Vec<_> {
            let games = service.games().into_iter();
            games.map(|g| (g.id, g.adult, g.adult_by_owner)).collect()
        };
        let other = ("steam-553850".to_owned(), false, false);
        assert_eq!(
            says(&service),
            [("gog-1".into(), false, false), other.clone()]
        );

        let marked = service.mark_adult("gog-1", true).unwrap();
        assert_eq!((marked.id.as_str(), marked.adult), ("gog-1", true));
        let reopened = LibraryService::open(dir.path().join("library.json")).unwrap();
        for service in [&service, &reopened] {
            assert_eq!(says(service), [("gog-1".into(), true, true), other.clone()]);
        }

        assert!(!service.mark_adult("gog-1", false).unwrap().adult);
        assert_eq!(says(&service), [("gog-1".into(), false, false), other]);
        assert!(matches!(
            service.mark_adult("nope", true),
            Err(Error::UnknownGame(_))
        ));
    }

    #[test]
    fn what_igdb_says_is_kept_and_what_changed_by_it_is_told() {
        let (dir, service) = fresh();
        service.scan(&two_games()).unwrap();
        let file = dir.path().join("library.json");
        let said = |gog, steam| {
            [
                ("gog-1".to_owned(), gog),
                ("steam-553850".to_owned(), steam),
            ]
        };
        let adults = |service: &LibraryService| -> Vec<String> {
            let games = service.games().into_iter().filter(|g| g.adult);
            games.map(|g| g.id).collect()
        };
        assert_eq!(
            service.mark_adult_online(&said(true, false)).unwrap(),
            ["gog-1"]
        );
        assert_eq!(adults(&service), ["gog-1"]);
        assert!(!service.games()[0].adult_by_owner);
        assert_eq!(adults(&LibraryService::open(&file).unwrap()), ["gog-1"]);

        // Nothing is written when nothing is new.
        fs::remove_file(&file).unwrap();
        assert!(
            service
                .mark_adult_online(&said(true, false))
                .unwrap()
                .is_empty()
        );
        assert!(!file.exists());

        // It can also be taken back.
        assert_eq!(
            service.mark_adult_online(&said(false, false)).unwrap(),
            [""; 0]
        );
        assert!(file.exists());
        for service in [&service, &LibraryService::open(&file).unwrap()] {
            assert_eq!(adults(service), [""; 0]);
        }

        // A game of which the owner said so already does not turn into one.
        service.mark_adult("steam-553850", true).unwrap();
        assert!(
            service
                .mark_adult_online(&said(false, true))
                .unwrap()
                .is_empty()
        );
        assert_eq!(adults(&service), ["steam-553850"]);
    }

    // --- the matrix ------------------------------------------------------

    #[test]
    fn the_matrix_view_lists_all_eight_features_in_order() {
        let (_dir, service) = fresh();
        service.scan(&two_games()).unwrap();
        let matrix = service.matrix("steam-553850").unwrap();
        let ids: Vec<_> = matrix.rows.iter().map(|r| r.feature).collect();
        assert_eq!(ids, Feature::ALL);
        assert_eq!(matrix.game_name, "Helldivers 2");
        assert!(matrix.rows.iter().all(|r| !r.enabled && r.can_enable));
        assert_eq!(matrix.headline, Status::NotInvestigated);
    }

    #[test]
    fn an_unknown_game_has_no_matrix() {
        let (_dir, service) = fresh();
        assert!(matches!(service.matrix("nope"), Err(Error::UnknownGame(_))));
    }

    // --- ticking ---------------------------------------------------------

    #[test]
    fn a_tick_is_applied_saved_and_survives_a_rescan_and_a_restart() {
        let (dir, service) = fresh();
        service.scan(&two_games()).unwrap();

        let matrix = service
            .set_tick("steam-553850", "save_isolation", true)
            .unwrap();
        assert!(row(&matrix, Feature::SaveIsolation).enabled);

        service.scan(&two_games()).unwrap();
        assert!(
            row(
                &service.matrix("steam-553850").unwrap(),
                Feature::SaveIsolation
            )
            .enabled
        );

        let reopened = LibraryService::open(dir.path().join("library.json")).unwrap();
        assert!(
            row(
                &reopened.matrix("steam-553850").unwrap(),
                Feature::SaveIsolation
            )
            .enabled
        );

        let matrix = service
            .set_tick("steam-553850", "save_isolation", false)
            .unwrap();
        assert!(!row(&matrix, Feature::SaveIsolation).enabled);
    }

    #[test]
    fn steam_headless_is_allowed_for_steam_games_and_refused_for_others() {
        let (dir, service) = fresh();
        service.scan(&two_games()).unwrap();

        let ok = service
            .set_tick("steam-553850", "steam_headless", true)
            .unwrap();
        assert!(row(&ok, Feature::SteamHeadless).enabled);

        let gog = service.matrix("gog-1").unwrap();
        let headless = row(&gog, Feature::SteamHeadless);
        assert_eq!(headless.compatibility, Compatibility::NotApplicable);
        assert!(!headless.can_enable);
        assert_eq!(headless.note.as_deref(), Some("Steam titles only"));

        let error = service
            .set_tick("gog-1", "steam_headless", true)
            .unwrap_err();
        assert!(
            matches!(error, Error::FeatureUnavailable { .. }),
            "{error:?}"
        );
        assert!(!row(&service.matrix("gog-1").unwrap(), Feature::SteamHeadless).enabled);

        // Unticking is always allowed, and the refused tick was never written to disk.
        service.set_tick("gog-1", "steam_headless", false).unwrap();
        let reopened = LibraryService::open(dir.path().join("library.json")).unwrap();
        assert!(!row(&reopened.matrix("gog-1").unwrap(), Feature::SteamHeadless).enabled);
    }

    #[test]
    fn unknown_games_and_features_are_refused() {
        let (_dir, service) = fresh();
        service.scan(&two_games()).unwrap();
        assert!(matches!(
            service.set_tick("nope", "mods", true),
            Err(Error::UnknownGame(_))
        ));
        for bad in ["", "Mods", "mod", "Save isolation", "mods; drop"] {
            assert!(
                matches!(service.set_tick("gog-1", bad, true), Err(Error::Invalid(_))),
                "{bad:?}"
            );
        }
    }

    #[test]
    fn a_failed_save_changes_nothing_in_memory() {
        let (dir, service) = fresh();
        service.scan(&two_games()).unwrap();
        // Make the rename target a directory so the atomic save cannot complete.
        let path = dir.path().join("library.json");
        fs::remove_file(&path).unwrap();
        fs::create_dir(&path).unwrap();
        fs::write(path.join("keep"), "x").unwrap();

        assert!(service.set_tick("gog-1", "mods", true).is_err());
        assert!(
            !row(&service.matrix("gog-1").unwrap(), Feature::Mods).enabled,
            "memory must not run ahead of disk"
        );
        assert!(service.scan(&Fixed(vec![])).is_err());
        assert!(service.games().iter().all(|g| g.present));
    }

    #[test]
    fn concurrent_ticks_are_not_lost() {
        let (_dir, service) = fresh();
        service.scan(&two_games()).unwrap();
        let service = Arc::new(service);

        let threads: Vec<_> = Feature::ALL
            .into_iter()
            .filter(|f| *f != Feature::SteamHeadless)
            .map(|feature| {
                let service = Arc::clone(&service);
                std::thread::spawn(move || {
                    service.set_tick("gog-1", feature.id(), true).unwrap();
                })
            })
            .collect();
        for thread in threads {
            thread.join().unwrap();
        }

        let matrix = service.matrix("gog-1").unwrap();
        for r in &matrix.rows {
            assert_eq!(
                r.enabled,
                r.feature != Feature::SteamHeadless,
                "{:?}",
                r.feature
            );
        }
    }

    #[test]
    fn views_serialise_with_the_names_the_ui_reads() {
        let (_dir, service) = fresh();
        service.scan(&two_games()).unwrap();
        let games = serde_json::to_value(service.games()).unwrap();
        let steam = games
            .as_array()
            .unwrap()
            .iter()
            .find(|g| g["id"] == "steam-553850")
            .unwrap();
        assert_eq!(steam["source"], "steam");
        assert_eq!(steam["steam_app_id"], 553850);
        assert_eq!(steam["present"], true);
        assert_eq!(steam["headline"], "not_investigated");

        let matrix = serde_json::to_value(service.matrix("gog-1").unwrap()).unwrap();
        assert_eq!(matrix["game_id"], "gog-1");
        let headless = &matrix["rows"][2];
        assert_eq!(headless["feature"], "steam_headless");
        assert_eq!(headless["compatibility"], "not_applicable");
        assert_eq!(headless["status"], "unsupported");
        assert_eq!(headless["can_enable"], false);
    }
}
