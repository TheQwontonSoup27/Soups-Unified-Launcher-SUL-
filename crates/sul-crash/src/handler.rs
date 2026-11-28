//! The crash handler: what happens, in order, when a panic is caught (Ch. 12 §2.3).
//!
//! 1. The panic is recorded (thread, location, message: all passed through the share-safe rules first).
//! 2. A minidump is written into the crash directory through the [`DumpWriter`]. If that fails the event says so with
//!    `E_CRASH_DUMP_WRITE_FAILED`, and the process still follows its panic mode: a failed dump never stops a recovery.
//! 3. Old dumps are rotated (the last 10, at most 100 MB).
//! 4. The panic is counted against its subsystem; the third makes it degraded (Mode E).
//!
//! The handler **reports and does not act**: it returns a [`Handled`] saying what the panic mode says should happen next,
//! and the caller respawns, relaunches or restarts. It does not exit the process, and it does not call out of it.
//!
//! Nothing here blocks on a lock held by the same thread, and nothing panics: a panic inside the handler would be a panic
//! inside a panic hook, which aborts the process and loses the crash this exists to keep.

use crate::code::CrashCode;
use crate::dump::{CrashDir, DumpFailure, DumpInfo, DumpWriter, write_dump};
use crate::process::{PanicMode, ProcessKind, Supervisor, Verdict};
use crate::rotation::{Rotation, RotationPolicy, rotate};
use crate::sanitize::Sanitizer;
use crate::sink::{CrashEvent, CrashSink, EventKind};
use std::panic::PanicHookInfo;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{SystemTime, UNIX_EPOCH};

/// The panic message is cut to this many characters before it is redacted and recorded.
pub const MAX_MESSAGE_CHARS: usize = 1024;
const MAX_FIELD_CHARS: usize = 256;

/// What a panic said about itself.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PanicReport {
    pub thread: Option<String>,
    /// `file:line:column`.
    pub location: Option<String>,
    pub message: String,
}

impl PanicReport {
    /// From the information the panic hook is given.
    pub fn from_hook(info: &PanicHookInfo<'_>) -> Self {
        let payload = info.payload();
        let message = if let Some(s) = payload.downcast_ref::<&str>() {
            (*s).to_owned()
        } else if let Some(s) = payload.downcast_ref::<String>() {
            s.clone()
        } else {
            "(the panic carried something that is not text)".to_owned()
        };
        Self {
            thread: std::thread::current().name().map(str::to_owned),
            location: info
                .location()
                .map(|l| format!("{}:{}:{}", l.file(), l.line(), l.column())),
            message,
        }
    }
}

/// What was done about one panic, and what the caller should do next.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Handled {
    /// What the spec says this process does about a panic.
    pub panic_mode: PanicMode,
    /// Whether the process is still running afterwards (see [`PanicMode::process_survives`]).
    pub process_survives: bool,
    /// Respawn it, or it has panicked too often and is degraded.
    pub verdict: Verdict,
    /// The dump, or why there is none (always paired with an `E_CRASH_DUMP_WRITE_FAILED` event).
    pub dump: Result<DumpInfo, DumpFailure>,
    /// The rotation after a dump was written.
    pub rotation: Option<Rotation>,
}

impl Handled {
    /// The failure code, if the dump could not be written.
    pub fn code(&self) -> Option<CrashCode> {
        self.dump.is_err().then_some(CrashCode::DumpWriteFailed)
    }
}

/// One per process.
pub struct CrashHandler {
    process: ProcessKind,
    dir: CrashDir,
    writer: Mutex<Box<dyn DumpWriter + Send>>,
    sink: Arc<dyn CrashSink>,
    sanitizer: Sanitizer,
    supervisor: Mutex<Supervisor>,
    policy: RotationPolicy,
    number: AtomicU32,
    clock: fn() -> u64,
}

fn unix_now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

fn cut(text: &str, max: usize) -> String {
    text.chars().take(max).collect()
}

