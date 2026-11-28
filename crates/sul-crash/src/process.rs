//! What each SUL process does when it panics, as Ch. 12 §2.3 gives it, and the "three times is degraded" rule of Mode E
//! (Ch. 14 §2.11).
//!
//! This is the policy as data. The crate decides nothing about a process it does not own: it names what the spec says
//! should happen ([`PanicMode`]), counts repeats ([`Supervisor`]) and tells the caller, and the caller (the supervisor in
//! `sul.exe`, or the parent that restarts a child) acts.

use serde::Serialize;
use std::collections::BTreeMap;

/// The processes the spec names a panic mode for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ProcessKind {
    Sul,
    SulAi,
    SulIpc,
    SulVision,
    SulMusic,
    SulBroadcast,
    SulCsi,
    SulBci,
    SulVoiceStudio,
}

impl ProcessKind {
    pub const ALL: [ProcessKind; 9] = [
        Self::Sul,
        Self::SulAi,
        Self::SulIpc,
        Self::SulVision,
        Self::SulMusic,
        Self::SulBroadcast,
        Self::SulCsi,
        Self::SulBci,
        Self::SulVoiceStudio,
    ];

    /// The executable's name, as the spec writes it.
    pub const fn exe(self) -> &'static str {
        match self {
            Self::Sul => "sul.exe",
            Self::SulAi => "sul-ai.exe",
            Self::SulIpc => "sul-ipc.exe",
            Self::SulVision => "sul-vision.exe",
            Self::SulMusic => "sul-music.exe",
            Self::SulBroadcast => "sul-broadcast.exe",
            Self::SulCsi => "sul-csi.exe",
            Self::SulBci => "sul-bci.exe",
            Self::SulVoiceStudio => "sul-voicestudio.exe",
        }
    }

    /// The executable's name without the extension: what goes into a dump's file name and into the crash log.
    pub const fn slug(self) -> &'static str {
        match self {
            Self::Sul => "sul",
            Self::SulAi => "sul-ai",
            Self::SulIpc => "sul-ipc",
            Self::SulVision => "sul-vision",
            Self::SulMusic => "sul-music",
            Self::SulBroadcast => "sul-broadcast",
            Self::SulCsi => "sul-csi",
            Self::SulBci => "sul-bci",
            Self::SulVoiceStudio => "sul-voicestudio",
        }
    }

    /// What this process does when it panics (Ch. 12 §2.3, "Panic mode per process").
    pub const fn panic_mode(self) -> PanicMode {
        match self {
            Self::Sul => PanicMode::RespawnAfterValidation,
            Self::SulAi | Self::SulIpc => PanicMode::KillAndRelaunchClean,
            Self::SulVision => PanicMode::RespawnSafeMode,
            Self::SulMusic => PanicMode::RestartedByParentWithState,
            Self::SulBroadcast => PanicMode::RestartedByParentWithToast,
            Self::SulCsi | Self::SulBci | Self::SulVoiceStudio => {
                PanicMode::RestartedByParentOnDemand
            }
        }
    }
}

/// How a process recovers from a panic.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum PanicMode {
    /// `sul.exe`: the supervised thread's panic is caught, logged, and the thread respawned **after** its shared state is
    /// validated against the last-known-good copy. The process itself keeps running.
    RespawnAfterValidation,
    /// `sul-ai.exe`, `sul-ipc.exe`: killed and relaunched clean.
    KillAndRelaunchClean,
    /// `sul-vision.exe`: respawned with `--safe-mode` (the Windows App SDK OCR only).
    RespawnSafeMode,
    /// `sul-music.exe`: restarted by `sul.exe` with the last known queue and position (Ch. 5 §5.7).
    RestartedByParentWithState,
    /// `sul-broadcast.exe`: restarted by `sul.exe`; the person sees "Broadcast engine crashed — restart?" (Ch. 6 §6.2).
    RestartedByParentWithToast,
    /// `sul-csi.exe`, `sul-bci.exe`, `sul-voicestudio.exe`: restarted by `sul.exe` on demand; the module's own recovery is
    /// in Ch. 15.
    RestartedByParentOnDemand,
}

impl PanicMode {
    /// The spec's sentence.
    pub const fn describes(self) -> &'static str {
        match self {
            Self::RespawnAfterValidation => "catch_unwind, log, respawn after state validation",
            Self::KillAndRelaunchClean => "kill and relaunch clean",
            Self::RespawnSafeMode => "respawn with --safe-mode",
            Self::RestartedByParentWithState => {
                "restarted by sul.exe with the last known queue and position"
            }
            Self::RestartedByParentWithToast => {
                "restarted by sul.exe; the person is asked to restart"
            }
            Self::RestartedByParentOnDemand => "restarted by sul.exe on demand",
        }
    }

    /// Whether the panicking process is still running afterwards. Only a supervised thread in `sul.exe` is respawned inside
    /// a live process; every other mode ends the process and starts another, which is what "continues / terminates per its
    /// panic mode" (the ledger's recovery for a failed dump) means.
    pub const fn process_survives(self) -> bool {
        matches!(self, Self::RespawnAfterValidation)
    }
}

/// The third panic of the same subsystem in one session makes it degraded (Mode E: "3× repeat → degraded").
pub const DEGRADE_AFTER: u32 = 3;

