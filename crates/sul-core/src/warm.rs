//! Reading a folder's files before they are needed, so the system still has them in memory when a game asks for them.
//!
//! Windows keeps what was read from a drive in memory that no program is using, and gives that memory up the moment a program
//! needs it. A game whose files are there does not wait for the drive, which for a hard disk is most of its loading time. This
//! only reads: files are opened the way a backup opens them, so nothing is changed, locked or hidden from anyone.
//!
//! * [`room`] says how much may be read, so the games and everything else keep memory of their own.
//! * [`files`] lists what a folder has to read.
//! * [`plan`] picks from the files of one game or several: small ones first, and an equal share of the room for every game.
//! * [`read`] reads them, says how far it is, and stops when told.
//! * [`speed`] reads some of them again: the proof that they now come from memory.

use std::fs::{self, File, Metadata};
use std::io::{ErrorKind, Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Instant;

use crate::Result;
use crate::error::io;

/// How much is read in one go, and so how soon a stop is noticed: the slowest hard disk needs about a hundredth of a second.
const BLOCK: usize = 1024 * 1024;

/// Files up to this size are read first.
const SMALL: u64 = 8 * 1024 * 1024;

/// The computer's memory in bytes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Memory {
    pub total: u64,
    /// What a program could still get, with the files the system merely remembers counted as free.
    pub free: u64,
}

/// How much of the free memory may be filled: everything except a quarter of all memory.
pub fn room(memory: Memory) -> u64 {
    memory.free.saturating_sub(memory.total / 4)
}

/// One file to read.
#[derive(Debug)]
struct Planned {
    /// Which game it belongs to.
    game: usize,
    path: PathBuf,
    size: u64,
    /// How much of it was read so far.
    read: AtomicU64,
}

/// How much of one game is read.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Part {
    /// How much was read so far.
    pub read: u64,
    /// How much reading it is.
    pub total: u64,
    /// How much of the game does not fit into the room there is.
    pub left_out: u64,
}

/// What to read, in this order, and how far that is.
#[derive(Debug)]
pub struct Plan {
    files: Vec<Planned>,
    /// How much of each game does not fit into the room there is.
    left_out: Vec<u64>,
}

impl Plan {
    pub fn files(&self) -> impl Iterator<Item = &Path> {
        self.files.iter().map(|file| file.path.as_path())
    }

    /// Every game on its own, in the order they were given.
    pub fn games(&self) -> Vec<Part> {
        let unread = |&left_out| Part {
            left_out,
            ..Part::default()
        };
        let mut games: Vec<_> = self.left_out.iter().map(unread).collect();
        for file in &self.files {
            let game = &mut games[file.game];
            game.read += file.read.load(Ordering::Relaxed);
            game.total += file.size;
        }
        games
    }

    /// All games together.
    pub fn all(&self) -> Part {
        let add = |a: Part, b: Part| Part {
            read: a.read + b.read,
            total: a.total + b.total,
            left_out: a.left_out + b.left_out,
        };
        self.games().into_iter().fold(Part::default(), add)
    }

    /// About `bytes` of what was read, in pieces of at most one block from all over it: which file, where in it, how much.
    fn sample(&self, bytes: u64) -> Vec<(&Path, u64, u64)> {
        let block = BLOCK as u64;
        // As if all files were one long one, in which a piece begins every so many bytes.
        let every = (self.all().read / (bytes / block).max(1)).max(block);
        let mut pieces = Vec::new();
        let mut before = 0;
        for file in &self.files {
            let read = file.read.load(Ordering::Relaxed);
            let mut at = 0;
            while at < read {
                let into = (before + at) % every;
                if into < block {
                    let size = (block - into).min(read - at);
                    pieces.push((file.path.as_path(), at, size));
                    at += size;
                } else {
                    at += every - into;
                }
            }
            before += read;
        }
        pieces
    }
}

/// The files under `root` that are worth reading, with their sizes. Links are not followed, and a file that is only a name for
/// something in a cloud is left alone, because reading it would download it. `go_on` is asked before every folder; what was
/// found so far is the answer when it says no.
pub fn files(root: &Path, mut go_on: impl FnMut() -> bool) -> Result<Vec<(PathBuf, u64)>> {
    let mut found = Vec::new();
    let mut folders = vec![fs::read_dir(root).map_err(io(root))?];
    while let Some(folder) = folders.pop()
        && go_on()
    {
        for entry in folder.flatten() {
            let Ok(about) = entry.metadata() else {
                continue;
            };
            if about.is_dir() {
                folders.extend(fs::read_dir(entry.path()));
            } else if about.is_file() && about.len() > 0 && !in_a_cloud(&about) {
                found.push((entry.path(), about.len()));
            }
        }
    }
    Ok(found)
}