impl CrashHandler {
    pub fn new(
        process: ProcessKind,
        dir: CrashDir,
        writer: Box<dyn DumpWriter + Send>,
        sink: Arc<dyn CrashSink>,
        sanitizer: Sanitizer,
    ) -> Self {
        Self {
            process,
            dir,
            writer: Mutex::new(writer),
            sink,
            sanitizer,
            supervisor: Mutex::new(Supervisor::new()),
            policy: RotationPolicy::default(),
            number: AtomicU32::new(1),
            clock: unix_now,
        }
    }

    /// Other rotation limits than the spec's (tests).
    pub fn with_policy(mut self, policy: RotationPolicy) -> Self {
        self.policy = policy;
        self
    }

    /// Another clock than the system's (tests).
    pub fn with_clock(mut self, clock: fn() -> u64) -> Self {
        self.clock = clock;
        self
    }

    pub fn process(&self) -> ProcessKind {
        self.process
    }

    fn safe(&self, text: &str, max: usize) -> String {
        self.sanitizer.redact(&cut(text, max)).text
    }

    /// Handle one panic of `subsystem` (a supervised thread's name; `"main"` if it has none).
    pub fn handle(&self, subsystem: &str, report: &PanicReport) -> Handled {
        let now = (self.clock)();
        let slug = self.process.slug();
        let subsystem = self.safe(subsystem, 64);

        let mut panic = CrashEvent::new(now, slug, EventKind::Panic);
        panic.thread = report
            .thread
            .as_deref()
            .map(|t| self.safe(t, MAX_FIELD_CHARS));
        panic.subsystem = Some(subsystem.clone());
        panic.location = report
            .location
            .as_deref()
            .map(|l| self.safe(l, MAX_FIELD_CHARS));
        panic.message = Some(self.safe(&report.message, MAX_MESSAGE_CHARS));
        self.sink.record(&panic);

        // The dump. The lock is taken blocking: the only way to hold it twice is a second thread panicking at the same
        // moment, which waits its turn. A poisoned lock (the writer itself panicked earlier) is used anyway.
        let number = self.number.fetch_add(1, Ordering::Relaxed);
        let dump = {
            let mut writer = self.writer.lock().unwrap_or_else(PoisonError::into_inner);
            write_dump(&self.dir, &mut **writer, self.process, now, number)
        };
        let mut rotation = None;
        match &dump {
            Ok(info) => {
                let mut written = CrashEvent::new(now, slug, EventKind::DumpWritten);
                written.dump = Some(info.name.clone());
                self.sink.record(&written);
                if let Ok(r) = rotate(&self.dir, &self.policy) {
                    if r.deleted > 0 {
                        let mut rotated = CrashEvent::new(now, slug, EventKind::Rotated);
                        rotated.deleted = Some(r.deleted);
                        self.sink.record(&rotated);
                    }
                    rotation = Some(r);
                }
            }
            Err(failure) => {
                let mut failed = CrashEvent::new(now, slug, EventKind::DumpFailed);
                failed.code = Some(CrashCode::DumpWriteFailed.as_str());
                failed.failure = Some(format!(
                    "{}: {}",
                    serde_json::to_value(failure.stage)
                        .ok()
                        .and_then(|v| v.as_str().map(str::to_owned))
                        .unwrap_or_default(),
                    failure.kind
                ));
                self.sink.record(&failed);
            }
        }

        let verdict = self
            .supervisor
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .record(&subsystem);
        if let Verdict::Degraded { crashes } = verdict {
            let mut degraded = CrashEvent::new(now, slug, EventKind::Degraded);
            degraded.subsystem = Some(subsystem);
            degraded.crashes = Some(crashes);
            self.sink.record(&degraded);
        }

        let panic_mode = self.process.panic_mode();
        Handled {
            panic_mode,
            process_survives: panic_mode.process_survives(),
            verdict,
            dump,
            rotation,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dump::tests::{Bytes, Full};
    use crate::sanitize::Identity;
    use crate::sink::MemorySink;
    use std::fs;

    fn clock() -> u64 {
        1_764_300_000
    }

    struct Rig {
        _tmp: tempfile::TempDir,
        dir: CrashDir,
        sink: Arc<MemorySink>,
        handler: CrashHandler,
    }

    fn rig(process: ProcessKind, writer: Box<dyn DumpWriter + Send>) -> Rig {
        let tmp = tempfile::tempdir().unwrap();
        let dir = CrashDir::under_appdata(tmp.path()).unwrap();
        let sink = Arc::new(MemorySink::new());
        let sanitizer = Sanitizer::new(Identity {
            user_names: vec!["bobsmith".into()],
            machine_names: vec!["BOB-PC".into()],
        });
        let handler = CrashHandler::new(process, dir.clone(), writer, sink.clone(), sanitizer)
            .with_clock(clock);
        Rig {
            _tmp: tmp,
            dir,
            sink,
            handler,
        }
    }

    fn report(message: &str) -> PanicReport {
        PanicReport {
            thread: Some("audio".into()),
            location: Some("crates/sul-audio/src/lib.rs:10:5".into()),
            message: message.into(),
        }
    }

    fn kinds(rig: &Rig) -> Vec<EventKind> {
        rig.sink.events().iter().map(|e| e.kind).collect()
    }

    #[test]
    fn a_panic_is_recorded_dumped_and_counted_in_that_order() {
        let r = rig(ProcessKind::Sul, Box::new(Bytes(2048)));
        let handled = r.handler.handle("audio", &report("index out of bounds"));
        assert_eq!(kinds(&r), vec![EventKind::Panic, EventKind::DumpWritten]);
        assert_eq!(handled.verdict, Verdict::Respawn { attempt: 1 });
        assert_eq!(handled.panic_mode, PanicMode::RespawnAfterValidation);
        assert!(handled.process_survives);
        assert_eq!(handled.code(), None);
        let info = handled.dump.unwrap();
        assert_eq!(info.name, "sul-1764300000-000001.dmp");
        assert_eq!(
            fs::metadata(r.dir.root().join(&info.name)).unwrap().len(),
            2048
        );
        let events = r.sink.events();
        assert_eq!(events[0].subsystem.as_deref(), Some("audio"));
        assert_eq!(events[0].message.as_deref(), Some("index out of bounds"));
        assert_eq!(events[1].dump.as_deref(), Some("sul-1764300000-000001.dmp"));
    }

    #[test]
    fn a_failed_dump_is_reported_with_its_code_and_does_not_stop_the_recovery() {
        let r = rig(ProcessKind::SulAi, Box::new(Full));
        let handled = r.handler.handle("inference", &report("boom"));
        assert_eq!(kinds(&r), vec![EventKind::Panic, EventKind::DumpFailed]);
        assert_eq!(handled.code(), Some(CrashCode::DumpWriteFailed));
        assert!(handled.dump.is_err());
        // The spec: "process continues / terminates per its panic mode". sul-ai is killed and relaunched clean.
        assert_eq!(handled.panic_mode, PanicMode::KillAndRelaunchClean);
        assert!(!handled.process_survives);
        assert_eq!(handled.verdict, Verdict::Respawn { attempt: 1 });
        let failed = &r.sink.events()[1];
        assert_eq!(failed.code, Some("E_CRASH_DUMP_WRITE_FAILED"));
        assert_eq!(failed.failure.as_deref(), Some("write: no storage space"));
        assert_eq!(handled.rotation, None);
    }

    #[test]
    fn everything_in_an_event_is_redacted_before_it_is_recorded() {
        let r = rig(ProcessKind::Sul, Box::new(Bytes(10)));
        let mut rep = report(
            r"failed to open C:\Users\bobsmith\AppData\x as bobsmith@example.com on BOB-PC with token=abc123",
        );
        rep.thread = Some("worker-bobsmith".into());
        rep.location = Some(r"C:\Users\bobsmith\dev\sul\src\lib.rs:1:1".into());
        r.handler.handle("bobsmith-subsystem", &rep);
        let json = serde_json::to_string(&r.sink.events()).unwrap();
        for secret in ["bobsmith", "BOB-PC", "example.com", "abc123"] {
            assert!(
                !json.contains(secret),
                "{secret} reached the crash log: {json}"
            );
        }
        assert!(
            json.contains("<user>")
                && json.contains("<machine>")
                && json.contains("<redacted:email>"),
            "{json}"
        );
    }

    #[test]
    fn a_long_message_is_cut_before_it_is_recorded() {
        let r = rig(ProcessKind::Sul, Box::new(Bytes(10)));
        r.handler.handle("x", &report(&"é".repeat(5000)));
        let message = r.sink.events()[0].message.clone().unwrap();
        assert_eq!(message.chars().count(), MAX_MESSAGE_CHARS);
    }

    #[test]
    fn the_third_panic_of_a_subsystem_adds_a_degraded_event() {
        let r = rig(ProcessKind::Sul, Box::new(Bytes(10)));
        assert_eq!(
            r.handler.handle("audio", &report("1")).verdict,
            Verdict::Respawn { attempt: 1 }
        );
        assert_eq!(
            r.handler.handle("audio", &report("2")).verdict,
            Verdict::Respawn { attempt: 2 }
        );
        assert_eq!(
            r.sink
                .events()
                .iter()
                .filter(|e| e.kind == EventKind::Degraded)
                .count(),
            0
        );
        assert_eq!(
            r.handler.handle("audio", &report("3")).verdict,
            Verdict::Degraded { crashes: 3 }
        );
        let degraded: Vec<_> = r
            .sink
            .events()
            .into_iter()
            .filter(|e| e.kind == EventKind::Degraded)
            .collect();
        assert_eq!(degraded.len(), 1);
        assert_eq!(
            (degraded[0].subsystem.as_deref(), degraded[0].crashes),
            (Some("audio"), Some(3))
        );
        // Another subsystem is not affected.
        assert_eq!(
            r.handler.handle("overlay", &report("x")).verdict,
            Verdict::Respawn { attempt: 1 }
        );
    }

    #[test]
    fn dumps_are_numbered_and_old_ones_rotate_with_an_event() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = CrashDir::under_appdata(tmp.path()).unwrap();
        let sink = Arc::new(MemorySink::new());
        let handler = CrashHandler::new(
            ProcessKind::Sul,
            dir.clone(),
            Box::new(Bytes(10)),
            sink.clone(),
            Sanitizer::default(),
        )
        .with_clock(clock)
        .with_policy(RotationPolicy {
            keep: 2,
            cap_bytes: u64::MAX,
        });
        for _ in 0..4 {
            handler.handle("t", &report("x"));
        }
        let mut names: Vec<String> = fs::read_dir(dir.root())
            .unwrap()
            .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        names.sort();
        assert_eq!(
            names,
            vec!["sul-1764300000-000003.dmp", "sul-1764300000-000004.dmp"]
        );
        let rotated: Vec<_> = sink
            .events()
            .into_iter()
            .filter(|e| e.kind == EventKind::Rotated)
            .collect();
        assert_eq!(
            rotated.len(),
            2,
            "the third and the fourth panic each deleted one"
        );
        assert!(rotated.iter().all(|e| e.deleted == Some(1)));
    }

    #[test]
    fn every_process_reports_its_own_mode() {
        for process in ProcessKind::ALL {
            let r = rig(process, Box::new(Bytes(10)));
            let handled = r.handler.handle("t", &report("x"));
            assert_eq!(handled.panic_mode, process.panic_mode());
            assert_eq!(handled.process_survives, process == ProcessKind::Sul);
            assert!(
                r.dir
                    .root()
                    .join(format!("{}-1764300000-000001.dmp", process.slug()))
                    .exists()
            );
        }
    }
}
