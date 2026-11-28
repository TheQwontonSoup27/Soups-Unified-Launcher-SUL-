//! A real panic, through a real panic hook, in a process of its own (the hook is process-wide, so this file holds one test).
//!
//! What it proves: a panic on a named thread is recorded with every personal detail removed, produces a dump inside the
//! crash directory and nowhere else, is counted per subsystem, becomes "degraded" on the third, and never takes the process
//! with it. The previous hook is not called (the default for the product).

use std::io;
use std::panic;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use sul_crash::dump::{CrashDir, DumpPath, DumpWriter};
use sul_crash::handler::CrashHandler;
use sul_crash::hook::{Hook, InstallError, UNNAMED_THREAD, supervised};
use sul_crash::process::{PanicMode, ProcessKind, Verdict};
use sul_crash::sanitize::{Identity, Sanitizer};
use sul_crash::sink::{CrashEvent, CrashSink, EventKind, JsonlSink, MemorySink};

static PREVIOUS_CALLED: AtomicBool = AtomicBool::new(false);

fn clock() -> u64 {
    1_764_300_000
}

/// Writes a small stand-in for a minidump and remembers where it was told to write.
struct Stub(Arc<Mutex<Vec<PathBuf>>>);

impl DumpWriter for Stub {
    fn write_minidump(&mut self, dest: &DumpPath) -> io::Result<u64> {
        self.0.lock().unwrap().push(dest.as_path().to_path_buf());
        std::fs::write(dest.as_path(), b"MDMP-stand-in")?;
        Ok(13)
    }
}

/// Memory and file together, and prints each event so a failed assertion in this file shows what was recorded (the hook
/// replaces the test harness's own, so the panic message is not printed by anyone else).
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

fn panic_on(name: Option<&str>, f: impl FnOnce() + Send + 'static) {
    let mut builder = std::thread::Builder::new();
    if let Some(name) = name {
        builder = builder.name(name.to_owned());
    }
    let result = builder.spawn(f).unwrap().join();
    assert!(result.is_err(), "the thread was expected to panic");
}

