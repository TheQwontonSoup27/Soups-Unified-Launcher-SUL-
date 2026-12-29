//! What does warming a game up save? This reads the files of a folder in a mixed order, the way a game that loads does: once
//! from the drive and once after the warm-up.
//!
//! `cargo run --profile try -p sul-core --example warm_up -- FOLDER`. It only reads, so FOLDER can be a real game. Before each
//! measurement Windows is made to forget the files; other systems are not, so there the first number already comes from memory.
use std::fs::File;
use std::path::Path;
use std::sync::atomic::AtomicU64;
use std::time::Instant;

use sul_core::{drive, warm};

fn main() {
    let Some(root) = std::env::args().nth(1) else {
        eprintln!("Say which folder to read.");
        return;
    };
    let root = Path::new(&root);
    let memory = warm::memory().expect("the system says how much memory it has");
    let plan = warm::plan(root, warm::room(memory)).expect("a folder that can be read");
    let files: Vec<_> = plan.files().map(|(file, _)| file).collect();
    println!(
        "{} files, {:.2} GB, drive: {:?}",
        files.len(),
        plan.bytes as f64 / 1e9,
        drive::kind_of(root)
    );

    let time = |what: &str, work: &dyn Fn()| {
        let start = Instant::now();
        work();
        let seconds = start.elapsed().as_secs_f64();
        let speed = plan.bytes as f64 / 1e6 / seconds;
        println!("{what}: {seconds:.1} s, {speed:.0} MB a second");
    };
    let load = || {
        for n in 0..files.len() {
            // A prime number as the step: every file has its turn, and neighbours do not follow each other.
            if let Ok(mut file) = File::open(files[n * 7_919 % files.len()]) {
                let _ = std::io::copy(&mut file, &mut std::io::sink());
            }
        }
    };
    forget(&files);
    time("from the drive", &load);
    forget(&files);
    time("the warm-up", &|| {
        warm::read(&plan, &AtomicU64::new(0), || true);
    });
    time("after the warm-up", &load);
}

/// Windows drops what it remembers of a file when a program opens it to read past that memory.
fn forget(files: &[&Path]) {
    #[cfg(windows)]
    for file in files {
        use std::os::windows::fs::OpenOptionsExt;
        const FILE_FLAG_NO_BUFFERING: u32 = 0x2000_0000;
        let _ = File::options()
            .read(true)
            .custom_flags(FILE_FLAG_NO_BUFFERING)
            .open(file);
    }
    #[cfg(not(windows))]
    let _ = files;
}
