//! Finding the clip buffer's whole segments on the drive after a crash (decision D-189, note 0031).
//!
//! `sul-clip` holds the rules and does no file work; this crate is the file part. [`scan`] lists one folder and sorts what it
//! finds by name: whole segments, pieces that were still being written, and everything else. `sul_clip::window::recover_tail`
//! then picks the newest unbroken run.
//!
//! It reads names only. It never opens, writes, renames or deletes a file.
//!
//! This crate has no `unsafe` and imports no network crate.
#![forbid(unsafe_code)]

use std::path::{Path, PathBuf};

use sul_clip::segname::{self, Name};
use sul_clip::window::Segment;

/// A whole segment and where it is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Found {
    /// Its time span, from its name.
    pub segment: Segment,
    /// The file.
    pub path: PathBuf,
}

/// What a buffer folder holds.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Scan {
    /// Whole segments, earliest first.
    pub whole: Vec<Found>,
    /// Pieces that were still being written when SUL stopped, in name order.
    pub unfinished: Vec<PathBuf>,
    /// Folders and files with any other name.
    pub ignored: usize,
}

/// The folder could not be listed.
#[derive(Debug, thiserror::Error)]
#[error("cannot list the clip buffer folder {}: {source}", path.display())]
pub struct ScanError {
    /// Which folder.
    pub path: PathBuf,
    /// What the system said.
    #[source]
    pub source: std::io::Error,
}

/// List `dir`. Changes nothing.
pub fn scan(dir: &Path) -> Result<Scan, ScanError> {
    let failed = |source| ScanError {
        path: dir.to_path_buf(),
        source,
    };
    let mut found = Scan::default();
    for entry in std::fs::read_dir(dir).map_err(failed)? {
        let entry = entry.map_err(failed)?;
        // The kind of the entry itself: a link is not followed, so it never counts as a segment.
        let is_file = entry.file_type().map_err(failed)?.is_file();
        let name = entry.file_name();
        match name.to_str().and_then(segname::parse) {
            Some(Name::Finished(segment)) if is_file => found.whole.push(Found {
                segment,
                path: entry.path(),
            }),
            Some(Name::Partial { .. }) if is_file => found.unfinished.push(entry.path()),
            _ => found.ignored += 1,
        }
    }
    found
        .whole
        .sort_by_key(|f| (f.segment.start_ms, f.segment.len_ms));
    found.unfinished.sort();
    Ok(found)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn folder(names: &[&str]) -> tempfile::TempDir {
        let dir = tempfile::tempdir().unwrap();
        for name in names {
            fs::write(dir.path().join(name), b"x").unwrap();
        }
        dir
    }

    #[test]
    fn an_empty_folder_holds_nothing() {
        let dir = folder(&[]);
        assert_eq!(scan(dir.path()).unwrap(), Scan::default());
    }

    #[test]
    fn whole_pieces_come_out_in_time_order_whatever_their_names_sort_like() {
        // As text, "10000" sorts before "2000".
        let dir = folder(&["seg-10000-2000.seg", "seg-2000-2000.seg", "seg-0-2000.seg"]);
        let starts: Vec<u64> = scan(dir.path())
            .unwrap()
            .whole
            .iter()
            .map(|f| f.segment.start_ms)
            .collect();
        assert_eq!(starts, [0, 2000, 10000]);
    }

    #[test]
    fn unfinished_pieces_folders_and_other_files_are_kept_apart() {
        let dir = folder(&["seg-0-2000.seg", "seg-2000.part", "notes.txt", "seg-5.seg"]);
        fs::create_dir(dir.path().join("seg-9-9.seg")).unwrap();
        fs::create_dir(dir.path().join("seg-9.part")).unwrap();
        let found = scan(dir.path()).unwrap();
        assert_eq!(found.whole.len(), 1);
        assert_eq!(found.whole[0].path, dir.path().join("seg-0-2000.seg"));
        assert_eq!(found.unfinished, [dir.path().join("seg-2000.part")]);
        assert_eq!(found.ignored, 4);
    }

    #[test]
    fn a_missing_folder_is_an_error_that_names_it() {
        let dir = tempfile::tempdir().unwrap();
        let missing = dir.path().join("no-such-buffer");
        let error = scan(&missing).unwrap_err();
        assert!(error.to_string().contains("no-such-buffer"), "{error}");
    }

    #[test]
    fn looking_changes_nothing() {
        let dir = folder(&["seg-0-2000.seg", "seg-2000.part", "notes.txt"]);
        let listing = || {
            let mut names: Vec<_> = fs::read_dir(dir.path())
                .unwrap()
                .map(|e| e.unwrap().file_name())
                .collect();
            names.sort();
            names
        };
        let before = listing();
        scan(dir.path()).unwrap();
        assert_eq!(listing(), before);
    }

    #[test]
    fn what_it_finds_can_go_straight_into_the_crash_rule() {
        let dir = folder(&[
            "seg-0-2000.seg",
            "seg-6000-2000.seg",
            "seg-8000-2000.seg",
            "seg-10000.part",
        ]);
        let segments: Vec<Segment> = scan(dir.path())
            .unwrap()
            .whole
            .iter()
            .map(|f| f.segment)
            .collect();
        assert_eq!(segments.len(), 3);
        assert_eq!(segments[1].end_ms(), segments[2].start_ms);
    }
}
