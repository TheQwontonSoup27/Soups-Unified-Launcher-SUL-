//! The hours the owner played: what Steam counted, and what SUL counted itself (D-223).
//!
//! Steam's files only say how long a game was played in all. So every time SUL looks, it writes the totals down, and from then on it
//! can tell the months apart. Games that do not come from Steam are counted by SUL, while it is open. The numbers stay on this PC,
//! in one file beside the library, and [`HoursService::forget`] empties it.

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::time::Duration;

use serde::{Deserialize, Serialize};

use crate::kept::Kept;
use crate::registry::paths::{steam_app, steam_id};
use crate::registry::{NoHours, SteamApp, SteamHours};
use crate::service::{GameView, unix_now};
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
    /// What Steam calls a program or a tool. It can run all day, so it is counted nowhere else.
    pub programs: Vec<GameHours>,
    /// The last twelve months, this one last.
    pub months: Vec<Month>,
    /// The years since SUL began to write the totals down, this one last.
    pub years: Vec<Year>,
    /// The games that the owner or Steam marked for adults, without their names. They count nowhere else: only the card of such a
    /// game, which is shown when the owner asks for its kind, says how long it was played.
    pub marked: Vec<GameHours>,
}

/// One game on the hours page.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct GameHours {
    /// Its id in the library, also when it is not installed.
    pub id: String,
    /// What the library calls it, or else Steam. `None` when neither knows it.
    pub name: Option<String>,
    /// Minutes in all.
    pub minutes: u32,
    /// Minutes in the last two weeks. Steam's own number is as old as its file.
    pub two_weeks: u32,
    /// Minutes in this month and in this year, as far as SUL knows them.
    pub this_month: u32,
    pub this_year: u32,
    /// The day it was last played.
    pub last_day: String,
    /// The day its newest version came out, when that was after it was last played. Only for games that are installed.
    pub new_version: Option<String>,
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

/// One year of play, game by game, as far as SUL knows it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Year {
    pub year: u32,
    /// Minutes of every game that was played, by its id in the library.
    pub games: BTreeMap<String, u32>,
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

    /// Now, as this PC shows it.
    pub fn here() -> Self {
        #[cfg(windows)]
        let ahead = crate::clocks::minutes_ahead_of_utc();
        #[cfg(not(windows))]
        let ahead = 0;
        Self::now(ahead)
    }

    /// The number of today where the owner lives.
    pub(crate) fn today(self) -> u32 {
        self.day(self.unix)
    }

    /// The number of the day at this time where the owner lives.
    fn day(self, unix: u64) -> u32 {
        let local = i64::try_from(unix)
            .unwrap_or(i64::MAX)
            .saturating_add(self.ahead());
        u32::try_from(local.div_euclid(86_400)).unwrap_or(0)
    }

    /// The days on which something went on that ended now, oldest first, each with its seconds.
    fn days(self, lasted: Duration) -> Vec<(u32, u64)> {
        let end = self.unix;
        let start = end.saturating_sub(lasted.as_secs());
        let midnight = |day: u32| (u64::from(day) * 86_400).saturating_add_signed(-self.ahead());
        let days = (self.day(start)..=self.day(end)).map(|day| {
            let (from, to) = (start.max(midnight(day)), end.min(midnight(day + 1)));
            (day, to.saturating_sub(from))
        });
        days.filter(|(_, seconds)| *seconds > 0).collect()
    }

    /// Seconds.
    fn ahead(self) -> i64 {
        i64::from(self.utc_offset_minutes) * 60
    }
}

/// The file.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
struct Books {
    /// The account whose hours were read last, by Steam's number on this PC.
    last: Option<u32>,
    accounts: BTreeMap<u32, Book>,
    /// What Steam says about the games, by their id in the library. Read once and kept, because its lists are long.
    #[serde(default)]
    apps: BTreeMap<String, SteamApp>,
    #[serde(default)]
    own: Own,
}

