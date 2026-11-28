//! What the crash handler records, and where it goes.
//!
//! A [`CrashEvent`] has closed fields and, at most, three pieces of free text (the thread's name, the panic's location and
//! its message), and the handler passes all three through the share-safe rules ([`crate::sanitize`]) before an event is
//! made. So the line in the crash log is already fit to share: that is what lets the diagnostics bundle include it.
//!
//! The sink is a trait because the destination is not this crate's to choose: `sul-metrics` (the telemetry ring) and the
//! Windows event log (the ledger's "log to event log") are other crates' business. This crate ships the two sinks it
//! can: [`MemorySink`] for tests and [`JsonlSink`], an append-only file of one JSON object per line.

use serde::Serialize;
use std::fs::OpenOptions;
use std::io::Write;
use std::path::PathBuf;
use std::sync::Mutex;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum EventKind {
    /// A panic was caught.
    Panic,
    /// A minidump was written.
    DumpWritten,
    /// A minidump could not be written (`code` says `E_CRASH_DUMP_WRITE_FAILED`).
    DumpFailed,
    /// Old dumps were deleted to keep the directory within its limits.
    Rotated,
    /// A subsystem panicked for the third time and is not to be respawned again this session.
    Degraded,
}

/// One line of the crash log.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct CrashEvent {
    pub unix: u64,
    pub process: &'static str,
    pub kind: EventKind,
    /// The panicking thread's name, if it had one. Already redacted.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub thread: Option<String>,
    /// The subsystem the panic was counted against.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub subsystem: Option<String>,
    /// `file:line:column` of the panic, already redacted.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub location: Option<String>,
    /// The panic message, cut to a bounded length and already redacted.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub message: Option<String>,
    /// The failure code, for [`EventKind::DumpFailed`].
    #[serde(skip_serializing_if = "Option::is_none")]
    pub code: Option<&'static str>,
    /// Where in writing the dump it failed, and the kind of I/O error, for [`EventKind::DumpFailed`].
    #[serde(skip_serializing_if = "Option::is_none")]
    pub failure: Option<String>,
    /// The dump's file name (generated, so it holds no path), for [`EventKind::DumpWritten`].
    #[serde(skip_serializing_if = "Option::is_none")]
    pub dump: Option<String>,
    /// How many dumps were deleted, for [`EventKind::Rotated`].
    #[serde(skip_serializing_if = "Option::is_none")]
    pub deleted: Option<u32>,
    /// How many times the subsystem has panicked, for [`EventKind::Degraded`].
    #[serde(skip_serializing_if = "Option::is_none")]
    pub crashes: Option<u32>,
}

impl CrashEvent {
    pub fn new(unix: u64, process: &'static str, kind: EventKind) -> Self {
        Self {
            unix,
            process,
            kind,
            thread: None,
            subsystem: None,
            location: None,
            message: None,
            code: None,
            failure: None,
            dump: None,
            deleted: None,
            crashes: None,
        }
    }
}

/// Where events go. `record` runs inside a panic hook, so an implementation must not panic and must not block for long;
/// it has no way to report an error to a caller that is already handling a crash, and keeps its own record of one instead.
pub trait CrashSink: Send + Sync {
    fn record(&self, event: &CrashEvent);
}

/// Keeps events in memory. For tests, and for a caller that wants to look at what happened.
#[derive(Debug, Default)]
pub struct MemorySink {
    events: Mutex<Vec<CrashEvent>>,
}

impl MemorySink {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn events(&self) -> Vec<CrashEvent> {
        self.events
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .clone()
    }
}

impl CrashSink for MemorySink {
    fn record(&self, event: &CrashEvent) {
        self.events
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .push(event.clone());
    }
}

/// Appends one JSON object per line to a file, opening it for each event so a crash cannot leave it half-held, and writing
/// each line in one call so two processes appending at once do not interleave inside a line.
#[derive(Debug)]
pub struct JsonlSink {
    path: PathBuf,
    last_error: Mutex<Option<std::io::ErrorKind>>,
}

impl JsonlSink {
    /// The file, and its directory if needed, are created on the first event.
    pub fn new(path: impl Into<PathBuf>) -> Self {
        Self {
            path: path.into(),
            last_error: Mutex::new(None),
        }
    }

