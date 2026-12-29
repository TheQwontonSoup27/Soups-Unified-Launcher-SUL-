//! Which program starts a game that no store starts.
//!
//! A person who opens the game's folder sees which of the programs in it is the game. SUL goes by their names and places. When
//! these leave a doubt, the owner picks once, and the choice is remembered.

use std::path::{Path, PathBuf};

use super::search::{is_an_installer, is_passed_by};
use super::title::title;
use super::{letters_and_digits, program_name};
use crate::fsys::FileSystem;

/// How many folders below the game's own its program can lie, as in `Bin\x64`.
const DEPTH: usize = 4;

/// The most programs that are offered.
const MOST: usize = 30;

/// The most folders of a game that are looked into. A drive that has to move its head needs seconds for a few hundred.
const MOST_FOLDERS: usize = 300;

/// What stands in the names of programs, and of folders with programs, that only help a game.
const HELPERS: [&str; 25] = [
    "7z",
    "chromedriver",
    "cleanup",
    "config",
    "console",
    "crash",
    "directx",
    "dotnet",
    "elevate",
    "ffmpeg",
    "helper",
    "oalinst",
    "patch",
    "prereq",
    "python",
    "redist",
    "report",
    "server",
    "settings",
    "sndrpt",
    "subprocess",
    "tool",
    "touchup",
    "update",
    "zsync",
];

struct Found {
    path: String,
    depth: usize,
    /// It is called like the game.
    is_named: bool,
    is_a_helper: bool,
    /// The same program is there for a better processor.
    is_a_lesser_twin: bool,
    /// The path without what says for which processor the program is.
    bare: String,
    bits: Bits,
}

impl Found {
    fn may_be_the_game(&self) -> bool {
        !self.is_a_helper && !self.is_a_lesser_twin
    }
}

/// For which processor a program is, by its name. The better one comes first.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Bits {
    SixtyFour,
    Unsaid,
    ThirtyTwo,
}

/// The program that starts the game called `name` in `dir`, as a path below that folder, if there is no doubt.
///
/// The first folders with a program that may be the game decide: it is the one called like the game, or else the only one. So
/// for most games SUL looks into one folder, which matters on a slow drive.
pub fn program<F: FileSystem + ?Sized>(fs: &F, dir: &Path, name: &str) -> Option<String> {
    let mut found = Levels::new(fs, dir, name)
        .map(|level| level.into_iter().filter(Found::may_be_the_game).collect())
        .find(|level: &Vec<Found>| !level.is_empty())?;
    if found.iter().any(|p| p.is_named) {
        found.retain(|p| p.is_named);
    }
    match found.len() {
        1 => found.pop().map(|p| p.path),
        _ => None,
    }
}

/// All programs in the folder of the game, the likeliest first.
pub fn programs<F: FileSystem + ?Sized>(fs: &F, dir: &Path, name: &str) -> Vec<String> {
    let mut found: Vec<Found> = Levels::new(fs, dir, name).flatten().collect();
    found.sort_by_cached_key(|p| {
        (
            p.is_a_helper,
            p.is_a_lesser_twin,
            !p.is_named,
            p.depth,
            p.path.to_lowercase(),
        )
    });
    found.truncate(MOST);
    found.into_iter().map(|p| p.path).collect()
}

/// Whether a program in the folder of the game, given as a path below it, only helps the game.
pub(crate) fn only_helps(dir: &Path, name: &str, program: &str) -> bool {
    program_name(program).is_some_and(|stem| found(stem, program, 0, &names(dir, name)).is_a_helper)
}

/// What a game is called, in the library and by its folder, without its version.
fn names(dir: &Path, name: &str) -> [String; 2] {
    let folder = dir.to_string_lossy();
    let folder = folder.rsplit(['\\', '/']).next().unwrap_or_default();
    [name, folder].map(|name| letters_and_digits(&title(name)))
}

/// The programs in the folder of a game, then those one folder further down, and so on.
struct Levels<'a, F: ?Sized> {
    fs: &'a F,
    names: [String; 2],
    depth: usize,
    /// The folders of the next level, and how their paths begin below the game's own.
    folders: Vec<(PathBuf, String)>,
    /// How many more folders may be looked into.
    left: usize,
}

