//! The persisted game library: scan results plus each game's compatibility matrix.
//!
//! A scan only reports what is installed *right now*. The library index is what
//! remembers the user's ticks across scans, so rescanning merges into it instead of
//! replacing it. A game that vanishes from a scan (uninstalled, drive unplugged) is
//! marked not-present rather than deleted, so its ticks come back with it.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::folders::GameFolder;
use crate::matrix::{CompatibilityMatrix, Feature};
use crate::registry::{GameScanner, GameSource, InstalledGame, path_key};
use crate::versions::{self, Version};
use sul_core::{Error, Result};

pub const INDEX_SCHEMA: u32 = 1;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LibraryEntry {
    pub game: InstalledGame,
    pub matrix: CompatibilityMatrix,
    /// Whether the most recent scan found the game.
    pub present: bool,
    /// The program that the owner picked to start it, as a path below its folder.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub program: Option<String>,
    /// Whether it is for adults, where the owner says something else than its folder and Steam ([`LibraryIndex::is_adult`]).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub adult: Option<bool>,
    /// Whether IGDB calls it erotic, as far as SUL looked it up there.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub adult_online: bool,
    /// The versions of it that SUL saw on this PC, the oldest first.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub versions: Vec<Version>,
}

/// What a merge changed, by game id.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct MergeReport {
    pub added: Vec<String>,
    /// Present before and now, with different details (name, folder, source...).
    pub updated: Vec<String>,
    /// Missing from the previous scan, found again now.
    pub returned: Vec<String>,
    /// Present before, not found now.
    pub missing: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LibraryIndex {
    schema: u32,
    games: BTreeMap<String, LibraryEntry>,
    /// The folders the owner told SUL to search, in the order of their paths.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    folders: Vec<GameFolder>,
}

impl Default for LibraryIndex {
    fn default() -> Self {
        Self::new()
    }
}

/// Whether only the search of an added folder can have found this game, and none of `folders` holds it.
fn has_lost_its_folder(game: &InstalledGame, folders: &[GameFolder]) -> bool {
    game.source == GameSource::Folder && !folders.iter().any(|f| f.holds(&game.install_dir))
}

/// Whether Steam marks a game for adults, if Steam said.
fn by_steam(game: &InstalledGame) -> Option<bool> {
    game.steam.as_ref()?.adult
}

impl LibraryIndex {
    pub fn new() -> Self {
        Self {
            schema: INDEX_SCHEMA,
            games: BTreeMap::new(),
            folders: Vec::new(),
        }
    }

    pub fn len(&self) -> usize {
        self.games.len()
    }

    pub fn is_empty(&self) -> bool {
        self.games.is_empty()
    }

    pub fn get(&self, id: &str) -> Option<&LibraryEntry> {
        self.games.get(id)
    }

    pub fn iter(&self) -> impl Iterator<Item = &LibraryEntry> {
        self.games.values()
    }

    /// The same folder is the same game. One that something else finds now keeps the id that its ticks, its hours and so on
    /// are kept under. Only the games of a store have the id that the store knows them by.
    fn keep_ids(&self, scanned: &mut [InstalledGame]) {
        let found: BTreeSet<_> = scanned.iter().map(|game| game.id.clone()).collect();
        let entries = self.games.values().map(|entry| &entry.game);
        let left: BTreeMap<_, _> = entries
            .filter(|game| game.source.is_only_a_place() && !found.contains(&game.id))
            .map(|game| (path_key(&game.install_dir), &game.id))
            .collect();
        for game in scanned {
            if game.source.is_only_a_place()
                && !self.games.contains_key(&game.id)
                && let Some(id) = left.get(&path_key(&game.install_dir))
            {
                game.id = (*id).clone();
            }
        }
    }

