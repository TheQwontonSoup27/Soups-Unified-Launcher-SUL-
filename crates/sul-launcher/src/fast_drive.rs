//! Which games are worth the fast drive (note 0043, idea 2): those the owner plays now, from a hard disk to a solid drive.
//!
//! SUL only says so. Steam does the moving, because the game's files are Steam's. Everything here comes from what is known already:
//! where the last scan found the games, how long they were played, and Steam's own list of its libraries. No game's folder is read,
//! so no hard disk has to start turning for it.

use std::cmp::Reverse;
use std::collections::BTreeMap;
use std::path::Path;

use serde::Serialize;
use sul_core::drive::Kind;

use crate::hours::{Clock, GameHours, HoursView, date};
use crate::registry::{SteamLibrary, is_inside, paths};
use crate::service::GameView;

/// What stays free on the fast drive, for Windows and for updates: a large one needs tens of gigabytes while it is put in place.
const KEPT_FREE: u64 = 50 * GB;
/// A smaller game loads quickly from any drive.
const WORTH_IT: u64 = GB;
/// A game counts as played now when it was played in this many days...
const LATELY: u32 = 30;
/// ...and as left alone when it was not played in this many.
const LONG_AGO: u32 = 90;
/// More games than this at once are no advice any more.
const MOST: usize = 5;
const GB: u64 = 1024 * 1024 * 1024;

/// The advice. Sizes are bytes.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct FastDrive {
    /// The solid drive on which Steam has a library, like `C:`.
    pub drive: String,
    pub free: u64,
    /// How much of it stays free.
    pub kept_free: u64,
    /// Games on a hard disk that all fit there together, the most played first.
    pub fits: Vec<Candidate>,
    /// Games that are played as well, but are too big for what is left.
    pub too_big: Vec<Candidate>,
    /// Games on the fast drive that were not played for months. Without these the first of `too_big` fits.
    pub makes_room: Vec<Candidate>,
}

/// One game the advice names.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Candidate {
    pub game_id: String,
    pub app_id: u32,
    pub name: String,
    pub size: u64,
    /// Minutes in the last two weeks.
    pub two_weeks: u32,
    /// The day it was last played.
    pub last_day: String,
}

/// The advice, or `None` when there is nothing to do. `hours` leaves out the games for adults, and so does this. `free` is what is
/// free on the drive of a folder.
pub fn advise(
    games: &[GameView],
    hours: &HoursView,
    libraries: &[SteamLibrary],
    now: Clock,
    kind_of: impl Fn(&Path) -> Kind,
    free: impl Fn(&Path) -> Option<u64>,
) -> Option<FastDrive> {
    let (solid, others): (Vec<_>, Vec<_>) = libraries
        .iter()
        .map(|library| (kind_of(&library.folder), library))
        .partition(|(kind, _)| *kind == Kind::Solid);
    let with_room = solid
        .into_iter()
        .filter_map(|(_, library)| Some((free(&library.folder)?, library)));
    let (free, fast) = with_room.max_by_key(|(free, _)| *free)?;

    let played: BTreeMap<_, _> = hours.games.iter().map(|g| (g.id.as_str(), g)).collect();
    let days_ago = |days| date(now.today().saturating_sub(days));
    let (lately, long_ago) = (days_ago(LATELY), days_ago(LONG_AGO));

    let slow = others
        .into_iter()
        .filter(|(kind, _)| *kind == Kind::Spinning);
    let mut wanted: Vec<_> = slow
        .flat_map(|(_, library)| in_library(library, games, &played))
        .filter(|game| game.size >= WORTH_IT && game.last_day >= lately)
        .collect();
    wanted.sort_by_key(|game| Reverse((game.two_weeks, game.last_day.clone())));

    let mut room = free.saturating_sub(KEPT_FREE);
    let (mut fits, mut too_big) = (Vec::new(), Vec::new());
    for game in wanted {
        if fits.len() < MOST && game.size <= room {
            room -= game.size;
            fits.push(game);
        } else if too_big.len() < MOST && game.size > room {
            too_big.push(game);
        }
    }

    let left_alone = in_library(fast, games, &played).filter(|game| game.last_day < long_ago);
    let makes_room = too_big
        .first()
        .and_then(|game| enough(left_alone.collect(), game.size - room));
    let makes_room = makes_room.unwrap_or_default();
    if fits.is_empty() && makes_room.is_empty() {
        return None;
    }
    let letter = paths::drive_letter(&fast.folder.to_string_lossy());
    Some(FastDrive {
        drive: letter.map_or_else(|| fast.folder.display().to_string(), |l| format!("{l}:")),
        free,
        kept_free: KEPT_FREE,
        fits,
        too_big,
        makes_room,
    })
}

