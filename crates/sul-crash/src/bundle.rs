//! The share-safe diagnostic bundle: draft, preview, approval (Ch. 12 §2.9; decision 0013, P6).
//!
//! The spec wants a bundle the owner can send to someone for help without it carrying who they are. This module is the part
//! that decides **what** goes in and makes sure nothing goes anywhere until the owner has seen it:
//!
//! 1. **Draft.** The caller adds what it collected, one entry at a time. Text goes through the share-safe rules
//!    ([`crate::sanitize`]) on the way in and what was removed is counted per rule. Anything that cannot be cleaned (a
//!    minidump holds the process's memory; a file that is not UTF-8; a file too big to scan) is **opaque**.
//! 2. **Preview.** [`BundleDraft::preview`] says what would be shipped, what was removed from each file (a count per rule,
//!    never the removed text), which files were left out and why, and a SHA-256 digest of the exact bytes.
//! 3. **Approval.** [`BundleDraft::approve`] takes the digest the owner was shown and returns an [`ApprovedBundle`] only if
//!    it is still the digest of what the draft holds. Change anything after the preview (add a file, let a minidump in) and
//!    the old approval no longer matches. Nothing else can make an [`ApprovedBundle`], and nothing that writes or sends a
//!    bundle may take anything else.
//!
//! ```compile_fail,E0451
//! // An approved bundle cannot be made by hand: its fields are private, and the only maker is `BundleDraft::approve`.
//! let _ = sul_crash::bundle::ApprovedBundle { files: Vec::new(), digest: String::new(), created_unix: 0 };
//! ```
//!
//! **Opaque files are left out unless the owner lets them in**, one by one ([`BundleDraft::include_opaque`]). The spec's
//! list of contents includes "crash dumps (last 5)"; a dump cannot be redacted, so by default the bundle carries the
//! redacted crash log instead and the dumps wait for the owner's yes. Included, a file is marked unredacted in the manifest
//! and in the preview.
//!
//! What is not here: the zip container with zstd (needs the `zip` crate, not added; the emitter of `E_DIAG_BUNDLE_WRITE_FAILED`
//! goes with it), the collector that reads the logs, the telemetry ring and the configuration, and the upload (opt-in,
//! default off, not built).

use crate::sanitize::{Hits, Sanitizer};
use serde::Serialize;
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;

/// The manifest every bundle carries as its own entry.
pub const MANIFEST_NAME: &str = "manifest.json";
/// The manifest's `format` field.
pub const FORMAT: &str = "sul-diagnostic-bundle/1";
pub const MAX_ENTRIES: usize = 512;
pub const MAX_NAME_BYTES: usize = 128;
/// Text longer than this is not scanned (the caller should send the last part of a log, not all of it): it is opaque.
pub const MAX_TEXT_BYTES: usize = 16 * 1024 * 1024;
/// Everything in a draft, before redaction.
pub const MAX_TOTAL_BYTES: usize = 256 * 1024 * 1024;

const DIGEST_DOMAIN: &[u8] = b"sul-crash/diagnostic-bundle/v1\0";

/// Why a file cannot be cleaned.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum OpaqueReason {
    /// A minidump: the process's memory, which no rule can read.
    Minidump,
    /// Binary data of any other kind.
    Binary,
    /// Offered as text and is not valid UTF-8.
    NotText,
    /// Offered as text and is longer than [`MAX_TEXT_BYTES`].
    TooLarge,
}

/// How an entry was placed in a draft.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Placed {
    /// Text, cleaned; what was removed.
    Redacted(Hits),
    /// Could not be cleaned: left out until the owner includes it.
    Opaque(OpaqueReason),
}

/// Why an entry could not be added at all.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BundleError {
    /// The name is empty, too long, uses a character outside `A-Z a-z 0-9 . _ - /`, is absolute, has an empty, `.` or `..`
    /// part, or holds something the share-safe rules would remove (a name must not carry the account name).
    BadName,
    /// The name is the manifest's.
    ReservedName,
    /// An entry of this name is already in the draft (names are compared without regard to case: a zip unpacked on Windows
    /// would otherwise overwrite one with the other).
    DuplicateName,
    TooManyEntries,
    /// The draft would hold more than [`MAX_TOTAL_BYTES`].
    TooLarge,
}

