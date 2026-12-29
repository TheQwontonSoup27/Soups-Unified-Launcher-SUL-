//! How many files to read at the same time, and doing it.
//!
//! A solid-state drive answers several reads at once, so checking a game with several readers is faster. A spinning drive has
//! one arm: several readers make it jump back and forth and everything gets slower. So [`reads_at_once`] asks what the folder
//! is on, and [`in_order`] does the work with that many readers. A drive that cannot be told apart is treated as spinning.

use std::path::Path;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::thread;

use crate::{Error, Result};

/// What a folder's drive is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// No moving parts: SSD or NVMe.
    Solid,
    /// A hard disk.
    Spinning,
    /// Windows did not say (a network share, several disks joined into one, another system).
    Unknown,
}

/// The most readers SUL ever uses, so a check never takes the whole processor or drive.
pub const MOST_AT_ONCE: usize = 4;

/// The rule: how many files to read at once on a drive of this kind, with this many processor threads.
pub fn readers_for(kind: Kind, threads: usize) -> usize {
    match kind {
        Kind::Solid => threads.clamp(1, MOST_AT_ONCE),
        Kind::Spinning | Kind::Unknown => 1,
    }
}

/// Do `work` on every item, `at_once` at a time, and give the results in the order of `items`.
///
/// Each reader calls `start` once for a working space of its own (a buffer) and keeps it for all its items. When an item
/// fails, no new item is begun, and the error returned is the one a single reader would have met first: items are handed out
/// in order, so everything before a failed item has been handed out already and is finished before this returns.
pub fn in_order<T, S, R>(
    items: &[T],
    at_once: usize,
    start: impl Fn() -> S + Sync,
    work: impl Fn(&mut S, &T) -> Result<R> + Sync,
) -> Result<Vec<R>>
where
    T: Sync,
    R: Send,
{
    let (next, stop) = (AtomicUsize::new(0), AtomicBool::new(false));
    let reader = || {
        let mut done: Vec<(usize, R)> = Vec::new();
        let mut space = None;
        while !stop.load(Ordering::Relaxed) {
            let at = next.fetch_add(1, Ordering::Relaxed);
            let Some(item) = items.get(at) else { break };
            match work(space.get_or_insert_with(&start), item) {
                Ok(r) => done.push((at, r)),
                Err(e) => {
                    stop.store(true, Ordering::Relaxed);
                    return (done, Some((at, e)));
                }
            }
        }
        (done, None)
    };

    let mut done = Vec::with_capacity(items.len());
    let mut first: Option<(usize, Error)> = None;
    thread::scope(|scope| {
        // This thread reads too. A helper Windows cannot start is one reader fewer, not a failure.
        let helpers: Vec<_> = (1..at_once.min(items.len()))
            .map_while(|_| thread::Builder::new().spawn_scoped(scope, reader).ok())
            .collect();
        let mine = reader();
        let theirs = helpers.into_iter().map(|h| {
            h.join()
                .unwrap_or_else(|panic| std::panic::resume_unwind(panic))
        });
        for (some, failed) in std::iter::once(mine).chain(theirs) {
            done.extend(some);
            if let Some((at, e)) = failed
                && first.as_ref().is_none_or(|(earliest, _)| at < *earliest)
            {
                first = Some((at, e));
            }
        }
    });
    if let Some((_, e)) = first {
        return Err(e);
    }
    done.sort_unstable_by_key(|(at, _)| *at);
    Ok(done.into_iter().map(|(_, r)| r).collect())
}

/// What the folder `path` is on. It asks Windows, needs no administrator rights and reads nothing from the drive.
#[cfg(windows)]
pub fn kind_of(path: &Path) -> Kind {
    match windows_impl::has_moving_parts(path) {
        Some(false) => Kind::Solid,
        Some(true) => Kind::Spinning,
        None => Kind::Unknown,
    }
}

/// Windows only. Off Windows SUL does not ask, so it reads one file at a time.
#[cfg(not(windows))]
pub fn kind_of(_path: &Path) -> Kind {
    Kind::Unknown
}