/// Pick from the files of every game what fits into `room`. The small files of all games come first, then the big ones; within
/// a game each kind goes folder by folder, because an installer usually wrote them to the drive in that order.
///
/// The next file is always one of the game that has the least so far. So the games share the room alike, and what a small game
/// does not need goes to the others.
pub fn plan(mut games: Vec<Vec<(PathBuf, u64)>>, room: u64) -> Plan {
    let mut files = Vec::new();
    let mut left = room;
    let mut taken = vec![0; games.len()];
    let mut left_out = vec![0; games.len()];
    // The next file of a game is the last one in its list, where it is easy to take away.
    for game in &mut games {
        game.sort_unstable_by(|(a, a_size), (b, b_size)| {
            (*b_size > SMALL, b).cmp(&(*a_size > SMALL, a))
        });
    }
    let next = |games: &[Vec<(PathBuf, u64)>], taken: &[u64]| {
        let waiting = games.iter().enumerate().filter_map(|(game, files)| {
            let (_, size) = files.last()?;
            Some((*size > SMALL, taken[game], game))
        });
        waiting.min().map(|(_, _, game)| game)
    };
    while let Some(game) = next(&games, &taken)
        && let Some((path, size)) = games[game].pop()
    {
        if size > left {
            left_out[game] += size;
            continue;
        }
        left -= size;
        taken[game] += size;
        files.push(Planned {
            game,
            path,
            size,
            read: AtomicU64::new(0),
        });
    }
    // One game after the other, so that a hard disk goes back and forth less.
    files.sort_by_key(|file| (file.size > SMALL, file.game));
    Plan { files, left_out }
}

#[cfg(windows)]
fn in_a_cloud(about: &Metadata) -> bool {
    use std::os::windows::fs::MetadataExt;
    /// `FILE_ATTRIBUTE_OFFLINE`, `FILE_ATTRIBUTE_RECALL_ON_OPEN`, `FILE_ATTRIBUTE_RECALL_ON_DATA_ACCESS`.
    const NOT_HERE: u32 = 0x1000 | 0x0004_0000 | 0x0040_0000;
    about.file_attributes() & NOT_HERE != 0
}

#[cfg(not(windows))]
fn in_a_cloud(_about: &Metadata) -> bool {
    false
}

/// Read everything in the plan and forget it again: the system remembers it. The plan counts what was read. `go_on` is asked
/// before every block; the reading ends as soon as it says no. The answer is how many files could not be read, or not to their end.
pub fn read(plan: &Plan, mut go_on: impl FnMut() -> bool) -> usize {
    let mut space = vec![0u8; BLOCK];
    let mut skipped = 0;
    for planned in &plan.files {
        let Ok(mut file) = File::open(&planned.path) else {
            skipped += 1;
            continue;
        };
        windows_only::give_way(&file);
        let mut left = planned.size;
        while left > 0 {
            if !go_on() {
                return skipped;
            }
            let block = usize::try_from(left).map_or(BLOCK, |left| left.min(BLOCK));
            match file.read(&mut space[..block]) {
                Ok(0) => break,
                Ok(n) => {
                    left -= n as u64;
                    planned.read.fetch_add(n as u64, Ordering::Relaxed);
                }
                Err(e) if e.kind() == ErrorKind::Interrupted => {}
                Err(_) => {
                    skipped += 1;
                    break;
                }
            }
        }
    }
    skipped
}

/// Read about `sample` bytes of what was read once more and say how many bytes a second that gave. `None` when nothing was read.
pub fn speed(plan: &Plan, sample: u64) -> Option<u64> {
    let pieces = plan.sample(sample);
    let mut space = vec![0u8; BLOCK];
    let mut bytes = 0;
    let start = Instant::now();
    for (path, from, size) in pieces {
        let Ok(mut file) = File::open(path) else {
            continue;
        };
        if file.seek(SeekFrom::Start(from)).is_err() {
            continue;
        }
        let mut piece = file.take(size);
        while let Ok(n) = piece.read(&mut space)
            && n > 0
        {
            bytes += n as u64;
        }
    }
    let nanos = start.elapsed().as_nanos().max(1);
    (bytes > 0).then(|| (u128::from(bytes) * 1_000_000_000 / nanos) as u64)
}