/// Why an approval was refused.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ApprovalError {
    /// The digest is not the digest of what the draft holds now: the owner saw something else.
    Stale,
    /// There is nothing to ship but the manifest.
    NothingToShare,
}

enum Body {
    Text {
        text: String,
        hits: Hits,
    },
    Opaque {
        bytes: Vec<u8>,
        reason: OpaqueReason,
        include: bool,
    },
}

struct Entry {
    name: String,
    body: Body,
}

/// What the owner sees for a file that would be shipped.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Shipped {
    pub name: String,
    /// `true` for an opaque file the owner let in.
    pub unredacted: bool,
    pub bytes: u64,
    pub removed: Hits,
}

/// What the owner sees for a file that is left out.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Excluded {
    pub name: String,
    pub reason: OpaqueReason,
    pub bytes: u64,
}

/// Everything the owner is asked to approve.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Preview {
    /// SHA-256 of the exact bytes that would be shipped (hex). What [`BundleDraft::approve`] takes.
    pub digest: String,
    pub shipped: Vec<Shipped>,
    pub excluded: Vec<Excluded>,
    /// What was removed from all the text together.
    pub removed: Hits,
    /// The size of everything shipped, manifest included.
    pub total_bytes: u64,
}

/// A bundle the owner approved: the files to write, and nothing else.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ApprovedBundle {
    files: Vec<(String, Vec<u8>)>,
    digest: String,
    created_unix: u64,
}

impl ApprovedBundle {
    /// `(name, content)`, in name order, the manifest among them.
    pub fn files(&self) -> &[(String, Vec<u8>)] {
        &self.files
    }

    pub fn digest(&self) -> &str {
        &self.digest
    }

    pub fn created_unix(&self) -> u64 {
        self.created_unix
    }
}

#[derive(Serialize)]
struct Manifest<'a> {
    format: &'static str,
    created_unix: u64,
    shipped: &'a [Shipped],
    excluded: &'a [Excluded],
    removed: &'a Hits,
}

/// What a bundle would hold. Built by the caller, previewed, approved.
pub struct BundleDraft {
    sanitizer: Sanitizer,
    created_unix: u64,
    entries: BTreeMap<String, Entry>,
    total_bytes: usize,
    max_total_bytes: usize,
}

struct Assembled {
    files: Vec<(String, Vec<u8>)>,
    shipped: Vec<Shipped>,
    excluded: Vec<Excluded>,
    removed: Hits,
    digest: String,
}

impl BundleDraft {
    pub fn new(sanitizer: Sanitizer, created_unix: u64) -> Self {
        Self {
            sanitizer,
            created_unix,
            entries: BTreeMap::new(),
            total_bytes: 0,
            max_total_bytes: MAX_TOTAL_BYTES,
        }
    }

    /// A smaller total than [`MAX_TOTAL_BYTES`], so a test need not allocate hundreds of megabytes.
    #[cfg(test)]
    fn with_max_total(mut self, bytes: usize) -> Self {
        self.max_total_bytes = bytes;
        self
    }

