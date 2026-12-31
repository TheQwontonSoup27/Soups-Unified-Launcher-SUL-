//! Searching a folder the owner chose.
//!
//! In a "Games" folder every folder is one game ([`super::drives`]). A folder somebody filled by hand is not like that: the
//! games lie in groups, and unpacking often puts one more folder around each. So this search goes down until it comes to a
//! program, and the folder that holds the program is the game.

use std::path::{Path, PathBuf};

use super::drives::IGNORED_FOLDERS;
use super::paths::name_id;
use super::{GameSource, InstalledGame, is_inside, path_key, program_name, title};
use crate::folders::GameFolder;
use crate::fsys::FileSystem;

/// How many folders below the chosen one a game can lie.
const DEPTH: usize = 6;

/// Folders that hold a part of a game. Their names do not say which game it is, so the game is the folder around them.
const PARTS: [&str; 19] = [
    "app", "bin", "bin32", "bin64", "binaries", "build", "engine", "exe", "game", "pc", "release",
    "retail", "system", "win", "win32", "win64", "windows", "x64", "x86",
];

/// Files that lie between games as well as in them: archives, notes, pictures and single programs.
const LOOSE: [&str; 13] = [
    "7z", "db", "exe", "ini", "jpg", "lnk", "nfo", "pdf", "png", "rar", "txt", "url", "zip",
];

/// The games in the folders the owner chose. A folder that is not there, or cannot be opened, has none.
pub(super) fn search<F: FileSystem + ?Sized>(fs: &F, folders: &[GameFolder]) -> Vec<InstalledGame> {
    let search = Search { fs, folders };
    folders
        .iter()
        .flat_map(|chosen| search.games_in(&chosen.path, 0))
        .map(game_in)
        .collect()
}

struct Search<'a, F: ?Sized> {
    fs: &'a F,
    folders: &'a [GameFolder],
}

impl<F: FileSystem + ?Sized> Search<'_, F> {
    /// The folders of the games in `dir`. If `dir` is a game itself, that is the only one.
    fn games_in(&self, dir: &Path, depth: usize) -> Vec<PathBuf> {
        let Ok(inside) = self.fs.list_dir(dir) else {
            return Vec::new();
        };
        let mut files = inside.iter().filter(|e| !e.is_dir).map(|e| &e.name);
        let has_a_program = files
            .clone()
            .any(|file| program_name(file).is_some_and(|name| !is_an_installer(name)));
        // A single program can lie in a group of games too. A group has no other files of a game in it.
        let may_be_a_group = depth == 0 || files.all(|file| is_loose(file));
        if has_a_program && !may_be_a_group {
            return vec![dir.to_path_buf()];
        }

        let mut games = Vec::new();
        let mut parts = Vec::new();
        for entry in inside.iter().filter(|e| e.is_dir) {
            let folder = dir.join(&entry.name);
            if depth == DEPTH || is_passed_by(&entry.name) || self.is_chosen(&folder) {
                continue;
            }
            let found = self.games_in(&folder, depth + 1);
            if is_a_part(&entry.name) && found == [folder] {
                parts.extend(found);
            } else {
                games.extend(found);
            }
        }
        let is_a_game = has_a_program || !parts.is_empty();
        if is_a_game && games.len() < 2 && !self.holds_a_chosen_folder(dir) {
            return vec![dir.to_path_buf()];
        }
        games.extend(parts);
        games
    }

    fn is_chosen(&self, dir: &Path) -> bool {
        let key = path_key(dir);
        self.folders.iter().any(|f| path_key(&f.path) == key)
    }

    fn holds_a_chosen_folder(&self, dir: &Path) -> bool {
        let key = path_key(dir);
        self.folders
            .iter()
            .any(|f| is_inside(&f.path, dir) && path_key(&f.path) != key)
    }
}

/// A program that installs or removes a game instead of being one.
pub(super) fn is_an_installer(program: &str) -> bool {
    let name = program.to_ascii_lowercase();
    ["setup", "install", "unins", "vcredist", "vc_redist"]
        .iter()
        .any(|word| name.starts_with(word))
        || ["setup", "install", "installer"]
            .iter()
            .any(|word| name.ends_with(word))
}

