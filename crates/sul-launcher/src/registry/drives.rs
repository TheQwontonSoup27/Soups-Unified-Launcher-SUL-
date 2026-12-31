//! Drive enumeration and library-folder probing.
//!
//! Games that never registered anywhere (portable copies, manual installs) usually
//! sit in a "Games"-style folder on some drive. For every fixed drive we look inside
//! a short list of conventional library folders and report each subfolder that has a
//! program in it.

use std::path::PathBuf;

use super::launchers::{self, AMAZON, EA, EPIC, GOG, UBISOFT, XBOX};
use super::paths::name_id;
use super::{
    GameSource, InstalledGame, holds_a_program, letters_and_digits, path_key, program_name, title,
};
use crate::fsys::{DirEntryInfo, FileSystem};

/// Lists the drive roots to probe (for example `C:\`, `D:\`).
pub trait DriveLister {
    fn fixed_drive_roots(&self) -> Vec<PathBuf>;
}

/// A fixed list of roots: tests, or user-added scan folders.
#[derive(Debug, Default, Clone)]
pub struct StaticDrives(pub Vec<PathBuf>);

impl DriveLister for StaticDrives {
    fn fixed_drive_roots(&self) -> Vec<PathBuf> {
        self.0.clone()
    }
}

#[cfg(windows)]
pub use windows_impl::FixedDrives;

#[cfg(windows)]
mod windows_impl {
    use std::path::PathBuf;

    use super::DriveLister;

    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetLogicalDrives() -> u32;
        fn GetDriveTypeW(root_path_name: *const u16) -> u32;
    }

    /// `GetDriveTypeW` result for a local fixed disk. Network, removable and optical
    /// drives are skipped on purpose: probing a disconnected network drive can block
    /// for a long time.
    const DRIVE_FIXED: u32 = 3;

    /// Every local fixed disk, via `GetLogicalDrives` / `GetDriveTypeW`.
    #[derive(Debug, Default, Clone, Copy)]
    pub struct FixedDrives;

    impl DriveLister for FixedDrives {
        fn fixed_drive_roots(&self) -> Vec<PathBuf> {
            // SAFETY: `GetLogicalDrives` takes no arguments and has no preconditions.
            let mask = unsafe { GetLogicalDrives() };

            (0..26u8)
                .filter(|bit| mask & (1u32 << bit) != 0)
                .filter_map(|bit| {
                    let root = format!("{}:\\", char::from(b'A' + bit));
                    let wide: Vec<u16> = root.encode_utf16().chain(std::iter::once(0)).collect();
                    // SAFETY: `wide` is a valid NUL-terminated UTF-16 string that outlives the call.
                    let kind = unsafe { GetDriveTypeW(wide.as_ptr()) };
                    (kind == DRIVE_FIXED).then(|| PathBuf::from(root))
                })
                .collect()
        }
    }
}

/// Conventional game library folders, relative to a drive root, and the launcher that puts its games there.
const LIBRARY_DIRS: &[(&[&str], Option<&str>)] = &[
    (&["Games"], None),
    (&["Amazon Games", "Library"], Some(AMAZON)),
    (&["GOG Games"], Some(GOG)),
    (&["Epic Games"], Some(EPIC)),
    (&["XboxGames"], Some(XBOX)),
    (&["Program Files", "Epic Games"], Some(EPIC)),
    (&["Program Files", "EA Games"], Some(EA)),
    (&["Program Files (x86)", "EA Games"], Some(EA)),
    (&["Program Files (x86)", "Origin Games"], Some(EA)),
    (&["Program Files (x86)", "GOG Galaxy", "Games"], Some(GOG)),
    (
        &["Program Files", "Ubisoft", "Ubisoft Game Launcher", "games"],
        Some(UBISOFT),
    ),
    (
        &[
            "Program Files (x86)",
            "Ubisoft",
            "Ubisoft Game Launcher",
            "games",
        ],
        Some(UBISOFT),
    ),
];

/// Folders among games that hold tooling, not games (lowercase).
pub(super) const IGNORED_FOLDERS: [&str; 7] = [
    "launcher",
    "epic online services",
    "directxredist",
    "redist",
    "_commonredist",
    "common files",
    "installer",
];

