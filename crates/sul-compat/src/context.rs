//! What the validator needs to know that the configuration cannot say.
//!
//! A rule such as "FG is refused on a kernel-level anti-cheat title" needs the game registry; "`sul_quant` needs A.96" needs
//! the gate ledger's outcome on this hardware; "the toggle is from a later release" needs `release.toml` and `releases.md`.
//! The caller (the launcher at startup, `cargo xtask config-check` in CI) gathers these and passes them in, so the rules stay
//! pure functions of `(Config, Context)`: the same input always gives the same findings, and a test can state any situation.
//!
//! **A fact that is not supplied is not assumed.** `None` means "not known here", and a rule that needs it records that it
//! was skipped (see [`crate::Report::skipped`]) instead of passing or failing on a guess.

use std::collections::{BTreeMap, BTreeSet};
use sul_ipc_types::ReleaseClass;

/// The release plan: what the installed binary is, and which release class each `[features.*]` toggle belongs to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReleasePlan {
    /// The release class recorded in `%APPDATA%/SUL/release.toml` at install time.
    pub installed: ReleaseClass,
    /// The toggle's full dotted path as it is written in `config.toml` (`features.audio.routing_matrix`) to the class that
    /// introduces it (`releases.md`). The paths are plain (letters, digits, `_` and `.`): a toggle the file spells any other
    /// way cannot be in the plan.
    pub feature_release: BTreeMap<String, ReleaseClass>,
}

/// What a game's registry entry says that a rule needs (`game_registry.json`, Ch. 3 §3.24). No title or path is kept: a
/// finding names a count, never a game.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct GameFacts {
    /// `anti_cheat.kernel_level`.
    pub kernel_level: bool,
    /// The game's own `frame_gen.engine`, if the entry sets one. `None` inherits the global default and is not an explicit
    /// request for frame generation (see rule 6 in [`crate::rules`]).
    pub frame_gen_engine: Option<String>,
    /// The game's `run_ahead_frames` (0 = off, 1 or 2).
    pub run_ahead_frames: u8,
}

/// What is running now, for the layered VRAM ceiling (rule 35).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct RuntimeState {
    pub game_running: bool,
    pub combat_ai_on: bool,
    /// The Deep tier is loaded or about to be.
    pub deep_loaded: bool,
    /// Broadcast is running at 4K.
    pub broadcast_4k: bool,
    /// Frame generation is active for the running game.
    pub frame_gen_active: bool,
}

/// What the hardware and devices look like, where a rule needs it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct DeviceFacts {
    /// Whether a virtual audio cable is installed (`None`: not probed).
    pub virtual_cable_detected: Option<bool>,
    /// Whether the loopback capture holds the music player's output device (`None`: not probed).
    pub loopback_on_music_device: Option<bool>,
}

#[derive(Debug, Clone, Default)]
pub struct Context {
    /// `None`: no release plan was supplied (rules 29 and 32 are skipped).
    pub release: Option<ReleasePlan>,
    /// The gates (`"A.96"`) that have passed on this hardware. A gate not in the set has not passed.
    pub gates_passed: BTreeSet<String>,
    /// The game registry's facts. `None`: the registry was not read, and every rule that needs a game says it was skipped
    /// (an empty list means the registry was read and holds no game).
    pub games: Option<Vec<GameFacts>>,
    /// The Tauri capabilities the shell declares (`"sul-wire:default"`). `None`: not read (rule 5 is skipped).
    pub capabilities: Option<BTreeSet<String>>,
    pub state: RuntimeState,
    /// The total SUL VRAM footprint of the enabled feature set, in MB. `None`: not measured (rule 35 is skipped).
    pub vram_mb: Option<u32>,
    pub devices: DeviceFacts,
}

impl Context {
    pub fn gate_passed(&self, gate: &str) -> bool {
        self.gates_passed.contains(gate)
    }

    /// The registry, if it was read.
    pub fn registry(&self) -> Option<&[GameFacts]> {
        self.games.as_deref()
    }

    /// How many games in the registry run kernel-level anti-cheat (0 when the registry was not read: check [`Self::registry`]
    /// first where that matters).
    pub fn kernel_level_games(&self) -> usize {
        self.registry()
            .map_or(0, |games| games.iter().filter(|g| g.kernel_level).count())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nothing_is_assumed_by_default() {
        let c = Context::default();
        assert!(
            c.release.is_none()
                && c.capabilities.is_none()
                && c.vram_mb.is_none()
                && c.games.is_none()
        );
        assert!(c.registry().is_none());
        assert!(!c.gate_passed("A.96"));
        assert_eq!(c.kernel_level_games(), 0);
        assert_eq!(c.devices, DeviceFacts::default());
        assert!(!c.state.game_running);
    }

    #[test]
    fn kernel_level_games_are_counted_not_named() {
        let c = Context {
            games: Some(vec![
                GameFacts {
                    kernel_level: true,
                    ..GameFacts::default()
                },
                GameFacts::default(),
                GameFacts {
                    kernel_level: true,
                    frame_gen_engine: Some("auto".into()),
                    run_ahead_frames: 2,
                },
            ]),
            ..Context::default()
        };
        assert_eq!(c.kernel_level_games(), 2);
        assert_eq!(c.registry().map(<[GameFacts]>::len), Some(3));
        // A registry that holds no game is not the same as one that was not read.
        let empty = Context {
            games: Some(Vec::new()),
            ..Context::default()
        };
        assert_eq!(
            (
                empty.registry().map(<[GameFacts]>::len),
                empty.kernel_level_games()
            ),
            (Some(0), 0)
        );
    }
}
