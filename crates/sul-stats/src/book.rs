//! What SUL writes down about play time: for every game its total, on the days when that total grew.
//!
//! Steam keeps one total per game and no history, so hours per month can only be known from the day SUL began to write totals
//! down. A day is a whole number of days since 1970-01-01, in the owner's own time. Pure rules: no files, no clock.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::recap::{Snapshot, by_month, civil, played_in};

/// A game's play time as its store tells it now.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Total {
    /// SUL's own id of the game.
    pub game: String,
    pub minutes: u32,
    /// The day it was last played, if that is known.
    pub last_day: Option<u32>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Book {
    /// The first day SUL wrote totals down.
    since: Option<u32>,
    /// The last day it did.
    looked: Option<u32>,
    /// For every game the days on which its total grew, oldest first, each with the total as it then stood.
    games: BTreeMap<String, Vec<(u32, u32)>>,
}

impl Book {
    /// The first day SUL wrote totals down. What was played before it is only in the totals.
    pub fn since(&self) -> Option<u32> {
        self.since
    }

    /// Write down today's totals. Says whether anything has to be saved.
    ///
    /// The play belongs to the day the game was last played, which can be long before today when SUL was not opened. A total that
    /// went down is left out: play time only grows. A game that was not there at the last look had no play then, so all of it is new.
    pub fn note(&mut self, today: u32, totals: &[Total]) -> bool {
        let mut changed = self.looked != Some(today);
        for total in totals.iter().filter(|t| t.minutes > 0) {
            let played = total.last_day.unwrap_or(today).min(today);
            let days = self.games.entry(total.game.clone()).or_default();
            match days.last_mut() {
                Some((_, known)) if *known >= total.minutes => continue,
                Some((day, known)) if *day >= played => *known = total.minutes,
                Some(_) => days.push((played, total.minutes)),
                None => {
                    if let Some(looked) = self.looked {
                        days.push((looked.min(played.saturating_sub(1)), 0));
                    }
                    days.push((played, total.minutes));
                }
            }
            changed = true;
        }
        self.since = Some(self.since.map_or(today, |since| since.min(today)));
        self.looked = Some(today);
        changed
    }

    /// Every game with the last total SUL knows and the day it was last played.
    pub fn totals(&self) -> impl Iterator<Item = (&str, u32, u32)> {
        self.games.iter().filter_map(|(game, days)| {
            let &(day, minutes) = days.last()?;
            Some((game.as_str(), minutes, day))
        })
    }

    /// The same book as if only these games had ever been in it.
    pub fn only(&self, games: impl Fn(&str) -> bool) -> Self {
        let mut book = self.clone();
        book.games.retain(|game, _| games(game));
        book
    }

    /// This book and another one as one. No game should be in both.
    pub fn with(&self, other: &Self) -> Self {
        let mut both = self.clone();
        both.games.extend(other.games.clone());
        both.since = [self.since, other.since].into_iter().flatten().min();
        both.looked = self.looked.max(other.looked);
        both
    }

    /// Minutes played per game from `from` to `to`, both included, as far as SUL knows them. Games without any are left out.
    pub fn played(&self, from: u32, to: u32) -> BTreeMap<&str, u32> {
        played_in(&self.snapshots(), from, to)
    }

    /// Minutes played in each month of `year`, all games together. `None` is a month SUL cannot know: before it began to write
    /// totals down, or after today.
    pub fn months(&self, year: u32, today: u32) -> [Option<u32>; 12] {
        let Some(since) = self.since else {
            return [None; 12];
        };
        let number = |day| {
            let (year, month, _) = civil(day);
            u64::from(year) * 12 + u64::from(month) - 1
        };
        let known = number(since)..=number(today);
        let minutes = by_month(&self.snapshots(), year);
        std::array::from_fn(|month| {
            known
                .contains(&(u64::from(year) * 12 + month as u64))
                .then_some(minutes[month])
        })
    }

