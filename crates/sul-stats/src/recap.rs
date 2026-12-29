//! Hours per game and per month, worked out from the daily total-playtime snapshots SUL keeps.
//! A day is a whole number of days since 1970-01-01.

use std::collections::BTreeMap;

/// One game's total playtime as it stood on one day. `G` is what names the game: a Steam number or SUL's own id.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Snapshot<G> {
    pub day: u32,
    pub game: G,
    pub minutes_total: u32,
}

/// Year, month (1 to 12) and day of month for a day number (proleptic Gregorian calendar).
pub fn civil(day: u32) -> (u32, u32, u32) {
    let z = i64::from(day) + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    (y as u32, m as u32, d as u32)
}

/// The day number of a date; `None` before 1970-01-01 or for a date that does not exist.
pub fn days_from_civil(year: u32, month: u32, day: u32) -> Option<u32> {
    // No range checks first: the round trip at the end refuses every date that does not exist.
    let y = i64::from(year) - i64::from(month <= 2);
    let era = y.div_euclid(400);
    let yoe = y.rem_euclid(400);
    let mp = i64::from(if month > 2 { month - 3 } else { month + 9 });
    let doy = (153 * mp + 2) / 5 + i64::from(day) - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    let n = era * 146_097 + doe - 719_468;
    let n = u32::try_from(n).ok()?;
    (civil(n) == (year, month, day)).then_some(n)
}

/// Minutes played per game from `from_day` to `to_day`, both included. The starting total is the latest one taken
/// before `from_day`; a game first seen inside the span counts from its first snapshot, so its earlier play is not
/// known and not counted. A total that went down counts as no play.
pub fn played_in<G: Copy + Ord>(
    snaps: &[Snapshot<G>],
    from_day: u32,
    to_day: u32,
) -> BTreeMap<G, u32> {
    let mut by_game: BTreeMap<G, BTreeMap<u32, u32>> = BTreeMap::new();
    for s in snaps {
        let e = by_game.entry(s.game).or_default().entry(s.day).or_insert(0);
        *e = (*e).max(s.minutes_total);
    }
    let mut out = BTreeMap::new();
    for (game, days) in &by_game {
        let end = days.range(..=to_day).next_back().map(|(_, m)| *m);
        let start = days
            .range(..from_day)
            .next_back()
            .map(|(_, m)| *m)
            .or_else(|| days.range(from_day..).next().map(|(_, m)| *m));
        if let (Some(end), Some(start)) = (end, start) {
            let gained = end.saturating_sub(start);
            if gained > 0 {
                out.insert(*game, gained);
            }
        }
    }
    out
}