    /// Merge one scan into the index.
    ///
    /// Games the user added by hand (`Manual`, `Emulated`) are never marked missing,
    /// because a scan could not have found them.
    pub fn merge_scan(&mut self, mut scanned: Vec<InstalledGame>) -> MergeReport {
        self.keep_ids(&mut scanned);
        let mut report = MergeReport::default();
        let mut seen = BTreeSet::new();

        for mut game in scanned {
            // The folder was taken out while the scan was running.
            if has_lost_its_folder(&game, &self.folders) {
                continue;
            }
            seen.insert(game.id.clone());
            match self.games.get_mut(&game.id) {
                Some(entry) => {
                    if let (None, Some(adult)) = (by_steam(&game), by_steam(&entry.game)) {
                        // Steam may be writing its lists just now.
                        game.steam.get_or_insert_default().adult = Some(adult);
                    }
                    let was_present = entry.present;
                    let changed = entry.game != game;
                    entry.game = game;
                    entry.present = true;
                    entry.matrix.reconcile(&entry.game);

                    if !was_present {
                        report.returned.push(entry.game.id.clone());
                    } else if changed {
                        report.updated.push(entry.game.id.clone());
                    }
                }
                None => {
                    let id = game.id.clone();
                    let matrix = CompatibilityMatrix::for_game(&game);
                    self.games.insert(
                        id.clone(),
                        LibraryEntry {
                            game,
                            matrix,
                            present: true,
                            program: None,
                            adult: None,
                            adult_online: false,
                            versions: Vec::new(),
                        },
                    );
                    report.added.push(id);
                }
            }
        }

        for (id, entry) in &mut self.games {
            if entry.present && !seen.contains(id) && !entry.game.source.is_user_managed() {
                entry.present = false;
                report.missing.push(id.clone());
            }
        }
        report
    }

    /// Write down which versions of the games are there `now`, in seconds since 1970.
    pub fn note_versions(&mut self, now: u64) {
        for entry in self.games.values_mut().filter(|entry| entry.present) {
            versions::note(&mut entry.versions, &entry.game, now);
        }
    }

    /// Run a scan and merge it. If the scan fails the index is left untouched, so a
    /// failed scan can never make every game look uninstalled.
    pub fn refresh<S: GameScanner + ?Sized>(&mut self, scanner: &S) -> Result<MergeReport> {
        Ok(self.merge_scan(scanner.scan()?))
    }

    pub fn folders(&self) -> &[GameFolder] {
        &self.folders
    }

    /// Add a folder, or change the kind of one that is there already.
    pub fn set_folder(&mut self, folder: GameFolder) {
        self.folders.retain(|f| f.id != folder.id);
        self.folders.push(folder);
        self.folders.sort_by_cached_key(|f| path_key(&f.path));
    }

    /// Take a folder out of the library, and with it the games that only its search found. The folder itself is not touched.
    pub fn remove_folder(&mut self, id: &str) -> Result<()> {
        let at = self
            .folders
            .iter()
            .position(|f| f.id == id)
            .ok_or_else(|| Error::Invalid("SUL does not search this folder".to_owned()))?;
        self.folders.remove(at);
        let folders = &self.folders;
        self.games
            .retain(|_, entry| !has_lost_its_folder(&entry.game, folders));
        Ok(())
    }

    /// The added folder that `dir` is in. If there is one inside another, the inner one counts.
    pub fn folder_of(&self, dir: &Path) -> Option<&GameFolder> {
        // In the order of their paths a folder comes after the one around it.
        self.folders.iter().rfind(|f| f.holds(dir))
    }

    /// Whether a game is for adults. What the owner says of the game itself counts more than what its folder and Steam say, and Steam
    /// more than IGDB.
    pub fn is_adult(&self, entry: &LibraryEntry) -> bool {
        entry.adult.unwrap_or_else(|| self.is_marked(entry))
    }

    fn is_marked(&self, entry: &LibraryEntry) -> bool {
        let folder = self.folder_of(&entry.game.install_dir);
        folder.is_some_and(|f| f.adult) || by_steam(&entry.game).unwrap_or(entry.adult_online)
    }

