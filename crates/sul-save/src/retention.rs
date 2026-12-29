//! Which save copies to keep. The owner's rule (D-196): the newest ten copies, plus the newest copy of each of the last
//! fourteen days, plus anything he pinned. Everything else may be thinned, only inside SUL's own copy folders.
//!
//! Pure: the caller passes the copies and today's day number in his own time zone, and does the deleting.

use std::cmp::Reverse;
use std::collections::HashSet;

/// How many of the newest copies are always kept.
pub const KEEP_NEWEST: usize = 10;
/// How many days (today and the days before it) keep their newest copy.
pub const KEEP_DAYS: i64 = 14;
/// The most copies one plan will look at.
pub const MAX_COPIES: usize = 10_000;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SaveCopy {
    pub id: u64,
    /// Seconds since 1970 (UTC). Orders the copies.
    pub taken_at: i64,
    /// The day he would call it, as a day number in his own time zone (the caller works it out).
    pub day: i64,
    pub pinned: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum RetentionError {
    #[error("more than {MAX_COPIES} copies")]
    TooMany,
    #[error("copy {0} is listed twice")]
    DuplicateId(u64),
}

/// Both lists are ordered newest first.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Plan {
    pub keep: Vec<u64>,
    pub thin: Vec<u64>,
}

pub fn plan(copies: &[SaveCopy], today: i64) -> Result<Plan, RetentionError> {
    if copies.len() > MAX_COPIES {
        return Err(RetentionError::TooMany);
    }
    let mut ids = HashSet::new();
    for c in copies {
        if !ids.insert(c.id) {
            return Err(RetentionError::DuplicateId(c.id));
        }
    }
    let mut order: Vec<&SaveCopy> = copies.iter().collect();
    order.sort_by_key(|c| Reverse((c.taken_at, c.id)));
    let first_day = today - (KEEP_DAYS - 1);
    let mut days_seen = HashSet::new();
    let mut plan = Plan {
        keep: Vec::new(),
        thin: Vec::new(),
    };
    for (n, c) in order.into_iter().enumerate() {
        let newest = n < KEEP_NEWEST;
        let day_winner = (first_day..=today).contains(&c.day) && days_seen.insert(c.day);
        if newest || day_winner || c.pinned {
            plan.keep.push(c.id);
        } else {
            plan.thin.push(c.id);
        }
    }
    Ok(plan)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn c(id: u64, taken_at: i64, day: i64) -> SaveCopy {
        SaveCopy {
            id,
            taken_at,
            day,
            pinned: false,
        }
    }

    #[test]
    fn nothing_to_plan() {
        assert_eq!(
            plan(&[], 100).unwrap(),
            Plan {
                keep: vec![],
                thin: vec![]
            }
        );
    }

    #[test]
    fn ten_copies_on_one_day_are_all_kept() {
        let v: Vec<_> = (0..10).map(|i| c(i, 1000 + i as i64, 100)).collect();
        let p = plan(&v, 100).unwrap();
        assert_eq!(p.keep.len(), 10);
        assert!(p.thin.is_empty());
    }

    #[test]
    fn the_eleventh_copy_of_a_day_is_thinned() {
        let v: Vec<_> = (0..11).map(|i| c(i, 1000 + i as i64, 100)).collect();
        let p = plan(&v, 100).unwrap();
        assert_eq!(p.keep, vec![10, 9, 8, 7, 6, 5, 4, 3, 2, 1]);
        assert_eq!(p.thin, vec![0]);
    }

    #[test]
    fn one_copy_a_day_for_twenty_days_keeps_fourteen() {
        // day d = 100 - i, copy i; newest first is i = 0.
        let v: Vec<_> = (0..20)
            .map(|i| c(i, 100_000 - (i as i64) * 86_400, 100 - i as i64))
            .collect();
        let p = plan(&v, 100).unwrap();
        assert_eq!(p.keep, (0..14).collect::<Vec<u64>>());
        assert_eq!(p.thin, (14..20).collect::<Vec<u64>>());
    }

    #[test]
    fn day_window_edges() {
        // today - 13 is inside, today - 14 is outside.
        let mut v: Vec<_> = (0..10).map(|i| c(i, 50_000 + i as i64, 100)).collect();
        v.push(c(20, 40_000, 87)); // today - 13
        v.push(c(21, 30_000, 86)); // today - 14
        let p = plan(&v, 100).unwrap();
        assert!(p.keep.contains(&20));
        assert_eq!(p.thin, vec![21]);
    }

    #[test]
    fn only_the_newest_copy_of_each_day_is_kept() {
        // three copies a day for ten days; ids grow with time.
        let mut v = Vec::new();
        let mut id = 0;
        for d in 0..10i64 {
            for k in 0..3i64 {
                v.push(c(id, d * 86_400 + k * 3_600, 91 + d));
                id += 1;
            }
        }
        let p = plan(&v, 100).unwrap();
        // newest ten copies: ids 29 down to 20 (days 100, 99, 98 and part of 97); the newest of days 91..=96 are kept too.
        for newest_of_day in [2u64, 5, 8, 11, 14, 17, 20, 23, 26, 29] {
            assert!(p.keep.contains(&newest_of_day), "{newest_of_day}");
        }
        assert!(p.thin.contains(&0));
        assert!(p.thin.contains(&19));
        assert_eq!(p.keep.len() + p.thin.len(), 30);
    }

    #[test]
    fn a_pinned_old_copy_is_kept() {
        let mut v: Vec<_> = (0..12).map(|i| c(i, 1000 + i as i64, 100)).collect();
        v[0].pinned = true;
        let p = plan(&v, 100).unwrap();
        assert!(p.keep.contains(&0));
        assert_eq!(p.thin, vec![1]);
    }

    #[test]
    fn copies_from_the_future_count_as_newest_but_not_as_a_day() {
        let mut v: Vec<_> = (0..10).map(|i| c(i, 1000 + i as i64, 100)).collect();
        v.push(c(50, 9_999_999, 101)); // tomorrow: newest, outside the day window
        v.push(c(51, 9_999_998, 101)); // tomorrow, older: not the day's newest, not in the newest ten
        let p = plan(&v, 100).unwrap();
        assert_eq!(p.keep[0], 50);
        assert!(p.thin.contains(&51) || p.keep.contains(&51));
        // ten newest = 50, 51, then ids 9..=2; so id 1 and 0 are thinned unless they are a day's newest (they are not).
        assert_eq!(p.thin, vec![1, 0]);
    }

    #[test]
    fn equal_times_are_ordered_by_id() {
        let v: Vec<_> = (0..11).map(|i| c(i, 1000, 100)).collect();
        let p = plan(&v, 100).unwrap();
        assert_eq!(p.thin, vec![0]);
    }

    #[test]
    fn the_order_of_the_input_does_not_matter() {
        let v: Vec<_> = (0..30)
            .map(|i| c(i, 1000 + (i as i64) * 7_000, 90 + (i as i64) / 3))
            .collect();
        let mut w = v.clone();
        w.reverse();
        assert_eq!(plan(&v, 100).unwrap(), plan(&w, 100).unwrap());
    }

    #[test]
    fn keep_and_thin_partition_the_copies() {
        let v: Vec<_> = (0..57)
            .map(|i| c(i, 1000 + (i as i64) * 20_000, 80 + (i as i64) / 4))
            .collect();
        let p = plan(&v, 94).unwrap();
        let mut all: Vec<u64> = p.keep.iter().chain(p.thin.iter()).copied().collect();
        all.sort_unstable();
        assert_eq!(all, (0..57).collect::<Vec<u64>>());
        assert!(p.keep.iter().all(|k| !p.thin.contains(k)));
        assert!(p.keep.len() >= KEEP_NEWEST);
    }

    #[test]
    fn the_newest_copy_is_never_thinned_even_if_its_day_is_unknown() {
        let v = vec![c(1, 5, -1_000_000)];
        assert_eq!(plan(&v, 100).unwrap().keep, vec![1]);
    }

    #[test]
    fn limits() {
        let v: Vec<_> = (0..MAX_COPIES as u64).map(|i| c(i, i as i64, 5)).collect();
        assert!(plan(&v, 5).is_ok());
        let mut w = v.clone();
        w.push(c(MAX_COPIES as u64, 0, 5));
        assert_eq!(plan(&w, 5), Err(RetentionError::TooMany));
        let d = vec![c(1, 1, 1), c(1, 2, 2)];
        assert_eq!(plan(&d, 2), Err(RetentionError::DuplicateId(1)));
    }

    #[test]
    fn the_numbers_are_the_ones_on_the_card() {
        assert_eq!((KEEP_NEWEST, KEEP_DAYS, MAX_COPIES), (10, 14, 10_000));
    }

    #[test]
    fn today_counts_as_a_day_and_tomorrow_does_not() {
        // ten copies from the day after tomorrow fill the newest ten
        let mut v: Vec<_> = (0..10).map(|i| c(100 + i, 5000 + i as i64, 102)).collect();
        v.push(c(1, 100, 100)); // today: kept as the newest copy of its day
        v.push(c(2, 200, 101)); // tomorrow: not a day, not in the newest ten
        let p = plan(&v, 100).unwrap();
        assert!(p.keep.contains(&1));
        assert_eq!(p.thin, vec![2]);
    }
}
