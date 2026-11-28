//! Crash dump rotation: keep the last 10 `.dmp` files and at most 100 MB, oldest deleted first (Ch. 12 §2.3).
//!
//! Only regular `.dmp` files directly in the crash directory are touched: a link, a directory, a log or anything else that
//! happens to be there is left alone, and a link is never followed (deleting through one could remove a file outside the
//! directory).
//!
//! **One deliberate difference from a literal reading of the spec.** The newest dump is never deleted, even if it alone is
//! larger than the cap: it is the one that was just written, the one the person is about to look at, and deleting it to
//! satisfy a number would discard the very thing the handler exists to keep. The result says so ([`Rotation::newest_over_cap`])
//! and the decision record flags it for the owner.

use crate::dump::CrashDir;
use serde::Serialize;
use std::fs;
use std::io;
use std::time::SystemTime;

/// How many dumps and how many bytes to keep.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RotationPolicy {
    pub keep: usize,
    pub cap_bytes: u64,
}

impl Default for RotationPolicy {
    /// The spec's numbers: the last 10, at most 100 MB.
    fn default() -> Self {
        Self {
            keep: 10,
            cap_bytes: 100 * 1024 * 1024,
        }
    }
}

/// What a rotation did.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize)]
pub struct Rotation {
    /// Dumps deleted.
    pub deleted: u32,
    /// Dumps that should have been deleted and could not be (in use, no permission). They stay, and the count or the size
    /// may be above the limit until the next rotation.
    pub failed: u32,
    /// Dumps left.
    pub kept: u32,
    /// Their total size.
    pub kept_bytes: u64,
    /// The newest dump alone is larger than the cap. It was kept (see the module documentation).
    pub newest_over_cap: bool,
}

struct Dump {
    name: std::ffi::OsString,
    modified: SystemTime,
    len: u64,
}

