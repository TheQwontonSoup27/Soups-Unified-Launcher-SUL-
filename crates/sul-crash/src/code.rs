//! The failure codes `sul-crash` raises, as `SUL-LEDGER/failures.md` and Ch. 12 give them.
//!
//! | Code                          | Ledger letter | Trigger                                        | Recovery the spec names                                          |
//! |-------------------------------|---------------|------------------------------------------------|------------------------------------------------------------------|
//! | `E_CRASH_DUMP_WRITE_FAILED`   | none          | `MiniDumpWriteDump` fails (permissions, disk full) | Log to event log; process continues / terminates per its panic mode |
//! | `E_DIAG_BUNDLE_WRITE_FAILED`  | none          | Zip write fails (disk full)                    | Log; user notified; partial bundle offered                       |
//!
//! The letter is the one in the code's own row of the ledger (D-152). Both rows read "—": they are failures of writing
//! a file, not of a model, a channel or a subsystem, so there is nothing to retry or restart and no [`FailureMode`].
//!
//! A test reads `SUL-LEDGER/failures.md` and fails if either row disagrees with this file on the letter or the trigger, and
//! if the ledger holds an `E_CRASH_*` code this file does not know (a code that is in the ledger and never raised).

use serde::{Deserialize, Serialize};
use sul_ipc_types::FailureMode;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CrashCode {
    /// The minidump could not be written: no permission, no space, or the writer itself failed.
    DumpWriteFailed,
    /// The diagnostics bundle could not be written out.
    BundleWriteFailed,
}

impl CrashCode {
    pub const ALL: [CrashCode; 2] = [Self::DumpWriteFailed, Self::BundleWriteFailed];

    /// The code as written in the ledger and in logs.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::DumpWriteFailed => "E_CRASH_DUMP_WRITE_FAILED",
            Self::BundleWriteFailed => "E_DIAG_BUNDLE_WRITE_FAILED",
        }
    }

    /// The ledger's trigger column.
    pub const fn trigger(self) -> &'static str {
        match self {
            Self::DumpWriteFailed => "MiniDumpWriteDump fails (permissions, disk full)",
            Self::BundleWriteFailed => "Zip write fails (disk full)",
        }
    }

    /// What the spec says should happen. The crate reports and the caller acts (the same split as the watchdog, decision
    /// 0014): this is the sentence a caller or a person reads, not something the crate does.
    pub const fn recovery(self) -> &'static str {
        match self {
            Self::DumpWriteFailed => {
                "Log to event log; process continues / terminates per its panic mode"
            }
            Self::BundleWriteFailed => "Log; user notified; partial bundle offered",
        }
    }

    /// The failure mode the ledger gives this code's row, if it gives one. Neither does.
    pub const fn failure_mode(self) -> Option<FailureMode> {
        match self {
            Self::DumpWriteFailed | Self::BundleWriteFailed => None,
        }
    }

    pub fn from_code(text: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|c| c.as_str() == text)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    fn ledger() -> String {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../SUL-LEDGER/failures.md");
        // The ledger escapes underscores for Markdown (`E\_CRASH\_DUMP\_WRITE\_FAILED`) and separates columns with tabs.
        std::fs::read_to_string(&path)
            .expect("SUL-LEDGER/failures.md")
            .replace("\r\n", "\n")
            .replace('\\', "")
    }

    #[test]
    fn codes_round_trip_and_are_distinct() {
        for code in CrashCode::ALL {
            assert_eq!(CrashCode::from_code(code.as_str()), Some(code));
            assert_eq!(code.failure_mode(), None);
        }
        assert_eq!(CrashCode::from_code("E_CRASH_UNKNOWN"), None);
        assert_eq!(CrashCode::from_code("e_crash_dump_write_failed"), None);
        assert_ne!(
            CrashCode::DumpWriteFailed.as_str(),
            CrashCode::BundleWriteFailed.as_str()
        );
    }

    /// The ledger is the source of truth (README, D-152): each row must agree on the letter and on the trigger, and a code
    /// with no row at all is a failure too.
    #[test]
    fn the_ledger_rows_agree_with_the_codes() {
        let plain = ledger();
        for code in CrashCode::ALL {
            let mut rows = 0;
            for line in plain.lines() {
                let mut cells = line.split('\t');
                if cells.next() != Some(code.as_str()) {
                    continue;
                }
                rows += 1;
                assert_eq!(
                    cells.next().expect("a letter column").trim(),
                    "—",
                    "{} letter",
                    code.as_str()
                );
                assert_eq!(
                    cells.next().expect("a trigger column").trim(),
                    code.trigger(),
                    "{} trigger",
                    code.as_str()
                );
                // The recovery column starts with the same words (the ledger ends it with a full stop).
                let recovery = cells
                    .next()
                    .expect("a recovery column")
                    .trim()
                    .trim_end_matches('.');
                assert_eq!(recovery, code.recovery(), "{} recovery", code.as_str());
            }
            assert_eq!(
                rows,
                1,
                "{} must have exactly one row in failures.md",
                code.as_str()
            );
        }
    }

    /// The other direction: a crash code in the ledger and not here would never be raised.
    #[test]
    fn every_crash_code_in_the_ledger_is_known_here() {
        let mut seen = std::collections::BTreeSet::new();
        for line in ledger().lines() {
            if let Some(first) = line.split('\t').next()
                && first.starts_with("E_CRASH_")
                && line.contains('\t')
            {
                seen.insert(first.to_owned());
            }
        }
        assert!(!seen.is_empty());
        for name in &seen {
            assert!(
                CrashCode::from_code(name).is_some(),
                "{name} is in the ledger but not in CrashCode"
            );
        }
    }
}