#[cfg(windows)]
mod windows_impl {
    use std::ffi::OsString;
    use std::os::windows::ffi::{OsStrExt, OsStringExt};
    use std::os::windows::fs::OpenOptionsExt;
    use std::os::windows::io::AsRawHandle;
    use std::path::Path;

    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetVolumePathNameW(file: *const u16, root: *mut u16, len: u32) -> i32;
        fn GetVolumeNameForVolumeMountPointW(root: *const u16, name: *mut u16, len: u32) -> i32;
        fn DeviceIoControl(
            device: *mut core::ffi::c_void,
            code: u32,
            input: *const Query,
            input_len: u32,
            output: *mut Answer,
            output_len: u32,
            returned: *mut u32,
            overlapped: *mut core::ffi::c_void,
        ) -> i32;
    }

    /// `IOCTL_STORAGE_QUERY_PROPERTY`.
    const QUERY_PROPERTY: u32 = 0x002D_1400;
    /// `StorageDeviceSeekPenaltyProperty`.
    const SEEK_PENALTY: u32 = 7;

    /// `STORAGE_PROPERTY_QUERY`; a `kind` of 0 asks for the property itself.
    #[repr(C)]
    struct Query {
        property: u32,
        kind: u32,
        more: [u8; 1],
    }

    /// `DEVICE_SEEK_PENALTY_DESCRIPTOR`.
    #[repr(C)]
    #[derive(Default)]
    struct Answer {
        version: u32,
        size: u32,
        incurs_seek_penalty: u8,
    }

    /// Whether the drive under `path` has to move an arm to read somewhere else. `None` when Windows does not say.
    pub fn has_moving_parts(path: &Path) -> Option<bool> {
        let real = path.canonicalize().ok()?;
        // `canonicalize` gives `\\?\C:\...`; the two calls below are documented for `C:\...`. A network path has no volume here.
        let wide: Vec<u16> = real.as_os_str().encode_wide().collect();
        let prefix: Vec<u16> = r"\\?\".encode_utf16().collect();
        let plain = wide.strip_prefix(prefix.as_slice()).unwrap_or(&wide);
        if plain.get(1) != Some(&u16::from(b':')) {
            return None;
        }
        let file: Vec<u16> = plain.iter().copied().chain([0]).collect();

        let mut root = vec![0u16; file.len() + 2];
        // SAFETY: `file` ends in a zero and outlives the call; `root` is writable for exactly the length given.
        if unsafe { GetVolumePathNameW(file.as_ptr(), root.as_mut_ptr(), root.len() as u32) } == 0 {
            return None;
        }
        // The longest answer, `\\?\Volume{GUID}\` and its zero, is 50 characters.
        let mut name = [0u16; 64];
        // SAFETY: `root` was filled with a zero-ended string by the call above; `name` is writable for the length given.
        if unsafe {
            GetVolumeNameForVolumeMountPointW(root.as_ptr(), name.as_mut_ptr(), name.len() as u32)
        } == 0
        {
            return None;
        }
        let end = name.iter().position(|c| *c == 0)?;
        // Without the last backslash the name means the volume; with it, the volume's top folder.
        let volume = OsString::from_wide(name[..end].strip_suffix(&[u16::from(b'\\')])?);
        // No access rights are asked for: enough for this question, and what a normal user may do.
        let device = std::fs::OpenOptions::new()
            .access_mode(0)
            .open(volume)
            .ok()?;

        let query = Query {
            property: SEEK_PENALTY,
            kind: 0,
            more: [0],
        };
        let (mut answer, mut returned) = (Answer::default(), 0u32);
        // SAFETY: `device` is an open handle for the whole call; `query` and `answer` have the layouts Windows documents for
        // this code, are valid for the sizes given and outlive the call, which is not overlapped.
        let ok = unsafe {
            DeviceIoControl(
                device.as_raw_handle().cast(),
                QUERY_PROPERTY,
                &query,
                size_of::<Query>() as u32,
                &mut answer,
                size_of::<Answer>() as u32,
                &mut returned,
                std::ptr::null_mut(),
            )
        };
        (ok != 0 && returned as usize >= std::mem::offset_of!(Answer, incurs_seek_penalty) + 1)
            .then_some(answer.incurs_seek_penalty != 0)
    }
}