/// The games in one of Steam's libraries that were ever played. Where the last scan and Steam's list do not agree, the game was
/// moved since one of them was made, so it is left out.
fn in_library<'a>(
    library: &'a SteamLibrary,
    games: &'a [GameView],
    played: &'a BTreeMap<&str, &GameHours>,
) -> impl Iterator<Item = Candidate> + 'a {
    games.iter().filter_map(|game| {
        let app_id = game.steam_app_id?;
        let size = *library.games.get(&app_id)?;
        let hours = played.get(game.id.as_str())?;
        let there = game.present && is_inside(Path::new(&game.install_dir), &library.folder);
        there.then(|| Candidate {
            game_id: game.id.clone(),
            app_id,
            name: game.name.clone(),
            size,
            two_weeks: hours.two_weeks,
            last_day: hours.last_day.clone(),
        })
    })
}

/// The fewest of the `games` that take up at least `size` bytes together, or `None` when all of them take up less.
fn enough(mut games: Vec<Candidate>, size: u64) -> Option<Vec<Candidate>> {
    games.sort_by_key(|game| Reverse(game.size));
    let mut sum = 0;
    let last = games.iter().position(|game| {
        sum += game.size;
        sum >= size
    })?;
    games.truncate(last + 1);
    Some(games)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::capability::Status;
    use crate::registry::GameSource;
    use sul_stats::days_from_civil;

    const TODAY: (u32, u32, u32) = (2026, 12, 29);

    fn now() -> Clock {
        let day = days_from_civil(TODAY.0, TODAY.1, TODAY.2).unwrap();
        Clock {
            unix: u64::from(day) * 86_400 + 12 * 3600,
            utc_offset_minutes: 0,
        }
    }

    /// A PC with games. `C:` is solid, `D:` is a hard disk, `N:` does not say.
    #[derive(Default)]
    struct Pc {
        games: Vec<GameView>,
        hours: Vec<GameHours>,
        libraries: BTreeMap<char, BTreeMap<u32, u64>>,
    }

    impl Pc {
        /// A game of this size in gigabytes on a drive, with the minutes of the last two weeks and the day it was last played.
        fn game(mut self, app: u32, drive: char, size: u64, two_weeks: u32, last: &str) -> Self {
            let id = format!("steam-{app}");
            let library = self.libraries.entry(drive).or_default();
            library.insert(app, size * GB);
            self.games.push(GameView {
                id: id.clone(),
                name: format!("Game {app}"),
                install_dir: format!(r"{drive}:\SteamLibrary\steamapps\common\Game {app}"),
                source: GameSource::Steam,
                store_id: Some(app.to_string()),
                publisher: None,
                steam_app_id: Some(app),
                present: true,
                headline: Status::NotInvestigated,
                launcher: None,
                kind: None,
                adult: false,
                adult_by_owner: false,
            });
            self.hours.push(GameHours {
                id,
                name: Some(format!("Game {app}")),
                minutes: 1000,
                two_weeks,
                this_month: 0,
                this_year: 0,
                last_day: last.into(),
                new_version: None,
            });
            self
        }

        /// The advice with this much free on every drive, in gigabytes.
        fn advice(&self, free: u64) -> Option<FastDrive> {
            self.with(|_| Some(free * GB))
        }

        fn with(&self, free: impl Fn(&Path) -> Option<u64>) -> Option<FastDrive> {
            let view = HoursView {
                problem: None,
                account: None,
                since: None,
                games: self.hours.clone(),
                programs: Vec::new(),
                months: Vec::new(),
                years: Vec::new(),
                marked: vec![],
            };
            let libraries: Vec<_> = self
                .libraries
                .iter()
                .map(|(drive, games)| SteamLibrary {
                    folder: format!(r"{drive}:\SteamLibrary").into(),
                    games: games.clone(),
                })
                .collect();
            let kind_of = |folder: &Path| match folder.to_str().unwrap().chars().next() {
                Some('C' | 'S') => Kind::Solid,
                Some('D') => Kind::Spinning,
                _ => Kind::Unknown,
            };
            advise(&self.games, &view, &libraries, now(), kind_of, free)
        }

        fn change(mut self, app: u32, change: impl Fn(&mut GameView, &mut GameHours)) -> Self {
            let at = self.games.iter().position(|g| g.steam_app_id == Some(app));
            let at = at.unwrap();
            change(&mut self.games[at], &mut self.hours[at]);
            self
        }
    }

    fn apps(candidates: &[Candidate]) -> Vec<u32> {
        candidates.iter().map(|c| c.app_id).collect()
    }

    /// A game on the solid drive, so that Steam has a library there.
    fn pc() -> Pc {
        Pc::default().game(1, 'C', 10, 0, "2026-12-01")
    }

    #[test]
    fn a_game_that_is_played_now_is_worth_the_fast_drive() {
        let pc = pc().game(2, 'D', 20, 90, "2026-12-28");
        let advice = pc.advice(100).unwrap();
        assert_eq!(
            advice,
            FastDrive {
                drive: "C:".into(),
                free: 100 * GB,
                kept_free: 50 * GB,
                fits: vec![Candidate {
                    game_id: "steam-2".into(),
                    app_id: 2,
                    name: "Game 2".into(),
                    size: 20 * GB,
                    two_weeks: 90,
                    last_day: "2026-12-28".into(),
                }],
                too_big: Vec::new(),
                makes_room: Vec::new(),
            }
        );
    }

    #[test]
    fn the_page_gets_these_names() {
        let advice = pc().game(2, 'D', 1, 90, "2026-12-28").advice(100);
        let gb = 1024 * 1024 * 1024u64;
        assert_eq!(
            serde_json::to_value(advice).unwrap(),
            serde_json::json!({
                "drive": "C:", "free": 100 * gb, "kept_free": 50 * gb,
                "fits": [{ "game_id": "steam-2", "app_id": 2, "name": "Game 2", "size": gb, "two_weeks": 90, "last_day": "2026-12-28" }],
                "too_big": [], "makes_room": []
            })
        );
    }

    #[test]
    fn the_most_played_come_first_and_then_the_last_played() {
        let pc = pc()
            .game(2, 'D', 1, 0, "2026-12-01")
            .game(3, 'D', 1, 10, "2026-12-28")
            .game(4, 'D', 1, 0, "2026-12-10")
            .game(5, 'D', 1, 300, "2026-12-20");
        assert_eq!(apps(&pc.advice(100).unwrap().fits), [5, 3, 4, 2]);
    }

    #[test]
    fn a_game_that_was_not_played_for_a_month_can_stay_where_it_is() {
        let pc = pc()
            .game(2, 'D', 1, 0, "2026-11-28")
            .game(3, 'D', 1, 0, "2026-11-29");
        assert_eq!(apps(&pc.advice(100).unwrap().fits), [3]);
    }

    #[test]
    fn a_small_game_is_quick_from_any_drive() {
        let small = pc().game(2, 'D', 0, 90, "2026-12-28");
        assert_eq!(small.advice(100), None);
    }

    #[test]
    fn only_a_drive_that_is_known_to_turn_is_slow() {
        let pc = pc()
            .game(2, 'N', 1, 90, "2026-12-28")
            .game(3, 'C', 1, 90, "2026-12-28");
        assert_eq!(pc.advice(100), None);
    }

    #[test]
    fn it_all_has_to_fit_and_some_stays_free() {
        let pc = pc()
            .game(2, 'D', 30, 90, "2026-12-28")
            .game(3, 'D', 21, 80, "2026-12-28")
            .game(4, 'D', 20, 70, "2026-12-28");
        let advice = pc.advice(100).unwrap();
        assert_eq!(apps(&advice.fits), [2, 4]);
        assert_eq!(apps(&advice.too_big), [3]);
        assert_eq!(
            pc.advice(49),
            None,
            "less than what stays free: nothing fits"
        );
    }

    #[test]
    fn it_names_no_more_than_five() {
        let mut pc = pc();
        for app in 2..10 {
            pc = pc.game(app, 'D', 1, 90, "2026-12-28");
        }
        for app in 10..20 {
            pc = pc.game(app, 'D', 500, 90, "2026-12-28");
        }
        let advice = pc.advice(100).unwrap();
        assert_eq!(apps(&advice.fits), [2, 3, 4, 5, 6]);
        assert_eq!(advice.too_big.len(), 5);
    }

    #[test]
    fn games_that_were_left_alone_make_room() {
        let pc = pc()
            .game(2, 'D', 60, 90, "2026-12-28")
            .game(3, 'C', 8, 0, "2026-09-29")
            .game(4, 'C', 30, 0, "2026-09-30")
            .game(5, 'C', 5, 0, "2025-01-01")
            .game(6, 'C', 9, 0, "2024-01-01")
            .game(7, 'D', 99, 0, "2024-01-01");
        // 40 GB can be used and 60 are needed. The one that was played 90 days ago stays.
        let advice = pc.advice(90).unwrap();
        assert_eq!(advice.fits, []);
        assert_eq!(apps(&advice.too_big), [2]);
        assert_eq!(apps(&advice.makes_room), [6, 3, 5]);
        // 43 GB can be used, and the two biggest take up exactly the 17 that are missing.
        assert_eq!(apps(&pc.advice(93).unwrap().makes_room), [6, 3]);
        // All of them together are not enough.
        assert_eq!(pc.advice(87), None);
    }

    #[test]
    fn room_is_made_for_what_is_left_after_the_games_that_fit() {
        let pc = pc()
            .game(2, 'D', 60, 90, "2026-12-28")
            .game(3, 'D', 20, 80, "2026-12-28")
            .game(4, 'C', 25, 0, "2025-01-01")
            .game(5, 'C', 15, 0, "2025-01-01");
        let advice = pc.advice(100).unwrap();
        assert_eq!(apps(&advice.fits), [3]);
        assert_eq!(apps(&advice.makes_room), [4, 5]);
    }

    #[test]
    fn nothing_makes_room_when_everything_fits() {
        let pc = pc()
            .game(2, 'D', 5, 90, "2026-12-28")
            .game(3, 'C', 9, 0, "2024-01-01");
        assert_eq!(pc.advice(100).unwrap().makes_room, []);
    }

    #[test]
    fn of_two_solid_drives_the_one_with_more_room_is_used() {
        let pc = pc()
            .game(2, 'D', 20, 90, "2026-12-28")
            .game(3, 'S', 30, 0, "2024-01-01");
        let free = |c: Option<u64>, s: Option<u64>| {
            pc.with(|folder| {
                match folder.starts_with("C:") || folder.to_str().unwrap().starts_with('C') {
                    true => c.map(|gb| gb * GB),
                    false => s.map(|gb| gb * GB),
                }
            })
            .map(|advice| advice.drive)
        };
        assert_eq!(free(Some(100), Some(200)).as_deref(), Some("S:"));
        assert_eq!(free(Some(200), Some(100)).as_deref(), Some("C:"));
        assert_eq!(free(Some(100), None).as_deref(), Some("C:"));
        assert_eq!(free(None, None), None);
    }

    #[test]
    fn without_a_steam_library_on_a_solid_drive_there_is_no_advice() {
        let pc = Pc::default().game(2, 'D', 20, 90, "2026-12-28");
        assert_eq!(pc.advice(100), None);
        // A drive that does not say what it is may be slow as well.
        let pc = pc.game(3, 'N', 1, 0, "2026-12-01");
        assert_eq!(pc.advice(100), None);
    }

    #[test]
    fn a_game_that_moved_or_is_gone_is_left_out() {
        let on_the_disk = || pc().game(2, 'D', 20, 90, "2026-12-28");
        assert!(on_the_disk().advice(100).is_some());
        // The last scan found it on the solid drive already, and Steam's list is older.
        let moved = on_the_disk().change(2, |game, _| {
            game.install_dir = r"C:\SteamLibrary\steamapps\common\Game 2".into();
        });
        assert_eq!(moved.advice(100), None);
        let gone = on_the_disk().change(2, |game, _| game.present = false);
        assert_eq!(gone.advice(100), None);
        let not_from_steam = on_the_disk().change(2, |game, _| game.steam_app_id = None);
        assert_eq!(not_from_steam.advice(100), None);
    }

    #[test]
    fn a_game_the_hours_do_not_show_is_not_named() {
        // The hours leave out the games for adults and those that were never played.
        let pc = pc()
            .game(2, 'D', 20, 90, "2026-12-28")
            .change(2, |_, hours| hours.id = "steam-3".into());
        assert_eq!(pc.advice(100), None);
    }

    #[test]
    fn it_is_named_as_the_library_names_it() {
        let pc = pc()
            .game(2, 'D', 20, 90, "2026-12-28")
            .change(2, |game, hours| {
                game.name = "Its name".into();
                hours.name = None;
            });
        assert_eq!(pc.advice(100).unwrap().fits[0].name, "Its name");
    }
}