impl<'a, F: FileSystem + ?Sized> Levels<'a, F> {
    fn new(fs: &'a F, dir: &Path, name: &str) -> Self {
        Self {
            fs,
            names: names(dir, name),
            depth: 0,
            folders: vec![(dir.to_path_buf(), String::new())],
            left: MOST_FOLDERS,
        }
    }
}

impl<F: FileSystem + ?Sized> Iterator for Levels<'_, F> {
    type Item = Vec<Found>;

    fn next(&mut self) -> Option<Vec<Found>> {
        let mut folders = std::mem::take(&mut self.folders);
        folders.truncate(self.left);
        if folders.is_empty() || self.depth > DEPTH {
            return None;
        }
        self.left -= folders.len();
        let mut level = Vec::new();
        for (folder, below) in folders {
            for entry in self.fs.list_dir(&folder).unwrap_or_default() {
                let path = format!("{below}{}", entry.name);
                if !entry.is_dir {
                    let program = program_name(&path);
                    level.extend(program.map(|stem| found(stem, &path, self.depth, &self.names)));
                } else if !is_passed_by(&entry.name) {
                    self.folders.push((folder.join(&entry.name), path + "/"));
                }
            }
        }
        self.depth += 1;
        for n in 0..level.len() {
            let (bare, bits) = (&level[n].bare, level[n].bits);
            level[n].is_a_lesser_twin = level.iter().any(|o| o.bare == *bare && o.bits < bits);
        }
        Some(level)
    }
}

fn found(stem: &str, path: &str, depth: usize, names: &[String; 2]) -> Found {
    let mut parts: Vec<&str> = stem.split('/').collect();
    let (bare, bits): (Vec<String>, Vec<Bits>) =
        parts.iter().map(|part| without_bits(part)).unzip();
    let own = parts.pop().unwrap_or_default();
    let is_named = [own, bare.last().map_or(own, String::as_str)]
        .iter()
        .any(|own| names.contains(&letters_and_digits(&title(own))));
    Found {
        path: path.to_owned(),
        depth,
        is_named,
        is_a_helper: !is_named
            && (is_an_installer(own) || helps(own) || parts.iter().any(|f| helps(f))),
        is_a_lesser_twin: false,
        bare: bare.join("/"),
        bits: bits
            .into_iter()
            .find(|b| *b != Bits::Unsaid)
            .unwrap_or(Bits::Unsaid),
    }
}

fn helps(name: &str) -> bool {
    let name = name.to_lowercase();
    HELPERS.iter().any(|word| name.contains(word))
}

