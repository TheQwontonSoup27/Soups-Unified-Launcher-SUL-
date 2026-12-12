//! The failure code `sul-ipc` raises, as `SUL-LEDGER/failures.md` gives it.
//!
//! | Code                  | Ledger letter | Trigger         | Recovery the spec names                                 |
//! |-----------------------|---------------|-----------------|---------------------------------------------------------|
//! | `E_IPC_CHANNEL_DEAD`  | C             | IPC channel dead | Recreate channel, replay last message, 3× fail → degraded |
//!
//! The letter is the one in the code's own row of the ledger (D-152). A test reads `SUL-LEDGER/failures.md` and fails if
//! the row disagrees with this file, and if the ledger holds an `E_IPC_*` code this file does not know. The other codes a
//! ring user meets are not this crate's: `E_WIRE_*` belong to `sul-wire` (frame and ring view) and the supervisor of a
//! panicking `sul-ipc.exe` is Mode E (`sul-crash`).

use sul_ipc_types::FailureMode;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum IpcCode {
    /// The ring cannot be trusted or has been re-created: the channel has to be re-created.
    ChannelDead,
}

impl IpcCode {
    pub const ALL: [IpcCode; 1] = [Self::ChannelDead];

    /// The code as written in the ledger and in logs.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::ChannelDead => "E_IPC_CHANNEL_DEAD",
        }
    }

    /// The ledger's trigger column.
    pub const fn trigger(self) -> &'static str {
        match self {
            Self::ChannelDead => "IPC channel dead",
        }
    }

    /// What the spec says should happen. The crate reports and the caller acts: this is the sentence a caller or a person
    /// reads. [`crate::supervise`] holds the part that can be decided without a process: the re-creation and the count.
    pub const fn recovery(self) -> &'static str {
        match self {
            Self::ChannelDead => "Recreate channel, replay last message, 3× fail → degraded.",
        }
    }

    /// The failure mode the ledger gives this code's row.
    pub const fn failure_mode(self) -> FailureMode {
        match self {
            Self::ChannelDead => FailureMode::ModeC,
        }
    }

    pub fn from_code(code: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|known| known.as_str() == code)
    }
}

impl core::fmt::Display for IpcCode {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.write_str(self.as_str())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    fn ledger() -> String {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../SUL-LEDGER/failures.md");
        // The ledger escapes underscores for Markdown (`E\_IPC\_CHANNEL\_DEAD`) and separates columns with tabs.
        std::fs::read_to_string(&path)
            .expect("SUL-LEDGER/failures.md")
            .replace("\r\n", "\n")
            .replace('\\', "")
    }

    fn letter(mode: FailureMode) -> &'static str {
        match mode {
            FailureMode::ModeA => "A",
            FailureMode::ModeB => "B",
            FailureMode::ModeC => "C",
            FailureMode::ModeD => "D",
            FailureMode::ModeE => "E",
            FailureMode::ModeF => "F",
        }
    }

    #[test]
    fn codes_round_trip() {
        for code in IpcCode::ALL {
            assert_eq!(IpcCode::from_code(code.as_str()), Some(code));
            assert_eq!(code.to_string(), code.as_str());
        }
        assert_eq!(IpcCode::from_code("E_IPC_UNKNOWN"), None);
        assert_eq!(IpcCode::from_code("e_ipc_channel_dead"), None);
    }

    /// The ledger is the source of truth (README, D-152): the row must agree on the letter, the trigger and the recovery,
    /// and a code with no row at all is a failure too.
    #[test]
    fn the_ledger_row_agrees_with_the_code() {
        let plain = ledger();
        for code in IpcCode::ALL {
            let mut rows = 0;
            for line in plain.lines() {
                let mut cells = line.split('\t');
                if cells.next() != Some(code.as_str()) {
                    continue;
                }
                rows += 1;
                assert_eq!(
                    cells.next().map(str::trim),
                    Some(letter(code.failure_mode())),
                    "{}: the ledger's letter",
                    code.as_str()
                );
                assert_eq!(
                    cells.next().map(str::trim),
                    Some(code.trigger()),
                    "{}: the ledger's trigger",
                    code.as_str()
                );
                assert_eq!(
                    cells.next().map(str::trim),
                    Some(code.recovery()),
                    "{}: the ledger's recovery",
                    code.as_str()
                );
            }
            assert_eq!(
                rows,
                1,
                "{} must have exactly one row in failures.md",
                code.as_str()
            );
        }
    }

    /// The other direction: an `E_IPC_*` code in the ledger and not here would never be raised.
    #[test]
    fn every_ipc_code_in_the_ledger_is_known_here() {
        let mut seen = std::collections::BTreeSet::new();
        for line in ledger().lines() {
            if let Some(first) = line.split('\t').next()
                && first.starts_with("E_IPC_")
                && line.contains('\t')
            {
                seen.insert(first.to_owned());
            }
        }
        assert!(!seen.is_empty());
        for name in &seen {
            assert!(
                IpcCode::from_code(name).is_some(),
                "{name} is in the ledger but not in IpcCode"
            );
        }
    }
}