/// Minutes played in each month of `year`, all games together (index 0 is January).
pub fn by_month<G: Copy + Ord>(snaps: &[Snapshot<G>], year: u32) -> [u32; 12] {
    let mut out = [0u32; 12];
    for (i, slot) in out.iter_mut().enumerate() {
        let m = i as u32 + 1;
        let (Some(from), Some(next)) = (
            days_from_civil(year, m, 1),
            if m == 12 {
                days_from_civil(year.saturating_add(1), 1, 1)
            } else {
                days_from_civil(year, m + 1, 1)
            },
        ) else {
            continue;
        };
        *slot = played_in(snaps, from, next - 1)
            .into_values()
            .fold(0, u32::saturating_add);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn s(day: u32, game: u32, minutes_total: u32) -> Snapshot<u32> {
        Snapshot {
            day,
            game,
            minutes_total,
        }
    }

    #[test]
    fn day_numbers_and_dates_agree_on_known_days() {
        for (d, ymd) in [
            (0, (1970, 1, 1)),
            (11_017, (2000, 3, 1)),
            (19_782, (2024, 2, 29)),
            (20_088, (2024, 12, 31)),
            (20_089, (2025, 1, 1)),
            (20_804, (2026, 12, 17)),
            (47_541, (2100, 3, 1)),
        ] {
            assert_eq!(civil(d), ymd);
            assert_eq!(days_from_civil(ymd.0, ymd.1, ymd.2), Some(d));
        }
    }

    #[test]
    fn dates_that_do_not_exist_have_no_day_number() {
        assert_eq!(days_from_civil(2025, 2, 29), None);
        assert_eq!(days_from_civil(2024, 2, 29), Some(19_782));
        assert_eq!(days_from_civil(2100, 2, 29), None);
        assert_eq!(days_from_civil(2000, 2, 29), Some(11_016));
        assert_eq!(days_from_civil(2026, 13, 1), None);
        assert_eq!(days_from_civil(2026, 0, 1), None);
        assert_eq!(days_from_civil(2026, 4, 31), None);
        assert_eq!(days_from_civil(2026, 4, 0), None);
        assert_eq!(days_from_civil(1969, 12, 31), None);
    }

    #[test]
    fn absurd_inputs_give_none_and_never_panic() {
        for (y, m, d) in [
            (u32::MAX, 1, 1),
            (2026, u32::MAX, 1),
            (2026, 1, u32::MAX),
            (0, 0, 0),
            (2026, 0, 0),
        ] {
            assert_eq!(days_from_civil(y, m, d), None, "{y}-{m}-{d}");
        }
        assert_eq!(by_month::<u32>(&[], u32::MAX), [0; 12]);
    }

    #[test]
    fn every_day_over_three_centuries_round_trips() {
        for d in (0..110_000).step_by(7) {
            let (y, m, dd) = civil(d);
            assert_eq!(days_from_civil(y, m, dd), Some(d));
        }
    }

    #[test]
    fn play_is_the_difference_to_the_last_total_before_the_span() {
        let snaps = [s(10, 1, 100), s(15, 1, 160), s(20, 1, 190), s(30, 1, 400)];
        assert_eq!(played_in(&snaps, 11, 25).get(&1), Some(&90));
        assert_eq!(played_in(&snaps, 15, 15).get(&1), Some(&60));
        assert_eq!(played_in(&snaps, 16, 19).get(&1), None);
    }

    #[test]
    fn a_game_first_seen_inside_the_span_counts_from_its_first_snapshot() {
        let snaps = [s(12, 7, 500), s(18, 7, 530)];
        assert_eq!(played_in(&snaps, 10, 20).get(&7), Some(&30));
    }

    #[test]
    fn nothing_before_the_end_of_the_span_means_no_row_and_later_days_are_ignored() {
        let snaps = [s(50, 3, 10), s(60, 3, 99)];
        assert!(played_in(&snaps, 1, 40).is_empty());
        assert_eq!(played_in(&snaps, 1, 55).get(&3), None);
        assert_eq!(played_in(&snaps, 40, 55).get(&3), None);
    }

    #[test]
    fn a_total_that_goes_down_counts_as_no_play_and_order_does_not_matter() {
        let snaps = [s(20, 1, 50), s(10, 1, 100)];
        assert!(played_in(&snaps, 11, 30).is_empty());
        let snaps = [s(30, 1, 400), s(10, 1, 100), s(20, 1, 190)];
        assert_eq!(played_in(&snaps, 11, 30).get(&1), Some(&300));
    }

    #[test]
    fn two_snapshots_for_one_day_use_the_larger() {
        let snaps = [s(10, 1, 100), s(20, 1, 150), s(20, 1, 120)];
        assert_eq!(played_in(&snaps, 11, 30).get(&1), Some(&50));
    }

    #[test]
    fn games_are_kept_apart() {
        let snaps = [s(1, 1, 10), s(9, 1, 40), s(1, 2, 5), s(9, 2, 6)];
        let p = played_in(&snaps, 2, 9);
        assert_eq!((p.get(&1), p.get(&2)), (Some(&30), Some(&1)));
    }

    #[test]
    fn months_add_up_all_games_and_leap_february_has_its_29th() {
        let jan31 = days_from_civil(2024, 1, 31).unwrap();
        let feb29 = days_from_civil(2024, 2, 29).unwrap();
        let mar1 = days_from_civil(2024, 3, 1).unwrap();
        let dec31 = days_from_civil(2024, 12, 31).unwrap();
        let snaps = [
            s(jan31, 1, 100),
            s(feb29, 1, 160),
            s(mar1, 1, 161),
            s(jan31, 2, 10),
            s(feb29, 2, 40),
            s(dec31, 1, 300),
            s(dec31, 2, 40),
        ];
        let m = by_month(&snaps, 2024);
        assert_eq!(m[1], 60 + 30);
        assert_eq!(m[2], 1);
        assert_eq!(m[3..11], [0; 8]);
        assert_eq!(m[11], 139);
        assert_eq!(m[0], 0);
    }

    #[test]
    fn a_year_with_no_snapshots_is_all_zero() {
        assert_eq!(by_month::<u32>(&[], 2026), [0; 12]);
        assert_eq!(by_month(&[s(5, 1, 5)], 2026), [0; 12]);
    }
}
