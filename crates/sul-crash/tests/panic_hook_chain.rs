//! `chain_previous(true)`: the hook that was installed before is still called, after the panic has been handled.
//! In a file of its own because the hook is process-wide.

use std::io;
use std::panic;
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};
use sul_crash::dump::{CrashDir, DumpPath, DumpWriter};
use sul_crash::handler::CrashHandler;
use sul_crash::hook::Hook;
use sul_crash::process::ProcessKind;
use sul_crash::sanitize::Sanitizer;
use sul_crash::sink::{EventKind, MemorySink};

static PREVIOUS_CALLS: AtomicU32 = AtomicU32::new(0);

struct Stub;

impl DumpWriter for Stub {
    fn write_minidump(&mut self, dest: &DumpPath) -> io::Result<u64> {
        std::fs::write(dest.as_path(), b"MDMP")?;
        Ok(4)
    }
}

#[test]
fn the_previous_hook_runs_after_the_panic_is_handled() {
    panic::set_hook(Box::new(|_| {
        PREVIOUS_CALLS.fetch_add(1, Ordering::SeqCst);
    }));
    let tmp = tempfile::tempdir().unwrap();
    let memory = Arc::new(MemorySink::new());
    let handler = Arc::new(CrashHandler::new(
        ProcessKind::SulMusic,
        CrashDir::under_appdata(tmp.path()).unwrap(),
        Box::new(Stub),
        memory.clone(),
        Sanitizer::default(),
    ));
    Hook::new(handler).chain_previous(true).install().unwrap();

    let result = std::thread::Builder::new()
        .name("queue".into())
        .spawn(|| panic!("boom"))
        .unwrap()
        .join();
    assert!(result.is_err());
    assert_eq!(PREVIOUS_CALLS.load(Ordering::SeqCst), 1);
    let kinds: Vec<_> = memory.events().iter().map(|e| e.kind).collect();
    assert_eq!(kinds, vec![EventKind::Panic, EventKind::DumpWritten]);
    assert_eq!(memory.events()[0].process, "sul-music");
}