    /// The kind of the most recent write error, if the last write failed.
    pub fn last_error(&self) -> Option<std::io::ErrorKind> {
        *self.last_error.lock().unwrap_or_else(|p| p.into_inner())
    }
}

impl CrashSink for JsonlSink {
    fn record(&self, event: &CrashEvent) {
        let outcome = serde_json::to_string(event)
            .map_err(|_| std::io::ErrorKind::InvalidData)
            .and_then(|mut line| {
                line.push('\n');
                if let Some(parent) = self.path.parent() {
                    std::fs::create_dir_all(parent).map_err(|e| e.kind())?;
                }
                let mut file = OpenOptions::new()
                    .create(true)
                    .append(true)
                    .open(&self.path)
                    .map_err(|e| e.kind())?;
                file.write_all(line.as_bytes()).map_err(|e| e.kind())
            });
        *self.last_error.lock().unwrap_or_else(|p| p.into_inner()) = outcome.err();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn panic_event() -> CrashEvent {
        let mut e = CrashEvent::new(100, "sul", EventKind::Panic);
        e.thread = Some("audio".into());
        e.message = Some("boom".into());
        e
    }

    #[test]
    fn an_event_serialises_only_the_fields_it_has() {
        let json = serde_json::to_string(&panic_event()).unwrap();
        assert_eq!(
            json,
            r#"{"unix":100,"process":"sul","kind":"panic","thread":"audio","message":"boom"}"#
        );
        let mut failed = CrashEvent::new(1, "sul-ai", EventKind::DumpFailed);
        failed.code = Some("E_CRASH_DUMP_WRITE_FAILED");
        failed.failure = Some("write: no storage space".into());
        assert_eq!(
            serde_json::to_string(&failed).unwrap(),
            r#"{"unix":1,"process":"sul-ai","kind":"dump_failed","code":"E_CRASH_DUMP_WRITE_FAILED","failure":"write: no storage space"}"#
        );
    }

    #[test]
    fn the_memory_sink_keeps_events_in_order() {
        let sink = MemorySink::new();
        sink.record(&panic_event());
        sink.record(&CrashEvent::new(101, "sul", EventKind::DumpWritten));
        let kinds: Vec<_> = sink.events().iter().map(|e| e.kind).collect();
        assert_eq!(kinds, vec![EventKind::Panic, EventKind::DumpWritten]);
    }

    #[test]
    fn the_file_sink_appends_one_parsable_line_per_event() {
        let tmp = tempfile::tempdir().unwrap();
        let sink = JsonlSink::new(tmp.path().join("crash.jsonl"));
        assert_eq!(sink.last_error(), None);
        sink.record(&panic_event());
        sink.record(&CrashEvent::new(101, "sul", EventKind::Rotated));
        let text = std::fs::read_to_string(tmp.path().join("crash.jsonl")).unwrap();
        let lines: Vec<&str> = text.lines().collect();
        assert_eq!(lines.len(), 2);
        for line in &lines {
            serde_json::from_str::<serde_json::Value>(line).unwrap();
        }
        assert!(lines[1].contains(r#""kind":"rotated""#));
        assert_eq!(sink.last_error(), None);
    }

    #[test]
    fn the_directory_is_created_when_it_is_not_there() {
        let tmp = tempfile::tempdir().unwrap();
        let path = tmp.path().join("SUL").join("logs").join("crash.jsonl");
        let sink = JsonlSink::new(&path);
        sink.record(&panic_event());
        assert_eq!(sink.last_error(), None);
        assert!(path.is_file());
    }

    #[test]
    fn a_file_that_cannot_be_written_is_remembered_not_panicked_over() {
        let tmp = tempfile::tempdir().unwrap();
        // A file where the directory should be.
        std::fs::write(tmp.path().join("logs"), b"not a directory").unwrap();
        let sink = JsonlSink::new(tmp.path().join("logs").join("crash.jsonl"));
        sink.record(&panic_event());
        assert!(sink.last_error().is_some());
        // The next event that can be written clears it.
        let good = JsonlSink::new(tmp.path().join("ok.jsonl"));
        good.record(&panic_event());
        assert_eq!(good.last_error(), None);
    }
}
