//! How long does copying a build, and putting mod files in place, take: the way SUL does it, and several files at a time?
//!
//! `cargo run --profile try -p sul-core --example copy_speed -- FOLDER` makes a folder of its own inside FOLDER, fills it with
//! about 1 GB of made-up files, copies them in different ways, and removes only that folder again.
use std::path::{Path, PathBuf};
use std::time::Instant;

use sul_core::drive;
use sul_core::fsops::{self, ProtectedRoots};
use sul_core::journal::Journal;

const SMALL: usize = 3_000;
const LARGE: usize = 5;
const LARGE_MB: usize = 160;
const MODS: usize = 400;

fn main() {
    let Some(root) = std::env::args().nth(1) else {
        eprintln!("Say in which folder to work.");
        return;
    };
    let root = Path::new(&root);
    let work = root.join(format!("sul-copy-speed-{}", std::process::id()));
    std::fs::create_dir(&work).expect("a new folder can be made there");
    measure(&work);
    std::fs::remove_dir_all(&work).expect("the folder made for this can be removed");
}

fn measure(work: &Path) {
    let source = work.join("source");
    make(&source);
    let mut files = Vec::new();
    list(&source, &mut files);
    println!(
        "{} files, {:.2} GB, drive: {:?}",
        files.len(),
        files.iter().map(|(_, size)| size).sum::<u64>() as f64 / 1e9,
        drive::kind_of(work)
    );
    let protected = ProtectedRoots::new();
    let journal = Journal::open(&work.join("journal.jsonl")).expect("a journal");

    for pass in 1..=2 {
        let to = work.join("copy");
        time(&format!("pass {pass}, a build, as SUL does it"), || {
            fsops::isolated_copy(&protected, &journal, &format!("{pass}"), &source, &to)
                .expect("copied");
        });
        std::fs::remove_dir_all(&to).expect("removed");
        for at_once in [2, 4, 8] {
            time(&format!("pass {pass}, a build, {at_once} at once"), || {
                for (file, _) in &files {
                    std::fs::create_dir_all(place(&source, &to, file).parent().expect("a folder"))
                        .expect("made");
                }
                drive::in_order(
                    &files,
                    at_once,
                    || (),
                    |(), (file, _)| {
                        std::fs::copy(file, place(&source, &to, file)).expect("copied");
                        Ok(())
                    },
                )
                .expect("copied");
            });
            std::fs::remove_dir_all(&to).expect("removed");
        }
    }

    let mods: Vec<_> = files
        .iter()
        .filter(|(_, size)| *size < 1 << 20)
        .take(MODS)
        .collect();
    for at_once in [1, 4, 8, 16] {
        let to = work.join(format!("mods-{at_once}"));
        time(
            &format!("{} mod files put in place, {at_once} at once", mods.len()),
            || {
                drive::in_order(
                    &mods,
                    at_once,
                    || (),
                    |(), (file, _)| {
                        fsops::copy_file_atomic(&protected, file, &place(&source, &to, file), false)
                    },
                )
                .expect("copied");
            },
        );
    }
}

fn time(what: &str, work: impl FnOnce()) {
    let start = Instant::now();
    work();
    println!("{what}: {} ms", start.elapsed().as_millis());
}

/// Where `file`, which is under `from`, belongs under `to`.
fn place(from: &Path, to: &Path, file: &Path) -> PathBuf {
    to.join(file.strip_prefix(from).expect("under the source"))
}

/// Files that do not squeeze: the numbers come from a small random-number generator with a fixed start.
fn make(source: &Path) {
    let mut seed = 0x9E37_79B9_7F4A_7C15_u64;
    let mut block = vec![0_u8; 1 << 20];
    for chunk in block.chunks_mut(8) {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        chunk.copy_from_slice(&seed.to_le_bytes()[..chunk.len()]);
    }
    for n in 0..SMALL {
        let folder = source.join(format!("small/{}", n % 60));
        std::fs::create_dir_all(&folder).expect("made");
        let size = 4_096 + (n * 7_919) % 60_000;
        std::fs::write(folder.join(format!("{n}.bin")), &block[..size]).expect("written");
    }
    std::fs::create_dir_all(source.join("large")).expect("made");
    for n in 0..LARGE {
        std::fs::write(
            source.join(format!("large/{n}.bin")),
            block.repeat(LARGE_MB),
        )
        .expect("written");
    }
}

fn list(folder: &Path, out: &mut Vec<(PathBuf, u64)>) {
    for entry in std::fs::read_dir(folder).expect("readable") {
        let entry = entry.expect("readable");
        let meta = entry.metadata().expect("readable");
        if meta.is_dir() {
            list(&entry.path(), out);
        } else {
            out.push((entry.path(), meta.len()));
        }
    }
}
