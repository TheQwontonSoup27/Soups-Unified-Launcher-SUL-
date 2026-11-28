//! Where a minidump may be written, and writing one (Ch. 12 §2.3; guard: "sul-crash minidump path is confined to
//! `%APPDATA%\SUL\crashes`").
//!
//! The confinement is in the types, not in a check that could be forgotten. The one thing that writes a dump is a
//! [`DumpWriter`], and the only path it is ever given is a [`DumpPath`], which only a [`CrashDir`] can make. A [`DumpPath`]
//! is the crash directory plus a file name this module generates (`sul-<process>-<unix time>-<number>.dmp`, nothing a
//! caller or a panic message can influence). So no panic, no thread name and no configuration value can steer a dump to
//! another directory.
//!
//! ```compile_fail,E0451
//! // A path cannot be made by hand: the field is private, and the only maker is `CrashDir::new_dump_path`.
//! let _ = sul_crash::dump::DumpPath { path: std::path::PathBuf::from("C:\\anywhere\\x.dmp") };
//! ```
//!
//! The Win32 call itself (`MiniDumpWriteDump`) needs `unsafe` and lives in a separate crate, `sul-crash-win`, which
//! implements [`DumpWriter`] (D-160); this crate keeps `#![forbid(unsafe_code)]`.

use crate::process::ProcessKind;
use serde::Serialize;
use std::fs;
use std::io;
use std::path::{Component, Path, PathBuf};

/// The crash directory. In the product it is `%APPDATA%\SUL\crashes` ([`CrashDir::under_appdata`]).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CrashDir {
    root: PathBuf,
}

/// Why a directory cannot be used as the crash directory.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DirError {
    /// The path is not absolute: its meaning would depend on the working directory.
    NotAbsolute,
    /// The path has a `..` in it.
    ParentComponent,
}

impl CrashDir {
    /// `appdata\SUL\crashes`: the one location the spec allows. `appdata` is what `%APPDATA%` expands to.
    pub fn under_appdata(appdata: &Path) -> Result<Self, DirError> {
        Self::new(appdata.join("SUL").join("crashes"))
    }

    /// Any absolute directory with no `..` in it. The product uses [`under_appdata`](Self::under_appdata); this exists so a
    /// test can use a temporary directory.
    pub fn new(root: impl Into<PathBuf>) -> Result<Self, DirError> {
        let root = root.into();
        if !root.is_absolute() {
            return Err(DirError::NotAbsolute);
        }
        if root.components().any(|c| matches!(c, Component::ParentDir)) {
            return Err(DirError::ParentComponent);
        }
        Ok(Self { root })
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    /// The path of the next dump: `sul-ai-1764300000-000003.dmp`.
    pub fn new_dump_path(&self, process: ProcessKind, unix: u64, number: u32) -> DumpPath {
        let name = format!("{}-{unix}-{number:06}.dmp", process.slug());
        DumpPath {
            path: self.root.join(name),
        }
    }
}

/// A place a dump may be written: inside the crash directory, with a generated name. It cannot be made any other way.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DumpPath {
    path: PathBuf,
}

impl DumpPath {
    pub fn as_path(&self) -> &Path {
        &self.path
    }

    /// The file name (always UTF-8: it is generated here).
    pub fn file_name(&self) -> &str {
        self.path.file_name().and_then(|n| n.to_str()).unwrap_or("")
    }
}

/// Writes a minidump of the current process to `dest`. On Windows this is `MiniDumpWriteDump` (`sul-crash-win`); in tests it
/// is whatever the test wants to write.
pub trait DumpWriter {
    /// Write the dump to `dest` and return the number of bytes written. The file at `dest` must hold exactly that many.
    fn write_minidump(&mut self, dest: &DumpPath) -> io::Result<u64>;
}

/// A dump that was written.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct DumpInfo {
    pub name: String,
    pub bytes: u64,
}

/// Where in writing a dump it went wrong.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Stage {
    /// The crash directory could not be created.
    CreateDir,
    /// The writer failed (permission, no space, or the dump call itself).
    Write,
    /// The writer said it succeeded and the file is not what it said.
    Verify,
}

