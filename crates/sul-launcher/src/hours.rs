//! The hours the owner played: what Steam counted, and what SUL wrote down of it day by day.
//!
//! Steam's files only say how long a game was played in all. So every time SUL looks, it writes the totals down, and from then on it
//! can tell the months apart. The numbers stay on this PC, in one file beside the library, and [`HoursService::forget`] empties it.

use std::collections::BTreeMap;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use serde::{Deserialize, Serialize};

use crate::registry::{NoHours, SteamHours, paths::store_id};
use crate::service::{GameView, quarantine, unix_now};
use crate::steam::lock;
use sul_core::fsops::{ProtectedRoots, atomic_write};
use sul_core::{Error, Result};
use sul_stats::{Book, Total, civil, days_from_civil};

/// The hours page.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct HoursView {
    /// Why there are no new numbers from Steam, as a sentence for the page. What SUL knew before is still shown.
    pub problem: Option<String>,
    /// The name that the Steam account shows to others.
    pub account: Option<String>,
    /// The first day SUL wrote the totals down, like `2026-12-29`. What was played before it is only in the totals.
    pub since: Option<String>,
    /// Every game with at least a minute, the most played first.
    pub games: Vec<GameHours>,
    /// The last twelve months, this one last.
    pub months: Vec<Month>,
    /// How many games are left out because they are marked for adults.
    pub left_out: usize,
}

/// One game on the hours page.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct GameHours {
    /// Its id in the library, also when it is not installed.
    pub id: String,
    /// What the library calls it. `None` when it is not there.
    pub name: Option<String>,
    /// Minutes in all.
    pub minutes: u32,
    /// Minutes in the two weeks before Steam wrote its file.
    pub two_weeks: u32,
    /// Minutes in this month and in this year, as far as SUL knows them.
    pub this_month: u32,
    pub this_year: u32,
    /// The day it was last played.
    pub last_day: String,
}

/// One month of play, all games together.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Month {
    pub year: u32,
    /// 1 is January.
    pub month: u32,
    /// `None` when SUL cannot know: it had not begun to write the totals down.
    pub minutes: Option<u32>,
}

/// The clock on the owner's wall.
#[derive(Debug, Clone, Copy)]
pub struct Clock {
    /// Seconds since 1970 (UTC).
    pub unix: u64,
    /// How far the local time is ahead of UTC.
    pub utc_offset_minutes: i32,
}

impl Clock {
    pub fn now(utc_offset_minutes: i32) -> Self {
        Self {
            unix: unix_now(),
            utc_offset_minutes,
        }
    }

    /// The number of the day at this time where the owner lives.
    fn day(self, unix: u64) -> u32 {
        let ahead = i64::from(self.utc_offset_minutes) * 60;
        let local = i64::try_from(unix)
            .unwrap_or(i64::MAX)
            .saturating_add(ahead);
        u32::try_from(local.div_euclid(86_400)).unwrap_or(0)
    }
}

/// The file.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
struct Books {
    /// The account whose hours were read last, by Steam's number on this PC.
    last: Option<u32>,
    accounts: BTreeMap<u32, Book>,
}

/// The saved hours plus what the page needs of them. Share it behind an `Arc`.
#[derive(Debug)]
pub struct HoursService {
    path: PathBuf,
    books: Mutex<Books>,
}

impl HoursService {
    /// Open the hours kept at `path`. A file that cannot be read as such is kept aside, as the library does it.
    pub fn open(path: impl Into<PathBuf>) -> Result<Self> {
        let path = path.into();
        let books = match std::fs::read(&path) {
            Ok(bytes) => serde_json::from_slice(&bytes).or_else(|error| {
                let aside = quarantine(&path)?;
                tracing::warn!(moved_to = %aside.display(), %error, "the saved hours could not be read; kept a copy and began anew");
                Ok::<_, Error>(Books::default())
            })?,
            Err(e) if e.kind() == ErrorKind::NotFound => Books::default(),
            Err(e) => return Err(Error::io(&path, e)),
        };
        Ok(Self {
            path,
            books: Mutex::new(books),
        })
    }