/// A name without what says for which processor the program is: `Some_x64`, `Some (x86)`, `bin64`.
fn without_bits(name: &str) -> (String, Bits) {
    let mut bits = Bits::Unsaid;
    let mut words = Vec::new();
    for word in name.to_lowercase().split([' ', '_', '-', '.', '(', ')']) {
        match word {
            "" => {}
            // The last one counts: "x86_64" is for 64 bits.
            "64" | "x64" | "win64" | "64bit" | "amd64" => bits = Bits::SixtyFour,
            "32" | "x32" | "x86" | "win32" | "32bit" | "i686" => bits = Bits::ThirtyTwo,
            _ => words.push(word.to_owned()),
        }
    }
    if bits == Bits::Unsaid
        && let Some(last) = words.last_mut()
    {
        for (mark, says) in [("64", Bits::SixtyFour), ("32", Bits::ThirtyTwo)] {
            if let Some(rest) = last.strip_suffix(mark)
                && rest.ends_with(char::is_alphabetic)
            {
                bits = says;
                *last = rest.to_owned();
                break;
            }
        }
    }
    (words.join(" "), bits)
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;
    use std::io;

    use super::*;
    use crate::fsys::DirEntryInfo;
    use crate::fsys::fake::FakeFs;

    /// A folder on a drive that counts how often it is asked for the contents of one.
    struct Drive {
        files: FakeFs,
        asked: Cell<usize>,
    }

    impl FileSystem for Drive {
        fn is_dir(&self, path: &Path) -> bool {
            self.files.is_dir(path)
        }

        fn is_file(&self, path: &Path) -> bool {
            self.files.is_file(path)
        }

        fn read_to_string(&self, path: &Path) -> io::Result<String> {
            self.files.read_to_string(path)
        }

        fn list_dir(&self, path: &Path) -> io::Result<Vec<DirEntryInfo>> {
            self.asked.set(self.asked.get() + 1);
            self.files.list_dir(path)
        }
    }

    /// The game "Some Game" in `D:\Games\SomeGame-1.0-pc` with these files, written with `/`.
    struct Game {
        drive: Drive,
        dir: PathBuf,
    }

    impl Game {
        fn with<T: AsRef<str>>(files: &[T]) -> Self {
            let dir = PathBuf::from(r"D:\Games").join("SomeGame-1.0-pc");
            let files = files.iter().fold(FakeFs::new().dir(&dir), |fs, file| {
                let mut path = dir.clone();
                path.extend(file.as_ref().split('/'));
                fs.file(path, "")
            });
            let asked = Cell::new(0);
            Self {
                drive: Drive { files, asked },
                dir,
            }
        }

        fn program(&self) -> Option<String> {
            program(&self.drive, &self.dir, "Some Game")
        }

        fn programs(&self) -> Vec<String> {
            programs(&self.drive, &self.dir, "Some Game")
        }
    }

    #[track_caller]
    fn clear(files: &[&str], program: &str) {
        assert_eq!(
            Game::with(files).program().as_deref(),
            Some(program),
            "{files:?}"
        );
    }

    #[track_caller]
    fn unclear(files: &[&str], likeliest: &str) {
        let game = Game::with(files);
        assert_eq!(game.program(), None, "{files:?}");
        assert_eq!(game.programs()[0], likeliest, "{files:?}");
    }

    #[test]
    fn the_only_program_starts_the_game() {
        clear(&["whatever.exe", "data.pak"], "whatever.exe");
        clear(
            &["bin/x64/whatever.exe", "data.pak"],
            "bin/x64/whatever.exe",
        );
        for nothing in [&["readme.txt"][..], &[]] {
            let game = Game::with(nothing);
            assert_eq!((game.program(), game.programs()), (None, vec![]));
        }
    }

    #[test]
    fn a_program_called_like_the_game_starts_it() {
        clear(&["Editor.exe", "SomeGame.exe", "Tool.exe"], "SomeGame.exe");
        clear(&["Editor.exe", "some_game.EXE"], "some_game.EXE");
        clear(&["Editor.exe", "SomeGame-1.0.exe"], "SomeGame-1.0.exe");
    }

    #[test]
    fn a_game_is_called_as_in_the_library_or_like_its_folder() {
        let called = |name, folder| {
            let dir = PathBuf::from(r"D:\Games").join(folder);
            let fs = FakeFs::new()
                .file(dir.join("Editor.exe"), "")
                .file(dir.join("SomeGame.exe"), "");
            program(&fs, &dir, name)
        };
        let some_game = Some("SomeGame.exe".to_owned());
        assert_eq!(called("Some Game", "Folder 7"), some_game);
        assert_eq!(called("Some Game version 1.0.3", "Folder 7"), some_game);
        assert_eq!(called("Quite Another Name", "Some_Game_v0.5"), some_game);
        assert_eq!(called("Quite Another Name", "Folder 7"), None);
    }

    #[test]
    fn the_first_folders_with_a_program_decide() {
        clear(
            &[
                "SomeGame.exe",
                "SomeGame/Binaries/Win64/SomeGame-Win64-Shipping.exe",
                "Engine/Binaries/Win64/CrashReportClient.exe",
            ],
            "SomeGame.exe",
        );
        // What a person would open who sees only one.
        clear(&["starter.exe", "bin/SomeGame.exe"], "starter.exe");
        clear(&["setup.exe", "bin/other.exe"], "bin/other.exe");
        unclear(
            &["a/one.exe", "b/two.exe", "b/c/SomeGame.exe"],
            "b/c/SomeGame.exe",
        );
    }

    #[test]
    fn it_looks_into_no_folder_that_it_does_not_need() {
        for (files, looked) in [
            (&["SomeGame.exe", "bin/x.exe", "data/a/b.pak"][..], 1),
            (&["one.exe", "two.exe", "data/a/b.pak"], 1),
            (&["bin/SomeGame.exe", "bin/x/y.dll", "data/a/b.pak"], 3),
        ] {
            let game = Game::with(files);
            game.program();
            assert_eq!(game.drive.asked.get(), looked, "{files:?}");
        }
    }

    #[test]
    fn programs_that_help_the_game_are_not_the_game() {
        for helper in [
            "unins000.exe",
            "setup.exe",
            "Some Setup.exe",
            "vc_redist.x64.exe",
            "UnityCrashHandler64.exe",
            "CrashSender1403.exe",
            "crashpad_handler.exe",
            "notification_helper.exe",
            "UnrealCEFSubProcess.exe",
            "python.exe",
            "zsync.exe",
            "dxwebsetup.exe",
            "config.exe",
            "Settings.exe",
        ] {
            clear(&[helper, "whatever.exe"], "whatever.exe");
        }
        // Tools in folders of their own, however many.
        clear(
            &[
                "game/some.exe",
                "_CommonRedist/a.exe",
                "redist/b.exe",
                "lib/py3-windows-x86_64/c.exe",
                ".tools/d.exe",
            ],
            "game/some.exe",
        );
    }

    #[test]
    fn a_helper_is_offered_when_there_is_nothing_else_but_never_just_started() {
        unclear(&["setup.exe"], "setup.exe");
        // A game may have such a name.
        let dir = PathBuf::from(r"D:\Games").join("Crash Test");
        let fs = FakeFs::new()
            .file(dir.join("Crash Test.exe"), "")
            .file(dir.join("other.exe"), "");
        assert_eq!(
            program(&fs, &dir, "Crash Test").as_deref(),
            Some("Crash Test.exe")
        );
    }

    #[test]
    fn a_helper_is_known_by_its_path_alone() {
        let dir = PathBuf::from(r"D:\Games").join("Crash Test");
        for (program, helps) in [
            ("bin/x64/whatever.exe", false),
            ("UnityCrashHandler64.exe", true),
            ("redist/whatever.exe", true),
            ("crash test.exe", false),
            ("crashtest_x64.EXE", false),
        ] {
            assert_eq!(only_helps(&dir, "Crash Test", program), helps, "{program}");
        }
    }

    #[test]
    fn of_programs_that_differ_in_their_bits_the_64_bit_one_is_taken() {
        for (files, program) in [
            (["whatever-32.exe", "whatever.exe"], "whatever.exe"),
            (["whatever.exe", "whatever_x64.exe"], "whatever_x64.exe"),
            (["whatever.exe", "whatever64.exe"], "whatever64.exe"),
            (["whatever (x86).exe", "whatever.exe"], "whatever.exe"),
            (
                ["whatever_x86_64.exe", "whatever.exe"],
                "whatever_x86_64.exe",
            ),
            (
                ["bin/x64/whatever.exe", "bin/x86/whatever.exe"],
                "bin/x64/whatever.exe",
            ),
            (
                ["Win32/whatever.exe", "Win64/whatever.exe"],
                "Win64/whatever.exe",
            ),
            (
                ["bin/whatever.exe", "bin64/whatever.exe"],
                "bin64/whatever.exe",
            ),
        ] {
            clear(&files, program);
        }
        // A number that is part of the name.
        unclear(&["Area 32.exe", "Level 64.exe"], "Area 32.exe");
        unclear(&["Year1932.exe", "Year1964.exe"], "Year1932.exe");
    }

    #[test]
    fn the_owner_decides_when_names_and_places_do_not_agree() {
        unclear(&["one.exe", "two.exe"], "one.exe");
        unclear(&["a/SomeGame.exe", "b/SomeGame.exe"], "a/SomeGame.exe");
    }

    #[test]
    fn every_program_is_offered_the_likeliest_first() {
        let game = Game::with(&[
            "setup.exe",
            "two.exe",
            "one.exe",
            "bin/deep.exe",
            "bin/SomeGame.exe",
            "one-32.exe",
        ]);
        assert_eq!(
            game.programs(),
            [
                "bin/SomeGame.exe",
                "one.exe",
                "two.exe",
                "bin/deep.exe",
                "one-32.exe",
                "setup.exe"
            ]
        );
    }

    #[test]
    fn the_search_has_its_limits() {
        // Four folders down.
        clear(&["1/2/3/4/x.exe"], "1/2/3/4/x.exe");
        let deep = Game::with(&["1/2/3/4/5/x.exe"]);
        assert_eq!((deep.program(), deep.programs()), (None, vec![]));

        let many: Vec<String> = (0..40).map(|n| format!("{n:02}.exe")).collect();
        assert_eq!(Game::with(&many).programs().len(), 30);

        let wide: Vec<String> = (0..400).map(|n| format!("{n}/data.pak")).collect();
        let wide = Game::with(&wide);
        assert_eq!(wide.programs(), [""; 0]);
        assert_eq!(wide.drive.asked.get(), 300);
    }
}
