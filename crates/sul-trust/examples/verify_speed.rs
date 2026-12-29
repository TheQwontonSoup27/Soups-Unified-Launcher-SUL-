//! How long does SUL take to list and check a build folder?
//!
//! `cargo run --profile try -p sul-trust --example verify_speed -- FOLDER` reads only, and changes nothing. It times one
//! reader, then several, twice each: the first pass also fills Windows' file cache, so compare the second passes.
use std::path::Path;
use std::time::Instant;
use sul_core::drive;
use sul_trust::manifest::{BuildManifest, Variant};

fn main() {
    let Some(root) = std::env::args().nth(1) else {
        eprintln!("Say which folder to check.");
        return;
    };
    let root = Path::new(&root);
    let m = BuildManifest::scan(root, "speed", "Speed", Variant::Original, "1", "speed test")
        .expect("the folder can be read");
    let gb = m.files.iter().map(|f| f.size).sum::<u64>() as f64 / 1e9;
    println!(
        "{} files, {gb:.2} GB, drive: {:?}, SUL would use {} reader(s)",
        m.files.len(),
        drive::kind_of(root),
        drive::reads_at_once(root)
    );
    for pass in 1..=2 {
        for readers in [1, 2, drive::MOST_AT_ONCE] {
            let start = Instant::now();
            let clean = m.verify_with(root, readers).expect("readable").is_clean();
            let s = start.elapsed().as_secs_f64();
            println!(
                "pass {pass}, {readers} reader(s): {s:.2} s, {:.2} GB/s, clean: {clean}",
                gb / s
            );
        }
    }
}