    /// Write down what Steam says now, and give the page. `library` names the games and says which are for adults.
    pub fn look(
        &self,
        steam: std::result::Result<SteamHours, NoHours>,
        library: &[GameView],
        now: Clock,
    ) -> HoursView {
        let today = now.day(now.unix);
        let mut kept = lock(&self.books);
        let mut books = kept.clone();
        let mut two_weeks = BTreeMap::new();
        let (account, problem) = match steam {
            Ok(hours) => {
                let totals: Vec<_> = hours
                    .games
                    .iter()
                    .map(|g| Total {
                        game: store_id("steam", &g.appid.to_string()),
                        minutes: g.minutes_total.unwrap_or(0),
                        last_day: g.last_played.map(|unix| now.day(unix)),
                    })
                    .collect();
                for (total, game) in totals.iter().zip(&hours.games) {
                    two_weeks.insert(total.game.clone(), game.minutes_2w.unwrap_or(0));
                }
                let new = books
                    .accounts
                    .entry(hours.account)
                    .or_default()
                    .note(today, &totals);
                let other = books.last.replace(hours.account) != Some(hours.account);
                let saved = if new || other {
                    save(&self.path, &books)
                } else {
                    Ok(())
                };
                if saved.is_ok() {
                    kept.clone_from(&books);
                }
                let problem = saved.err();
                (
                    hours.name,
                    problem.map(|e| format!("Today's hours could not be saved: {e}")),
                )
            }
            Err(why) => (None, Some(why.to_string())),
        };
        drop(kept);

        let book = books.last.and_then(|account| books.accounts.get(&account));
        let book = book.cloned().unwrap_or_default();
        let adult: Vec<_> = library.iter().filter(|g| g.adult).collect();
        let adult: Vec<_> = adult.iter().map(|g| g.id.as_str()).collect();
        let shown = book.without(&adult);
        HoursView {
            problem,
            account,
            since: shown.since().map(date),
            games: games(&shown, library, &two_weeks, today),
            months: last_twelve(&shown, today),
            left_out: book.totals().count() - shown.totals().count(),
        }
    }

    /// Empty every file in which SUL wrote hours down. The files stay: nothing of SUL deletes files outside the quarantine.
    pub fn forget(&self) -> Result<()> {
        let mut kept = lock(&self.books);
        let (Some(folder), Some(file)) = (self.path.parent(), self.path.file_name()) else {
            return Ok(());
        };
        let file = file.to_string_lossy();
        let inside = match std::fs::read_dir(folder) {
            Ok(inside) => inside,
            Err(e) if e.kind() == ErrorKind::NotFound => return Ok(()),
            Err(e) => return Err(Error::io(folder, e)),
        };
        for entry in inside {
            let path = entry.map_err(|e| Error::io(folder, e))?.path();
            let name = path.file_name().unwrap_or_default().to_string_lossy();
            // The one in use, and any that was kept aside because it could not be read.
            if name == file || name.starts_with(&format!("{file}.corrupt-")) {
                save(&path, &Books::default())?;
            }
        }
        *kept = Books::default();
        Ok(())
    }
}

fn save(path: &Path, books: &Books) -> Result<()> {
    atomic_write(&ProtectedRoots::new(), path, &serde_json::to_vec(books)?)
}

fn games(
    book: &Book,
    library: &[GameView],
    two_weeks: &BTreeMap<String, u32>,
    today: u32,
) -> Vec<GameHours> {
    let names: BTreeMap<_, _> = library.iter().map(|g| (g.id.as_str(), &g.name)).collect();
    let (year, month, _) = civil(today);
    let since = |month| book.played(days_from_civil(year, month, 1).unwrap_or(today), today);
    let (this_year, this_month) = (since(1), since(month));
    let mut games: Vec<_> = book
        .totals()
        .map(|(id, minutes, last_day)| GameHours {
            id: id.to_owned(),
            name: names.get(id).map(|name| name.to_string()),
            minutes,
            two_weeks: two_weeks.get(id).copied().unwrap_or(0),
            this_month: this_month.get(id).copied().unwrap_or(0),
            this_year: this_year.get(id).copied().unwrap_or(0),
            last_day: date(last_day),
        })
        .collect();
    games.sort_by(|a, b| b.minutes.cmp(&a.minutes).then_with(|| a.id.cmp(&b.id)));
    games
}

