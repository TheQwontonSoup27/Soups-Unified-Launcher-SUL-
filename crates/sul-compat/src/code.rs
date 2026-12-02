//! The failure codes this validator raises, as `SUL-LEDGER/failures.md` gives them.
//!
//! | Code                              | Ledger mode          | Raised for                                                       |
//! |-----------------------------------|----------------------|------------------------------------------------------------------|
//! | `E_CFG`                           | `— (startup abort)`  | Any validator rule that rejects the configuration                |
//! | `E_SPEC_CHAIN_UNTERMINATED`       | `— (validator)`      | A speculation chain that does not end in `"none"` (rule 1)       |
//! | `E_RELEASE_FEATURE_MISMATCH`      | `C`                  | A toggle from a later release class than the binary (rule 32)    |
//! | `E_ROUTING_VIRTUAL_CABLE_MISSING` | `B`                  | The routing matrix is on and no virtual cable is there (§5.1)    |
//! | `E_VOICE_FX_NEURAL_VC_TOO_SLOW`   | `informational`      | `neural_vc` is on and the A.88 gate has not passed (§5.1)        |
//! | `E_MUSIC_DEVICE_CONFLICT`         | `B`                  | Exclusive music mode while loopback holds the device (§5.1)      |
//! | `E_GB_ACCURACY_GATE_FAILED`       | `B`                  | `sul_gb` selected and the A.90 gate has not passed (§5.1)        |
//!
//! The mode is the second column of the code's row in the ledger, written as the ledger writes it (D-152: code reports the
//! row's letter, never one inferred from a definition). Only the three rows with a letter have a [`FailureMode`]; a startup
//! abort, a validator error and an informational entry are not recovery modes.
//!
//! Other codes that appear in the spec's matrix (`E_KV_ASYMMETRIC_FA`, `E_MEDUSA_*`, `E_SPEC_TYPE_UNSET`, `E_UNKNOWN_ARCH`,
//! `E_REFUSAL_POLICY` and others) are not raised here: their rules name keys that no chapter defines, or are decided at run
//! time by the module that owns them (see [`crate::coverage`]).
//!
//! A test reads `SUL-LEDGER/failures.md` and fails if any row for these codes disagrees with this file.

use serde::{Serialize, Serializer};
use sul_ipc_types::FailureMode;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum CompatCode {
    /// A rule rejected the configuration: startup aborts, nothing degrades silently.
    Cfg,
    /// A speculation chain that does not end in `"none"`.
    SpecChainUnterminated,
    /// A feature toggle enabled that the installed release class does not have.
    ReleaseFeatureMismatch,
    /// The audio routing matrix is on and no virtual cable was detected.
    RoutingVirtualCableMissing,
    /// `neural_vc` is on and the A.88 CPU gate has not passed.
    VoiceFxNeuralVcTooSlow,
    /// Exclusive music mode is on while the loopback capture holds the same device.
    MusicDeviceConflict,
    /// `sul_gb` is selected and the A.90 accuracy gate has not passed.
    GbAccuracyGateFailed,
}

impl CompatCode {
    pub const ALL: [CompatCode; 7] = [
        Self::Cfg,
        Self::SpecChainUnterminated,
        Self::ReleaseFeatureMismatch,
        Self::RoutingVirtualCableMissing,
        Self::VoiceFxNeuralVcTooSlow,
        Self::MusicDeviceConflict,
        Self::GbAccuracyGateFailed,
    ];

    /// The code as written in the ledger and in logs.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Cfg => "E_CFG",
            Self::SpecChainUnterminated => "E_SPEC_CHAIN_UNTERMINATED",
            Self::ReleaseFeatureMismatch => "E_RELEASE_FEATURE_MISMATCH",
            Self::RoutingVirtualCableMissing => "E_ROUTING_VIRTUAL_CABLE_MISSING",
            Self::VoiceFxNeuralVcTooSlow => "E_VOICE_FX_NEURAL_VC_TOO_SLOW",
            Self::MusicDeviceConflict => "E_MUSIC_DEVICE_CONFLICT",
            Self::GbAccuracyGateFailed => "E_GB_ACCURACY_GATE_FAILED",
        }
    }

    /// The ledger's mode column, exactly as the ledger writes it.
    pub const fn ledger_mode(self) -> &'static str {
        match self {
            Self::Cfg => "— (startup abort)",
            Self::SpecChainUnterminated => "— (validator)",
            Self::ReleaseFeatureMismatch => "C",
            Self::RoutingVirtualCableMissing
            | Self::MusicDeviceConflict
            | Self::GbAccuracyGateFailed => "B",
            Self::VoiceFxNeuralVcTooSlow => "informational",
        }
    }

    /// The recovery mode the ledger gives this code's row, when it gives a letter.
    pub const fn failure_mode(self) -> Option<FailureMode> {
        match self {
            Self::ReleaseFeatureMismatch => Some(FailureMode::ModeC),
            Self::RoutingVirtualCableMissing
            | Self::MusicDeviceConflict
            | Self::GbAccuracyGateFailed => Some(FailureMode::ModeB),
            Self::Cfg | Self::SpecChainUnterminated | Self::VoiceFxNeuralVcTooSlow => None,
        }
    }

    pub fn from_code(text: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|c| c.as_str() == text)
    }
}

impl Serialize for CompatCode {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(self.as_str())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    fn ledger() -> String {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../SUL-LEDGER/failures.md");
        // The ledger escapes underscores for Markdown (`E\_CFG`) and separates columns with tabs.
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
    fn codes_round_trip_and_are_distinct() {
        let mut seen = std::collections::BTreeSet::new();
        for code in CompatCode::ALL {
            assert_eq!(CompatCode::from_code(code.as_str()), Some(code));
            assert!(seen.insert(code.as_str()), "duplicate {}", code.as_str());
        }
        assert_eq!(CompatCode::from_code("E_CFG_X"), None);
        assert_eq!(CompatCode::from_code("e_cfg"), None);
    }

    #[test]
    fn a_letter_is_given_exactly_where_the_ledger_gives_one() {
        for code in CompatCode::ALL {
            let is_letter = code.ledger_mode().len() == 1
                && code.ledger_mode().chars().all(|c| c.is_ascii_uppercase());
            assert_eq!(
                code.failure_mode().is_some(),
                is_letter,
                "{}",
                code.as_str()
            );
            if let Some(mode) = code.failure_mode() {
                assert_eq!(letter(mode), code.ledger_mode(), "{}", code.as_str());
            }
        }
    }

    /// The ledger is the source of truth (README, D-152): every row for a code must give the mode written here, and a code
    /// with no row at all is a failure too. (Some codes have two rows, in different sections; both must agree.)
    #[test]
    fn the_ledger_rows_agree_with_the_codes() {
        let plain = ledger();
        for code in CompatCode::ALL {
            let mut rows = 0;
            for line in plain.lines() {
                let mut cells = line.split('\t');
                if cells.next() != Some(code.as_str()) {
                    continue;
                }
                rows += 1;
                assert_eq!(
                    cells.next().expect("a mode column").trim(),
                    code.ledger_mode(),
                    "{} mode",
                    code.as_str()
                );
            }
            assert!(rows >= 1, "{} has no row in failures.md", code.as_str());
        }
    }
}