/// How many files to read at once under `path` on this PC.
pub fn reads_at_once(path: &Path) -> usize {
    let threads = std::thread::available_parallelism().map_or(1, |n| n.get());
    readers_for(kind_of(path), threads)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Error;
    use std::sync::atomic::{AtomicUsize, Ordering::SeqCst};
    use std::sync::{Condvar, Mutex};
    use std::time::Duration;

    #[test]
    fn only_a_drive_known_to_be_solid_gets_more_than_one_reader() {
        for threads in [0, 1, 2, 12, 64] {
            assert_eq!(readers_for(Kind::Spinning, threads), 1);
            assert_eq!(readers_for(Kind::Unknown, threads), 1);
        }
        assert_eq!(readers_for(Kind::Solid, 12), 4);
    }

    #[test]
    fn a_small_processor_is_not_given_more_readers_than_threads() {
        assert_eq!(readers_for(Kind::Solid, 0), 1);
        assert_eq!(readers_for(Kind::Solid, 1), 1);
        assert_eq!(readers_for(Kind::Solid, 3), 3);
        assert_eq!(readers_for(Kind::Solid, 5), 4);
    }

    #[test]
    fn the_results_come_back_in_the_order_of_the_items() {
        let items: Vec<u64> = (0..500).collect();
        for at_once in [0, 1, 3, 4, 900] {
            let out = in_order(
                &items,
                at_once,
                || (),
                |_, n| {
                    if n % 7 == 0 {
                        std::thread::sleep(Duration::from_micros(200));
                    }
                    Ok(n * 2)
                },
            )
            .unwrap();
            assert_eq!(out, (0..500).map(|n| n * 2).collect::<Vec<_>>());
        }
        let none: Vec<u64> = in_order(&[], 4, || (), |_, n: &u64| Ok(*n)).unwrap();
        assert!(none.is_empty());
    }

    #[test]
    fn four_readers_really_work_at_the_same_time() {
        // Each job waits until four are inside together, so one reader alone would run into the time limit.
        let inside = (Mutex::new(0usize), Condvar::new());
        let met = AtomicUsize::new(0);
        in_order(
            &[0; 4],
            4,
            || (),
            |_, _| {
                let mut n = inside.0.lock().unwrap();
                *n += 1;
                inside.1.notify_all();
                let (n, late) = inside
                    .1
                    .wait_timeout_while(n, Duration::from_secs(20), |n| *n < 4)
                    .unwrap();
                drop(n);
                if !late.timed_out() {
                    met.fetch_add(1, SeqCst);
                }
                Ok(())
            },
        )
        .unwrap();
        assert_eq!(met.load(SeqCst), 4);
    }

    #[test]
    fn there_are_never_more_readers_than_asked_for() {
        for asked in [1, 3] {
            let (now, most) = (AtomicUsize::new(0), AtomicUsize::new(0));
            in_order(
                &[0; 60],
                asked,
                || (),
                |_, _| {
                    most.fetch_max(now.fetch_add(1, SeqCst) + 1, SeqCst);
                    std::thread::sleep(Duration::from_micros(300));
                    now.fetch_sub(1, SeqCst);
                    Ok(())
                },
            )
            .unwrap();
            assert!(most.load(SeqCst) <= asked, "{most:?} with {asked}");
        }
    }

    #[test]
    fn each_reader_keeps_its_own_working_space() {
        let made = AtomicUsize::new(0);
        in_order(&[0; 200], 3, || made.fetch_add(1, SeqCst), |_, _| Ok(())).unwrap();
        assert!((1..=3).contains(&made.load(SeqCst)), "{made:?}");
    }

    #[test]
    fn the_error_is_the_one_a_single_reader_would_have_met_first_and_the_rest_is_not_done() {
        let items: Vec<usize> = (0..2_000).collect();
        for at_once in [1, 4] {
            let done = AtomicUsize::new(0);
            let e = in_order(
                &items,
                at_once,
                || (),
                |_, n| {
                    done.fetch_add(1, SeqCst);
                    match n {
                        // The earlier one is slower, so the later one fails first on the clock.
                        10 => {
                            std::thread::sleep(Duration::from_millis(30));
                            Err(Error::Invalid("ten".into()))
                        }
                        11 => Err(Error::Invalid("eleven".into())),
                        _ => Ok(()),
                    }
                },
            )
            .unwrap_err();
            assert!(matches!(&e, Error::Invalid(m) if m == "ten"), "{e}");
            assert!(done.load(SeqCst) < 100, "{done:?} of 2000 were done");
        }
    }

    #[test]
    fn a_folder_that_does_not_exist_counts_as_unknown() {
        let dir = tempfile::tempdir().unwrap();
        assert_eq!(kind_of(&dir.path().join("nowhere")), Kind::Unknown);
    }

    #[test]
    fn asking_about_a_real_folder_gives_a_usable_number() {
        let dir = tempfile::tempdir().unwrap();
        println!(
            "this machine's temp folder is on: {:?}",
            kind_of(dir.path())
        );
        assert!((1..=MOST_AT_ONCE).contains(&reads_at_once(dir.path())));
    }
}