/// A dump that was not written. Only the stage and the kind of I/O error are kept: an operating-system message often quotes
/// a path, and a path has the account name in it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct DumpFailure {
    pub stage: Stage,
    #[serde(serialize_with = "kind_name")]
    pub kind: io::ErrorKind,
}

fn kind_name<S: serde::Serializer>(kind: &io::ErrorKind, s: S) -> Result<S::Ok, S::Error> {
    s.serialize_str(&kind.to_string())
}

/// Write one dump for `process` into `dir`. The directory is created if it is not there. If the writer fails, or the file
/// is not the size it reported, the partial file is removed (a half-written dump is worse than none: a reader would
/// trust it).
pub fn write_dump(
    dir: &CrashDir,
    writer: &mut dyn DumpWriter,
    process: ProcessKind,
    unix: u64,
    number: u32,
) -> Result<DumpInfo, DumpFailure> {
    fs::create_dir_all(dir.root()).map_err(|e| DumpFailure {
        stage: Stage::CreateDir,
        kind: e.kind(),
    })?;
    let dest = dir.new_dump_path(process, unix, number);
    let discard = |dest: &DumpPath| {
        let _ = fs::remove_file(dest.as_path());
    };
    let bytes = match writer.write_minidump(&dest) {
        Ok(bytes) => bytes,
        Err(e) => {
            discard(&dest);
            return Err(DumpFailure {
                stage: Stage::Write,
                kind: e.kind(),
            });
        }
    };
    match fs::symlink_metadata(dest.as_path()) {
        Ok(meta) if meta.is_file() && meta.len() == bytes && bytes > 0 => Ok(DumpInfo {
            name: dest.file_name().to_owned(),
            bytes,
        }),
        other => {
            discard(&dest);
            Err(DumpFailure {
                stage: Stage::Verify,
                kind: other.err().map_or(io::ErrorKind::InvalidData, |e| e.kind()),
            })
        }
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// Writes a fixed number of bytes where it is told.
    pub struct Bytes(pub usize);

    impl DumpWriter for Bytes {
        fn write_minidump(&mut self, dest: &DumpPath) -> io::Result<u64> {
            fs::write(dest.as_path(), vec![b'M'; self.0])?;
            Ok(self.0 as u64)
        }
    }

    /// Fails the way a full disk does.
    pub struct Full;

    impl DumpWriter for Full {
        fn write_minidump(&mut self, dest: &DumpPath) -> io::Result<u64> {
            // A real writer may leave a partial file behind before it fails.
            fs::write(dest.as_path(), b"MD")?;
            Err(io::Error::new(
                io::ErrorKind::StorageFull,
                "C:\\Users\\Bob\\AppData: disk full",
            ))
        }
    }

    /// Says it wrote more than it did.
    struct Liar;

    impl DumpWriter for Liar {
        fn write_minidump(&mut self, dest: &DumpPath) -> io::Result<u64> {
            fs::write(dest.as_path(), b"short")?;
            Ok(5000)
        }
    }

    struct Nothing;

    impl DumpWriter for Nothing {
        fn write_minidump(&mut self, _: &DumpPath) -> io::Result<u64> {
            Ok(0)
        }
    }

    /// Creates an empty file and reports zero bytes: the sizes agree and the dump is still worthless.
    struct EmptyFile;

    impl DumpWriter for EmptyFile {
        fn write_minidump(&mut self, dest: &DumpPath) -> io::Result<u64> {
            fs::write(dest.as_path(), b"")?;
            Ok(0)
        }
    }

    fn dir() -> (tempfile::TempDir, CrashDir) {
        let tmp = tempfile::tempdir().unwrap();
        let crash = CrashDir::new(tmp.path().join("SUL").join("crashes")).unwrap();
        (tmp, crash)
    }

    #[test]
    fn the_directory_must_be_absolute_and_free_of_parent_components() {
        assert_eq!(CrashDir::new("crashes"), Err(DirError::NotAbsolute));
        assert_eq!(CrashDir::new(""), Err(DirError::NotAbsolute));
        let tmp = tempfile::tempdir().unwrap();
        assert_eq!(
            CrashDir::new(tmp.path().join("..").join("x")),
            Err(DirError::ParentComponent)
        );
        assert!(CrashDir::new(tmp.path()).is_ok());
    }

    #[test]
    fn under_appdata_is_the_one_location_the_spec_names() {
        let tmp = tempfile::tempdir().unwrap();
        let crash = CrashDir::under_appdata(tmp.path()).unwrap();
        assert_eq!(crash.root(), tmp.path().join("SUL").join("crashes"));
        assert!(CrashDir::under_appdata(Path::new("Roaming")).is_err());
    }

    #[test]
    fn a_dump_path_is_inside_the_directory_with_a_generated_name() {
        let (_tmp, crash) = dir();
        for process in ProcessKind::ALL {
            let p = crash.new_dump_path(process, 1_764_300_000, 3);
            assert_eq!(p.as_path().parent(), Some(crash.root()));
            assert_eq!(
                p.file_name(),
                format!("{}-1764300000-000003.dmp", process.slug())
            );
            // Nothing in the name can climb out of the directory.
            assert!(
                p.file_name()
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'.')
            );
        }
    }

    #[test]
    fn a_written_dump_is_reported_with_its_size_and_the_directory_is_created() {
        let (_tmp, crash) = dir();
        assert!(!crash.root().exists());
        let info = write_dump(&crash, &mut Bytes(4096), ProcessKind::SulAi, 100, 1).unwrap();
        assert_eq!(
            info,
            DumpInfo {
                name: "sul-ai-100-000001.dmp".into(),
                bytes: 4096
            }
        );
        assert_eq!(
            fs::metadata(crash.root().join(&info.name)).unwrap().len(),
            4096
        );
    }

    #[test]
    fn a_failed_write_leaves_no_partial_file_and_keeps_no_os_message() {
        let (_tmp, crash) = dir();
        let failure = write_dump(&crash, &mut Full, ProcessKind::Sul, 100, 1).unwrap_err();
        assert_eq!(
            failure,
            DumpFailure {
                stage: Stage::Write,
                kind: io::ErrorKind::StorageFull
            }
        );
        assert_eq!(
            fs::read_dir(crash.root()).unwrap().count(),
            0,
            "the half-written file was removed"
        );
        // The report names the kind of error and nothing that could quote a path.
        let json = serde_json::to_string(&failure).unwrap();
        assert!(!json.contains("Bob") && !json.contains("AppData"), "{json}");
        assert_eq!(json, r#"{"stage":"write","kind":"no storage space"}"#);
    }

    #[test]
    fn a_writer_that_says_more_than_it_wrote_or_wrote_nothing_is_a_failure() {
        let (_tmp, crash) = dir();
        let lied = write_dump(&crash, &mut Liar, ProcessKind::Sul, 100, 1).unwrap_err();
        assert_eq!(lied.stage, Stage::Verify);
        let empty = write_dump(&crash, &mut Nothing, ProcessKind::Sul, 100, 2).unwrap_err();
        assert_eq!(empty.stage, Stage::Verify);
        // An empty file whose size matches what the writer reported is still no dump, and is removed.
        let hollow = write_dump(&crash, &mut EmptyFile, ProcessKind::Sul, 100, 3).unwrap_err();
        assert_eq!(hollow.stage, Stage::Verify);
        assert_eq!(fs::read_dir(crash.root()).unwrap().count(), 0);
    }

    #[test]
    fn an_unusable_directory_is_reported_as_a_create_failure() {
        let tmp = tempfile::tempdir().unwrap();
        // A file where the directory should be.
        let blocker = tmp.path().join("SUL");
        fs::write(&blocker, b"not a directory").unwrap();
        let crash = CrashDir::new(blocker.join("crashes")).unwrap();
        let failure = write_dump(&crash, &mut Bytes(10), ProcessKind::Sul, 1, 1).unwrap_err();
        assert_eq!(failure.stage, Stage::CreateDir);
    }
}