/// At most this many different subsystems are counted separately; the rest share one count. A process cannot be made to
/// grow this table by inventing thread names.
const MAX_SUBSYSTEMS: usize = 256;
const MAX_NAME: usize = 64;
const OVERFLOW: &str = "(other)";

/// What to do about the panic that was just counted.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Verdict {
    /// Respawn it. `attempt` is 1 for the first panic, 2 for the second.
    Respawn { attempt: u32 },
    /// Do not respawn it again this session: it has panicked `crashes` times. Every later panic is still degraded.
    Degraded { crashes: u32 },
}

/// Counts panics by subsystem for one session.
#[derive(Debug, Clone, Default)]
pub struct Supervisor {
    counts: BTreeMap<String, u32>,
}

impl Supervisor {
    pub fn new() -> Self {
        Self::default()
    }

    /// Count one more panic of `subsystem` and say what to do.
    pub fn record(&mut self, subsystem: &str) -> Verdict {
        let name: String = subsystem.chars().take(MAX_NAME).collect();
        let key = if self.counts.contains_key(&name) || self.counts.len() < MAX_SUBSYSTEMS {
            name
        } else {
            OVERFLOW.to_owned()
        };
        let n = self.counts.entry(key).or_insert(0);
        *n = n.saturating_add(1);
        if *n >= DEGRADE_AFTER {
            Verdict::Degraded { crashes: *n }
        } else {
            Verdict::Respawn { attempt: *n }
        }
    }

    /// How many times `subsystem` has panicked this session.
    pub fn crashes(&self, subsystem: &str) -> u32 {
        let name: String = subsystem.chars().take(MAX_NAME).collect();
        self.counts.get(&name).copied().unwrap_or(0)
    }

    /// The caller brought the subsystem back deliberately (the person turned it on again): start counting from nothing.
    pub fn forgive(&mut self, subsystem: &str) {
        let name: String = subsystem.chars().take(MAX_NAME).collect();
        self.counts.remove(&name);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_process_has_a_mode_that_matches_the_spec() {
        use PanicMode::*;
        let expect = [
            (ProcessKind::Sul, RespawnAfterValidation),
            (ProcessKind::SulAi, KillAndRelaunchClean),
            (ProcessKind::SulIpc, KillAndRelaunchClean),
            (ProcessKind::SulVision, RespawnSafeMode),
            (ProcessKind::SulMusic, RestartedByParentWithState),
            (ProcessKind::SulBroadcast, RestartedByParentWithToast),
            (ProcessKind::SulCsi, RestartedByParentOnDemand),
            (ProcessKind::SulBci, RestartedByParentOnDemand),
            (ProcessKind::SulVoiceStudio, RestartedByParentOnDemand),
        ];
        assert_eq!(expect.len(), ProcessKind::ALL.len());
        for (process, mode) in expect {
            assert_eq!(process.panic_mode(), mode, "{}", process.exe());
        }
        // Only the supervised thread in sul.exe is respawned inside a living process.
        let survivors: Vec<_> = ProcessKind::ALL
            .into_iter()
            .filter(|p| p.panic_mode().process_survives())
            .collect();
        assert_eq!(survivors, vec![ProcessKind::Sul]);
    }

    #[test]
    fn names_are_consistent_and_safe_for_a_file_name() {
        let mut seen = std::collections::BTreeSet::new();
        for process in ProcessKind::ALL {
            assert_eq!(format!("{}.exe", process.slug()), process.exe());
            assert!(
                process
                    .slug()
                    .bytes()
                    .all(|b| b.is_ascii_lowercase() || b == b'-'),
                "{}",
                process.slug()
            );
            assert!(
                seen.insert(process.slug()),
                "duplicate slug {}",
                process.slug()
            );
        }
    }

    #[test]
    fn the_third_panic_of_a_subsystem_degrades_it_and_it_stays_degraded() {
        let mut s = Supervisor::new();
        assert_eq!(s.record("audio"), Verdict::Respawn { attempt: 1 });
        assert_eq!(s.record("audio"), Verdict::Respawn { attempt: 2 });
        // Another subsystem has its own count.
        assert_eq!(s.record("overlay"), Verdict::Respawn { attempt: 1 });
        assert_eq!(s.record("audio"), Verdict::Degraded { crashes: 3 });
        assert_eq!(s.record("audio"), Verdict::Degraded { crashes: 4 });
        assert_eq!(s.crashes("audio"), 4);
        assert_eq!(s.crashes("overlay"), 1);
        assert_eq!(s.crashes("never"), 0);
        // Turning it back on by hand starts again.
        s.forgive("audio");
        assert_eq!(s.record("audio"), Verdict::Respawn { attempt: 1 });
    }

    #[test]
    fn invented_names_cannot_grow_the_table_without_bound() {
        let mut s = Supervisor::new();
        for i in 0..(MAX_SUBSYSTEMS + 500) {
            s.record(&format!("thread-{i}"));
        }
        assert!(s.counts.len() <= MAX_SUBSYSTEMS + 1, "{}", s.counts.len());
        // Names that overflowed share one count, so they degrade together; a known name is still counted on its own.
        assert_eq!(s.crashes("thread-0"), 1);
        assert!(s.crashes(OVERFLOW) >= 500);
        // A long name is cut, so it cannot be used to make the table hold large keys.
        let long = "x".repeat(10_000);
        s.record(&long);
        assert!(
            s.counts
                .keys()
                .all(|k| k.chars().count() <= MAX_NAME.max(OVERFLOW.len()))
        );
    }
}