/// How much memory the computer has and how much of it is free. `None` when the system does not say.
pub fn memory() -> Option<Memory> {
    windows_only::memory()
}

#[cfg(windows)]
mod windows_only {
    use std::fs::File;
    use std::os::windows::io::AsRawHandle;

    use super::Memory;

    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GlobalMemoryStatusEx(status: *mut Status) -> i32;
        fn SetFileInformationByHandle(
            file: *mut core::ffi::c_void,
            class: i32,
            information: *const Hint,
            size: u32,
        ) -> i32;
    }

    /// `MEMORYSTATUSEX`.
    #[repr(C)]
    #[derive(Default)]
    struct Status {
        length: u32,
        load: u32,
        total: u64,
        free: u64,
        more: [u64; 5],
    }

    /// `FILE_IO_PRIORITY_HINT_INFO`, which Windows wants to start at a multiple of eight.
    #[repr(C, align(8))]
    struct Hint {
        priority: i32,
    }

    /// `FileIoPriorityHintInfo`.
    const PRIORITY: i32 = 12;
    /// `IoPriorityHintLow`: behind every program that reads normally. Not the lowest one, which waits for an idle drive.
    const LOW: i32 = 1;

    /// Let every other program's reading go before the reading of `file`. A drive that cannot do that ignores it.
    pub fn give_way(file: &File) -> bool {
        let hint = Hint { priority: LOW };
        // SAFETY: the handle is open for the whole call; `hint` has the layout and alignment Windows documents for this class,
        // is valid for the four bytes named and outlives the call.
        unsafe { SetFileInformationByHandle(file.as_raw_handle().cast(), PRIORITY, &hint, 4) != 0 }
    }

    pub fn memory() -> Option<Memory> {
        let mut status = Status {
            length: size_of::<Status>() as u32,
            ..Status::default()
        };
        // SAFETY: `status` has the documented layout, is writable, and says its own size in its first field.
        let ok = unsafe { GlobalMemoryStatusEx(&mut status) };
        (ok != 0).then_some(Memory {
            total: status.total,
            free: status.free,
        })
    }

    #[cfg(test)]
    mod tests {
        #[test]
        fn windows_takes_the_low_priority() {
            let file = tempfile::tempfile().unwrap();
            assert!(
                super::give_way(&file),
                "{}",
                std::io::Error::last_os_error()
            );
        }
    }
}

/// SUL is a Windows program. Elsewhere (the tests, the cloud) the memory is read from Linux and the priority is left alone.
#[cfg(not(windows))]
mod windows_only {
    use super::Memory;

    pub fn give_way(_file: &std::fs::File) -> bool {
        false
    }

    pub fn memory() -> Option<Memory> {
        let text = std::fs::read_to_string("/proc/meminfo").ok()?;
        let bytes = |name: &str| {
            let line = text.lines().find_map(|l| l.strip_prefix(name))?;
            let kilobytes: u64 = line.split_whitespace().next()?.parse().ok()?;
            Some(kilobytes * 1024)
        };
        Some(Memory {
            total: bytes("MemTotal:")?,
            free: bytes("MemAvailable:")?,
        })
    }
}

#[cfg(test)]
mod tests {
    use std::fs::{self, File};
    use std::path::{Path, PathBuf};

    use super::*;

    const GB: u64 = 1 << 30;