/// Another launcher's folder, or a collection: it has a `Games` folder of its own and no program beside it.
fn is_a_library(inside: &[DirEntryInfo]) -> bool {
    inside
        .iter()
        .any(|e| e.is_dir && e.name.eq_ignore_ascii_case("games"))
        && !inside.iter().any(|e| program_name(&e.name).is_some())
}

/// The name to show for the game in `folder`.
///
/// Some launchers put a number of their own behind the name: `Foo-1234`, with a folder or a program
/// called `Foo` inside. That number is left out. "Cyberpunk-2077" has nothing called "Cyberpunk" inside,
/// so it keeps its number, and a single digit is a sequel.
fn shown_name<'a>(folder: &'a str, inside: &[DirEntryInfo]) -> &'a str {
    let Some((name, number)) = folder.rsplit_once('-') else {
        return folder;
    };
    let bare = letters_and_digits(name);
    let has_that_name = |entry: &DirEntryInfo| {
        let own = if entry.is_dir {
            Some(entry.name.as_str())
        } else {
            program_name(&entry.name)
        };
        own.is_some_and(|own| letters_and_digits(own) == bare)
    };
    let was_added = number.len() > 1
        && number.bytes().all(|b| b.is_ascii_digit())
        && !bare.is_empty()
        && inside.iter().any(has_that_name);
    if was_added { name } else { folder }
}

