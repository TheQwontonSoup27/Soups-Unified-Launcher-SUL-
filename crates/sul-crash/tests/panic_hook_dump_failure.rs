//! The ledger's row for `E_CRASH_DUMP_WRITE_FAILED`: "process continues / terminates per its panic mode". A dump that cannot
//! be written is reported with its code and does not stop the recovery. In a file of its own because the hook is process-wide.

use std::io;
use std::sync::Arc;
use sul_crash::code::CrashCode;
use sul_crash::dump::{CrashDir, DumpPath, DumpWriter, Stage};
use sul_crash::handler::CrashHandler;
use sul_crash::hook::{Hook, supervised};
use sul_crash::process::{ProcessKind, Verdict};
use sul_crash::sanitize::Sanitizer;
use sul_crash::sink::{CrashEvent, CrashSink, EventKind, JsonlSink, MemorySink};

/// A full disk: leaves a partial file behind and fails.
struct DiskFull;

impl DumpWriter for DiskFull {
    fn write_minidump(&mut self, dest: &DumpPath) -> io::Result<u64> {
        std::fs::write(dest.as_path(), b"MD")?;
        Err(io::Error::new(
            io::ErrorKind::StorageFull,
            r"C:\Users\bobsmith\AppData\Roaming\SUL\crashes: no space",
        ))
    }
}

struct Tee {
    memory: Arc<MemorySink>,
    file: JsonlSink,
}

impl CrashSink for Tee {
    fn record(&self, event: &CrashEvent) {
        eprintln!("crash event: {event:?}");
        self.memory.record(event);
        self.file.record(event);
    }
}

#[test]
fn a_dump_that_cannot_be_written_is_reported_and_the_process_carries_on() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = CrashDir::under_appdata(tmp.path()).unwrap();
    let log = tmp.path().join("crash.jsonl");
    let memory = Arc::new(MemorySink::new());
    let handler = Arc::new(CrashHandler::new(
        ProcessKind::SulAi,
        dir.clone(),
        Box::new(DiskFull),
        Arc::new(Tee {
            memory: memory.clone(),
            file: JsonlSink::new(&log),
        }),
        Sanitizer::default(),
    ));
    Hook::new(handler).install().unwrap();

    let caught = supervised(|| -> u8 { panic!("inference thread died") }).unwrap_err();
    let handled = caught.handled.unwrap();

    // The code, the stage, the kind of error: and nothing from the operating system's message.
    assert_eq!(handled.code(), Some(CrashCode::DumpWriteFailed));
    let failure = handled.dump.clone().unwrap_err();
    assert_eq!(failure.stage, Stage::Write);
    assert_eq!(failure.kind, io::ErrorKind::StorageFull);
    // The recovery goes ahead: sul-ai is killed and relaunched clean, counted as a first panic.
    assert_eq!(handled.verdict, Verdict::Respawn { attempt: 1 });
    assert!(!handled.process_survives);
    assert_eq!(handled.rotation, None);

    let kinds: Vec<_> = memory.events().iter().map(|e| e.kind).collect();
    assert_eq!(kinds, vec![EventKind::Panic, EventKind::DumpFailed]);
    assert_eq!(memory.events()[1].code, Some("E_CRASH_DUMP_WRITE_FAILED"));

    // No partial dump is left behind, and the log on disk names the code and not the path.
    assert_eq!(std::fs::read_dir(dir.root()).unwrap().count(), 0);
    let text = std::fs::read_to_string(&log).unwrap();
    assert!(text.contains("E_CRASH_DUMP_WRITE_FAILED"));
    assert!(
        !text.contains("bobsmith") && !text.contains("AppData"),
        "{text}"
    );

    // And the process is still here to run the next test step.
    assert_eq!(supervised(|| 1 + 1).unwrap(), 2);
}