    fn write(root: &Path, name: &str, size: usize) -> PathBuf {
        let path = root.join(name);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, vec![7u8; size]).unwrap();
        path
    }

    /// A file that says it is `size` big and takes no room on the drive.
    fn big(root: &Path, name: &str, size: u64) -> PathBuf {
        let path = write(root, name, 0);
        File::options()
            .write(true)
            .open(&path)
            .unwrap()
            .set_len(size)
            .unwrap();
        path
    }

    /// The plan for the one game in `root`.
    fn plan_of(root: &Path, room: u64) -> Plan {
        plan(vec![files(root, || true).unwrap()], room)
    }

    /// A game that is only a list of names and sizes: enough to pick from.
    fn made_up<const N: usize>(files: [(&str, u64); N]) -> Vec<(PathBuf, u64)> {
        files.map(|(name, size)| (name.into(), size)).to_vec()
    }

    fn names(plan: &Plan, root: &Path) -> Vec<String> {
        plan.files()
            .map(|path| {
                let name = path.strip_prefix(root).unwrap();
                name.to_string_lossy().replace('\\', "/")
            })
            .collect()
    }

    /// What is read of each game and what is left out.
    fn shares(plan: &Plan) -> Vec<(u64, u64)> {
        let games = plan.games();
        games.iter().map(|g| (g.total, g.left_out)).collect()
    }

    #[test]
    fn a_quarter_of_the_memory_stays_free() {
        let memory = |total, free| Memory {
            total: total * GB,
            free: free * GB,
        };
        assert_eq!(room(memory(64, 46)), 30 * GB);
        assert_eq!(room(memory(16, 10)), 6 * GB);
        assert_eq!(room(memory(16, 4)), 0);
        assert_eq!(room(memory(16, 1)), 0, "never below nothing");
    }

    #[test]
    fn this_computer_says_how_much_memory_it_has() {
        let memory = memory().expect("Windows and Linux both say it");
        assert!(memory.total > GB / 2 && memory.free <= memory.total);
    }

    #[test]
    fn small_files_come_first_folder_by_folder_and_then_the_big_ones() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        big(root, "a/archive.pak", SMALL + 1);
        write(root, "b/2.txt", 5);
        write(root, "b/1.txt", 900);
        write(root, "a/z.txt", 10);
        big(root, "b/edge.bin", SMALL);
        let plan = plan_of(root, GB);
        assert_eq!(
            names(&plan, root),
            [
                "a/z.txt",
                "b/1.txt",
                "b/2.txt",
                "b/edge.bin",
                "a/archive.pak"
            ]
        );
        assert_eq!(shares(&plan), [(SMALL * 2 + 916, 0)]);
    }

    #[test]
    fn what_does_not_fit_is_left_out_and_counted() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        write(root, "a.txt", 60);
        write(root, "b.txt", 50);
        write(root, "c.txt", 30);
        let some = plan_of(root, 90);
        assert_eq!(names(&some, root), ["a.txt", "c.txt"]);
        assert_eq!(shares(&some), [(90, 50)]);

        let none = plan_of(root, 0);
        assert_eq!(none.files().count(), 0);
        assert_eq!(shares(&none), [(0, 140)]);
    }

    /// Whichever of the games is started, its small files are the wait that a hard disk makes longest.
    #[test]
    fn the_small_files_of_every_game_come_before_any_big_one() {
        let big = SMALL + 1;
        let games = [
            made_up([("a/big", big), ("a/1", 6)]),
            made_up([("b/2", 5), ("b/big", big), ("b/1", 7)]),
        ];
        let order = |room| names(&plan(games.to_vec(), room), Path::new(""));
        assert_eq!(order(GB), ["a/1", "b/1", "b/2", "a/big", "b/big"]);
        assert_eq!(
            order(big + 13),
            ["a/1", "b/1", "b/2"],
            "a big one never takes the room that a small one needs"
        );
    }

    #[test]
    fn games_share_the_room_alike() {
        let four = |name: &str| (1..5).map(|i| (format!("{name}/{i}").into(), 10)).collect();
        let plan = plan(vec![four("a"), four("b"), four("c")], 60);
        assert_eq!(shares(&plan), [(20, 20); 3]);
        assert_eq!(
            names(&plan, Path::new("")),
            ["a/1", "a/2", "b/1", "b/2", "c/1", "c/2"],
            "one game after the other, so the drive goes back and forth less"
        );
    }

    #[test]
    fn what_a_small_game_does_not_need_goes_to_the_others() {
        let games = vec![
            made_up([("a/1", 40), ("a/2", 40), ("a/3", 40)]),
            made_up([("b/1", 10)]),
            made_up([]),
        ];
        assert_eq!(shares(&plan(games, 90)), [(80, 40), (10, 0), (0, 0)]);
    }

    /// Two games with one huge file each and room for one of them: better one game that is ready than none.
    #[test]
    fn a_file_that_is_more_than_its_share_is_taken_when_there_is_room() {
        let games = vec![made_up([("a/1", 70)]), made_up([("b/1", 70), ("b/2", 20)])];
        assert_eq!(shares(&plan(games, 100)), [(70, 0), (20, 70)]);
    }

    #[test]
    fn an_empty_file_is_not_worth_opening() {
        let dir = tempfile::tempdir().unwrap();
        write(dir.path(), "empty.txt", 0);
        assert_eq!(plan_of(dir.path(), GB).files().count(), 0);
    }

    /// A hard disk needs a while to list a big game.
    #[test]
    fn it_stops_looking_for_files_when_told() {
        let dir = tempfile::tempdir().unwrap();
        for i in 0..5 {
            write(dir.path(), &format!("{i}/a.bin"), 10);
        }
        let mut folders = 0;
        let found = files(dir.path(), || {
            folders += 1;
            folders <= 3
        });
        assert_eq!(found.unwrap().len(), 2, "the folder itself and two in it");
    }

    #[test]
    fn a_folder_that_is_not_there_is_an_error() {
        let dir = tempfile::tempdir().unwrap();
        let gone = dir.path().join("gone");
        let error = files(&gone, || true).unwrap_err().to_string();
        assert!(error.contains("gone"), "{error}");
    }

    /// A game's folder may hold a link to somewhere else, or back to itself.
    #[cfg(unix)]
    #[test]
    fn links_are_not_followed() {
        let dir = tempfile::tempdir().unwrap();
        let (game, other) = (dir.path().join("game"), dir.path().join("other"));
        write(&game, "own.txt", 3);
        write(&other, "private.txt", 4);
        std::os::unix::fs::symlink(&other, game.join("folder-link")).unwrap();
        std::os::unix::fs::symlink(&game, game.join("circle")).unwrap();
        std::os::unix::fs::symlink(other.join("private.txt"), game.join("file-link")).unwrap();
        assert_eq!(names(&plan_of(&game, GB), &game), ["own.txt"]);
    }

    /// The same with a junction, the kind of folder link that Windows lets anyone create.
    #[cfg(windows)]
    #[test]
    fn links_are_not_followed() {
        use std::os::windows::process::CommandExt;
        let dir = tempfile::tempdir().unwrap();
        write(dir.path(), "own.txt", 3);
        let made = std::process::Command::new("cmd")
            .raw_arg(format!(
                r#"/C mklink /J "{}" "{}""#,
                dir.path().join("circle").display(),
                dir.path().display()
            ))
            .output()
            .unwrap();
        assert!(made.status.success(), "mklink failed");
        assert_eq!(names(&plan_of(dir.path(), GB), dir.path()), ["own.txt"]);
    }

    #[test]
    fn everything_in_the_plan_is_read_and_counted_on_the_way() {
        let dir = tempfile::tempdir().unwrap();
        write(dir.path(), "a.bin", BLOCK * 2 + 17);
        write(dir.path(), "b.bin", 5);
        let plan = plan_of(dir.path(), GB);
        let mut seen = Vec::new();
        let skipped = read(&plan, || {
            seen.push(plan.all().read);
            true
        });
        assert_eq!(skipped, 0);
        assert_eq!(plan.all().read, BLOCK as u64 * 2 + 22);
        assert!(seen.contains(&(BLOCK as u64)), "asked between two blocks");
    }

    #[test]
    fn what_was_read_is_counted_for_each_game() {
        let dir = tempfile::tempdir().unwrap();
        write(dir.path(), "a/1.bin", 10);
        write(dir.path(), "b/1.bin", 20);
        write(dir.path(), "b/2.bin", 30);
        let games = ["a", "b"].map(|game| files(&dir.path().join(game), || true).unwrap());
        let plan = plan(games.to_vec(), GB);
        read(&plan, || plan.all().read < 30);
        let part = |read, total| Part {
            read,
            total,
            left_out: 0,
        };
        assert_eq!(plan.games(), [part(10, 10), part(20, 50)]);
        assert_eq!(plan.all(), part(30, 60));
    }

    #[test]
    fn it_stops_between_two_blocks_when_told() {
        let dir = tempfile::tempdir().unwrap();
        write(dir.path(), "a.bin", BLOCK * 3);
        write(dir.path(), "b.bin", BLOCK);
        let plan = plan_of(dir.path(), GB);
        read(&plan, || plan.all().read < 2 * BLOCK as u64);
        assert_eq!(plan.all().read, 2 * BLOCK as u64);
    }

    #[test]
    fn a_file_that_went_away_is_skipped_and_the_rest_is_read() {
        let dir = tempfile::tempdir().unwrap();
        let gone = write(dir.path(), "a.bin", 10);
        write(dir.path(), "b.bin", 20);
        let plan = plan_of(dir.path(), GB);
        fs::remove_file(gone).unwrap();
        assert_eq!(read(&plan, || true), 1);
        assert_eq!(plan.all().read, 20);
    }

    /// Steam may be updating the game: never read more than was planned, or the count would pass its end.
    #[test]
    fn a_file_that_grew_is_read_only_as_far_as_planned() {
        let dir = tempfile::tempdir().unwrap();
        let path = write(dir.path(), "a.bin", 10);
        let plan = plan_of(dir.path(), GB);
        fs::write(path, [1u8; 5000]).unwrap();
        read(&plan, || true);
        assert_eq!(plan.all().read, 10);
    }

    #[test]
    fn reading_does_not_keep_anyone_from_changing_a_file() {
        let dir = tempfile::tempdir().unwrap();
        let path = write(dir.path(), "a.bin", BLOCK * 2);
        let plan = plan_of(dir.path(), GB);
        let mut tried = false;
        read(&plan, || {
            // Asked while the file is open: Steam must be able to replace it now.
            if plan.all().read > 0 && !tried {
                fs::write(&path, b"new").unwrap();
                fs::remove_file(&path).unwrap();
                tried = true;
            }
            true
        });
        assert!(tried);
    }

    #[test]
    fn the_second_reading_gives_a_speed_and_nothing_to_read_gives_none() {
        let dir = tempfile::tempdir().unwrap();
        for i in 0..40 {
            write(dir.path(), &format!("{i:02}.bin"), 200_000);
        }
        let plan = plan_of(dir.path(), GB);
        assert_eq!(speed(&plan, GB), None, "nothing was read yet");
        read(&plan, || true);
        assert!(speed(&plan, GB).unwrap() > 0);
        assert!(speed(&plan, 1).unwrap() > 0, "at least one file");
    }

    /// What was not read comes from the drive, and that is not the speed asked for.
    #[test]
    fn the_second_reading_takes_only_what_the_first_one_read() {
        let dir = tempfile::tempdir().unwrap();
        for name in ["1", "2", "3", "5"] {
            write(dir.path(), name, 1000);
        }
        write(dir.path(), "4", BLOCK * 3);
        let plan = plan_of(dir.path(), GB);
        fs::remove_file(dir.path().join("2")).unwrap();
        let block = BLOCK as u64;
        read(&plan, || plan.all().read < 2000 + block);
        let again: Vec<_> = plan
            .sample(GB)
            .iter()
            .map(|(path, from, bytes)| (path.file_name().unwrap().to_str().unwrap(), *from, *bytes))
            .collect();
        assert_eq!(
            again,
            [
                ("1", 0, 1000),
                ("3", 0, 1000),
                ("4", 0, block - 2000),
                ("4", block - 2000, 2000)
            ]
        );
    }

    /// A game can have thousands of small files and a few that hold almost everything.
    #[test]
    fn the_second_reading_takes_pieces_from_all_over_it() {
        let block = BLOCK as u64;
        let mut files = vec![("big".into(), 990 * block)];
        files.extend((0..10_240).map(|i| (format!("small/{i:05}").into(), 1024)));
        let plan = plan(vec![files], GB);
        for file in &plan.files {
            file.read.store(file.size, Ordering::Relaxed);
        }
        let again = plan.sample(100 * block);
        let bytes = |pieces: &[(&Path, u64, u64)]| pieces.iter().map(|(_, _, n)| n).sum::<u64>();
        assert_eq!(bytes(&again), 100 * block);
        let (big, small): (Vec<_>, Vec<_>) =
            again.into_iter().partition(|p| p.0 == Path::new("big"));
        assert_eq!(bytes(&small), block, "a hundredth of it, as in the game");
        let from: Vec<_> = big.iter().map(|(_, from, _)| from / block).collect();
        assert_eq!(from, (0..99).map(|n| n * 10).collect::<Vec<_>>());
    }
}