    /// What IGDB says of a game. A scan does not change it.
    pub fn set_adult_online(&mut self, id: &str, adult: bool) {
        if let Some(entry) = self.games.get_mut(id) {
            entry.adult_online = adult;
        }
    }

    /// The owner says of one game whether it is for adults. A scan does not change it. If everyone else says the same, nothing is
    /// kept, and the game goes on following them.
    pub fn set_adult(&mut self, id: &str, adult: bool) -> Result<()> {
        let known = self.games.get(id).map(|entry| self.is_marked(entry));
        let entry = self
            .games
            .get_mut(id)
            .ok_or_else(|| Error::UnknownGame(id.to_owned()))?;
        entry.adult = (known != Some(adult)).then_some(adult);
        Ok(())
    }

    /// Tick or untick a feature for one game.
    pub fn set_feature_enabled(&mut self, id: &str, feature: Feature, enabled: bool) -> Result<()> {
        self.games
            .get_mut(id)
            .ok_or_else(|| Error::UnknownGame(id.to_owned()))?
            .matrix
            .set_enabled(feature, enabled)
    }

    /// Remember which program starts a game. A scan does not change it.
    pub fn set_program(&mut self, id: &str, program: &str) -> Result<()> {
        let entry = self
            .games
            .get_mut(id)
            .ok_or_else(|| Error::UnknownGame(id.to_owned()))?;
        entry.program = Some(program.to_owned());
        Ok(())
    }

