//! A game for the tests: it shows no window, makes no sound, and writes one small file into the folder it runs in
//! (`tests/play.rs`).
//!
//! Many games are started by another program. So if there is a `bin/real.exe`, it starts that one and ends at once. Otherwise it
//! is the game itself: it writes down which folder it runs in, and ends when that file is gone.
#![cfg_attr(windows, windows_subsystem = "windows")]

use std::path::Path;
use std::process::Command;
use std::time::Duration;

fn main() -> std::io::Result<()> {
    let here = std::env::current_dir()?;
    let bin = here.join("bin");
    let real = bin.join("real.exe");
    if real.is_file() {
        Command::new(real).current_dir(bin).spawn()?;
        return Ok(());
    }
    let note = Path::new("pretend_game.txt");
    std::fs::write(note, here.display().to_string())?;
    // Half a minute at most, in case nobody takes the file away.
    for _ in 0..600 {
        if !note.exists() {
            return Ok(());
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    std::fs::remove_file(note)
}