    fn check_name(&self, name: &str) -> Result<String, BundleError> {
        let ok_chars = name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'-' | b'/'));
        let ok_parts = name
            .split('/')
            .all(|part| !part.is_empty() && part != "." && part != "..");
        if name.is_empty() || name.len() > MAX_NAME_BYTES || !ok_chars || !ok_parts {
            return Err(BundleError::BadName);
        }
        if name.eq_ignore_ascii_case(MANIFEST_NAME) {
            return Err(BundleError::ReservedName);
        }
        // A name is shown, written into the archive and read by someone else: it must not hold what the rules remove.
        if !self.sanitizer.redact(name).hits.is_empty() {
            return Err(BundleError::BadName);
        }
        let key = name.to_ascii_lowercase();
        if self.entries.contains_key(&key) {
            return Err(BundleError::DuplicateName);
        }
        if self.entries.len() >= MAX_ENTRIES {
            return Err(BundleError::TooManyEntries);
        }
        Ok(key)
    }

    fn charge(&mut self, bytes: usize) -> Result<(), BundleError> {
        let total = self
            .total_bytes
            .checked_add(bytes)
            .filter(|t| *t <= self.max_total_bytes)
            .ok_or(BundleError::TooLarge)?;
        self.total_bytes = total;
        Ok(())
    }

    /// Add a file offered as text. It is cleaned if it is UTF-8 and not longer than [`MAX_TEXT_BYTES`]; otherwise it is
    /// kept as opaque (and left out of the bundle until the owner includes it).
    pub fn add_text(&mut self, name: &str, bytes: &[u8]) -> Result<Placed, BundleError> {
        let key = self.check_name(name)?;
        self.charge(bytes.len())?;
        let (body, placed) = if bytes.len() > MAX_TEXT_BYTES {
            (
                Body::opaque(bytes, OpaqueReason::TooLarge),
                Placed::Opaque(OpaqueReason::TooLarge),
            )
        } else if let Ok(text) = std::str::from_utf8(bytes) {
            let redacted = self.sanitizer.redact(text);
            let placed = Placed::Redacted(redacted.hits.clone());
            (
                Body::Text {
                    text: redacted.text,
                    hits: redacted.hits,
                },
                placed,
            )
        } else {
            (
                Body::opaque(bytes, OpaqueReason::NotText),
                Placed::Opaque(OpaqueReason::NotText),
            )
        };
        self.entries.insert(
            key,
            Entry {
                name: name.to_owned(),
                body,
            },
        );
        Ok(placed)
    }

    /// Add a file that cannot be cleaned (a minidump, other binary data). It is left out until the owner includes it.
    pub fn add_opaque(
        &mut self,
        name: &str,
        bytes: &[u8],
        reason: OpaqueReason,
    ) -> Result<(), BundleError> {
        let key = self.check_name(name)?;
        self.charge(bytes.len())?;
        self.entries.insert(
            key,
            Entry {
                name: name.to_owned(),
                body: Body::opaque(bytes, reason),
            },
        );
        Ok(())
    }

    /// The owner lets an opaque file in (or takes it out again). Returns `false` if there is no opaque file of that name.
    pub fn include_opaque(&mut self, name: &str, include: bool) -> bool {
        match self.entries.get_mut(&name.to_ascii_lowercase()) {
            Some(Entry {
                body: Body::Opaque { include: flag, .. },
                ..
            }) => {
                *flag = include;
                true
            }
            _ => false,
        }
    }

    /// The cleaned text of a text entry: what the owner can read to see exactly what would be shipped.
    pub fn redacted_text(&self, name: &str) -> Option<&str> {
        match self.entries.get(&name.to_ascii_lowercase()) {
            Some(Entry {
                body: Body::Text { text, .. },
                ..
            }) => Some(text),
            _ => None,
        }
    }

    fn assemble(&self) -> Assembled {
        let mut files: Vec<(String, Vec<u8>)> = Vec::new();
        let mut shipped = Vec::new();
        let mut excluded = Vec::new();
        let mut removed = Hits::default();
        for entry in self.entries.values() {
            match &entry.body {
                Body::Text { text, hits } => {
                    removed.merge(hits);
                    shipped.push(Shipped {
                        name: entry.name.clone(),
                        unredacted: false,
                        bytes: text.len() as u64,
                        removed: hits.clone(),
                    });
                    files.push((entry.name.clone(), text.clone().into_bytes()));
                }
                Body::Opaque {
                    bytes,
                    include: true,
                    ..
                } => {
                    shipped.push(Shipped {
                        name: entry.name.clone(),
                        unredacted: true,
                        bytes: bytes.len() as u64,
                        removed: Hits::default(),
                    });
                    files.push((entry.name.clone(), bytes.clone()));
                }
                Body::Opaque {
                    bytes,
                    reason,
                    include: false,
                } => excluded.push(Excluded {
                    name: entry.name.clone(),
                    reason: *reason,
                    bytes: bytes.len() as u64,
                }),
            }
        }
        shipped.sort_by(|a, b| a.name.cmp(&b.name));
        excluded.sort_by(|a, b| a.name.cmp(&b.name));
        let manifest = Manifest {
            format: FORMAT,
            created_unix: self.created_unix,
            shipped: &shipped,
            excluded: &excluded,
            removed: &removed,
        };
        // A manifest of plain strings and numbers always serialises.
        let manifest = serde_json::to_vec_pretty(&manifest).unwrap_or_default();
        files.push((MANIFEST_NAME.to_owned(), manifest));
        files.sort_by(|a, b| a.0.cmp(&b.0));
        let digest = digest_of(&files);
        Assembled {
            files,
            shipped,
            excluded,
            removed,
            digest,
        }
    }

    /// What the owner is asked to approve.
    pub fn preview(&self) -> Preview {
        let a = self.assemble();
        Preview {
            total_bytes: a.files.iter().map(|(_, b)| b.len() as u64).sum(),
            digest: a.digest,
            shipped: a.shipped,
            excluded: a.excluded,
            removed: a.removed,
        }
    }

    /// The owner approved the preview whose digest is `seen_digest`. Refused if the draft has changed since.
    pub fn approve(&self, seen_digest: &str) -> Result<ApprovedBundle, ApprovalError> {
        let a = self.assemble();
        if !seen_digest.trim().eq_ignore_ascii_case(&a.digest) {
            return Err(ApprovalError::Stale);
        }
        if a.shipped.is_empty() {
            return Err(ApprovalError::NothingToShare);
        }
        Ok(ApprovedBundle {
            files: a.files,
            digest: a.digest,
            created_unix: self.created_unix,
        })
    }
}