/// What SUL counted itself: the games that do not come from Steam, by their id in the library.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
struct Own {
    book: Book,
    games: BTreeMap<String, Counted>,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
struct Counted {
    /// In all. The book only has whole minutes.
    seconds: u64,
    /// When it was counted last, in seconds since 1970.
    until: u64,
}

impl Own {
    fn add(&mut self, played: &BTreeMap<String, Duration>, now: Clock) {
        for (game, lasted) in played {
            let counted = self.games.entry(game.clone()).or_default();
            counted.until = now.unix;
            for (day, seconds) in now.days(*lasted) {
                counted.seconds += seconds;
                let total = Total {
                    game: game.clone(),
                    minutes: u32::try_from(counted.seconds / 60).unwrap_or(u32::MAX),
                    last_day: Some(day),
                };
                // SUL was there on this day, so a game that the book does not know yet begins at zero.
                self.book.note(day, &[]);
                self.book.note(day, &[total]);
            }
        }
    }
}

/// The saved hours plus what the page needs of them. Share it behind an `Arc`.
#[derive(Debug)]
pub struct HoursService(Kept<Books>);

impl HoursService {
    /// Open the hours kept at `path`.
    pub fn open(path: impl Into<PathBuf>) -> Result<Self> {
        Kept::open(path).map(Self)
    }

    /// Write down what Steam says now, and give the page. `library` names the games and says which are for adults.
    pub fn look(
        &self,
        steam: std::result::Result<SteamHours, NoHours>,
        library: &[GameView],
        now: Clock,
    ) -> HoursView {
        let (mut view, saved) = self.0.change(|books| books.look(steam, library, now));
        if let Err(e) = saved {
            view.problem = Some(not_saved(e));
        }
        view
    }

    /// Write down how long games were played until now. Only for games that Steam does not count. An error is a sentence for the
    /// page.
    pub fn add(
        &self,
        played: &BTreeMap<String, Duration>,
        now: Clock,
    ) -> std::result::Result<(), String> {
        let (_, saved) = self.0.change(|books| books.own.add(played, now));
        saved.map_err(not_saved)
    }

    /// How long ago the time of this game was written down last, if ever.
    pub fn counted(&self, game: &str, now: Clock) -> Option<Duration> {
        let counted = self.0.read(|books| books.own.games.get(game).copied())?;
        Some(Duration::from_secs(now.unix.saturating_sub(counted.until)))
    }