#[test]
fn a_real_panic_is_recorded_dumped_counted_and_survived() {
    // Someone else's hook is there first; the product's default is not to call it.
    panic::set_hook(Box::new(|_| PREVIOUS_CALLED.store(true, Ordering::SeqCst)));

    let tmp = tempfile::tempdir().unwrap();
    let dir = CrashDir::under_appdata(tmp.path()).unwrap();
    let log = tmp.path().join("SUL").join("logs").join("crash.jsonl");
    let memory = Arc::new(MemorySink::new());
    let paths = Arc::new(Mutex::new(Vec::new()));
    let seen: Arc<Mutex<Vec<(String, Verdict)>>> = Arc::new(Mutex::new(Vec::new()));

    let handler = Arc::new(
        CrashHandler::new(
            ProcessKind::Sul,
            dir.clone(),
            Box::new(Stub(paths.clone())),
            Arc::new(Tee {
                memory: memory.clone(),
                file: JsonlSink::new(&log),
            }),
            Sanitizer::new(Identity {
                user_names: vec!["bobsmith".into()],
                machine_names: vec!["BOB-PC".into()],
            }),
        )
        .with_clock(clock),
    );
    let seen_by_hook = seen.clone();
    Hook::new(handler)
        .on_handled(Box::new(move |subsystem, handled| {
            seen_by_hook
                .lock()
                .unwrap()
                .push((subsystem.to_owned(), handled.verdict));
        }))
        .install()
        .unwrap();
    // A second hook in the same process is refused, not stacked.
    let again = Arc::new(CrashHandler::new(
        ProcessKind::Sul,
        dir.clone(),
        Box::new(Stub(paths.clone())),
        memory.clone(),
        Sanitizer::default(),
    ));
    assert_eq!(
        Hook::new(again).install(),
        Err(InstallError::AlreadyInstalled)
    );

    // 1. A panic with a formatted message full of personal details, on a named thread.
    let who = r"C:\Users\bobsmith\AppData\Roaming\SUL\profile.toml";
    panic_on(Some("audio"), move || {
        panic!("could not read {who} for bob@example.com on BOB-PC")
    });
    let events = memory.events();
    assert_eq!(
        events.iter().map(|e| e.kind).collect::<Vec<_>>(),
        vec![EventKind::Panic, EventKind::DumpWritten]
    );
    let message = events[0].message.clone().unwrap();
    assert!(
        message.contains("<user>")
            && message.contains("<redacted:email>")
            && message.contains("<machine>"),
        "{message}"
    );
    for secret in ["bobsmith", "example.com", "BOB-PC"] {
        assert!(
            !message.contains(secret),
            "{secret} reached the crash log: {message}"
        );
    }
    assert_eq!(events[0].subsystem.as_deref(), Some("audio"));
    assert!(
        events[0]
            .location
            .as_deref()
            .unwrap()
            .contains("panic_hook.rs"),
        "{:?}",
        events[0].location
    );
    let crashes = dir.root();
    assert_eq!(
        std::fs::metadata(crashes.join("sul-1764300000-000001.dmp"))
            .unwrap()
            .len(),
        13
    );

    // 2. A supervised call on this thread: caught, and the verdict is handed back. (This thread is named after the test.)
    let caught = supervised(|| -> u8 { panic!("a literal message") }).unwrap_err();
    let handled = caught
        .handled
        .expect("the hook was installed, so there is a verdict");
    assert_eq!(handled.verdict, Verdict::Respawn { attempt: 1 });
    assert_eq!(handled.panic_mode, PanicMode::RespawnAfterValidation);
    assert!(handled.process_survives);
    assert_eq!(
        handled.dump.as_ref().unwrap().name,
        "sul-1764300000-000002.dmp"
    );
    // A call that does not panic is untouched.
    assert_eq!(supervised(|| 5).unwrap(), 5);

    // 3. "audio" again twice: the third panic of a subsystem is degraded.
    panic_on(Some("audio"), || panic!("second"));
    panic_on(Some("audio"), || panic!("third"));
    let audio: Vec<Verdict> = seen
        .lock()
        .unwrap()
        .iter()
        .filter(|(s, _)| s == "audio")
        .map(|(_, v)| *v)
        .collect();
    assert_eq!(
        audio,
        vec![
            Verdict::Respawn { attempt: 1 },
            Verdict::Respawn { attempt: 2 },
            Verdict::Degraded { crashes: 3 }
        ]
    );
    let degraded: Vec<CrashEvent> = memory
        .events()
        .into_iter()
        .filter(|e| e.kind == EventKind::Degraded)
        .collect();
    assert_eq!(degraded.len(), 1);
    assert_eq!(degraded[0].subsystem.as_deref(), Some("audio"));

    // 4. A panic with something that is not text, on a thread with no name.
    panic_on(None, || panic::panic_any(42u8));
    let last_panic = memory
        .events()
        .into_iter()
        .rev()
        .find(|e| e.kind == EventKind::Panic)
        .unwrap();
    assert_eq!(last_panic.subsystem.as_deref(), Some(UNNAMED_THREAD));
    assert_eq!(
        last_panic.message.as_deref(),
        Some("(the panic carried something that is not text)")
    );

    // 5. A thread name that tries to climb out of the crash directory changes nothing: the file name is generated.
    panic_on(Some("../../evil"), || panic!("x"));

    // Every dump went inside the crash directory, with a generated name, and only there.
    let written = paths.lock().unwrap().clone();
    assert_eq!(written.len(), 6, "one dump per panic: {written:?}");
    for path in &written {
        assert_eq!(
            path.parent(),
            Some(crashes),
            "{path:?} is outside the crash directory"
        );
    }
    let mut names: Vec<String> = std::fs::read_dir(crashes)
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    assert_eq!(names.len(), 6, "{names:?}");
    assert!(
        names
            .iter()
            .all(|n| n.starts_with("sul-1764300000-") && n.ends_with(".dmp")),
        "{names:?}"
    );
    assert!(
        !tmp.path().join("evil").exists() && !tmp.path().parent().unwrap().join("evil").exists()
    );

    // The crash log on disk is the same record, one line per event, with nothing personal in it.
    let text = std::fs::read_to_string(&log).unwrap();
    assert_eq!(text.lines().count(), memory.events().len());
    for line in text.lines() {
        serde_json::from_str::<serde_json::Value>(line).unwrap();
    }
    for secret in ["bobsmith", "example.com", "BOB-PC"] {
        assert!(
            !text.contains(secret),
            "{secret} reached the crash log on disk"
        );
    }

    // The previous hook was replaced, not called.
    assert!(!PREVIOUS_CALLED.load(Ordering::SeqCst));
}