impl Body {
    fn opaque(bytes: &[u8], reason: OpaqueReason) -> Self {
        Self::Opaque {
            bytes: bytes.to_vec(),
            reason,
            include: false,
        }
    }
}

/// SHA-256 over the files, each framed by the length of its name and of its content, so that moving a byte from one file to
/// the next, or renaming, changes it.
fn digest_of(files: &[(String, Vec<u8>)]) -> String {
    let mut hasher = Sha256::new();
    hasher.update(DIGEST_DOMAIN);
    hasher.update((files.len() as u64).to_le_bytes());
    for (name, bytes) in files {
        hasher.update((name.len() as u64).to_le_bytes());
        hasher.update(name.as_bytes());
        hasher.update((bytes.len() as u64).to_le_bytes());
        hasher.update(bytes);
    }
    hex::encode(hasher.finalize())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sanitize::{Identity, Rule};

    fn sanitizer() -> Sanitizer {
        Sanitizer::new(Identity {
            user_names: vec!["bobsmith".into()],
            machine_names: vec!["BOB-PC".into()],
        })
    }

    fn draft() -> BundleDraft {
        BundleDraft::new(sanitizer(), 1_764_300_000)
    }

    fn names(files: &[(String, Vec<u8>)]) -> Vec<&str> {
        files.iter().map(|(n, _)| n.as_str()).collect()
    }

    #[test]
    fn text_is_cleaned_and_what_was_removed_is_counted_per_file_and_in_all() {
        let mut d = draft();
        let placed = d
            .add_text(
                "logs/sul.log",
                br"opened C:\Users\bobsmith\x for bob@example.com and eve@example.org",
            )
            .unwrap();
        let Placed::Redacted(hits) = placed else {
            panic!("not redacted")
        };
        assert_eq!((hits.get(Rule::Email), hits.get(Rule::UserPath)), (2, 1));
        d.add_text("logs/clean.log", b"nothing here").unwrap();
        let p = d.preview();
        assert_eq!(p.shipped.len(), 2);
        let sul = p.shipped.iter().find(|s| s.name == "logs/sul.log").unwrap();
        assert_eq!(sul.removed.total(), 3);
        assert!(!sul.unredacted);
        assert_eq!(
            p.shipped
                .iter()
                .find(|s| s.name == "logs/clean.log")
                .unwrap()
                .removed
                .total(),
            0
        );
        assert_eq!(p.removed.total(), 3);
        let shown = d.redacted_text("logs/sul.log").unwrap();
        assert!(
            shown.contains("<redacted:email>")
                && !shown.contains("bobsmith")
                && !shown.contains("example.com"),
            "{shown}"
        );
        assert_eq!(d.redacted_text("LOGS/SUL.LOG"), Some(shown));
    }

    #[test]
    fn a_minidump_is_left_out_until_the_owner_lets_it_in_and_then_it_is_marked() {
        let mut d = draft();
        d.add_text("crash.jsonl", b"{}").unwrap();
        d.add_opaque(
            "crashes/sul-1-000001.dmp",
            b"MDMP....memory....",
            OpaqueReason::Minidump,
        )
        .unwrap();
        let before = d.preview();
        assert_eq!(
            before
                .shipped
                .iter()
                .map(|s| s.name.as_str())
                .collect::<Vec<_>>(),
            vec!["crash.jsonl"]
        );
        assert_eq!(
            before.excluded,
            vec![Excluded {
                name: "crashes/sul-1-000001.dmp".into(),
                reason: OpaqueReason::Minidump,
                bytes: 18
            }]
        );
        assert!(d.include_opaque("crashes/sul-1-000001.dmp", true));
        let after = d.preview();
        assert_ne!(before.digest, after.digest);
        assert!(after.excluded.is_empty());
        let dump = after
            .shipped
            .iter()
            .find(|s| s.name.ends_with(".dmp"))
            .unwrap();
        assert!(dump.unredacted);
        // Taken out again: back to the first digest.
        assert!(d.include_opaque("crashes/sul-1-000001.dmp", false));
        assert_eq!(d.preview().digest, before.digest);
        // Only opaque entries can be toggled.
        assert!(!d.include_opaque("crash.jsonl", true));
        assert!(!d.include_opaque("nothing.dmp", true));
    }

    #[test]
    fn text_that_cannot_be_cleaned_becomes_opaque() {
        let mut d = draft();
        assert_eq!(
            d.add_text("a.log", &[0xff, 0xfe, b'h', 0x00]).unwrap(),
            Placed::Opaque(OpaqueReason::NotText)
        );
        let big = vec![b'x'; MAX_TEXT_BYTES + 1];
        assert_eq!(
            d.add_text("big.log", &big).unwrap(),
            Placed::Opaque(OpaqueReason::TooLarge)
        );
        let exactly = vec![b'x'; MAX_TEXT_BYTES];
        assert!(matches!(
            d.add_text("fits.log", &exactly).unwrap(),
            Placed::Redacted(_)
        ));
        let p = d.preview();
        let reasons: Vec<_> = p
            .excluded
            .iter()
            .map(|e| (e.name.as_str(), e.reason))
            .collect();
        assert_eq!(
            reasons,
            vec![
                ("a.log", OpaqueReason::NotText),
                ("big.log", OpaqueReason::TooLarge)
            ]
        );
        assert_eq!(p.shipped.len(), 1);
    }

    #[test]
    fn names_that_could_carry_something_or_climb_out_are_refused() {
        let mut d = draft();
        for bad in [
            "",
            "/etc/passwd",
            "../x",
            "a/../x",
            "a//b",
            "a/./b",
            "a/",
            "back\\slash",
            "C:x",
            "naïve.log",
            "with space.log",
            "bobsmith-log.txt",
            "logs/BOB-PC.txt",
            "nul\0.log",
            &"x".repeat(MAX_NAME_BYTES + 1),
        ] {
            assert_eq!(
                d.add_text(bad, b"x").unwrap_err(),
                BundleError::BadName,
                "{bad:?}"
            );
        }
        assert_eq!(
            d.add_text("manifest.json", b"{}").unwrap_err(),
            BundleError::ReservedName
        );
        assert_eq!(
            d.add_text("Manifest.JSON", b"{}").unwrap_err(),
            BundleError::ReservedName
        );
        d.add_text("logs/a.log", b"x").unwrap();
        assert_eq!(
            d.add_text("logs/a.log", b"y").unwrap_err(),
            BundleError::DuplicateName
        );
        assert_eq!(
            d.add_text("LOGS/A.LOG", b"y").unwrap_err(),
            BundleError::DuplicateName
        );
        assert_eq!(
            d.add_opaque("Logs/A.log", b"y", OpaqueReason::Binary)
                .unwrap_err(),
            BundleError::DuplicateName
        );
        // Refused entries left nothing behind.
        assert_eq!(d.preview().shipped.len(), 1);
        assert_eq!(MAX_NAME_BYTES, "x".repeat(MAX_NAME_BYTES).len());
        assert!(d.add_text(&"x".repeat(MAX_NAME_BYTES), b"x").is_ok());
    }

    #[test]
    fn the_number_of_entries_and_their_total_size_are_bounded() {
        let mut d = draft();
        for i in 0..MAX_ENTRIES {
            d.add_text(&format!("f{i}.log"), b"x").unwrap();
        }
        assert_eq!(
            d.add_text("one-more.log", b"x").unwrap_err(),
            BundleError::TooManyEntries
        );

        let mut d = draft().with_max_total(1000);
        d.add_opaque("a.bin", &[0u8; 490], OpaqueReason::Binary)
            .unwrap();
        d.add_opaque("b.bin", &[0u8; 490], OpaqueReason::Binary)
            .unwrap();
        assert_eq!(
            d.add_opaque("c.bin", &[0u8; 21], OpaqueReason::Binary)
                .unwrap_err(),
            BundleError::TooLarge
        );
        assert_eq!(
            d.add_text("c.log", &[b'x'; 21]).unwrap_err(),
            BundleError::TooLarge
        );
        // A refused file was not counted: exactly the rest still fits.
        d.add_opaque("c.bin", &[0u8; 20], OpaqueReason::Binary)
            .unwrap();
        assert_eq!(
            d.add_opaque("d.bin", b"x", OpaqueReason::Binary)
                .unwrap_err(),
            BundleError::TooLarge
        );
        assert_eq!(d.preview().excluded.len(), 3);
    }

    #[test]
    fn only_the_digest_the_owner_saw_approves_and_a_change_makes_it_stale() {
        let mut d = draft();
        d.add_text("logs/sul.log", b"hello bob@example.com")
            .unwrap();
        let seen = d.preview().digest;
        let approved = d.approve(&seen).unwrap();
        assert_eq!(approved.digest(), seen);
        assert_eq!(approved.created_unix(), 1_764_300_000);
        assert_eq!(
            names(approved.files()),
            vec!["logs/sul.log", "manifest.json"]
        );
        assert_eq!(approved.files()[0].1, b"hello <redacted:email>".to_vec());
        // Upper case and surrounding space in the digest are the same digest.
        assert!(
            d.approve(&format!(" {} ", seen.to_ascii_uppercase()))
                .is_ok()
        );
        // Not the digest, or a prefix of it.
        assert_eq!(d.approve("").unwrap_err(), ApprovalError::Stale);
        assert_eq!(
            d.approve(&seen[..seen.len() - 1]).unwrap_err(),
            ApprovalError::Stale
        );
        assert_eq!(
            d.approve(&"0".repeat(64)).unwrap_err(),
            ApprovalError::Stale
        );
        // Anything added after the preview makes the old approval stale.
        d.add_text("logs/extra.log", b"later").unwrap();
        assert_eq!(d.approve(&seen).unwrap_err(), ApprovalError::Stale);
        // So does a file that is left out: the manifest lists it, and the owner saw a list without it.
        let seen2 = d.preview().digest;
        d.add_opaque("c.dmp", b"MDMP", OpaqueReason::Minidump)
            .unwrap();
        assert_eq!(d.approve(&seen2).unwrap_err(), ApprovalError::Stale);
    }

    #[test]
    fn an_excluded_file_is_listed_in_the_manifest_so_the_digest_covers_the_list() {
        let mut d = draft();
        d.add_text("a.log", b"x").unwrap();
        let without = d.preview().digest;
        d.add_opaque("c.dmp", b"MDMP", OpaqueReason::Minidump)
            .unwrap();
        let with = d.preview().digest;
        assert_ne!(without, with);
        let approved = d.approve(&with).unwrap();
        let manifest: serde_json::Value = serde_json::from_slice(
            &approved
                .files()
                .iter()
                .find(|(n, _)| n == MANIFEST_NAME)
                .unwrap()
                .1,
        )
        .unwrap();
        assert_eq!(manifest["format"], FORMAT);
        assert_eq!(manifest["created_unix"], 1_764_300_000u64);
        assert_eq!(manifest["excluded"][0]["name"], "c.dmp");
        assert_eq!(manifest["excluded"][0]["reason"], "minidump");
        assert_eq!(manifest["shipped"][0]["name"], "a.log");
    }

    #[test]
    fn nothing_but_the_manifest_is_nothing_to_share() {
        let mut d = draft();
        assert_eq!(
            d.approve(&d.preview().digest).unwrap_err(),
            ApprovalError::NothingToShare
        );
        d.add_opaque("c.dmp", b"MDMP", OpaqueReason::Minidump)
            .unwrap();
        assert_eq!(
            d.approve(&d.preview().digest).unwrap_err(),
            ApprovalError::NothingToShare
        );
        assert!(d.include_opaque("c.dmp", true));
        assert!(d.approve(&d.preview().digest).is_ok());
    }

    #[test]
    fn the_digest_depends_on_content_names_and_where_one_file_ends() {
        let make = |files: &[(&str, &str)]| {
            let mut d = draft();
            for (n, c) in files {
                d.add_text(n, c.as_bytes()).unwrap();
            }
            d.preview().digest
        };
        let base = make(&[("a.log", "x"), ("b.log", "y")]);
        assert_eq!(
            base,
            make(&[("b.log", "y"), ("a.log", "x")]),
            "the order of adding does not matter"
        );
        assert_eq!(
            base,
            make(&[("a.log", "x"), ("b.log", "y")]),
            "and it is repeatable"
        );
        assert_ne!(base, make(&[("a.log", "x"), ("b.log", "z")]));
        assert_ne!(base, make(&[("a.log", "x"), ("c.log", "y")]));
        // Moving a byte across the boundary between two files is a different bundle.
        assert_ne!(
            make(&[("a.log", "ab"), ("b.log", "c")]),
            make(&[("a.log", "a"), ("b.log", "bc")])
        );
        assert_eq!(base.len(), 64);
        assert!(
            base.bytes()
                .all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase())
        );
    }

    fn file(name: &str, content: &[u8]) -> (String, Vec<u8>) {
        (name.to_owned(), content.to_vec())
    }

    #[test]
    fn the_digest_function_cannot_be_confused_by_moving_bytes_between_fields() {
        // The manifest already lists every name and size, so a draft is protected twice; the framing is checked on its own.
        assert_ne!(
            digest_of(&[file("a", b"x")]),
            digest_of(&[file("b", b"x")]),
            "the name counts"
        );
        assert_ne!(
            digest_of(&[file("a", b"x")]),
            digest_of(&[file("a", b"y")]),
            "the content counts"
        );
        assert_ne!(
            digest_of(&[file("a", b"x")]),
            digest_of(&[file("a", b"x"), file("b", b"")]),
            "the count counts"
        );
        // A name that ends with the bytes of a length field, against a name that is shorter and a content that starts with
        // them: the same stream without a length in front of the name.
        let mut longer_name = String::from("a");
        longer_name.push('\u{8}');
        longer_name.push_str(&"\0".repeat(7));
        assert_ne!(
            digest_of(&[file("a", &[0u8; 8])]),
            digest_of(&[file(&longer_name, b"")]),
            "the length of the name is part of the digest"
        );
        // Content that holds the next file's header, against that file: the same stream without a length behind the content.
        let mut swallowed = 1u64.to_le_bytes().to_vec();
        swallowed.push(b'b');
        assert_ne!(
            digest_of(&[file("a", b""), file("b", &swallowed)]),
            digest_of(&[file("a", &swallowed), file("b", b"")]),
            "the length of the content is part of the digest"
        );
    }

    #[test]
    fn nothing_the_rules_remove_is_in_any_file_of_an_approved_bundle() {
        let secrets = [
            "https://discord.com/api/webhooks/123456789012345678/abcDEFghiJKLmnoPQRstuVWXyz0123456789_-abcdefgh",
            "https://user:hunter2pass@example.com/x",
            "token=Zk3Lm9Qw8Xr2Tn5Vb7Yc",
            "carol@example.net",
            r"C:\Users\bobsmith\Desktop",
            "bobsmith",
            "BOB-PC",
            "76561198012345678",
            "2001:db8:85a3::8a2e:370:7334",
            "203.0.113.77",
        ];
        let mut d = draft();
        d.add_text("logs/all.log", secrets.join("\n").as_bytes())
            .unwrap();
        d.add_text(
            "config/settings.toml",
            format!("owner = \"{}\"", secrets[3]).as_bytes(),
        )
        .unwrap();
        let approved = d.approve(&d.preview().digest).unwrap();
        for (name, content) in approved.files() {
            let text = String::from_utf8(content.clone()).unwrap();
            for secret in [
                "hunter2pass",
                "abcDEFghiJKLmnoPQRstuVWXyz",
                "Zk3Lm9Qw8Xr2Tn5Vb7Yc",
                "carol@example.net",
                "bobsmith",
                "BOB-PC",
                "76561198012345678",
                "2001:db8",
                "203.0.113.77",
            ] {
                assert!(!text.contains(secret), "{secret} is in {name}: {text}");
            }
        }
    }
}
