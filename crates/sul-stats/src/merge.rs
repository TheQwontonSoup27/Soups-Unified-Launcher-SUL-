//! Joining what Steam's files on this PC say with what Steam's web service says.

use crate::steam::Owned;
use std::collections::BTreeMap;

/// What Steam's own files on the PC held for one game. Any of the numbers may be missing.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LocalGame {
    pub appid: u32,
    pub minutes_total: Option<u32>,
    /// Play in the two weeks before Steam last wrote the file.
    pub minutes_2w: Option<u32>,
    pub last_played: Option<u64>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Source {
    Local,
    Web,
    Both,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Numbers {
    pub appid: u32,
    pub minutes_total: u32,
    pub minutes_2w: u32,
    pub last_played: Option<u64>,
    pub source: Source,
}

/// One row per game in either list, sorted by app id. Playtime only ever grows, and the files can be ahead of the web
/// service (a game played a minute ago), so the larger total wins; the later last-played time wins; the two-week figure
/// comes from the web service where it has the game, because a file keeps an old one until Steam writes it again.
pub fn merge(local: &[LocalGame], web: &[Owned]) -> Vec<Numbers> {
    let mut rows: BTreeMap<u32, Numbers> = BTreeMap::new();
    for l in local {
        rows.insert(
            l.appid,
            Numbers {
                appid: l.appid,
                minutes_total: l.minutes_total.unwrap_or(0),
                minutes_2w: l.minutes_2w.unwrap_or(0),
                last_played: l.last_played,
                source: Source::Local,
            },
        );
    }
    for w in web {
        match rows.get_mut(&w.appid) {
            Some(n) => {
                n.minutes_total = n.minutes_total.max(w.minutes_total);
                n.minutes_2w = w.minutes_2w;
                n.last_played = n.last_played.max(w.last_played);
                n.source = Source::Both;
            }
            None => {
                rows.insert(
                    w.appid,
                    Numbers {
                        appid: w.appid,
                        minutes_total: w.minutes_total,
                        minutes_2w: w.minutes_2w,
                        last_played: w.last_played,
                        source: Source::Web,
                    },
                );
            }
        }
    }
    rows.into_values().collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn web(appid: u32, total: u32, two: u32, last: Option<u64>) -> Owned {
        Owned {
            appid,
            name: None,
            minutes_total: total,
            minutes_2w: two,
            last_played: last,
        }
    }

    fn local(appid: u32, total: Option<u32>, last: Option<u64>) -> LocalGame {
        LocalGame {
            appid,
            minutes_total: total,
            minutes_2w: None,
            last_played: last,
        }
    }

    #[test]
    fn the_files_two_weeks_count_only_where_the_web_service_says_nothing() {
        let with = |appid| LocalGame {
            minutes_2w: Some(30),
            ..local(appid, Some(100), None)
        };
        let m = merge(&[with(1), with(2)], &[web(1, 100, 4, None)]);
        assert_eq!((m[0].minutes_2w, m[1].minutes_2w), (4, 30));
    }

    #[test]
    fn games_in_only_one_list_keep_that_source() {
        let m = merge(&[local(2, Some(10), Some(5))], &[web(1, 20, 3, Some(9))]);
        assert_eq!(m.len(), 2);
        assert_eq!(m[0].appid, 1);
        assert_eq!(
            (m[0].minutes_total, m[0].minutes_2w, m[0].source),
            (20, 3, Source::Web)
        );
        assert_eq!(m[1].appid, 2);
        assert_eq!(
            (m[1].minutes_total, m[1].minutes_2w, m[1].source),
            (10, 0, Source::Local)
        );
        assert_eq!(m[1].last_played, Some(5));
    }

    #[test]
    fn the_larger_total_wins_whichever_side_it_is_on() {
        let m = merge(&[local(1, Some(100), None)], &[web(1, 90, 4, None)]);
        assert_eq!((m[0].minutes_total, m[0].source), (100, Source::Both));
        let m = merge(&[local(1, Some(80), None)], &[web(1, 90, 4, None)]);
        assert_eq!(m[0].minutes_total, 90);
        assert_eq!(m[0].minutes_2w, 4);
    }

    #[test]
    fn a_missing_local_total_is_not_a_zero_that_hides_the_web_total() {
        let m = merge(&[local(1, None, Some(7))], &[web(1, 55, 0, None)]);
        assert_eq!(m[0].minutes_total, 55);
        assert_eq!(m[0].last_played, Some(7));
    }

    #[test]
    fn the_later_last_played_time_wins_and_none_never_beats_a_time() {
        let m = merge(&[local(1, None, Some(50))], &[web(1, 0, 0, Some(40))]);
        assert_eq!(m[0].last_played, Some(50));
        let m = merge(&[local(1, None, Some(30))], &[web(1, 0, 0, Some(40))]);
        assert_eq!(m[0].last_played, Some(40));
        let m = merge(&[local(1, None, None)], &[web(1, 0, 0, None)]);
        assert_eq!(m[0].last_played, None);
    }

    #[test]
    fn the_result_is_sorted_and_empty_in_means_empty_out() {
        let m = merge(
            &[local(9, None, None), local(3, None, None)],
            &[web(5, 1, 0, None)],
        );
        assert_eq!(m.iter().map(|n| n.appid).collect::<Vec<_>>(), [3, 5, 9]);
        assert!(merge(&[], &[]).is_empty());
    }
}