/// Apply `policy` to the dumps in `dir`. A directory that does not exist has nothing to rotate.
pub fn rotate(dir: &CrashDir, policy: &RotationPolicy) -> io::Result<Rotation> {
    let entries = match fs::read_dir(dir.root()) {
        Ok(entries) => entries,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(Rotation::default()),
        Err(e) => return Err(e),
    };
    let mut dumps: Vec<Dump> = Vec::new();
    for entry in entries {
        let Ok(entry) = entry else { continue };
        let name = entry.file_name();
        let is_dmp = std::path::Path::new(&name)
            .extension()
            .is_some_and(|e| e.eq_ignore_ascii_case("dmp"));
        if !is_dmp {
            continue;
        }
        // `symlink_metadata` does not follow: a link to a file elsewhere is not a regular file here.
        let Ok(meta) = fs::symlink_metadata(entry.path()) else {
            continue;
        };
        if !meta.is_file() {
            continue;
        }
        dumps.push(Dump {
            name,
            modified: meta.modified().unwrap_or(SystemTime::UNIX_EPOCH),
            len: meta.len(),
        });
    }
    // Oldest first. Dumps made in the same second are ordered by name, which carries the sequence number.
    dumps.sort_by(|a, b| {
        a.modified
            .cmp(&b.modified)
            .then_with(|| a.name.cmp(&b.name))
    });

    let mut total: u64 = dumps.iter().map(|d| d.len).sum();
    let mut count = dumps.len();
    let mut result = Rotation::default();
    let mut oldest = 0;
    while oldest + 1 < dumps.len() && (count > policy.keep || total > policy.cap_bytes) {
        let victim = &dumps[oldest];
        oldest += 1;
        match fs::remove_file(dir.root().join(&victim.name)) {
            Ok(()) => {
                result.deleted += 1;
                count -= 1;
                total -= victim.len;
            }
            Err(_) => result.failed += 1,
        }
    }
    result.kept = (dumps.len() as u32).saturating_sub(result.deleted);
    result.kept_bytes = total;
    result.newest_over_cap = dumps.last().is_some_and(|d| d.len > policy.cap_bytes);
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    const BASE: u64 = 1_764_300_000;

    fn setup() -> (tempfile::TempDir, CrashDir) {
        let tmp = tempfile::tempdir().unwrap();
        let dir = CrashDir::new(tmp.path()).unwrap();
        (tmp, dir)
    }

    /// A dump `age` seconds after BASE, of `len` bytes.
    fn dump(dir: &CrashDir, name: &str, age: u64, len: usize) {
        let path = dir.root().join(name);
        fs::write(&path, vec![0u8; len]).unwrap();
        let file = fs::File::options().write(true).open(&path).unwrap();
        file.set_modified(SystemTime::UNIX_EPOCH + Duration::from_secs(BASE + age))
            .unwrap();
    }

    fn names(dir: &CrashDir) -> Vec<String> {
        let mut n: Vec<String> = fs::read_dir(dir.root())
            .unwrap()
            .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        n.sort();
        n
    }

    #[test]
    fn the_defaults_are_the_specs_numbers() {
        let p = RotationPolicy::default();
        assert_eq!((p.keep, p.cap_bytes), (10, 104_857_600));
    }

    #[test]
    fn the_oldest_beyond_ten_go_first_and_the_newest_ten_stay() {
        let (_tmp, dir) = setup();
        for i in 0..13u64 {
            dump(&dir, &format!("d{i:02}.dmp"), i * 10, 100);
        }
        let r = rotate(&dir, &RotationPolicy::default()).unwrap();
        assert_eq!((r.deleted, r.kept, r.failed), (3, 10, 0));
        let left = names(&dir);
        assert_eq!(left.len(), 10);
        assert_eq!(left.first().unwrap(), "d03.dmp");
        assert_eq!(left.last().unwrap(), "d12.dmp");
        assert_eq!(r.kept_bytes, 1000);
    }

    #[test]
    fn the_size_cap_deletes_oldest_first_until_it_fits() {
        let (_tmp, dir) = setup();
        for i in 0..5u64 {
            dump(&dir, &format!("d{i}.dmp"), i, 400);
        }
        // 2000 bytes against a cap of 1000: the two oldest go... and then 1200 is still over, so three go.
        let r = rotate(
            &dir,
            &RotationPolicy {
                keep: 10,
                cap_bytes: 1000,
            },
        )
        .unwrap();
        assert_eq!(r.deleted, 3);
        assert_eq!(names(&dir), vec!["d3.dmp", "d4.dmp"]);
        assert_eq!(r.kept_bytes, 800);
        assert!(!r.newest_over_cap);
    }

    #[test]
    fn exactly_at_the_limits_nothing_is_deleted() {
        let (_tmp, dir) = setup();
        for i in 0..10u64 {
            dump(&dir, &format!("d{i}.dmp"), i, 100);
        }
        let r = rotate(
            &dir,
            &RotationPolicy {
                keep: 10,
                cap_bytes: 1000,
            },
        )
        .unwrap();
        assert_eq!((r.deleted, r.kept, r.kept_bytes), (0, 10, 1000));
    }

    #[test]
    fn the_newest_dump_is_kept_even_when_it_alone_is_over_the_cap() {
        let (_tmp, dir) = setup();
        dump(&dir, "old.dmp", 0, 100);
        dump(&dir, "new.dmp", 10, 5000);
        let r = rotate(
            &dir,
            &RotationPolicy {
                keep: 10,
                cap_bytes: 1000,
            },
        )
        .unwrap();
        assert_eq!(names(&dir), vec!["new.dmp"]);
        assert!(r.newest_over_cap);
        assert_eq!((r.deleted, r.kept), (1, 1));
        // Alone, and over: still kept.
        let again = rotate(
            &dir,
            &RotationPolicy {
                keep: 10,
                cap_bytes: 1000,
            },
        )
        .unwrap();
        assert_eq!(
            (again.deleted, again.kept, again.newest_over_cap),
            (0, 1, true)
        );
    }

    #[test]
    fn dumps_made_in_the_same_second_are_ordered_by_their_name() {
        let (_tmp, dir) = setup();
        for i in [3u32, 1, 2, 4] {
            dump(&dir, &format!("sul-{BASE}-{i:06}.dmp"), 0, 10);
        }
        rotate(
            &dir,
            &RotationPolicy {
                keep: 2,
                cap_bytes: u64::MAX,
            },
        )
        .unwrap();
        assert_eq!(
            names(&dir),
            vec![
                format!("sul-{BASE}-000003.dmp"),
                format!("sul-{BASE}-000004.dmp")
            ]
        );
    }

    #[test]
    fn only_regular_dmp_files_are_touched() {
        let (_tmp, dir) = setup();
        for i in 0..4u64 {
            dump(&dir, &format!("d{i}.dmp"), i, 100);
        }
        dump(&dir, "crash.jsonl", 0, 100_000);
        dump(&dir, "readme.txt", 0, 10);
        dump(&dir, "UPPER.DMP", 1, 100);
        dump(&dir, "dmp", 0, 10); // no extension
        fs::create_dir(dir.root().join("sub.dmp")).unwrap();
        let r = rotate(
            &dir,
            &RotationPolicy {
                keep: 2,
                cap_bytes: u64::MAX,
            },
        )
        .unwrap();
        // Five `.dmp` files (case-insensitive), two kept.
        assert_eq!((r.deleted, r.kept), (3, 2));
        let left = names(&dir);
        for untouched in ["crash.jsonl", "readme.txt", "dmp", "sub.dmp"] {
            assert!(
                left.iter().any(|n| n == untouched),
                "{untouched} was touched: {left:?}"
            );
        }
    }

    #[cfg(unix)]
    #[test]
    fn a_link_is_neither_counted_nor_followed() {
        let (tmp, dir) = setup();
        let outside = tmp.path().join("outside");
        fs::create_dir(&outside).unwrap();
        let target = outside.join("precious.dmp");
        fs::write(&target, vec![0u8; 100]).unwrap();
        // The crash directory is the temp root; a link inside it points at the file in `outside`.
        std::os::unix::fs::symlink(&target, dir.root().join("link.dmp")).unwrap();
        dump(&dir, "a.dmp", 1, 100);
        dump(&dir, "b.dmp", 2, 100);
        let r = rotate(
            &dir,
            &RotationPolicy {
                keep: 1,
                cap_bytes: u64::MAX,
            },
        )
        .unwrap();
        assert_eq!((r.deleted, r.kept), (1, 1));
        assert!(
            target.exists(),
            "a file outside the directory was deleted through a link"
        );
        assert!(
            dir.root().join("link.dmp").symlink_metadata().is_ok(),
            "the link itself was counted"
        );
    }

    #[test]
    fn a_missing_directory_has_nothing_to_rotate() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = CrashDir::new(tmp.path().join("nope")).unwrap();
        assert_eq!(
            rotate(&dir, &RotationPolicy::default()).unwrap(),
            Rotation::default()
        );
    }
}