pub(crate) fn probe<F: FileSystem + ?Sized>(fs: &F, roots: &[PathBuf]) -> Vec<InstalledGame> {
    let mut libraries: Vec<_> = roots
        .iter()
        .flat_map(|root| {
            LIBRARY_DIRS.iter().map(move |(parts, launcher)| {
                let mut library = root.clone();
                library.extend(parts.iter());
                (library, *launcher)
            })
        })
        .collect();

    let mut games = Vec::new();
    while let Some((library, launcher)) = libraries.pop() {
        let Ok(entries) = fs.list_dir(&library) else {
            continue;
        };
        for entry in entries.into_iter().filter(|e| e.is_dir) {
            let lower = entry.name.to_ascii_lowercase();
            if entry.name.starts_with(['.', '$']) || IGNORED_FOLDERS.contains(&lower.as_str()) {
                continue;
            }
            let install_dir = library.join(&entry.name);
            let inside = fs.list_dir(&install_dir).unwrap_or_default();
            if is_a_library(&inside) {
                libraries.push((install_dir.join("Games"), None));
                continue;
            }
            if !holds_a_program(fs, &install_dir) {
                continue;
            }
            let launcher = launcher.or_else(|| launchers::by_mark(&inside));
            let version = if launcher == Some(XBOX) {
                launchers::xbox_version(fs, &install_dir)
            } else {
                title::version(&entry.name).map(str::to_owned)
            };
            games.push(InstalledGame {
                launcher: launcher.map(str::to_owned),
                version,
                ..InstalledGame::new(
                    // From the whole folder name, so the id of a game that is already listed stays the same.
                    name_id("lib", &entry.name, &path_key(&install_dir)),
                    shown_name(&entry.name, &inside),
                    install_dir,
                    GameSource::DriveScan,
                )
            });
        }
    }
    games
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fsys::fake::FakeFs;
    use sul_core::storage::validate_game_id;

    fn root(letter: char) -> PathBuf {
        PathBuf::from(format!("{letter}:\\"))
    }

    /// A path below `D:\Games`.
    fn games(parts: &[&str]) -> PathBuf {
        let mut path = root('D').join("Games");
        path.extend(parts);
        path
    }

    /// What the search finds on D:, by name.
    fn found(fs: &FakeFs) -> Vec<InstalledGame> {
        let mut games = probe(fs, &[root('D')]);
        games.sort_by(|a, b| a.name.cmp(&b.name));
        games
    }

    fn names(games: &[InstalledGame]) -> Vec<&str> {
        games.iter().map(|g| g.name.as_str()).collect()
    }

    #[test]
    fn finds_game_folders_on_every_drive_and_skips_tooling() {
        let (c, d) = (root('C'), root('D'));
        let epic = c.join("Program Files").join("Epic Games");
        let fs = FakeFs::new()
            .file(d.join("Games").join("Foo").join("foo.exe"), "")
            .file(d.join("Games").join("Bar Baz").join("bar.exe"), "")
            .file(d.join("Games").join("setup.exe"), "not a folder")
            .file(d.join("Games").join("$RECYCLE.BIN").join("x.exe"), "")
            .file(epic.join("Fortnite").join("fortnite.exe"), "")
            .file(epic.join("Launcher").join("launcher.exe"), "")
            .dir(c.join("Windows"))
            .dir(c.join("Users"));

        let mut games = probe(&fs, &[c.clone(), d.clone()]);
        games.sort_by(|a, b| a.name.cmp(&b.name));

        assert_eq!(names(&games), ["Bar Baz", "Foo", "Fortnite"]);
        assert_eq!(games[0].install_dir, d.join("Games").join("Bar Baz"));
        assert!(games.iter().all(|g| g.source == GameSource::DriveScan));
        for g in &games {
            validate_game_id(&g.id).unwrap();
        }
    }

    #[test]
    fn a_folder_without_a_program_is_not_a_game() {
        let fs = FakeFs::new()
            .file(games(&["Direct", "Direct.EXE"]), "")
            // An Unreal game that starts without a helper keeps its program this deep, as Fortnite does.
            .file(
                games(&["Deep", "Project", "Binaries", "Win64", "p.exe"]),
                "",
            )
            .file(games(&["Too Deep", "a", "b", "c", "d", "tool.exe"]), "")
            .file(games(&["Songs", "Pack", "track.ogg"]), "")
            .file(games(&["Notes", "exe"]), "a file called exe is no program")
            .dir(games(&["Empty"]));
        assert_eq!(names(&found(&fs)), ["Deep", "Direct"]);
    }

    #[test]
    fn a_folder_that_cannot_be_opened_stays_in_the_list() {
        // SUL could not look, so it does not know. A game must not vanish because of that.
        let fs = FakeFs::new()
            .locked(games(&["Closed"]))
            .locked(games(&["Closed Inside", "Content"]));
        assert_eq!(names(&found(&fs)), ["Closed", "Closed Inside"]);
    }

    #[test]
    fn a_number_added_by_a_launcher_is_not_part_of_the_name() {
        let fs = FakeFs::new()
            .file(games(&["Foo Quest-1234", "Foo Quest", "game.exe"]), "")
            .file(games(&["Foo's Farm-87", "foos_farm.exe"]), "")
            // These numbers belong to the name: nothing inside is called the same without them.
            .file(games(&["Cyberpunk-2077", "bin", "x64", "c.exe"]), "")
            .file(games(&["Football-2024", "Football 2024.exe"]), "")
            .file(games(&["Foo-Deluxe", "Foo", "foo.exe"]), "")
            // One digit is a sequel.
            .file(games(&["Hallways-2", "Hallways", "h.exe"]), "")
            // A name never ends up empty.
            .file(games(&["-99", "_", "x.exe"]), "");
        let found = found(&fs);
        assert_eq!(
            names(&found),
            [
                "-99",
                "Cyberpunk-2077",
                "Foo Quest",
                "Foo's Farm",
                "Foo-Deluxe",
                "Football-2024",
                "Hallways-2"
            ]
        );

        // The id still comes from the whole folder name: a changed id would lose the ticks of a game that is already listed.
        let quest = &found[2];
        let folder = games(&["Foo Quest-1234"]);
        assert_eq!(quest.install_dir, folder);
        assert_eq!(
            quest.id,
            name_id("lib", "Foo Quest-1234", &path_key(&folder))
        );
    }

    #[test]
    fn a_folder_with_its_own_games_folder_is_searched_not_listed() {
        let fs = FakeFs::new()
            .file(games(&["Other Launcher", "Games", "Foo", "foo.exe"]), "")
            .dir(games(&["Other Launcher", "Downloads"]))
            // A game can have a folder called "games" too. It has its program beside it.
            .file(games(&["Party Pack", "pack.exe"]), "")
            .file(games(&["Party Pack", "games", "quiz", "quiz.exe"]), "");
        let found = found(&fs);
        assert_eq!(names(&found), ["Foo", "Party Pack"]);
        assert_eq!(
            found[0].install_dir,
            games(&["Other Launcher", "Games", "Foo"])
        );
    }

    /// The names of the games, each with its launcher.
    fn launchers(games: &[InstalledGame]) -> Vec<(&str, Option<&str>)> {
        let games = games.iter();
        games
            .map(|g| (g.name.as_str(), g.launcher.as_deref()))
            .collect()
    }

    #[test]
    fn a_folder_that_a_launcher_uses_names_it() {
        let x86 = "Program Files (x86)";
        let ubisoft = ["Ubisoft", "Ubisoft Game Launcher", "games"];
        for (library, launcher) in [
            (&["Games"][..], None),
            (&["Amazon Games", "Library"], Some("Amazon Games")),
            (&["GOG Games"], Some("GOG")),
            (&[x86, "GOG Galaxy", "Games"], Some("GOG")),
            (&["Epic Games"], Some("Epic Games")),
            (&["Program Files", "Epic Games"], Some("Epic Games")),
            (&["XboxGames"], Some("Xbox")),
            (&["Program Files", "EA Games"], Some("EA")),
            (&[x86, "EA Games"], Some("EA")),
            (&[x86, "Origin Games"], Some("EA")),
            (
                &["Program Files", ubisoft[0], ubisoft[1], ubisoft[2]],
                Some("Ubisoft"),
            ),
            (&[x86, ubisoft[0], ubisoft[1], ubisoft[2]], Some("Ubisoft")),
        ] {
            let mut program = root('D');
            program.extend(library);
            program.extend(["Foo", "foo.exe"]);
            let found = found(&FakeFs::new().file(program, ""));
            assert_eq!(launchers(&found), [("Foo", launcher)], "{library:?}");
        }
    }

    #[test]
    fn a_launcher_in_the_folder_of_another_one_keeps_its_games() {
        let mut program = root('D');
        program.extend(["Epic Games", "Other Launcher", "Games", "Foo", "foo.exe"]);
        let found = found(&FakeFs::new().file(program, ""));
        assert_eq!(launchers(&found), [("Foo", None)]);
    }

    #[test]
    fn elsewhere_the_mark_in_a_games_folder_names_its_launcher() {
        let fs = FakeFs::new()
            .file(games(&["Bar", "bar.exe"]), "")
            .file(games(&["Bar", ".egstore", "1.manifest"]), "")
            .file(games(&["Foo", "foo.exe"]), "")
            // A mark deeper inside belongs to something else.
            .file(games(&["Zoo", "zoo.exe"]), "")
            .file(games(&["Zoo", "other", ".build.info"]), "");
        assert_eq!(
            launchers(&found(&fs)),
            [("Bar", Some("Epic Games")), ("Foo", None), ("Zoo", None)]
        );
    }

    #[test]
    fn the_version_stands_in_the_name_of_the_folder_or_in_the_file_of_an_xbox_game() {
        let xbox = |name: &str| root('D').join("XboxGames").join(name).join("Content");
        let config =
            |version: &str| format!(r#"<Game><Identity Name="Foo" Version="{version}"/></Game>"#);
        let fs = FakeFs::new()
            .file(games(&["Bar v1.2", "bar.exe"]), "")
            .file(games(&["Cyberpunk-2077", "c.exe"]), "")
            .file(xbox("Quest").join("quest.exe"), "")
            .file(
                xbox("Quest").join("MicrosoftGame.config"),
                &config("1.4.0.0"),
            )
            .file(xbox("Zoo").join("zoo.exe"), "")
            // Not from the Xbox app: whoever copied the game may have changed it.
            .file(games(&["Copy", "copy.exe"]), "")
            .file(
                games(&["Copy", "Content", "MicrosoftGame.config"]),
                &config("9.9.0.0"),
            );
        let games = found(&fs);
        let versions: Vec<_> = games
            .iter()
            .map(|g| (g.name.as_str(), g.version.as_deref()))
            .collect();
        assert_eq!(
            versions,
            [
                ("Bar v1.2", Some("1.2")),
                ("Copy", None),
                ("Cyberpunk-2077", None),
                ("Quest", Some("1.4.0.0")),
                ("Zoo", None)
            ]
        );
    }

    #[test]
    fn missing_libraries_and_roots_are_fine() {
        assert!(probe(&FakeFs::new(), &[root('Z')]).is_empty());
        assert!(probe(&FakeFs::new(), &[]).is_empty());
    }

    #[test]
    fn static_drives_returns_its_roots() {
        let drives = StaticDrives(vec![root('D')]);
        assert_eq!(drives.fixed_drive_roots(), [root('D')]);
    }
}
