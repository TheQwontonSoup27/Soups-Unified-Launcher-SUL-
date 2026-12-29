//! Follows one match: when it starts, when it ends, and why (D-192).
use crate::match_profile::Profile;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EndReason {
    ScreenText,
    OwnerStopped,
    LongestMatch,
    GameClosed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Event {
    Started,
    /// `keep_after_ms` is how long the recorder keeps going after the end.
    Ended {
        reason: EndReason,
        keep_after_ms: u32,
    },
}

#[derive(Debug)]
pub struct Tracker {
    profile: Profile,
    started_ms: Option<u64>,
}

impl Tracker {
    pub fn new(profile: Profile) -> Self {
        Self {
            profile,
            started_ms: None,
        }
    }

    pub fn is_recording(&self) -> bool {
        self.started_ms.is_some()
    }

    pub fn started_at_ms(&self) -> Option<u64> {
        self.started_ms
    }

    fn end(&mut self, reason: EndReason, keep_after_ms: u32) -> Option<Event> {
        self.started_ms.take()?;
        Some(Event::Ended {
            reason,
            keep_after_ms,
        })
    }

    /// One piece of text the screen reader found in one box.
    pub fn observe(&mut self, region: &str, read: &str, now_ms: u64) -> Option<Event> {
        if self.started_ms.is_none() {
            if self.profile.start.iter().any(|t| t.matches(region, read)) {
                self.started_ms = Some(now_ms);
                return Some(Event::Started);
            }
            None
        } else if self.profile.end.iter().any(|t| t.matches(region, read)) {
            let keep = u32::from(self.profile.post_roll_s) * 1000;
            self.end(EndReason::ScreenText, keep)
        } else {
            None
        }
    }

    /// The owner starts it by hand. Nothing happens while already recording.
    pub fn owner_start(&mut self, now_ms: u64) -> Option<Event> {
        if self.started_ms.is_some() {
            return None;
        }
        self.started_ms = Some(now_ms);
        Some(Event::Started)
    }

    /// The owner stops it by hand: no time is kept after.
    pub fn owner_stop(&mut self) -> Option<Event> {
        self.end(EndReason::OwnerStopped, 0)
    }

    pub fn game_closed(&mut self) -> Option<Event> {
        self.end(EndReason::GameClosed, 0)
    }

    /// Call now and then: ends a match that has run past the longest allowed.
    /// A clock that went backwards never ends anything.
    pub fn tick(&mut self, now_ms: u64) -> Option<Event> {
        let started = self.started_ms?;
        let longest = u64::from(self.profile.max_minutes) * 60_000;
        if now_ms.saturating_sub(started) >= longest {
            self.end(EndReason::LongestMatch, 0)
        } else {
            None
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::match_profile::parse;

    fn tracker() -> Tracker {
        let p = parse("version = 1\ngame = \"G\"\npost_roll_s = 10\nmax_minutes = 2\n[[start]]\nregion = \"a\"\ncontains = \"go\"\n[[end]]\nregion = \"b\"\ncontains = \"done\"\n").unwrap();
        Tracker::new(p)
    }

    #[test]
    fn a_match_starts_and_ends_on_screen_text() {
        let mut t = tracker();
        assert!(!t.is_recording());
        assert_eq!(t.observe("b", "all done", 1), None);
        assert_eq!(t.observe("a", "nothing", 2), None);
        assert_eq!(t.observe("a", "GO!", 1_000), Some(Event::Started));
        assert!(t.is_recording());
        assert_eq!(t.started_at_ms(), Some(1_000));
        assert_eq!(
            t.observe("b", "Done", 5_000),
            Some(Event::Ended {
                reason: EndReason::ScreenText,
                keep_after_ms: 10_000
            })
        );
        assert!(!t.is_recording());
        assert_eq!(t.started_at_ms(), None);
    }

    #[test]
    fn a_second_start_text_does_not_start_again_and_the_end_text_in_the_wrong_box_does_not_end() {
        let mut t = tracker();
        t.observe("a", "go", 1);
        assert_eq!(t.observe("a", "go", 2), None);
        assert_eq!(t.started_at_ms(), Some(1));
        assert_eq!(t.observe("a", "done", 3), None);
        assert!(t.is_recording());
    }

    #[test]
    fn the_owner_can_start_and_stop_by_hand() {
        let mut t = tracker();
        assert_eq!(t.owner_stop(), None);
        assert_eq!(t.owner_start(10), Some(Event::Started));
        assert_eq!(t.owner_start(20), None);
        assert_eq!(t.started_at_ms(), Some(10));
        assert_eq!(
            t.owner_stop(),
            Some(Event::Ended {
                reason: EndReason::OwnerStopped,
                keep_after_ms: 0
            })
        );
        assert_eq!(t.owner_stop(), None);
    }

    #[test]
    fn the_game_closing_ends_it_with_nothing_kept() {
        let mut t = tracker();
        assert_eq!(t.game_closed(), None);
        t.owner_start(0);
        assert_eq!(
            t.game_closed(),
            Some(Event::Ended {
                reason: EndReason::GameClosed,
                keep_after_ms: 0
            })
        );
    }

    #[test]
    fn the_longest_match_ends_it_exactly_at_the_limit() {
        let mut t = tracker();
        assert_eq!(t.tick(999_999), None);
        t.owner_start(1_000);
        assert_eq!(t.tick(120_999), None);
        assert_eq!(
            t.tick(121_000),
            Some(Event::Ended {
                reason: EndReason::LongestMatch,
                keep_after_ms: 0
            })
        );
        assert_eq!(t.tick(999_999), None);
    }

    #[test]
    fn a_clock_that_goes_backwards_never_ends_a_match() {
        let mut t = tracker();
        t.owner_start(500_000);
        assert_eq!(t.tick(1), None);
        assert!(t.is_recording());
    }

    #[test]
    fn it_can_run_again_after_an_end() {
        let mut t = tracker();
        t.observe("a", "go", 1);
        t.observe("b", "done", 2);
        assert_eq!(t.observe("a", "go", 3), Some(Event::Started));
        assert_eq!(t.started_at_ms(), Some(3));
    }
}
