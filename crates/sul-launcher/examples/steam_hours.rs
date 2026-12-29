//! Tries Steam's own files on this PC: `cargo run -p sul-launcher --example steam_hours`.
//!
//! It only reads, and it says how many and how fast, never which games.

use std::time::Instant;

use sul_launcher::registry::{system_achievements, system_hours, system_pictures};

fn main() {
    // Says which of Steam's files could not be read, and why.
    tracing_subscriber::fmt()
        .with_max_level(tracing::Level::DEBUG)
        .init();
    let start = Instant::now();
    let hours = match system_hours() {
        Ok(hours) => hours,
        Err(why) => return println!("{why}"),
    };
    println!("{} games in {:?}", hours.games.len(), start.elapsed());

    let start = Instant::now();
    let played = hours.games.iter().filter(|g| g.minutes_total.is_some());
    let wanted: Vec<_> = played.map(|g| g.appid).collect();
    let apps = hours.apps.find(wanted.iter().copied());
    let took = start.elapsed();
    let programs = apps.values().filter(|a| a.program).count();
    let adult = apps.values().filter(|a| a.adult).count();
    println!(
        "{} of {} played games have a name, {programs} are programs, {adult} are marked for adults, in {took:?}",
        apps.len(),
        wanted.len(),
    );

    let start = Instant::now();
    let pictures = system_pictures().expect("Steam is here, it has hours");
    let found: Vec<_> = wanted.iter().filter_map(|app| pictures.of(*app)).collect();
    println!(
        "{} of {} played games have a picture, {} bytes in all, in {:?}",
        found.len(),
        wanted.len(),
        found.iter().map(Vec::len).sum::<usize>(),
        start.elapsed(),
    );

    let start = Instant::now();
    let achievements = system_achievements().expect("Steam is here, it has hours");
    let games = achievements.games();
    let listed = start.elapsed();
    let sets: Vec<_> = games
        .keys()
        .filter_map(|app| achievements.of(*app))
        .collect();
    let took = start.elapsed();
    let all = || sets.iter().flatten();
    println!(
        "{} games with achievement files (listed in {listed:?}), {} could be read, {} have achievements, {} unlocked, {} open of \
         which {} show how far they are, {} hidden, {} sets apart from the game, {} of them sold apart, in {took:?}",
        games.len(),
        sets.len(),
        sets.iter().filter(|sets| !sets.is_empty()).count(),
        all().map(|s| s.unlocked.len()).sum::<usize>(),
        all().map(|s| s.open.len()).sum::<usize>(),
        all()
            .flat_map(|s| &s.open)
            .filter(|a| a.progress.is_some())
            .count(),
        all().map(|s| s.hidden).sum::<usize>(),
        all().filter(|s| s.name.is_some()).count(),
        all().filter(|s| s.dlc).count(),
    );
}
