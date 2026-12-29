//! The game-first ladder (D-194, replaces the learning-only governor of T-010).
//!
//! The game always wins. This watches the game's frame times against the limit the owner sets and says, for each
//! background job, whether it runs in full, runs reduced, or waits. Jobs give way one at a time, in a fixed order
//! (`ORDER`): what can wait goes first, then what can run smaller, and screen-text reading (OCR) is the last to give way
//! (the owner's choice). The emergency message and the voice lock are never governed: they are not in the list.

use std::collections::VecDeque;

/// Smallest and largest window of frames kept. Nothing is judged until the window is full, so a hitch while a game is
/// loading is not mistaken for a struggling game.
pub const WINDOW_RANGE: std::ops::RangeInclusive<usize> = 10..=10_000;

/// The background jobs, in the order they give way.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Job {
    Learning,
    ClipSqueeze,
    NetworkJobs,
    Checks,
    Answers,
    ReplayBuffer,
    WakeWord,
    Ocr,
}

pub const ORDER: [Job; 8] = [
    Job::Learning,
    Job::ClipSqueeze,
    Job::NetworkJobs,
    Job::Checks,
    Job::Answers,
    Job::ReplayBuffer,
    Job::WakeWord,
    Job::Ocr,
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Level {
    Full,
    /// Runs smaller (a smaller model, lower recording quality, fewer scans).
    Reduced,
    /// Waits until the game is over.
    Paused,
}

impl Job {
    /// Where the job stands in `ORDER` (0 gives way first).
    fn index(self) -> usize {
        match self {
            Job::Learning => 0,
            Job::ClipSqueeze => 1,
            Job::NetworkJobs => 2,
            Job::Checks => 3,
            Job::Answers => 4,
            Job::ReplayBuffer => 5,
            Job::WakeWord => 6,
            Job::Ocr => 7,
        }
    }

    /// True for jobs that can simply wait until the game is over.
    fn can_wait(self) -> bool {
        matches!(
            self,
            Job::Learning | Job::ClipSqueeze | Job::NetworkJobs | Job::Checks
        )
    }
}

#[derive(Debug, PartialEq, Eq, thiserror::Error)]
pub enum LadderError {
    #[error("the frame-time limit must be above zero")]
    BadLimit,
    #[error("the window must be 10 to 10000 frames")]
    BadWindow,
}

#[derive(Debug, Clone)]
pub struct Ladder {
    limit_us: u32,
    window: usize,
    frames: VecDeque<u32>,
    rung: usize,
    since_change: usize,
}

impl Ladder {
    pub fn new(limit_us: u32, window: usize) -> Result<Self, LadderError> {
        if limit_us == 0 {
            return Err(LadderError::BadLimit);
        }
        if !WINDOW_RANGE.contains(&window) {
            return Err(LadderError::BadWindow);
        }
        Ok(Self {
            limit_us,
            window,
            frames: VecDeque::new(),
            rung: 0,
            since_change: 0,
        })
    }

    /// Call with each frame's time in microseconds.
    pub fn observe(&mut self, frame_us: u32) {
        if self.frames.len() == self.window {
            self.frames.pop_front();
        }
        self.frames.push_back(frame_us);
        self.since_change = self.since_change.saturating_add(1);
        if self.frames.len() < self.window {
            return;
        }
        let count = self.frames.len() as u64;
        let over = self.frames.iter().filter(|&&f| f > self.limit_us).count() as u64;
        // Just over 1% slow frames gives up one job (over * 100 > count makes the quotient at least 1); each further whole
        // percent gives up one more, up to all eight.
        let target = if over * 100 > count {
            (over * 100 / count).min(ORDER.len() as u64) as usize
        } else {
            0
        };
        if target > self.rung {
            self.rung = target;
            self.since_change = 0;
            return;
        }
        // Coming back is slower than going: one job per full window, and only while no kept frame is above 80% of the limit.
        // The slow frames that caused the climb stay in the window until it has rolled over, so no other check is needed.
        let calm_line = u64::from(self.limit_us) * 8 / 10;
        let calm = self.frames.iter().all(|&f| u64::from(f) <= calm_line);
        if self.rung > target && calm && self.since_change >= self.window {
            self.rung -= 1;
            self.since_change = 0;
        }
    }

    /// How many jobs, counted from the front of `ORDER`, are giving way now.
    pub fn rung(&self) -> usize {
        self.rung
    }

    pub fn level(&self, job: Job) -> Level {
        if job.index() >= self.rung {
            Level::Full
        } else if job.can_wait() {
            Level::Paused
        } else {
            Level::Reduced
        }
    }

    /// Forget everything: call when the game ends.
    pub fn reset(&mut self) {
        self.frames.clear();
        self.rung = 0;
        self.since_change = 0;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const LIMIT: u32 = 10_000;

    fn ladder(window: usize) -> Ladder {
        Ladder::new(LIMIT, window).unwrap()
    }

    /// `slow` frames over the limit among `total`, the slow ones first.
    fn feed(l: &mut Ladder, total: usize, slow: usize) {
        for i in 0..total {
            l.observe(if i < slow { LIMIT + 1 } else { 1_000 });
        }
    }

    fn calm(l: &mut Ladder, frames: usize) {
        for _ in 0..frames {
            l.observe(1_000);
        }
    }

    #[test]
    fn bad_settings_are_refused() {
        assert_eq!(Ladder::new(0, 100).unwrap_err(), LadderError::BadLimit);
        assert_eq!(Ladder::new(1, 9).unwrap_err(), LadderError::BadWindow);
        assert_eq!(Ladder::new(1, 10_001).unwrap_err(), LadderError::BadWindow);
        assert!(Ladder::new(1, 10).is_ok());
        assert!(Ladder::new(1, 10_000).is_ok());
    }

    #[test]
    fn the_order_has_each_job_once_and_ocr_last() {
        for (i, job) in ORDER.iter().enumerate() {
            assert_eq!(job.index(), i);
        }
        assert_eq!(ORDER[7], Job::Ocr);
        assert_eq!(ORDER[0], Job::Learning);
    }

    #[test]
    fn it_starts_with_everything_running_in_full() {
        let l = ladder(100);
        assert_eq!(l.rung(), 0);
        for job in ORDER {
            assert_eq!(l.level(job), Level::Full);
        }
    }

    #[test]
    fn nothing_is_judged_until_the_window_is_full() {
        for window in [10, 20] {
            let mut l = ladder(window);
            for _ in 0..window - 1 {
                l.observe(u32::MAX);
            }
            assert_eq!(l.rung(), 0, "window {window}");
            l.observe(u32::MAX);
            assert_eq!(l.rung(), 8, "window {window}");
        }
    }

    #[test]
    fn the_one_percent_edge_and_each_further_percent() {
        for (window, slow, rung) in [
            (100, 0, 0),
            (100, 1, 0), // exactly 1%: fine
            (150, 2, 1), // just over 1%: one job
            (100, 2, 2),
            (100, 3, 3),
            (100, 7, 7),
            (100, 8, 8),
            (100, 50, 8), // never more than the eight jobs
            (10, 1, 8),   // 10% of a window of ten
            (200, 2, 0),  // 1% of 200: fine
            (200, 3, 1),
        ] {
            let mut l = ladder(window);
            feed(&mut l, window, slow);
            assert_eq!(l.rung(), rung, "{slow} of {window}");
        }
    }

    #[test]
    fn a_frame_exactly_at_the_limit_is_not_slow() {
        let mut l = ladder(100);
        for _ in 0..100 {
            l.observe(LIMIT);
        }
        assert_eq!(l.rung(), 0);
    }

    #[test]
    fn levels_follow_the_rung_with_waiting_jobs_paused_and_the_rest_reduced() {
        use Level::{Full, Paused, Reduced};
        let mut l = ladder(100);
        feed(&mut l, 100, 4);
        assert_eq!(l.rung(), 4);
        let got: Vec<Level> = ORDER.iter().map(|&j| l.level(j)).collect();
        assert_eq!(
            got,
            [Paused, Paused, Paused, Paused, Full, Full, Full, Full]
        );
        let mut l = ladder(100);
        feed(&mut l, 100, 5);
        let got: Vec<Level> = ORDER.iter().map(|&j| l.level(j)).collect();
        assert_eq!(
            got,
            [Paused, Paused, Paused, Paused, Reduced, Full, Full, Full]
        );
        let mut l = ladder(100);
        feed(&mut l, 100, 8);
        let got: Vec<Level> = ORDER.iter().map(|&j| l.level(j)).collect();
        assert_eq!(
            got,
            [
                Paused, Paused, Paused, Paused, Reduced, Reduced, Reduced, Reduced
            ]
        );
        assert_eq!(l.level(Job::Ocr), Level::Reduced);
    }

    #[test]
    fn it_gives_jobs_back_one_per_full_window_and_only_when_calm() {
        let mut l = ladder(100);
        feed(&mut l, 100, 3);
        assert_eq!(l.rung(), 3);
        // The slow frames are still in the window, so nothing comes back while they roll out.
        calm(&mut l, 99);
        assert_eq!(l.rung(), 3);
        calm(&mut l, 1);
        assert_eq!(l.rung(), 2);
        // The next job needs another full window.
        calm(&mut l, 99);
        assert_eq!(l.rung(), 2);
        calm(&mut l, 1);
        assert_eq!(l.rung(), 1);
        calm(&mut l, 100);
        assert_eq!(l.rung(), 0);
        calm(&mut l, 500);
        assert_eq!(l.rung(), 0);
    }

    #[test]
    fn frames_at_ninety_percent_of_the_limit_keep_the_rung_but_eighty_lets_it_go() {
        for (frame, back) in [(9_000, false), (8_001, false), (8_000, true)] {
            let mut l = ladder(100);
            feed(&mut l, 100, 2);
            assert_eq!(l.rung(), 2);
            for _ in 0..400 {
                l.observe(frame);
            }
            assert_eq!(l.rung() == 0, back, "frames of {frame}");
        }
    }

    #[test]
    fn it_climbs_at_once_even_while_coming_back() {
        let mut l = ladder(100);
        feed(&mut l, 100, 4);
        calm(&mut l, 100);
        assert_eq!(l.rung(), 3);
        // A burst of slow frames in the middle of recovery climbs immediately.
        for _ in 0..10 {
            l.observe(LIMIT + 1);
        }
        assert!(l.rung() > 3);
        // and a climb restarts the wait for the next job to come back
        let r = l.rung();
        calm(&mut l, 99);
        assert_eq!(l.rung(), r);
    }

    #[test]
    fn the_rung_does_not_drop_while_the_target_is_still_above_it() {
        let mut l = ladder(100);
        feed(&mut l, 100, 5);
        assert_eq!(l.rung(), 5);
        // Five slow frames in every hundred keep the pressure at five however long it lasts.
        for _ in 0..4 {
            for i in 0..100 {
                l.observe(if i % 20 == 0 { LIMIT + 1 } else { 1_000 });
            }
        }
        assert_eq!(l.rung(), 5);
    }

    #[test]
    fn the_wait_to_give_a_job_back_counts_from_the_last_climb_not_from_every_slow_frame() {
        let mut l = ladder(100);
        feed(&mut l, 100, 5);
        assert_eq!(l.rung(), 5);
        // Pressure that stays at five percent for a long time...
        for _ in 0..4 {
            for i in 0..100 {
                l.observe(if i % 20 == 0 { LIMIT + 1 } else { 1_000 });
            }
        }
        assert_eq!(l.rung(), 5);
        // ...then stops. The last slow frame was 19 frames ago and leaves the window after 81 more calm ones; the job comes
        // back at that moment, because the long wait is already over.
        calm(&mut l, 80);
        assert_eq!(l.rung(), 5);
        calm(&mut l, 1);
        assert_eq!(l.rung(), 4);
    }

    #[test]
    fn the_largest_frame_time_does_not_overflow() {
        let mut l = Ladder::new(u32::MAX, 10).unwrap();
        for _ in 0..30 {
            l.observe(u32::MAX);
        }
        assert_eq!(l.rung(), 0);
        let mut l = ladder(10);
        for _ in 0..30 {
            l.observe(u32::MAX);
        }
        assert_eq!(l.rung(), 8);
    }

    #[test]
    fn reset_forgets_everything() {
        let mut l = ladder(50);
        feed(&mut l, 50, 8);
        l.reset();
        assert_eq!(l.rung(), 0);
        for _ in 0..49 {
            l.observe(u32::MAX);
        }
        assert_eq!(
            l.rung(),
            0,
            "the old frames are gone, so the window is not full again"
        );
    }
}