    fn snapshots(&self) -> Vec<Snapshot<&str>> {
        self.games
            .iter()
            .flat_map(|(game, days)| {
                days.iter().map(|&(day, minutes_total)| Snapshot {
                    day,
                    game: game.as_str(),
                    minutes_total,
                })
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn t(game: &str, minutes: u32, last_day: u32) -> Total {
        Total {
            game: game.to_owned(),
            minutes,
            last_day: Some(last_day),
        }
    }

    fn played(book: &Book, from: u32, to: u32) -> Vec<(&str, u32)> {
        book.played(from, to).into_iter().collect()
    }

    #[test]
    fn play_from_before_the_first_day_is_not_counted_and_play_after_it_is() {
        let mut book = Book::default();
        assert_eq!(book.since(), None);
        assert!(book.note(100, &[t("a", 6000, 90)]));
        assert_eq!(book.since(), Some(100));
        assert!(played(&book, 0, 100).is_empty());

        assert!(book.note(103, &[t("a", 6090, 102)]));
        assert_eq!(played(&book, 101, 103), [("a", 90)]);
        assert_eq!(book.since(), Some(100), "the first day stays");
    }

    #[test]
    fn the_play_belongs_to_the_day_the_game_was_last_played_not_to_the_day_sul_looked() {
        let mut book = Book::default();
        book.note(100, &[t("a", 60, 99)]);
        book.note(140, &[t("a", 100, 110)]);
        assert_eq!(played(&book, 101, 110), [("a", 40)]);
        assert!(played(&book, 111, 140).is_empty());
    }

    #[test]
    fn looking_twice_on_one_day_counts_the_play_once() {
        let mut book = Book::default();
        book.note(100, &[t("a", 60, 100)]);
        assert!(book.note(100, &[t("a", 75, 100)]));
        assert!(!book.note(100, &[t("a", 75, 100)]), "nothing new to keep");
        book.note(101, &[t("a", 80, 101)]);
        assert_eq!(played(&book, 101, 101), [("a", 5)]);
    }

    #[test]
    fn play_later_on_the_first_day_is_counted() {
        let mut book = Book::default();
        book.note(100, &[t("a", 60, 95)]);
        book.note(100, &[t("a", 75, 100)]);
        assert_eq!(played(&book, 100, 100), [("a", 15)]);
    }

    #[test]
    fn a_game_that_is_new_since_the_last_look_counts_from_zero() {
        let mut book = Book::default();
        book.note(100, &[t("a", 60, 95)]);
        // Played for the first time in the evening of the same day, and on a later day.
        book.note(100, &[t("a", 60, 95), t("b", 45, 100)]);
        book.note(120, &[t("a", 60, 95), t("b", 45, 100), t("c", 30, 118)]);
        assert_eq!(played(&book, 100, 100), [("b", 45)]);
        assert_eq!(played(&book, 101, 120), [("c", 30)]);
    }

    #[test]
    fn a_game_without_play_is_not_kept_and_counts_from_zero_when_it_is_played() {
        let mut book = Book::default();
        let never = Total {
            game: "a".to_owned(),
            minutes: 0,
            last_day: None,
        };
        book.note(100, &[never]);
        book.note(104, &[t("a", 20, 104)]);
        assert_eq!(played(&book, 101, 104), [("a", 20)]);
    }

    #[test]
    fn a_total_that_goes_down_changes_nothing() {
        let mut book = Book::default();
        book.note(100, &[t("a", 600, 99)]);
        book.note(101, &[t("a", 20, 101)]);
        book.note(102, &[t("a", 630, 102)]);
        assert_eq!(played(&book, 101, 102), [("a", 30)]);
    }

    #[test]
    fn a_day_that_cannot_be_right_is_put_right() {
        let mut book = Book::default();
        book.note(100, &[t("a", 60, 500)]);
        // A last day in the future becomes today; one before the last growth becomes the day of that growth.
        book.note(102, &[t("a", 70, 900)]);
        assert_eq!(played(&book, 101, 102), [("a", 10)]);
        book.note(104, &[t("a", 75, 3)]);
        assert_eq!(played(&book, 101, 102), [("a", 15)]);
        let unknown = Total {
            last_day: None,
            ..t("a", 80, 0)
        };
        book.note(106, &[unknown]);
        assert_eq!(played(&book, 103, 106), [("a", 5)], "unknown: today");
    }

    #[test]
    fn a_clock_that_was_set_back_does_not_break_the_book() {
        let mut book = Book::default();
        book.note(100, &[t("a", 60, 100)]);
        book.note(50, &[t("a", 65, 50), t("b", 10, 50)]);
        book.note(101, &[t("a", 70, 101), t("b", 12, 101)]);
        assert_eq!(played(&book, 101, 101), [("a", 5), ("b", 2)]);
        assert_eq!(book.since(), Some(50));
    }

    #[test]
    fn a_month_before_sul_counted_or_after_today_is_unknown_not_zero() {
        let day = |m, d| crate::recap::days_from_civil(2027, m, d).unwrap();
        let mut book = Book::default();
        book.note(day(3, 20), &[t("a", 60, day(3, 19)), t("b", 5, day(1, 1))]);
        book.note(day(4, 2), &[t("a", 90, day(3, 31)), t("b", 5, day(1, 1))]);
        book.note(day(6, 10), &[t("a", 200, day(6, 9)), t("b", 25, day(6, 9))]);
        let mut expected = [None; 12];
        expected[2] = Some(30);
        expected[3] = Some(0);
        expected[4] = Some(0);
        expected[5] = Some(110 + 20);
        assert_eq!(book.months(2027, day(6, 10)), expected);
        assert_eq!(book.months(2026, day(6, 10)), [None; 12]);
        assert_eq!(Book::default().months(2027, day(6, 10)), [None; 12]);
    }

    #[test]
    fn it_tells_the_last_total_of_every_game_and_when_that_was() {
        let mut book = Book::default();
        book.note(100, &[t("a", 60, 90), t("b", 5, 20)]);
        book.note(110, &[t("a", 75, 108), t("b", 5, 20)]);
        let totals: Vec<_> = book.totals().collect();
        assert_eq!(totals, [("a", 75, 108), ("b", 5, 20)]);
    }

    #[test]
    fn a_book_with_only_some_games_counts_them_as_before() {
        let mut book = Book::default();
        book.note(100, &[t("a", 60, 90), t("b", 5, 20)]);
        book.note(110, &[t("a", 75, 108), t("b", 25, 109)]);
        let only = book.only(|game| game == "a");
        assert_eq!(only.totals().collect::<Vec<_>>(), [("a", 75, 108)]);
        assert_eq!(played(&only, 101, 110), [("a", 15)]);
        assert_eq!(only.since(), Some(100));
    }

    #[test]
    fn two_books_can_be_read_as_one() {
        let (mut one, mut two) = (Book::default(), Book::default());
        one.note(100, &[t("a", 60, 90)]);
        one.note(110, &[t("a", 75, 108)]);
        two.note(103, &[]);
        two.note(112, &[t("b", 20, 112)]);
        let both = one.with(&two);
        assert_eq!(both, two.with(&one));
        let totals: Vec<_> = both.totals().collect();
        assert_eq!(totals, [("a", 75, 108), ("b", 20, 112)]);
        assert_eq!(played(&both, 101, 112), [("a", 15), ("b", 20)]);
        assert_eq!(both.since(), Some(100));

        let nothing = Book::default();
        assert_eq!([one.with(&nothing), nothing.with(&one)], [one.clone(), one]);
    }

    #[test]
    fn a_book_survives_being_saved_and_read_again() {
        let mut book = Book::default();
        book.note(100, &[t("a", 60, 95), t("b", 5, 100)]);
        book.note(101, &[t("a", 90, 101)]);
        let text = serde_json::to_string(&book).unwrap();
        assert_eq!(serde_json::from_str::<Book>(&text).unwrap(), book);
    }

    #[test]
    fn a_book_with_days_out_of_order_is_read_without_a_panic() {
        let text = r#"{"since":100,"looked":90,"games":{"a":[[90,50],[80,70],[95,10]],"b":[]}}"#;
        let mut book: Book = serde_json::from_str(text).unwrap();
        book.note(120, &[t("a", 100, 120), t("b", 1, 120)]);
        let _ = book.played(0, u32::MAX);
        let _ = book.months(1970, 120);
    }
}