fn last_twelve(book: &Book, today: u32) -> Vec<Month> {
    let (this_year, this_month, _) = civil(today);
    [this_year.saturating_sub(1), this_year]
        .into_iter()
        .flat_map(|year| {
            let months = (1..).zip(book.months(year, today));
            months.map(move |(month, minutes)| Month {
                year,
                month,
                minutes,
            })
        })
        .skip(this_month as usize)
        .take(12)
        .collect()
}

fn date(day: u32) -> String {
    let (year, month, day) = civil(day);
    format!("{year:04}-{month:02}-{day:02}")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::capability::Status;
    use crate::registry::GameSource;
    use sul_stats::{LocalGame, days_from_civil};

    const DAY: u64 = 86_400;
    /// Toronto in winter.
    const TORONTO: i32 = -300;

    /// Noon on a day in Toronto.
    fn noon(year: u32, month: u32, day: u32) -> u64 {
        u64::from(days_from_civil(year, month, day).unwrap()) * DAY + 17 * 3600
    }

    fn clock(unix: u64) -> Clock {
        Clock {
            unix,
            utc_offset_minutes: TORONTO,
        }
    }

    fn game(appid: u32, minutes: u32, last_played: u64) -> LocalGame {
        LocalGame {
            appid,
            minutes_total: Some(minutes),
            minutes_2w: None,
            last_played: Some(last_played),
        }
    }

    fn steam(games: Vec<LocalGame>) -> std::result::Result<SteamHours, NoHours> {
        Ok(SteamHours {
            account: 1001,
            name: Some("One".into()),
            games,
        })
    }

    fn in_library(appid: u32, name: &str, adult: bool) -> GameView {
        GameView {
            id: format!("steam-{appid}"),
            name: name.into(),
            install_dir: String::new(),
            source: GameSource::Steam,
            store_id: Some(appid.to_string()),
            publisher: None,
            steam_app_id: Some(appid),
            present: true,
            headline: Status::NotInvestigated,
            kind: None,
            adult,
        }
    }

    fn service(dir: &Path) -> HoursService {
        HoursService::open(dir.join("play-time.json")).unwrap()
    }

    fn known(view: &HoursView) -> Vec<(u32, Option<u32>)> {
        view.months
            .iter()
            .filter(|m| m.minutes.is_some())
            .map(|m| (m.month, m.minutes))
            .collect()
    }

    #[test]
    fn it_says_how_long_every_game_was_played_the_most_played_first() {
        let dir = tempfile::tempdir().unwrap();
        let recent = LocalGame {
            minutes_2w: Some(90),
            ..game(20, 600, noon(2026, 12, 28))
        };
        let games = vec![
            game(10, 45, noon(2026, 3, 5)),
            recent,
            LocalGame {
                minutes_total: None,
                ..game(30, 0, noon(2026, 12, 1))
            },
        ];
        let view = service(dir.path()).look(
            steam(games),
            &[in_library(20, "Beta", false)],
            clock(noon(2026, 12, 29)),
        );
        let played = |id: &str, name: Option<&str>, minutes, two_weeks, last_day: &str| GameHours {
            id: id.into(),
            name: name.map(str::to_owned),
            minutes,
            two_weeks,
            this_month: 0,
            this_year: 0,
            last_day: last_day.into(),
        };
        assert_eq!(
            view.games,
            [
                played("steam-20", Some("Beta"), 600, 90, "2026-12-28"),
                played("steam-10", None, 45, 0, "2026-03-05"),
            ],
            "a game that was opened for less than a minute is no play time"
        );
        assert_eq!(view.account.as_deref(), Some("One"));
        assert_eq!(view.since.as_deref(), Some("2026-12-29"));
        assert_eq!((view.problem, view.left_out), (None, 0));
    }

    #[test]
    fn months_are_told_apart_from_the_day_sul_began_also_after_a_restart() {
        let dir = tempfile::tempdir().unwrap();
        let look = |minutes, played, now| {
            service(dir.path()).look(steam(vec![game(10, minutes, played)]), &[], clock(now))
        };
        let first = look(1000, noon(2026, 12, 20), noon(2026, 12, 29));
        assert_eq!(first.months.len(), 12);
        assert_eq!((first.months[0].year, first.months[0].month), (2026, 1));
        assert_eq!((first.months[11].year, first.months[11].month), (2026, 12));
        assert_eq!(known(&first), [(12, Some(0))]);

        look(1100, noon(2026, 12, 31), noon(2027, 1, 2));
        let last = look(1130, noon(2027, 1, 3), noon(2027, 1, 4));
        assert_eq!((last.months[0].year, last.months[0].month), (2026, 2));
        assert_eq!(known(&last), [(12, Some(100)), (1, Some(30))]);
        let game = &last.games[0];
        assert_eq!((game.this_month, game.this_year), (30, 30));
        assert_eq!(game.last_day, "2027-01-03");

        let later = look(1200, noon(2027, 2, 1), noon(2027, 2, 2));
        let game = &later.games[0];
        assert_eq!((game.this_month, game.this_year), (70, 100));
    }

    /// Two hours after midnight in London it is still yesterday evening in Toronto.
    #[test]
    fn a_day_is_a_day_where_the_owner_lives() {
        let dir = tempfile::tempdir().unwrap();
        let night = noon(2026, 12, 31) + 9 * 3600; // 2 o'clock on New Year's Day, UTC
        let hours = service(dir.path());
        hours.look(
            steam(vec![game(10, 100, 0)]),
            &[],
            clock(noon(2026, 12, 29)),
        );
        let view = hours.look(steam(vec![game(10, 160, night)]), &[], clock(night + 60));
        assert_eq!(view.games[0].last_day, "2026-12-31");
        assert_eq!(known(&view), [(12, Some(60))]);
    }

    #[test]
    fn every_account_has_its_own_hours() {
        let dir = tempfile::tempdir().unwrap();
        let hours = service(dir.path());
        hours.look(
            steam(vec![game(10, 100, 0)]),
            &[],
            clock(noon(2026, 12, 29)),
        );
        let day_after = clock(noon(2026, 12, 30));
        let other = || {
            let hours = SteamHours {
                account: 2002,
                name: None,
                games: vec![game(10, 700, noon(2026, 12, 30))],
            };
            Ok(hours)
        };
        let view = hours.look(other(), &[], day_after);
        assert_eq!(view.games[0].minutes, 700);
        assert_eq!(
            known(&view),
            [(12, Some(0))],
            "600 minutes were never played here"
        );
        assert_eq!(view.since.as_deref(), Some("2026-12-30"));

        // The one that was read last is also the one after a restart, though its second reading said nothing new.
        hours.look(steam(vec![game(10, 100, 0)]), &[], day_after);
        hours.look(other(), &[], day_after);
        let view = service(dir.path()).look(Err(NoHours::NoSteam), &[], day_after);
        assert_eq!(view.games[0].minutes, 700);
    }

    #[test]
    fn when_steam_says_nothing_the_last_known_hours_stay_and_the_reason_is_given() {
        let dir = tempfile::tempdir().unwrap();
        let now = clock(noon(2026, 12, 29));
        let empty = service(dir.path()).look(Err(NoHours::NoSteam), &[], now);
        assert_eq!(empty.problem, Some(NoHours::NoSteam.to_string()));
        assert_eq!((empty.games.len(), empty.since), (0, None));
        assert!(
            !dir.path().join("play-time.json").exists(),
            "nothing to save"
        );

        service(dir.path()).look(steam(vec![game(10, 100, noon(2026, 12, 1))]), &[], now);
        let view = service(dir.path()).look(
            Err(NoHours::Unreadable("it is locked".into())),
            &[in_library(10, "Alpha", false)],
            clock(noon(2027, 1, 5)),
        );
        assert!(view.problem.unwrap().contains("it is locked"));
        assert_eq!(view.games[0].minutes, 100);
        assert_eq!(view.games[0].name.as_deref(), Some("Alpha"));
        assert_eq!(view.games[0].last_day, "2026-12-01");
    }

    #[test]
    fn games_for_adults_are_counted_nowhere_but_the_page_can_say_how_many() {
        let dir = tempfile::tempdir().unwrap();
        let hours = service(dir.path());
        let library = [
            in_library(10, "Grown Up", true),
            in_library(20, "Beta", false),
            in_library(30, "Never Played", true),
        ];
        let at = |ten, twenty, day| {
            let when = noon(2026, 12, day);
            let games = vec![game(10, ten, when), game(20, twenty, when)];
            hours.look(steam(games), &library, clock(when))
        };
        at(500, 100, 29);
        let view = at(560, 110, 30);
        assert_eq!(view.games.len(), 1);
        assert_eq!(view.left_out, 1);
        assert_eq!(known(&view), [(12, Some(10))]);
        assert!(!serde_json::to_string(&view).unwrap().contains("steam-10"));
    }

    #[test]
    fn the_file_is_written_only_when_there_is_something_new() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("play-time.json");
        let hours = service(dir.path());
        let now = clock(noon(2026, 12, 29));
        hours.look(steam(vec![game(10, 100, 0)]), &[], now);
        std::fs::remove_file(&file).unwrap();
        hours.look(steam(vec![game(10, 100, 0)]), &[], now);
        assert!(!file.exists());
        hours.look(steam(vec![game(10, 101, 0)]), &[], now);
        assert!(file.exists());
    }

    #[test]
    fn a_count_that_cannot_be_saved_is_said_and_tried_again() {
        let dir = tempfile::tempdir().unwrap();
        let folder = dir.path().join("data");
        let hours = HoursService::open(folder.join("play-time.json")).unwrap();
        std::fs::write(&folder, "a file where the folder should be").unwrap();
        let now = clock(noon(2026, 12, 29));
        let look = || hours.look(steam(vec![game(10, 100, 0)]), &[], now);
        let view = look();
        assert!(view.problem.unwrap().contains("could not be saved"));
        assert_eq!(view.games[0].minutes, 100, "the page still has the numbers");

        std::fs::remove_file(&folder).unwrap();
        assert_eq!(look().problem, None);
        assert!(folder.join("play-time.json").exists());
    }

    #[test]
    fn a_file_that_makes_no_sense_is_kept_aside_not_overwritten() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("play-time.json"), "{ half").unwrap();
        service(dir.path()).look(
            steam(vec![game(10, 100, 0)]),
            &[],
            clock(noon(2026, 12, 29)),
        );
        let kept = names_in(dir.path());
        assert_eq!(kept.len(), 2, "{kept:?}");
        let aside = kept
            .iter()
            .find(|n| n.starts_with("play-time.json.corrupt-"));
        let text = std::fs::read_to_string(dir.path().join(aside.unwrap())).unwrap();
        assert_eq!(text, "{ half");
    }

    /// Beginning anew there would write over hours that are only locked for a moment.
    #[test]
    fn a_file_that_cannot_be_opened_is_an_error_and_not_an_empty_count() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::create_dir(dir.path().join("play-time.json")).unwrap();
        assert!(HoursService::open(dir.path().join("play-time.json")).is_err());
    }

    #[test]
    fn forgetting_empties_everything_sul_wrote_down_and_nothing_else() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("play-time.json"), "{ half").unwrap();
        std::fs::write(dir.path().join("library.json"), "the games").unwrap();
        let hours = service(dir.path());
        hours.look(
            steam(vec![game(10, 100, 0)]),
            &[],
            clock(noon(2026, 12, 29)),
        );
        hours.forget().unwrap();
        let left = names_in(dir.path());
        let left = left
            .iter()
            .map(|n| std::fs::read_to_string(dir.path().join(n)).unwrap());
        let nothing = r#"{"last":null,"accounts":{}}"#;
        assert_eq!(left.collect::<Vec<_>>(), ["the games", nothing, nothing]);

        for hours in [&hours, &service(dir.path())] {
            let view = hours.look(Err(NoHours::NoSteam), &[], clock(noon(2026, 12, 30)));
            assert_eq!((view.games.len(), view.since), (0, None));
        }
        let view = hours.look(
            steam(vec![game(10, 160, 0)]),
            &[],
            clock(noon(2026, 12, 30)),
        );
        assert_eq!(view.since.as_deref(), Some("2026-12-30"));
        assert_eq!(known(&view), [(12, Some(0))]);
    }

    #[test]
    fn forgetting_before_anything_was_written_makes_no_file() {
        let dir = tempfile::tempdir().unwrap();
        service(dir.path()).forget().unwrap();
        service(&dir.path().join("not there")).forget().unwrap();
        assert_eq!(names_in(dir.path()), [""; 0]);
    }

    fn names_in(dir: &Path) -> Vec<String> {
        let mut names: Vec<_> = std::fs::read_dir(dir)
            .unwrap()
            .map(|e| e.unwrap().file_name().into_string().unwrap())
            .collect();
        names.sort();
        names
    }
}
