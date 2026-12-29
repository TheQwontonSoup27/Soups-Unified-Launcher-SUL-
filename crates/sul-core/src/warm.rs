//! Reading a folder's files before they are needed, so the system still has them in memory when a game asks for them.
//!
//! Windows keeps what was read from a drive in memory that no program is using, and gives that memory up the moment a program
//! needs it. A game whose files are there does not wait for the drive, which for a hard disk is most of its loading time. This
//! only reads: files are opened the way a backup opens them, so nothing is changed, locked or hidden from anyone.
//!
//! * [`room`] says how much may be read, so the game and everything else keep memory of their own.
//! * [`plan`] picks the files: small ones first, because a hard disk loses the most time going from one to the next.
//! * [`read`] reads them, says how far it is, and stops when told.
//! * [`speed`] reads some of them again: the proof that they now come from memory.

use std::fs::{self, File, Metadata};
use std::io::{ErrorKind, Read};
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

/// What to read, in this order.
#[derive(Debug)]
pub struct Plan {
    files: Vec<(PathBuf, u64)>,
    /// How much reading it is.
    pub bytes: u64,
    /// How much of the folder does not fit into the room there is.
    pub left_out: u64,
}

impl Plan {
    /// The files and how much of each is read.
    pub fn files(&self) -> impl Iterator<Item = (&Path, u64)> {
        self.files
            .iter()
            .map(|(path, size)| (path.as_path(), *size))
    }
}

