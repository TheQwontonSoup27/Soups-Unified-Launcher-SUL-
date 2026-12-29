//! Starts games for real, as a double-click does, and waits for their end (Windows only). The games are copies of
//! `examples/pretend_game.rs`: they show no window and make no sound.
#![cfg(windows)]

use std::fs;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, Instant};

use sul_core::Result;
use sul_launcher::play::{Played, Player, ThisComputer};
use sul_launcher::registry::{GameScanner, GameSource, InstalledGame};
use sul_launcher::service::LibraryService;

struct Only(InstalledGame);

impl GameScanner for Only {
    fn scan(&self) -> Result<Vec<InstalledGame>> {
        Ok(vec![self.0.clone()])
    }
}

#[track_caller]
fn wait_until(what: &str, done: impl Fn() -> bool) {
    let start = Instant::now();
    while !done() {
        assert!(
            start.elapsed() < Duration::from_secs(20),
            "still not: {what}"
        );
        std::thread::sleep(Duration::from_millis(10));
    }
}

fn pretend_game() -> PathBuf {
    // Cargo puts the examples into a folder above this test, how far above depends on its version.
    let me = std::env::current_exe().unwrap();
    me.ancestors()
        .map(|dir| dir.join("examples").join("pretend_game.exe"))
        .find(|game| game.is_file())
        .expect("first: cargo build -p sul-launcher --example pretend_game")
}

fn put(programs: &[&str], dir: &Path) {
    for program in programs {
        let file = dir.join(program);
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        fs::copy(pretend_game(), file).unwrap();
    }
}

/// Plays "Some Game", which lies in `dir`, and ends it again. `real` is the program that is the game in the end.
#[track_caller]
fn plays(dir: &Path, picked: Option<&str>, started: &str, real: &str) {
    let temp = tempfile::tempdir().unwrap();
    let library = LibraryService::open(temp.path().join("library.json")).unwrap();
    library
        .scan(&Only(InstalledGame {
            id: "some-game".into(),
            name: "Some Game".into(),
            install_dir: dir.to_owned(),
            source: GameSource::DriveScan,
            store_id: None,
            publisher: None,
            steam: None,
        }))
        .unwrap();
    let game = &library.games()[0];
    let looks = [Duration::from_millis(100), Duration::from_millis(200)];
    let player = Player::new(ThisComputer, looks);

    let played = player.play(&library, game, picked).unwrap();
    let program = started.to_owned();
    assert_eq!(played, Played::Started { program });
    let folder = dir.join(real).parent().unwrap().to_owned();
    let note = folder.join("pretend_game.txt");
    wait_until("the game runs", || {
        fs::read_to_string(&note).is_ok_and(|text| !text.is_empty())
    });
    let ran_in = fs::read_to_string(&note).unwrap();
    assert_eq!(Path::new(&ran_in), folder, "it runs in its own folder");

    // A program that only started it has ended long ago.
    std::thread::sleep(Duration::from_secs(1));
    assert_eq!(player.now(), ["some-game"]);

    fs::remove_file(&note).unwrap();
    wait_until("the end is noticed", || player.now().is_empty());
}

#[test]
fn a_game_that_another_program_starts_runs_until_it_has_ended_itself() {
    let temp = tempfile::tempdir().unwrap();
    let dir = temp.path().join("Some Game");
    put(&["SomeGame.exe", "bin/real.exe"], &dir);
    plays(&dir, None, "SomeGame.exe", "bin/real.exe");
}

/// The owner moved it to another drive, and left a link behind.
#[test]
fn so_does_a_game_behind_a_link() {
    let temp = tempfile::tempdir().unwrap();
    let temp = sul_core::safepath::resolve_lenient(temp.path());
    let temp = Path::new(temp.to_str().unwrap().trim_start_matches(r"\\?\"));
    let (link, moved) = (temp.join("Some Game"), temp.join("moved"));
    put(&["SomeGame.exe", "bin/real.exe"], &moved);
    // A junction: the kind of folder link that Windows lets anyone create.
    let made = Command::new("cmd")
        .raw_arg(format!(
            r#"/C mklink /J "{}" "{}""#,
            link.display(),
            moved.display()
        ))
        .output()
        .unwrap();
    assert!(made.status.success(), "mklink failed");
    plays(&link, None, "SomeGame.exe", "bin/real.exe");
}

/// By its name it only helps a game, so nobody would look for it among the programs that run.
#[test]
fn whatever_the_owner_picked_runs_until_it_has_ended() {
    let temp = tempfile::tempdir().unwrap();
    let dir = temp.path().join("Some Game");
    put(&["settings.exe", "other.exe"], &dir);
    plays(&dir, Some("settings.exe"), "settings.exe", "settings.exe");
}