    /// Empty every file in which SUL wrote hours down.
    pub fn forget(&self) -> Result<()> {
        self.0.forget()
    }
}

fn not_saved(error: Error) -> String {
    format!("Today's hours could not be saved: {error}")
}

/// What Steam says about a game now, and SUL does not write down.
#[derive(Debug, Clone, Default)]
struct Now {
    two_weeks: u32,
    new_version: Option<String>,
}

impl Books {
    fn look(
        &mut self,
        steam: std::result::Result<SteamHours, NoHours>,
        library: &[GameView],
        now: Clock,
    ) -> HoursView {
        let today = now.today();
        let mut says = BTreeMap::new();
        let (account, problem) = match steam {
            Ok(hours) => {
                let totals: Vec<_> = hours
                    .games
                    .iter()
                    .map(|g| Total {
                        game: steam_id(g.appid),
                        minutes: g.minutes_total.unwrap_or(0),
                        last_day: g.last_played.map(|unix| now.day(unix)),
                    })
                    .collect();
                let here = library.iter().filter(|g| g.present);
                let newest = hours.apps.newest(here.filter_map(|g| g.steam_app_id));
                for (total, game) in totals.iter().zip(&hours.games) {
                    let out = newest.get(&game.appid).map(|version| version.at);
                    let new = out.filter(|out| game.last_played.is_some_and(|last| last < *out));
                    let of_this = Now {
                        two_weeks: game.minutes_2w.unwrap_or(0),
                        new_version: new.map(|out| date(now.day(out))),
                    };
                    says.insert(total.game.clone(), of_this);
                }
                let book = self.accounts.entry(hours.account).or_default();
                book.note(today, &totals);
                self.last = Some(hours.account);
                let ids = book.totals().map(|(id, ..)| id);
                let unknown = ids.filter(|id| !self.apps.contains_key(*id));
                let found = hours.apps.find(unknown.filter_map(steam_app));
                let found = found.into_iter().map(|(app, about)| (steam_id(app), about));
                self.apps.extend(found);
                (hours.name, None)
            }
            Err(why) => (None, Some(why.to_string())),
        };

        // Only what the library still has: it says which games are for adults.
        let here: BTreeMap<_, _> = library.iter().map(|g| (g.id.as_str(), g)).collect();
        self.own.book.note(today, &[]);
        let own = self.own.book.only(|id| here.contains_key(id));
        for (id, two_weeks) in own.played(today.saturating_sub(13), today) {
            let new_version = None;
            says.insert(
                id.to_owned(),
                Now {
                    two_weeks,
                    new_version,
                },
            );
        }

        let book = self.last.and_then(|account| self.accounts.get(&account));
        let book = book.cloned().unwrap_or_default().with(&own);
        let adult = |id: &str| match here.get(id) {
            Some(game) if game.adult || game.adult_by_owner => game.adult,
            // Steam's lists can say it before the library has asked them.
            _ => self.apps.get(id).is_some_and(|app| app.adult),
        };
        let program = |id: &str| self.apps.get(id).is_some_and(|app| app.program);
        let shown = book.only(|id| !adult(id) && !program(id));
        let programs = book.only(|id| !adult(id) && program(id));
        let named = |book: &Book| games(book, library, &self.apps, &says, today);
        let mut marked = named(&book.only(adult));
        for game in &mut marked {
            game.name = None;
        }
        HoursView {
            problem,
            account,
            since: shown.since().map(date),
            games: named(&shown),
            programs: named(&programs),
            months: last_twelve(&shown, today),
            years: years(&shown, today),
            marked,
        }
    }
}

fn games(
    book: &Book,
    library: &[GameView],
    apps: &BTreeMap<String, SteamApp>,
    says: &BTreeMap<String, Now>,
    today: u32,
) -> Vec<GameHours> {
    let mut names: BTreeMap<_, _> = apps
        .iter()
        .map(|(id, app)| (id.as_str(), &app.name))
        .collect();
    names.extend(library.iter().map(|g| (g.id.as_str(), &g.name)));
    let (year, month, _) = civil(today);
    let since = |month| book.played(days_from_civil(year, month, 1).unwrap_or(today), today);
    let (this_year, this_month) = (since(1), since(month));
    let mut games: Vec<_> = book
        .totals()
        .map(|(id, minutes, last_day)| {
            let now = says.get(id).cloned().unwrap_or_default();
            GameHours {
                id: id.to_owned(),
                name: names.get(id).map(|name| name.to_string()),
                minutes,
                two_weeks: now.two_weeks,
                this_month: this_month.get(id).copied().unwrap_or(0),
                this_year: this_year.get(id).copied().unwrap_or(0),
                last_day: date(last_day),
                new_version: now.new_version,
            }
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

fn years(book: &Book, today: u32) -> Vec<Year> {
    let year = |day| civil(day).0;
    let known = book.since().map(|since| year(since)..=year(today));
    let begins = |year| days_from_civil(year, 1, 1).unwrap_or(0);
    let of = |year| {
        let played = book.played(begins(year), begins(year + 1).saturating_sub(1));
        let games = played
            .into_iter()
            .map(|(id, minutes)| (id.to_owned(), minutes));
        Year {
            year,
            games: games.collect(),
        }
    };
    known.into_iter().flatten().map(of).collect()
}

/// A day as the page gets it, like `2026-12-29`. Later days come later in the alphabet too.
pub(crate) fn date(day: u32) -> String {
    let (year, month, day) = civil(day);
    format!("{year:04}-{month:02}-{day:02}")
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::*;
    use crate::capability::Status;
    use crate::registry::{GameSource, SteamApps, fake_apps};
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
            apps: SteamApps::new(Path::new("not there")),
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
            launcher: None,
            kind: None,
            adult,
            adult_by_owner: false,
        }
    }

    /// A game that SUL counts itself.
    fn of_sul(id: &str, name: &str, adult: bool) -> GameView {
        GameView {
            id: id.into(),
            source: GameSource::Folder,
            store_id: None,
            steam_app_id: None,
            ..in_library(0, name, adult)
        }
    }

    fn played(game: &str, seconds: u64) -> BTreeMap<String, Duration> {
        BTreeMap::from([(game.to_owned(), Duration::from_secs(seconds))])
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
            new_version: None,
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
        assert_eq!((view.problem, view.marked), (None, vec![]));
    }

    #[test]
    fn it_says_when_a_new_version_came_out_since_a_game_was_last_played() {
        let dir = tempfile::tempdir().unwrap();
        let steam_folder = tempfile::tempdir().unwrap();
        let out = noon(2026, 12, 27);
        let apps = [10, 20, 30, 40, 50, 60];
        let made = apps.map(|app| (app, 1, "A Game", 0));
        let versions = apps.map(|app| (app, 7, u32::try_from(out).unwrap()));
        let games = vec![
            game(10, 60, noon(2026, 12, 20)),
            game(20, 50, out),
            game(30, 40, out - 1),
            game(40, 30, noon(2026, 12, 20)),
            LocalGame {
                last_played: None,
                ..game(50, 20, 0)
            },
            game(60, 10, noon(2026, 12, 20)),
        ];
        let hours = SteamHours {
            apps: fake_apps::write_with(steam_folder.path(), &made, &versions),
            ..steam(games).unwrap()
        };
        // 40 is not in the library, and 60 is not on the PC any more.
        let mut library = [10, 20, 30, 50, 60].map(|app| in_library(app, "A Game", false));
        library[4].present = false;
        let view = service(dir.path()).look(Ok(hours), &library, clock(noon(2026, 12, 29)));
        let new: Vec<_> = view
            .games
            .iter()
            .map(|g| g.new_version.as_deref())
            .collect();
        let day = Some("2026-12-27");
        assert_eq!(new, [day, None, day, None, None, None]);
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

    #[test]
    fn every_year_since_sul_counts_has_its_own_hours() {
        let dir = tempfile::tempdir().unwrap();
        let hours = service(dir.path());
        let at = |ten, twenty, when| {
            let games = vec![game(10, ten, when), game(20, twenty, noon(2025, 5, 5))];
            hours.look(steam(games), &[], clock(when))
        };
        let year = |year, games: &[(&str, u32)]| Year {
            year,
            games: games.iter().map(|(id, m)| (id.to_string(), *m)).collect(),
        };
        let first = at(1000, 50, noon(2026, 12, 29));
        assert_eq!(first.years, [year(2026, &[])]);
        at(1100, 50, noon(2026, 12, 31));
        at(1130, 50, noon(2027, 1, 1));
        at(1135, 50, noon(2027, 12, 31));
        let last = at(1235, 50, noon(2029, 2, 1));
        let expected = [
            year(2026, &[("steam-10", 100)]),
            year(2027, &[("steam-10", 35)]),
            year(2028, &[]),
            year(2029, &[("steam-10", 100)]),
        ];
        assert_eq!(last.years, expected);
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

    #[cfg(windows)]
    #[test]
    fn the_days_are_those_on_the_clock_of_this_pc() {
        let ahead = crate::clocks::minutes_ahead_of_utc();
        assert_eq!(Clock::here().utc_offset_minutes, ahead);
    }

    #[test]
    fn a_time_that_goes_over_midnight_belongs_to_both_days() {
        let day = |day| days_from_civil(2026, 12, day).unwrap();
        let half_past_one = clock(noon(2026, 12, 30) - 10 * 3600 - 1800);
        let days = |hours: u64| half_past_one.days(Duration::from_secs(hours * 3600));
        assert_eq!(days(0), []);
        assert_eq!(days(1), [(day(30), 3600)]);
        assert_eq!(days(2), [(day(29), 1800), (day(30), 5400)]);
        let two_nights = [(day(28), 1800), (day(29), 86_400), (day(30), 5400)];
        assert_eq!(days(26), two_nights);
    }

    #[test]
    fn what_sul_counts_itself_stands_beside_what_steam_counted() {
        let dir = tempfile::tempdir().unwrap();
        let hours = service(dir.path());
        let library = [
            in_library(10, "Alpha", false),
            of_sul("beta", "Beta", false),
        ];
        let on = |day| clock(noon(2026, 12, day));
        hours.look(steam(vec![game(10, 500, 0)]), &library, on(10));
        hours.add(&played("beta", 90 * 60), on(11)).unwrap();
        hours.add(&played("beta", 30 * 60), on(12)).unwrap();
        hours.add(&played("beta", 60 * 60), on(24)).unwrap();
        let steam = steam(vec![game(10, 560, noon(2026, 12, 25))]);
        let view = hours.look(steam, &library, on(25));
        let beta = GameHours {
            id: "beta".into(),
            name: Some("Beta".into()),
            minutes: 180,
            two_weeks: 90, // From the 12th on.
            this_month: 180,
            this_year: 180,
            last_day: "2026-12-24".into(),
            new_version: None,
        };
        assert_eq!(view.games.len(), 2);
        assert_eq!(view.games[0].minutes, 560);
        assert_eq!(view.games[1], beta);
        assert_eq!(known(&view), [(12, Some(60 + 180))]);
        let year = [("beta".to_owned(), 180), ("steam-10".to_owned(), 60)];
        assert_eq!(view.years[0].games, BTreeMap::from(year));
        assert_eq!(view.since.as_deref(), Some("2026-12-10"));
    }

    #[test]
    fn seconds_add_up_to_minutes_also_after_a_restart() {
        let dir = tempfile::tempdir().unwrap();
        let library = [of_sul("beta", "Beta", false)];
        let now = clock(noon(2026, 12, 29));
        let counted = || {
            let hours = service(dir.path());
            hours.add(&played("beta", 50), now).unwrap();
            let view = hours.look(Err(NoHours::NoSteam), &library, now);
            view.games.first().map(|game| game.minutes)
        };
        assert_eq!(counted(), None, "less than a minute");
        assert_eq!(counted(), Some(1));
        assert_eq!(counted(), Some(2));
    }

    #[test]
    fn it_knows_how_long_ago_it_counted_a_game_also_after_a_restart() {
        let dir = tempfile::tempdir().unwrap();
        let noon = noon(2026, 12, 29);
        let counted = |unix| service(dir.path()).counted("beta", clock(unix));
        assert_eq!(counted(noon), None);
        let add = service(dir.path()).add(&played("beta", 5), clock(noon));
        add.unwrap();
        assert_eq!(counted(noon + 90), Some(Duration::from_secs(90)));
        assert_eq!(counted(noon - 90), Some(Duration::ZERO), "set back");
        let other = service(dir.path()).counted("alpha", clock(noon));
        assert_eq!(other, None);
    }

    /// Its folder may be gone from the library, and with it the mark that it is for adults.
    #[test]
    fn a_game_that_sul_counted_is_shown_only_while_the_library_has_it() {
        let dir = tempfile::tempdir().unwrap();
        let hours = service(dir.path());
        let now = clock(noon(2026, 12, 29));
        hours.add(&played("beta", 3600), now).unwrap();
        let look = |library: &[GameView]| hours.look(Err(NoHours::NoSteam), library, now);
        let without = look(&[of_sul("alpha", "Alpha", false)]);
        assert!(!serde_json::to_string(&without).unwrap().contains("beta"));
        assert_eq!(known(&without), [(12, Some(0))]);
        let with = look(&[of_sul("beta", "Beta", false)]);
        assert_eq!(with.games[0].minutes, 60, "it is still written down");
    }

    #[test]
    fn a_file_of_an_older_sul_is_read_as_well() {
        let dir = tempfile::tempdir().unwrap();
        let day = days_from_civil(2026, 12, 29).unwrap();
        let old = format!(
            r#"{{"last":1001,"accounts":{{"1001":{{"since":{day},"looked":{day},"games":{{"steam-10":[[{day},100]]}}}}}}}}"#
        );
        std::fs::write(dir.path().join("play-time.json"), old).unwrap();
        let now = clock(noon(2026, 12, 30));
        let view = service(dir.path()).look(Err(NoHours::NoSteam), &[], now);
        assert_eq!(view.games[0].minutes, 100);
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
                apps: SteamApps::new(Path::new("not there")),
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
        assert_eq!(empty.games, []);
        assert_eq!(known(&empty), [(12, Some(0))], "SUL counts from now on");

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
    fn games_for_adults_count_nowhere_and_only_their_own_cards_can_say_how_long() {
        let dir = tempfile::tempdir().unwrap();
        let hours = service(dir.path());
        let library = [
            in_library(10, "Grown Up", true),
            in_library(20, "Beta", false),
            in_library(30, "Never Played", true),
            of_sul("other", "Grown Up Too", true),
        ];
        let at = |ten, twenty, day| {
            let when = noon(2026, 12, day);
            hours.add(&played("other", 3600), clock(when)).unwrap();
            let games = vec![game(10, ten, when), game(20, twenty, when)];
            hours.look(steam(games), &library, clock(when))
        };
        at(500, 100, 29);
        let mut view = at(560, 110, 30);
        assert_eq!(view.games.len(), 1);
        assert_eq!(known(&view), [(12, Some(10))]);
        let marked = std::mem::take(&mut view.marked);
        let marked: Vec<_> = marked
            .iter()
            .map(|g| (g.id.as_str(), g.name.as_deref(), g.minutes, g.this_month))
            .collect();
        let expected = [("steam-10", None, 560, 60), ("other", None, 120, 120)];
        assert_eq!(marked, expected, "their names are left out");
        let rest = serde_json::to_string(&view).unwrap();
        assert!(!rest.contains("steam-10") && !rest.contains("other"));
    }

    #[test]
    fn a_game_that_is_not_installed_has_the_name_steam_gives_it_also_after_a_restart() {
        let dir = tempfile::tempdir().unwrap();
        let steam_folder = tempfile::tempdir().unwrap();
        let now = clock(noon(2026, 12, 29));
        let names = |view: HoursView| view.games.into_iter().map(|g| g.name).collect::<Vec<_>>();
        let games = || vec![game(10, 300, 0), game(20, 200, 0), game(30, 100, 0)];
        let look = |hours: SteamHours, library: &[GameView]| {
            names(service(dir.path()).look(Ok(hours), library, now))
        };
        assert_eq!(look(steam(games()).unwrap(), &[]), [None, None, None]);

        // Steam's lists are there now. Nothing else is new.
        let made = [(10, 1, "Alpha", 0), (20, 1, "Beta by Steam", 5)];
        let hours = SteamHours {
            apps: fake_apps::write(steam_folder.path(), &made),
            ..steam(games()).unwrap()
        };
        let some = |name: &str| Some(name.to_owned());
        assert_eq!(
            look(hours, &[in_library(20, "Beta", false)]),
            [some("Alpha"), some("Beta"), None],
            "the library's own name comes first"
        );

        let later = service(dir.path()).look(Err(NoHours::NoSteam), &[], now);
        assert_eq!(names(later), [some("Alpha"), some("Beta by Steam"), None]);
    }

    /// A program for the wallpaper runs all day.
    #[test]
    fn a_program_is_counted_apart_from_the_games() {
        let dir = tempfile::tempdir().unwrap();
        let steam_folder = tempfile::tempdir().unwrap();
        let made = [(10, 1, "Alpha", 0), (20, 2, "Wallpapers", 0)];
        let apps = fake_apps::write(steam_folder.path(), &made);
        let hours = service(dir.path());
        let at = |ten, twenty, day| {
            let when = noon(2026, 12, day);
            let steam = SteamHours {
                apps: apps.clone(),
                ..steam(vec![game(10, ten, when), game(20, twenty, when)]).unwrap()
            };
            hours.look(Ok(steam), &[], clock(when))
        };
        at(500, 9000, 29);
        let view = at(510, 10_000, 30);
        assert_eq!(view.games.len(), 1);
        assert_eq!(view.games[0].minutes, 510);
        assert_eq!(view.programs.len(), 1);
        let program = &view.programs[0];
        assert_eq!(program.name.as_deref(), Some("Wallpapers"));
        assert_eq!((program.minutes, program.this_month), (10_000, 1000));
        let games: Vec<_> = view.years[0].games.keys().collect();
        assert_eq!(games, ["steam-10"]);
        assert_eq!(known(&view), [(12, Some(10))]);
        assert_eq!(view.marked, []);
    }

    #[test]
    fn what_steam_marks_for_adults_is_left_out_like_what_the_owner_marked() {
        let dir = tempfile::tempdir().unwrap();
        let steam_folder = tempfile::tempdir().unwrap();
        let made = [
            (10, 1, "Grown Up", 3),
            (20, 1, "Beta", 0),
            (30, 2, "Grown Up Program", 4),
        ];
        let steam = SteamHours {
            apps: fake_apps::write(steam_folder.path(), &made),
            ..steam(vec![game(10, 300, 0), game(20, 200, 0), game(30, 100, 0)]).unwrap()
        };
        let look = |library: GameView| {
            let now = clock(noon(2026, 12, 29));
            service(dir.path()).look(Ok(steam.clone()), &[library], now)
        };
        let view = look(in_library(10, "Grown Up", false));
        assert_eq!(view.marked.len(), 2);
        assert_eq!((view.games.len(), view.programs.len()), (1, 0));
        assert!(!serde_json::to_string(&view).unwrap().contains("Grown"));

        let view = look(GameView {
            adult_by_owner: true,
            ..in_library(10, "For Everybody", false)
        });
        assert_eq!(view.games[0].name.as_deref(), Some("For Everybody"));
        assert_eq!((view.games.len(), view.marked.len()), (2, 1));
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
        let own = hours.add(&played("beta", 90), now).unwrap_err();
        assert!(own.contains("could not be saved"), "{own}");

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
        let add = hours.add(&played("beta", 90), clock(noon(2026, 12, 29)));
        add.unwrap();
        hours.forget().unwrap();
        let left = names_in(dir.path());
        let left = left
            .iter()
            .map(|n| std::fs::read_to_string(dir.path().join(n)).unwrap());
        let own = r#"{"book":{"since":null,"looked":null,"games":{}},"games":{}}"#;
        let nothing = &format!(r#"{{"last":null,"accounts":{{}},"apps":{{}},"own":{own}}}"#);
        assert_eq!(left.collect::<Vec<_>>(), ["the games", nothing, nothing]);

        for hours in [&hours, &service(dir.path())] {
            let library = [of_sul("beta", "Beta", false)];
            let view = hours.look(Err(NoHours::NoSteam), &library, clock(noon(2026, 12, 30)));
            assert_eq!(view.games, []);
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