fn is_loose(file: &str) -> bool {
    file.rsplit_once('.')
        .is_some_and(|(_, ending)| LOOSE.contains(&ending.to_ascii_lowercase().as_str()))
}

/// Hidden folders, tools, stores (they are searched on their own) and the engine files of a game.
pub(super) fn is_passed_by(folder: &str) -> bool {
    let name = folder.to_ascii_lowercase();
    name.starts_with(['.', '$'])
        || ["steamapps", "lib"].contains(&name.as_str())
        || IGNORED_FOLDERS.contains(&name.as_str())
}

fn is_a_part(folder: &str) -> bool {
    PARTS.contains(&folder.to_ascii_lowercase().as_str()) || title::is_only_a_version(folder)
}

fn game_in(dir: PathBuf) -> InstalledGame {
    let whole = dir.to_string_lossy().into_owned();
    let mut names = whole.rsplit(['\\', '/']);
    let folder = names.next().unwrap_or_default();
    let around = names.next().unwrap_or_default();
    InstalledGame {
        version: title::version_from(folder, around).map(str::to_owned),
        ..InstalledGame::new(
            name_id("lib", folder, &path_key(&dir)),
            title::title_in(folder, around),
            &dir,
            GameSource::Folder,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fsys::fake::FakeFs;
    use sul_core::storage::validate_game_id;

    fn chosen(path: &str) -> GameFolder {
        GameFolder::new(path, "Puzzle games", false).unwrap()
    }

    /// A path below `D:\Mine`.
    fn mine(parts: &[&str]) -> PathBuf {
        let mut path = PathBuf::from(r"D:\Mine");
        path.extend(parts);
        path
    }

    /// A folder tree from the paths of its files, all below `D:\Mine`.
    fn tree(files: &[&[&str]]) -> FakeFs {
        files
            .iter()
            .fold(FakeFs::new(), |fs, parts| fs.file(mine(parts), ""))
    }

    /// The folders that count as games, written from `D:\Mine` on.
    fn found(fs: &FakeFs) -> Vec<String> {
        let mut found: Vec<String> = search(fs, &[chosen(r"D:\Mine")])
            .iter()
            .map(|g| {
                let below = g.install_dir.strip_prefix(mine(&[])).unwrap();
                let parts: Vec<_> = below
                    .iter()
                    .map(|p| p.to_string_lossy().into_owned())
                    .collect();
                parts.join("/")
            })
            .collect();
        found.sort();
        found
    }

    #[test]
    fn games_are_found_in_groups_and_in_the_folder_unpacking_added() {
        let fs = tree(&[
            &["Foo", "foo.exe"],
            &["Foo", "data.pak"],
            &["Short ones", "Bar-1.0-pc", "Bar-1.0-pc", "Bar.EXE"],
            &["Short ones", "Bar-1.0-pc", "Bar-1.0-pc", "bar.py"],
            &["Short ones", "Baz", "baz.exe"],
            &["Short ones", "Baz", "baz.dll"],
            &["Short ones", "Baz.zip"],
            &["Short ones", "Build", "build.exe"],
            &["Songs", "track.ogg"],
        ]);
        assert_eq!(
            found(&fs),
            [
                "Foo",
                "Short ones/Bar-1.0-pc/Bar-1.0-pc",
                "Short ones/Baz",
                "Short ones/Build"
            ]
        );
    }

    #[test]
    fn a_game_has_a_tidy_name_and_an_id_from_its_folder() {
        let fs = tree(&[&["Short ones", "SomeGame-1.0-pc", "SomeGame.exe"]]);
        let games = search(&fs, &[chosen(r"D:\Mine")]);
        let dir = mine(&["Short ones", "SomeGame-1.0-pc"]);
        assert_eq!(
            games,
            [InstalledGame {
                version: Some("1.0".into()),
                ..InstalledGame::new(
                    name_id("lib", "SomeGame-1.0-pc", &path_key(&dir)),
                    "Some Game",
                    dir,
                    GameSource::Folder,
                )
            }]
        );
        validate_game_id(&games[0].id).unwrap();
    }

    #[test]
    fn the_folder_around_can_have_the_better_name() {
        let fs = tree(&[
            &["Some Good Game", "SGG-1.0-pc", "SGG.exe"],
            &["T", "t.exe"],
        ]);
        let names: Vec<String> = search(&fs, &[chosen(r"D:\Mine")])
            .into_iter()
            .map(|g| g.name)
            .collect();
        assert_eq!(names, ["Some Good Game", "T"]);
    }

    #[test]
    fn the_folders_tell_the_version() {
        let fs = tree(&[
            &["Bar", "bar.exe"],
            &["Foo-1.2-pc", "foo.exe"],
            &["Some Good Game v0.5", "SGG", "SGG.exe"],
        ]);
        let games = search(&fs, &[chosen(r"D:\Mine")]);
        let versions: Vec<_> = games
            .iter()
            .map(|g| (g.name.as_str(), g.version.as_deref()))
            .collect();
        assert_eq!(
            versions,
            [
                ("Bar", None),
                ("Foo", Some("1.2")),
                ("Some Good Game", Some("0.5"))
            ]
        );
    }

    #[test]
    fn a_folder_with_another_chosen_folder_in_it_is_not_a_game() {
        let fs = tree(&[
            &["patcher.exe"],
            &["Foo", "foo.exe"],
            &["Group", "Inner", "readme.txt"],
        ]);
        let folders = [
            chosen(r"D:\Mine"),
            GameFolder {
                path: mine(&["Group", "Inner"]),
                ..chosen(r"D:\Mine\Group\Inner")
            },
        ];
        let dirs: Vec<PathBuf> = search(&fs, &folders)
            .into_iter()
            .map(|g| g.install_dir)
            .collect();
        assert_eq!(dirs, [mine(&["Foo"])]);
    }

    #[test]
    fn what_lies_in_a_game_is_not_another_game() {
        let fs = tree(&[
            &["Foo", "foo.exe"],
            &["Foo", "engine.dll"],
            &["Foo", "Editor", "editor.exe"],
            &["Foo", "Old version", "foo.exe"],
            &["Foo", "Old version", "engine.dll"],
        ]);
        assert_eq!(found(&fs), ["Foo"]);
    }

    #[test]
    fn a_program_in_a_part_of_the_game_makes_the_folder_around_it_the_game() {
        let fs = tree(&[
            &["Foo", "bin", "x64", "foo.exe"],
            &["Foo", "bin", "x86", "foo.exe"],
            &["Foo", "data", "level.pak"],
            // An Unreal game without a program at the top.
            &["Bar", "BarGame", "Binaries", "Win64", "bar.exe"],
            &["Bar", "Engine", "Binaries", "Win64", "report.exe"],
            // Two versions of one game.
            &["Baz", "v1.0", "baz.exe"],
            &["Baz", "2.0-pc", "baz.exe"],
        ]);
        assert_eq!(found(&fs), ["Bar", "Baz", "Foo"]);
    }

    #[test]
    fn a_group_can_be_called_like_a_part_of_a_game() {
        let fs = tree(&[
            &["PC", "Foo", "foo.exe"],
            &["Windows", "Bar", "bar.exe"],
            &["Windows", "Baz", "baz.exe"],
        ]);
        assert_eq!(found(&fs), ["PC/Foo", "Windows/Bar", "Windows/Baz"]);
    }

    #[test]
    fn a_loose_program_does_not_turn_a_whole_group_into_one_game() {
        let group: [&[&str]; 4] = [
            &["Group", "Foo", "foo.exe"],
            &["Group", "Bar", "bar.exe"],
            &["Group", "Bar", "bar.dll"],
            &["Group", "README.TXT"],
        ];
        let games = ["Group/Bar", "Group/Foo"];
        for loose in ["patcher.exe", "Setup Something.exe", "unins000.exe"] {
            let fs = tree(&group).file(mine(&["Group", loose]), "");
            assert_eq!(found(&fs), games, "{loose}");
        }
        // The same in the chosen folder itself, whatever lies beside it.
        let fs = tree(&[
            &["Foo", "foo.exe"],
            &["Bar", "bar.exe"],
            &["patcher.exe"],
            &["patcher.dll"],
        ]);
        assert_eq!(found(&fs), ["Bar", "Foo"]);
    }

    #[test]
    fn a_game_can_have_nothing_but_its_program_beside_its_folders() {
        let fs = tree(&[
            &["Foo", "Foo.exe"],
            &["Foo", "Manifest.txt"],
            &["Foo", "Engine", "Binaries", "Win64", "report.exe"],
            &["Foo", "FooGame", "Binaries", "Win64", "Foo-Shipping.exe"],
            &["Bar", "Bar.exe"],
        ]);
        assert_eq!(found(&fs), ["Bar", "Foo"]);
    }

    #[test]
    fn the_chosen_folder_can_be_the_game() {
        let fs = tree(&[
            &["Mine.exe"],
            &["lib", "py3-windows", "Mine.exe"],
            &["lib", "windows", "Mine.exe"],
            &["game", "script.dat"],
        ]);
        let games = search(&fs, &[chosen(r"D:\Mine")]);
        assert_eq!(games.len(), 1);
        assert_eq!(games[0].install_dir, mine(&[]));
        assert_eq!(games[0].name, "Mine");
    }

    #[test]
    fn a_game_that_is_not_installed_yet_is_not_listed() {
        let fs = tree(&[
            &["Foo", "Foo Setup.exe"],
            &["Bar", "bar-installer.exe"],
            &["Baz", "install_baz.exe"],
        ]);
        assert_eq!(found(&fs), Vec::<String>::new());
    }

    #[test]
    fn stores_and_hidden_folders_are_left_alone() {
        let fs = tree(&[
            &["steamapps", "common", "Foo", "foo.exe"],
            &["Bar", "steamapps", "common", "Baz", "baz.exe"],
            &["$RECYCLE.BIN", "Old", "old.exe"],
            &[".tools", "tool.exe"],
            &["Baz", "_CommonRedist", "runtime.exe"],
        ]);
        assert_eq!(found(&fs), Vec::<String>::new());
    }

    #[test]
    fn the_programs_an_engine_brings_along_are_not_games() {
        // Unpacked on another system, this game has no program that runs here.
        let fs = tree(&[
            &["Foo", "foo.sh"],
            &["Foo", "lib", "py3-windows-x86_64", "python.exe"],
        ]);
        assert_eq!(found(&fs), Vec::<String>::new());
    }

    #[test]
    fn the_search_goes_six_folders_deep_and_no_deeper() {
        let fs = tree(&[
            &["1", "2", "3", "4", "5", "Six", "six.exe"],
            &["1", "2", "3", "4", "5", "6", "Seven", "seven.exe"],
        ]);
        assert_eq!(found(&fs), ["1/2/3/4/5/Six"]);
    }

    #[test]
    fn a_folder_that_was_added_too_is_searched_once_as_its_own() {
        let inner = PathBuf::from(r"D:\Mine\Inner");
        let fs = tree(&[&["Foo", "foo.exe"], &["Inner", "Bar", "bar.exe"]])
            // The same folder as its own path; on Windows the two are one.
            .file(inner.join("Bar").join("bar.exe"), "");
        let dirs = |inner_as_typed: &str| -> Vec<PathBuf> {
            search(&fs, &[chosen(r"D:\Mine"), chosen(inner_as_typed)])
                .into_iter()
                .map(|g| g.install_dir)
                .collect()
        };
        assert_eq!(
            dirs(r"D:\Mine\Inner"),
            [mine(&["Foo"]), inner.join("Bar")],
            "each game once"
        );
        // The made-up drive is strict about capitals, so only the outer search finds anything here, and it stops at the inner one.
        assert_eq!(dirs("d:/mine/INNER/"), [mine(&["Foo"])]);
    }

    #[test]
    fn a_folder_that_is_not_there_or_cannot_be_opened_has_no_games() {
        assert!(search(&FakeFs::new(), &[chosen(r"D:\Mine")]).is_empty());
        let fs = tree(&[&["Foo", "foo.exe"]]).locked(mine(&["Closed"]));
        assert_eq!(found(&fs), ["Foo"]);
        assert!(search(&fs, &[]).is_empty());
    }
}