/// Pick the files under `root` that fit into `room`: the small ones first, each kind folder by folder, because an installer
/// usually wrote them to the drive in that order. Links are not followed, and a file that is only a name for something in a
/// cloud is left alone, because reading it would download it.
pub fn plan(root: &Path, room: u64) -> Result<Plan> {
    let mut found = Vec::new();
    let mut folders = vec![fs::read_dir(root).map_err(io(root))?];
    while let Some(folder) = folders.pop() {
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
    found.sort_unstable_by(|(a, a_size), (b, b_size)| {
        (*a_size > SMALL, a).cmp(&(*b_size > SMALL, b))
    });

    let all: u64 = found.iter().map(|(_, size)| size).sum();
    let mut bytes = 0;
    found.retain(|(_, size)| {
        let fits = *size <= room - bytes;
        if fits {
            bytes += size;
        }
        fits
    });
    Ok(Plan {
        files: found,
        bytes,
        left_out: all - bytes,
    })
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

/// How a reading ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Done {
    /// Files that could not be read, or not to their end.
    pub skipped: usize,
    /// Whether it came to the end of the plan; `false` when it was told to stop.
    pub finished: bool,
}

/// Read everything in the plan and forget it again: the system remembers it. `so_far` counts the bytes. `go_on` is asked before
/// every block; the reading ends as soon as it says no.
pub fn read(plan: &Plan, so_far: &AtomicU64, mut go_on: impl FnMut() -> bool) -> Done {
    let mut space = vec![0u8; BLOCK];
    let mut skipped = 0;
    for (path, size) in &plan.files {
        let Ok(mut file) = File::open(path) else {
            skipped += 1;
            continue;
        };
        windows_only::give_way(&file);
        let mut left = *size;
        while left > 0 {
            if !go_on() {
                return Done {
                    skipped,
                    finished: false,
                };
            }
            let block = usize::try_from(left).map_or(BLOCK, |left| left.min(BLOCK));
            match file.read(&mut space[..block]) {
                Ok(0) => break,
                Ok(n) => {
                    left -= n as u64;
                    so_far.fetch_add(n as u64, Ordering::Relaxed);
                }
                Err(e) if e.kind() == ErrorKind::Interrupted => {}
                Err(_) => {
                    skipped += 1;
                    break;
                }
            }
        }
    }
    Done {
        skipped,
        finished: true,
    }
}

/// Read about `sample` bytes of the plan once more, taken from all over it, and say how many bytes a second that gave.
/// `None` when there was nothing to read.
pub fn speed(plan: &Plan, sample: u64) -> Option<u64> {
    let step = usize::try_from(plan.bytes / sample.max(1)).map_or(usize::MAX, |n| n.max(1));
    let mut space = vec![0u8; BLOCK];
    let mut bytes = 0;
    let start = Instant::now();
    for (path, _) in plan.files.iter().step_by(step) {
        let Ok(mut file) = File::open(path) else {
            continue;
        };
        while bytes < sample
            && let Ok(n) = file.read(&mut space)
            && n > 0
        {
            bytes += n as u64;
        }
        if bytes >= sample {
            break;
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
    use std::sync::atomic::{AtomicU64, Ordering::Relaxed};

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

    fn names(plan: &Plan, root: &Path) -> Vec<String> {
        plan.files()
            .map(|(path, _)| {
                let name = path.strip_prefix(root).unwrap();
                name.to_string_lossy().replace('\\', "/")
            })
            .collect()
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
        let plan = plan(root, GB).unwrap();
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
        assert_eq!(plan.bytes, SMALL * 2 + 916);
        assert_eq!(plan.left_out, 0);
    }

    #[test]
    fn what_does_not_fit_is_left_out_and_counted() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        write(root, "a.txt", 60);
        write(root, "b.txt", 50);
        write(root, "c.txt", 30);
        let some = plan(root, 100).unwrap();
        assert_eq!(names(&some, root), ["a.txt", "c.txt"]);
        assert_eq!((some.bytes, some.left_out), (90, 50));

        let none = plan(root, 0).unwrap();
        assert_eq!(
            (none.files().count(), none.bytes, none.left_out),
            (0, 0, 140)
        );
    }

    #[test]
    fn an_empty_file_is_not_worth_opening() {
        let dir = tempfile::tempdir().unwrap();
        write(dir.path(), "empty.txt", 0);
        assert_eq!(plan(dir.path(), GB).unwrap().files().count(), 0);
    }

    #[test]
    fn a_folder_that_is_not_there_is_an_error() {
        let dir = tempfile::tempdir().unwrap();
        let gone = dir.path().join("gone");
        let error = plan(&gone, GB).unwrap_err().to_string();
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
        assert_eq!(names(&plan(&game, GB).unwrap(), &game), ["own.txt"]);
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
        assert_eq!(
            names(&plan(dir.path(), GB).unwrap(), dir.path()),
            ["own.txt"]
        );
    }

    #[test]
    fn everything_in_the_plan_is_read_and_counted_on_the_way() {
        let dir = tempfile::tempdir().unwrap();
        write(dir.path(), "a.bin", BLOCK * 2 + 17);
        write(dir.path(), "b.bin", 5);
        let plan = plan(dir.path(), GB).unwrap();
        let (so_far, seen) = (AtomicU64::new(0), std::cell::RefCell::new(Vec::new()));
        let done = read(&plan, &so_far, || {
            seen.borrow_mut().push(so_far.load(Relaxed));
            true
        });
        assert_eq!(
            done,
            Done {
                skipped: 0,
                finished: true
            }
        );
        assert_eq!(so_far.load(Relaxed), plan.bytes);
        let block = BLOCK as u64;
        assert!(seen.borrow().contains(&block), "asked between two blocks");
    }

    #[test]
    fn it_stops_between_two_blocks_when_told() {
        let dir = tempfile::tempdir().unwrap();
        write(dir.path(), "a.bin", BLOCK * 3);
        write(dir.path(), "b.bin", BLOCK);
        let plan = plan(dir.path(), GB).unwrap();
        let so_far = AtomicU64::new(0);
        let done = read(&plan, &so_far, || so_far.load(Relaxed) < 2 * BLOCK as u64);
        assert!(!done.finished);
        assert_eq!(so_far.load(Relaxed), 2 * BLOCK as u64);
    }

    #[test]
    fn a_file_that_went_away_is_skipped_and_the_rest_is_read() {
        let dir = tempfile::tempdir().unwrap();
        let gone = write(dir.path(), "a.bin", 10);
        write(dir.path(), "b.bin", 20);
        let plan = plan(dir.path(), GB).unwrap();
        fs::remove_file(gone).unwrap();
        let so_far = AtomicU64::new(0);
        let done = read(&plan, &so_far, || true);
        assert_eq!(
            done,
            Done {
                skipped: 1,
                finished: true
            }
        );
        assert_eq!(so_far.load(Relaxed), 20);
    }

    /// Steam may be updating the game: never read more than was planned, or the count would pass its end.
    #[test]
    fn a_file_that_grew_is_read_only_as_far_as_planned() {
        let dir = tempfile::tempdir().unwrap();
        let path = write(dir.path(), "a.bin", 10);
        let plan = plan(dir.path(), GB).unwrap();
        fs::write(path, [1u8; 5000]).unwrap();
        let so_far = AtomicU64::new(0);
        read(&plan, &so_far, || true);
        assert_eq!(so_far.load(Relaxed), 10);
    }

    #[test]
    fn reading_does_not_keep_anyone_from_changing_a_file() {
        let dir = tempfile::tempdir().unwrap();
        let path = write(dir.path(), "a.bin", BLOCK * 2);
        let plan = plan(dir.path(), GB).unwrap();
        let so_far = AtomicU64::new(0);
        let mut tried = false;
        read(&plan, &so_far, || {
            // Asked while the file is open: Steam must be able to replace it now.
            if so_far.load(Relaxed) > 0 && !tried {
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
        assert_eq!(speed(&plan(dir.path(), GB).unwrap(), GB), None);
        for i in 0..40 {
            write(dir.path(), &format!("{i:02}.bin"), 200_000);
        }
        let plan = plan(dir.path(), GB).unwrap();
        assert!(speed(&plan, GB).unwrap() > 0);
        assert!(speed(&plan, 1).unwrap() > 0, "at least one file");
    }
}