    /// Load the index, or start an empty one if the file does not exist yet.
    pub fn load(path: &Path) -> Result<Self> {
        match fs::read_to_string(path) {
            Ok(text) => serde_json::from_str(&text).map_err(|e| Error::json(path, e)),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Self::new()),
            Err(e) => Err(Error::io(path, e)),
        }
    }

    /// Write atomically (temp file, then rename) so a crash cannot leave half a file.
    pub fn save(&self, path: &Path) -> Result<()> {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).map_err(|e| Error::io(parent, e))?;
        }
        let text = serde_json::to_string_pretty(self).map_err(|e| Error::json(path, e))?;

        let mut temp = path.as_os_str().to_owned();
        temp.push(".tmp");
        let temp = std::path::PathBuf::from(temp);
        fs::write(&temp, text).map_err(|e| Error::io(&temp, e))?;
        fs::rename(&temp, path).map_err(|e| Error::io(path, e))
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use super::*;
    use crate::matrix::Compatibility;
    use crate::steam::SteamAppInfo;

    fn game(id: &str, source: GameSource) -> InstalledGame {
        InstalledGame::new(id, id.to_uppercase(), format!(r"D:\Games\{id}"), source)
    }

    fn ids(v: &[String]) -> Vec<&str> {
        v.iter().map(String::as_str).collect()
    }

    #[test]
    fn first_scan_adds_games_with_fresh_matrices() {
        let mut index = LibraryIndex::new();
        let report = index.merge_scan(vec![
            game("a", GameSource::Steam),
            game("b", GameSource::Gog),
        ]);

        assert_eq!(ids(&report.added), ["a", "b"]);
        assert_eq!(index.len(), 2);
        let a = index.get("a").unwrap();
        assert!(a.present);
        assert_eq!(a.matrix.iter().count(), Feature::ALL.len());
    }

    #[test]
    fn a_version_is_written_down_only_while_the_game_is_there() {
        let foo = InstalledGame {
            version: Some("1.0".into()),
            ..game("a", GameSource::Gog)
        };
        let mut index = LibraryIndex::new();
        index.merge_scan(vec![foo.clone()]);
        // It was gone before SUL wrote down any version.
        index.merge_scan(vec![]);
        index.note_versions(100);
        assert_eq!(index.get("a").unwrap().versions, []);

        index.merge_scan(vec![foo]);
        index.note_versions(200);
        let version = &index.get("a").unwrap().versions[0];
        assert_eq!((version.name.as_str(), version.since), ("1.0", 200));
    }

    #[test]
    fn ticks_survive_rescans_and_absences() {
        let mut index = LibraryIndex::new();
        index.merge_scan(vec![game("a", GameSource::Steam)]);
        index
            .set_feature_enabled("a", Feature::SaveIsolation, true)
            .unwrap();

        // Drive unplugged: the game is not found.
        let report = index.merge_scan(vec![]);
        assert_eq!(ids(&report.missing), ["a"]);
        assert!(!index.get("a").unwrap().present);

        // Drive back: same game, same ticks.
        let report = index.merge_scan(vec![game("a", GameSource::Steam)]);
        assert_eq!(ids(&report.returned), ["a"]);
        assert!(index.get("a").unwrap().present);
        assert!(
            index
                .get("a")
                .unwrap()
                .matrix
                .get(Feature::SaveIsolation)
                .unwrap()
                .enabled
        );

        // A repeat scan with nothing new reports nothing.
        assert_eq!(
            index.merge_scan(vec![game("a", GameSource::Steam)]),
            MergeReport::default()
        );
    }

    #[test]
    fn changed_details_are_updated_in_place() {
        let mut index = LibraryIndex::new();
        index.merge_scan(vec![game("a", GameSource::Registry)]);
        index.set_feature_enabled("a", Feature::Mods, true).unwrap();

        let mut moved = game("a", GameSource::Registry);
        moved.install_dir = PathBuf::from(r"E:\Games\a");
        let report = index.merge_scan(vec![moved.clone()]);

        assert_eq!(ids(&report.updated), ["a"]);
        assert_eq!(index.get("a").unwrap().game, moved);
        assert!(
            index
                .get("a")
                .unwrap()
                .matrix
                .get(Feature::Mods)
                .unwrap()
                .enabled
        );
    }

    fn at(dir: &str, id: &str, source: GameSource) -> InstalledGame {
        InstalledGame::new(id, id, dir, source)
    }

    #[test]
    fn a_game_in_the_same_folder_stays_the_same_game_whatever_finds_it() {
        let mut index = LibraryIndex::new();
        index.merge_scan(vec![at(r"D:\Games\Foo", "lib-foo", GameSource::DriveScan)]);
        index
            .set_feature_enabled("lib-foo", Feature::SaveIsolation, true)
            .unwrap();
        // An installer can write another entry with every version of its game.
        for id in ["reg-foo-1", "reg-foo-2"] {
            let report = index.merge_scan(vec![at(r"d:\games\FOO", id, GameSource::Registry)]);
            assert_eq!(ids(&report.updated), ["lib-foo"], "{id}: {report:?}");
            assert_eq!(known(&index), ["lib-foo"]);
            let entry = index.get("lib-foo").unwrap();
            assert_eq!((entry.present, &*entry.game.id), (true, "lib-foo"));
            assert_eq!(entry.game.name, id);
            assert!(entry.matrix.get(Feature::SaveIsolation).unwrap().enabled);
        }
        // Without that entry only the search of the drives finds it, under a name that is new as well.
        index.merge_scan(vec![at(r"D:\Games\Foo", "lib-x", GameSource::DriveScan)]);
        assert_eq!(known(&index), ["lib-foo"]);
    }

    #[test]
    fn a_game_of_a_store_has_the_id_of_the_store() {
        let dir = r"D:\Games\Foo";
        for (id, store) in [("steam-220", GameSource::Steam), ("gog-1", GameSource::Gog)] {
            let mut index = LibraryIndex::new();
            index.merge_scan(vec![at(dir, "lib-foo", GameSource::DriveScan)]);
            let report = index.merge_scan(vec![at(dir, id, store)]);
            assert_eq!(ids(&report.added), [id]);
            assert_eq!(ids(&report.missing), ["lib-foo"]);
            // The store is gone, and the game is still there.
            let report = index.merge_scan(vec![at(dir, "reg-foo", GameSource::Registry)]);
            assert_eq!(ids(&report.returned), ["lib-foo"]);
            assert_eq!(ids(&report.missing), [id]);
        }
        // It never was anything but a game of the store.
        let mut index = LibraryIndex::new();
        index.merge_scan(vec![at(dir, "steam-220", GameSource::Steam)]);
        let report = index.merge_scan(vec![at(dir, "lib-foo", GameSource::DriveScan)]);
        assert_eq!(ids(&report.added), ["lib-foo"]);
    }

    #[test]
    fn a_game_does_not_take_the_id_of_another_one() {
        let dir = r"D:\Games\Foo";
        let mut index = LibraryIndex::new();
        index.merge_scan(vec![at(dir, "reg-foo", GameSource::Registry)]);
        // That game lies somewhere else now, and a new one is in its folder.
        let report = index.merge_scan(vec![
            at(dir, "reg-bar", GameSource::Registry),
            at(r"E:\Foo", "reg-foo", GameSource::Registry),
        ]);
        assert_eq!(ids(&report.added), ["reg-bar"]);
        assert_eq!(index.get("reg-foo").unwrap().game.name, "reg-foo");

        // Both are known already.
        index.merge_scan(vec![at(r"E:\Foo", "reg-foo", GameSource::Registry)]);
        let report = index.merge_scan(vec![at(r"E:\Foo", "reg-bar", GameSource::Registry)]);
        assert_eq!(ids(&report.returned), ["reg-bar"]);
        assert_eq!(ids(&report.missing), ["reg-foo"]);

        // What the owner added by hand is theirs.
        let mut index = LibraryIndex::new();
        index.merge_scan(vec![at(dir, "mine", GameSource::Manual)]);
        index.merge_scan(vec![at(dir, "reg-foo", GameSource::Registry)]);
        assert_eq!(known(&index), ["mine", "reg-foo"]);
    }

    #[test]
    fn matrix_follows_a_game_that_becomes_steam() {
        let mut index = LibraryIndex::new();
        index.merge_scan(vec![game("a", GameSource::Registry)]);
        assert_eq!(
            index
                .get("a")
                .unwrap()
                .matrix
                .get(Feature::SteamHeadless)
                .unwrap()
                .compatibility,
            Compatibility::NotApplicable
        );

        index.merge_scan(vec![game("a", GameSource::Steam)]);
        assert_eq!(
            index
                .get("a")
                .unwrap()
                .matrix
                .get(Feature::SteamHeadless)
                .unwrap()
                .compatibility,
            Compatibility::Unverified
        );
    }

    #[test]
    fn hand_added_games_are_never_marked_missing() {
        let mut index = LibraryIndex::new();
        index.merge_scan(vec![
            game("m", GameSource::Manual),
            game("e", GameSource::Emulated),
        ]);
        let report = index.merge_scan(vec![]);
        assert!(report.missing.is_empty());
        assert!(index.get("m").unwrap().present);
    }

    fn folder(path: &str, kind: &str) -> GameFolder {
        GameFolder::new(path, kind, false).unwrap()
    }

    fn game_in(dir: &str, source: GameSource) -> InstalledGame {
        InstalledGame {
            install_dir: PathBuf::from(dir),
            ..game(dir.rsplit('\\').next().unwrap(), source)
        }
    }

    fn known(index: &LibraryIndex) -> Vec<&str> {
        index.iter().map(|e| e.game.id.as_str()).collect()
    }

    #[test]
    fn a_folder_added_again_is_changed_and_not_listed_twice() {
        let mut index = LibraryIndex::new();
        let kinds = |index: &LibraryIndex| -> Vec<String> {
            index.folders().iter().map(|f| f.kind.clone()).collect()
        };
        index.set_folder(folder(r"E:\Puzzles", "Puzzle games"));
        index.set_folder(folder(r"D:\Races", "Racing games"));
        assert_eq!(kinds(&index), ["Racing games", "Puzzle games"]);
        index.set_folder(folder(r"d:/races/", "Cars"));
        assert_eq!(kinds(&index), ["Cars", "Puzzle games"]);
    }

    #[test]
    fn a_game_belongs_to_the_innermost_folder_around_it() {
        let mut index = LibraryIndex::new();
        index.set_folder(folder(r"D:\Mine", "All sorts"));
        index.set_folder(folder(r"D:\Mine\Puzzles", "Puzzle games"));
        let kind_of = |dir: &str| index.folder_of(Path::new(dir)).map(|f| f.kind.as_str());
        assert_eq!(kind_of(r"D:\Mine\Foo"), Some("All sorts"));
        assert_eq!(kind_of(r"d:\MINE\puzzles\Bar"), Some("Puzzle games"));
        assert_eq!(kind_of(r"D:\Games\Baz"), None);
    }

    #[test]
    fn taking_a_folder_out_forgets_only_what_its_search_found() {
        let mut index = LibraryIndex::new();
        let (outer, inner) = (
            folder(r"D:\Mine", "All sorts"),
            folder(r"D:\Mine\Puzzles", "Puzzle games"),
        );
        index.set_folder(outer.clone());
        index.set_folder(inner.clone());
        index.merge_scan(vec![
            game_in(r"D:\Mine\found", GameSource::Folder),
            game_in(r"D:\Mine\bought", GameSource::Gog),
            game_in(r"D:\Mine\Puzzles\puzzle", GameSource::Folder),
            game_in(r"D:\Games\other", GameSource::DriveScan),
        ]);
        // One that is not there at the moment is forgotten as well.
        index.merge_scan(vec![
            game_in(r"D:\Mine\bought", GameSource::Gog),
            game_in(r"D:\Mine\Puzzles\puzzle", GameSource::Folder),
            game_in(r"D:\Games\other", GameSource::DriveScan),
        ]);
        assert_eq!(known(&index), ["bought", "found", "other", "puzzle"]);

        index.remove_folder(&outer.id).unwrap();
        assert_eq!(
            known(&index),
            ["bought", "other", "puzzle"],
            "the inner folder still has its game"
        );
        assert_eq!(index.folders(), std::slice::from_ref(&inner));

        index.remove_folder(&inner.id).unwrap();
        assert_eq!(known(&index), ["bought", "other"]);
        assert!(
            matches!(index.remove_folder(&inner.id), Err(Error::Invalid(_))),
            "it is gone already"
        );
    }

    #[test]
    fn a_scan_that_ends_after_its_folder_was_taken_out_brings_nothing_back() {
        let mut index = LibraryIndex::new();
        let report = index.merge_scan(vec![
            game_in(r"D:\Mine\found", GameSource::Folder),
            game_in(r"D:\Mine\bought", GameSource::Gog),
        ]);
        assert_eq!(ids(&report.added), ["bought"]);
        assert_eq!(known(&index), ["bought"]);
    }

    #[test]
    fn folders_are_saved_and_a_file_from_before_them_still_opens() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("library.json");
        let mut index = LibraryIndex::new();
        index.merge_scan(vec![game("a", GameSource::Gog)]);
        index.save(&path).unwrap();
        let text = fs::read_to_string(&path).unwrap();
        assert!(
            !text.contains("folders"),
            "nothing to say about folders: {text}"
        );
        assert_eq!(LibraryIndex::load(&path).unwrap(), index);

        index.set_folder(GameFolder::new(r"D:\Mine", "Puzzle games", true).unwrap());
        index.save(&path).unwrap();
        let loaded = LibraryIndex::load(&path).unwrap();
        assert_eq!(loaded, index);
        assert!(loaded.folders()[0].adult);
    }

    #[test]
    fn the_program_the_owner_picked_is_kept() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("library.json");
        let mut index = LibraryIndex::new();
        index.merge_scan(vec![game("a", GameSource::Gog)]);
        index.save(&path).unwrap();
        let text = fs::read_to_string(&path).unwrap();
        assert!(!text.contains("\"program\""), "nobody picked one: {text}");
        assert_eq!(LibraryIndex::load(&path).unwrap(), index);

        index.set_program("a", "bin/game.exe").unwrap();
        // Its drive is taken away and comes back.
        index.merge_scan(vec![]);
        index.merge_scan(vec![game("a", GameSource::Gog)]);
        index.save(&path).unwrap();
        let loaded = LibraryIndex::load(&path).unwrap();
        assert_eq!(
            loaded.get("a").unwrap().program.as_deref(),
            Some("bin/game.exe")
        );
        assert!(matches!(
            index.set_program("nope", "game.exe"),
            Err(Error::UnknownGame(_))
        ));
    }

    /// A game from Steam, and whether Steam marks it for adults.
    fn marked_by_steam(id: &str, adult: Option<bool>) -> InstalledGame {
        InstalledGame {
            steam: Some(SteamAppInfo {
                adult,
                ..SteamAppInfo::default()
            }),
            ..game(id, GameSource::Steam)
        }
    }

    fn is_adult(index: &LibraryIndex, id: &str) -> bool {
        index.is_adult(index.get(id).unwrap())
    }

    #[test]
    fn a_game_is_for_adults_when_its_folder_or_steam_says_so() {
        let mut index = LibraryIndex::new();
        index.set_folder(GameFolder::new(r"D:\Mine", "Card games", true).unwrap());
        index.merge_scan(vec![
            game_in(r"D:\Mine\cards", GameSource::Folder),
            game("plain", GameSource::Gog),
            marked_by_steam("grown-up", Some(true)),
            marked_by_steam("for-all", Some(false)),
            marked_by_steam("unknown", None),
        ]);
        let adults: Vec<_> = index.iter().filter(|e| index.is_adult(e)).collect();
        let adults: Vec<_> = adults.iter().map(|e| e.game.id.as_str()).collect();
        assert_eq!(adults, ["cards", "grown-up"]);
    }

    #[test]
    fn what_the_owner_says_of_a_game_counts_more() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("library.json");
        let mine = || {
            vec![
                game_in(r"D:\Mine\cards", GameSource::Folder),
                game("plain", GameSource::Gog),
                marked_by_steam("grown-up", Some(true)),
            ]
        };
        let mut index = LibraryIndex::new();
        index.set_folder(GameFolder::new(r"D:\Mine", "Card games", true).unwrap());
        index.merge_scan(mine());
        index.save(&path).unwrap();
        assert_eq!(LibraryIndex::load(&path).unwrap(), index);

        for (id, adult) in [("cards", false), ("plain", true), ("grown-up", false)] {
            index.set_adult(id, adult).unwrap();
            assert_eq!(is_adult(&index, id), adult, "{id}");
        }
        // Its drive is taken away and comes back.
        index.merge_scan(vec![]);
        index.merge_scan(mine());
        index.save(&path).unwrap();
        let loaded = LibraryIndex::load(&path).unwrap();
        assert_eq!(loaded, index);
        let adults = ["cards", "plain", "grown-up"].map(|id| is_adult(&loaded, id));
        assert_eq!(adults, [false, true, false]);
        assert!(matches!(
            index.set_adult("nope", true),
            Err(Error::UnknownGame(_))
        ));
    }

    #[test]
    fn a_game_that_is_as_its_folder_says_follows_its_folder() {
        let mut index = LibraryIndex::new();
        let folder = |adult| GameFolder::new(r"D:\Mine", "Card games", adult).unwrap();
        index.set_folder(folder(true));
        index.merge_scan(vec![game_in(r"D:\Mine\cards", GameSource::Folder)]);
        // Taken out of them and put back.
        index.set_adult("cards", false).unwrap();
        index.set_adult("cards", true).unwrap();
        index.set_folder(folder(false));
        assert!(!is_adult(&index, "cards"));
    }

    /// Steam can be writing its lists while SUL looks. Then a game for adults must not turn up among the others.
    #[test]
    fn what_steam_marked_stays_until_steam_says_something_else() {
        let mut index = LibraryIndex::new();
        let mut look = |says| {
            index.merge_scan(vec![marked_by_steam("grown-up", says)]);
            is_adult(&index, "grown-up")
        };
        assert!(look(Some(true)));
        assert!(look(None));
        assert!(!look(Some(false)));

        // A manifest that says nothing at all.
        index.merge_scan(vec![marked_by_steam("grown-up", Some(true))]);
        index.merge_scan(vec![game("grown-up", GameSource::Steam)]);
        assert!(is_adult(&index, "grown-up"));
    }

    #[test]
    fn what_igdb_says_counts_where_nobody_who_knows_better_said_something() {
        let mut index = LibraryIndex::new();
        let mine = || {
            vec![
                game("plain", GameSource::Gog),
                marked_by_steam("for-all", Some(false)),
                marked_by_steam("unknown", None),
            ]
        };
        index.merge_scan(mine());
        let ids = ["plain", "for-all", "unknown"];
        let told = |index: &mut LibraryIndex, adult| {
            for id in ids {
                index.set_adult_online(id, adult);
            }
            ids.map(|id| is_adult(index, id))
        };
        assert_eq!(told(&mut index, true), [true, false, true]);
        // It outlives a scan and a restart.
        index.merge_scan(vec![]);
        index.merge_scan(mine());
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("library.json");
        index.save(&path).unwrap();
        let mut index = LibraryIndex::load(&path).unwrap();
        assert!(is_adult(&index, "plain"));
        // The owner has the last word, and that is kept only while it is another one.
        index.set_adult("plain", false).unwrap();
        assert_eq!(told(&mut index, true), [false, false, true]);
        assert_eq!(index.get("plain").unwrap().adult, Some(false));
        index.set_adult("plain", true).unwrap();
        assert_eq!(index.get("plain").unwrap().adult, None);
        assert_eq!(told(&mut index, false), [false; 3]);
        index.set_adult_online("nope", true);
        assert_eq!(index.len(), 3);
    }

    struct Fails;
    impl GameScanner for Fails {
        fn scan(&self) -> Result<Vec<InstalledGame>> {
            Err(Error::Unsupported("test"))
        }
    }

    struct Finds(Vec<InstalledGame>);
    impl GameScanner for Finds {
        fn scan(&self) -> Result<Vec<InstalledGame>> {
            Ok(self.0.clone())
        }
    }

    #[test]
    fn a_failed_scan_leaves_the_index_untouched() {
        let mut index = LibraryIndex::new();
        index
            .refresh(&Finds(vec![game("a", GameSource::Steam)]))
            .unwrap();
        let before = index.clone();

        assert!(index.refresh(&Fails).is_err());
        assert_eq!(index, before);
    }

    #[test]
    fn works_through_a_trait_object() {
        let boxed: Box<dyn GameScanner> = Box::new(Finds(vec![game("a", GameSource::Gog)]));
        let mut index = LibraryIndex::new();
        let report = index.refresh(boxed.as_ref()).unwrap();
        assert_eq!(ids(&report.added), ["a"]);
    }

    #[test]
    fn unknown_game_and_refused_tick_are_errors() {
        let mut index = LibraryIndex::new();
        index.merge_scan(vec![game("a", GameSource::Gog)]);
        assert!(matches!(
            index.set_feature_enabled("nope", Feature::Mods, true),
            Err(Error::UnknownGame(_))
        ));
        assert!(matches!(
            index.set_feature_enabled("a", Feature::SteamHeadless, true),
            Err(Error::FeatureUnavailable { .. })
        ));
    }

    #[test]
    fn save_and_load_round_trip() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("state/library.json");
        assert_eq!(LibraryIndex::load(&path).unwrap(), LibraryIndex::new());

        let mut index = LibraryIndex::new();
        index.merge_scan(vec![game("a", GameSource::Steam)]);
        index
            .set_feature_enabled("a", Feature::Overlay, true)
            .unwrap();
        index.save(&path).unwrap();

        assert_eq!(LibraryIndex::load(&path).unwrap(), index);
        assert!(
            !path.with_extension("json.tmp").exists(),
            "temp file is renamed away"
        );
    }
}
