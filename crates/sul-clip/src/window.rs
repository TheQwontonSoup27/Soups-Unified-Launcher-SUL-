//! Cutting a clip out of the rolling buffer, and finding what can be saved after a crash.
//!
//! In plain words: while a game runs, SUL keeps recording into small files ("segments") on the drive and throws the oldest
//! away, so the last stretch of play is always there. When a clip is asked for at some moment (the trigger), this module says
//! which segments hold it and how much to trim off each end. The owner's lead-up setting lets a clip begin before the
//! trigger (for Helldivers 2, before the host starts the mission): 5 seconds by default, up to a minute.
//!
//! Because the buffer is files, a crash does not lose it: [`recover_tail`] picks the newest unbroken run of segments that can
//! still be saved.
//!
//! Times are milliseconds on the capture clock. The segments must be given oldest first, each with a length above 0 and none
//! overlapping the one before; anything else is refused ([`WindowError`]), not repaired.

use thiserror::Error;

/// The longest lead-up the owner can set: one minute.
pub const MAX_LEAD_UP_MS: u64 = 60_000;

/// The lead-up used when the owner has not set one: five seconds.
pub const DEFAULT_LEAD_UP_MS: u64 = 5_000;

/// How far back one press of the hotkey reaches. The owner picks one of these four.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BufferLength {
    /// 30 seconds.
    Seconds30,
    /// 1 minute.
    Minute1,
    /// 2 minutes.
    Minutes2,
    /// 5 minutes.
    Minutes5,
}

impl BufferLength {
    /// The four choices, shortest first.
    pub const ALL: [Self; 4] = [
        Self::Seconds30,
        Self::Minute1,
        Self::Minutes2,
        Self::Minutes5,
    ];

    /// The length in milliseconds.
    pub const fn millis(self) -> u64 {
        match self {
            Self::Seconds30 => 30_000,
            Self::Minute1 => 60_000,
            Self::Minutes2 => 120_000,
            Self::Minutes5 => 300_000,
        }
    }
}

/// How much of the time before the trigger a clip starts with. At most [`MAX_LEAD_UP_MS`]; 0 means "start at the trigger".
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LeadUp(u64);

impl LeadUp {
    /// A lead-up of `ms` milliseconds.
    pub fn new(ms: u64) -> Result<Self, WindowError> {
        if ms > MAX_LEAD_UP_MS {
            return Err(WindowError::LeadUpTooLong {
                max_ms: MAX_LEAD_UP_MS,
                asked_ms: ms,
            });
        }
        Ok(Self(ms))
    }

    /// The lead-up in milliseconds.
    pub const fn millis(self) -> u64 {
        self.0
    }
}

impl Default for LeadUp {
    fn default() -> Self {
        Self(DEFAULT_LEAD_UP_MS)
    }
}

/// One finished file of the buffer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Segment {
    /// When it starts.
    pub start_ms: u64,
    /// How long it is.
    pub len_ms: u64,
}

impl Segment {
    /// When it ends (the first moment it no longer covers). Stops at the largest number instead of wrapping.
    pub const fn end_ms(self) -> u64 {
        self.start_ms.saturating_add(self.len_ms)
    }
}

/// Why a clip could not be planned.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum WindowError {
    /// The lead-up asked for is more than a minute.
    #[error("the lead-up can be at most {max_ms} ms, and {asked_ms} ms was asked for")]
    LeadUpTooLong {
        /// The most allowed.
        max_ms: u64,
        /// What was asked for.
        asked_ms: u64,
    },
    /// A segment has no length.
    #[error("segment {0} has no length")]
    EmptySegment(usize),
    /// A segment starts before the one before it ends, or the list is not oldest first.
    #[error(
        "segment {0} starts before the one before it ends; the buffer's files are out of order"
    )]
    OutOfOrder(usize),
    /// The lead-up and the time after the trigger are both 0.
    #[error("a clip must have some length: the lead-up and the time after the trigger are both 0")]
    EmptyRequest,
    /// Nothing in the buffer covers the asked-for moment.
    #[error("the buffer holds nothing from that moment")]
    NothingBuffered,
}

/// Which segments make a clip and how to trim them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClipPlan {
    /// The index of the first segment used.
    pub first: usize,
    /// The index of the last segment used (the same as `first` when one segment is enough).
    pub last: usize,
    /// Where the clip begins, after limiting it to what the buffer holds.
    pub start_ms: u64,
    /// Where the clip ends, after limiting it to what the buffer holds.
    pub end_ms: u64,
    /// How much to cut off the front of segment `first`.
    pub trim_head_ms: u64,
    /// How much to cut off the back of segment `last`.
    pub trim_tail_ms: u64,
    /// How much of the lead-up the buffer actually had.
    pub lead_up_got_ms: u64,
    /// How much of the lead-up it did not have (0 when it had all of it).
    pub short_by_ms: u64,
    /// Stretches inside the clip that no segment covers, as `(from, to)`.
    pub missing: Vec<(u64, u64)>,
}

fn validate(segments: &[Segment]) -> Result<(), WindowError> {
    for (index, segment) in segments.iter().enumerate() {
        if segment.len_ms == 0 {
            return Err(WindowError::EmptySegment(index));
        }
        if index > 0 && segment.start_ms < segments[index - 1].end_ms() {
            return Err(WindowError::OutOfOrder(index));
        }
    }
    Ok(())
}

/// Plans the clip for a trigger at `trigger_ms`: from `lead_up` before it to `tail_ms` after it, limited to what `segments`
/// hold. The clip may be shorter than asked (see `short_by_ms` and `missing`); it is an error only if nothing is there.
pub fn plan_clip(
    segments: &[Segment],
    trigger_ms: u64,
    lead_up: LeadUp,
    tail_ms: u64,
) -> Result<ClipPlan, WindowError> {
    validate(segments)?;
    let want_start = trigger_ms.saturating_sub(lead_up.millis());
    let want_end = trigger_ms.saturating_add(tail_ms);
    if want_end <= want_start {
        return Err(WindowError::EmptyRequest);
    }
    let first = segments
        .iter()
        .position(|s| s.end_ms() > want_start)
        .ok_or(WindowError::NothingBuffered)?;
    if segments[first].start_ms >= want_end {
        return Err(WindowError::NothingBuffered);
    }
    // Segments are in order and `segments[first]` starts before `want_end`, so this finds `first` or a later one.
    let last = segments
        .iter()
        .rposition(|s| s.start_ms < want_end)
        .ok_or(WindowError::NothingBuffered)?;
    let start_ms = want_start.max(segments[first].start_ms);
    let end_ms = want_end.min(segments[last].end_ms());
    // `start_ms` is never before `want_start`, which is `trigger_ms - lead_up` (or 0), so this is never more than the lead-up
    // asked for, and `short_by_ms` below cannot go below 0. The sweep test checks it.
    let lead_up_got_ms = trigger_ms.saturating_sub(start_ms);
    let mut missing = Vec::new();
    for pair in segments[first..=last].windows(2) {
        if pair[1].start_ms > pair[0].end_ms() {
            missing.push((pair[0].end_ms(), pair[1].start_ms));
        }
    }
    Ok(ClipPlan {
        first,
        last,
        start_ms,
        end_ms,
        trim_head_ms: start_ms - segments[first].start_ms,
        trim_tail_ms: segments[last].end_ms() - end_ms,
        lead_up_got_ms,
        short_by_ms: lead_up.millis() - lead_up_got_ms,
        missing,
    })
}

/// The newest unbroken run of segments, as indexes into the list.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Recovery {
    /// The index of the oldest segment in the run.
    pub first: usize,
    /// The index of the newest segment (the last in the list).
    pub last: usize,
    /// Where the run begins.
    pub start_ms: u64,
    /// Where the run ends.
    pub end_ms: u64,
}

/// After a crash: the newest run of segments with no hole bigger than `max_gap_ms` between neighbours, taken back until it
/// covers `keep_ms` (the newest segment is always included). `None` if there are no segments. The caller leaves out a final
/// segment that the crash left unfinished before calling; this function cannot tell from numbers alone.
pub fn recover_tail(
    segments: &[Segment],
    max_gap_ms: u64,
    keep_ms: u64,
) -> Result<Option<Recovery>, WindowError> {
    validate(segments)?;
    let Some(last) = segments.len().checked_sub(1) else {
        return Ok(None);
    };
    let end_ms = segments[last].end_ms();
    let mut first = last;
    while first > 0 {
        if end_ms - segments[first].start_ms >= keep_ms {
            break;
        }
        if segments[first].start_ms - segments[first - 1].end_ms() > max_gap_ms {
            break;
        }
        first -= 1;
    }
    Ok(Some(Recovery {
        first,
        last,
        start_ms: segments[first].start_ms,
        end_ms,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Ten-second segments back to back from `from`, `count` of them.
    fn run(from: u64, count: u64) -> Vec<Segment> {
        (0..count)
            .map(|i| Segment {
                start_ms: from + i * 10_000,
                len_ms: 10_000,
            })
            .collect()
    }

    fn lead(ms: u64) -> LeadUp {
        LeadUp::new(ms).unwrap()
    }

    #[test]
    fn the_four_buffer_choices_are_30_seconds_1_2_and_5_minutes() {
        let lengths: Vec<u64> = BufferLength::ALL.iter().map(|b| b.millis()).collect();
        assert_eq!(lengths, [30_000, 60_000, 120_000, 300_000]);
    }

    #[test]
    fn the_default_lead_up_is_five_seconds_and_the_longest_is_a_minute() {
        assert_eq!(LeadUp::default().millis(), 5_000);
        assert_eq!(LeadUp::new(0).unwrap().millis(), 0);
        assert_eq!(LeadUp::new(60_000).unwrap().millis(), 60_000);
        assert_eq!(
            LeadUp::new(60_001),
            Err(WindowError::LeadUpTooLong {
                max_ms: 60_000,
                asked_ms: 60_001
            })
        );
    }

    #[test]
    fn a_clip_starts_before_the_trigger_by_the_lead_up_and_is_trimmed_to_fit() {
        // Segments cover 0 to 60 s. Trigger at 30 s, 5 s before, 10 s after: 25 s to 40 s.
        let plan = plan_clip(&run(0, 6), 30_000, lead(5_000), 10_000).unwrap();
        assert_eq!((plan.first, plan.last), (2, 3));
        assert_eq!((plan.start_ms, plan.end_ms), (25_000, 40_000));
        assert_eq!((plan.trim_head_ms, plan.trim_tail_ms), (5_000, 0));
        assert_eq!((plan.lead_up_got_ms, plan.short_by_ms), (5_000, 0));
        assert!(plan.missing.is_empty());
    }

    #[test]
    fn a_clip_inside_one_segment_uses_that_segment() {
        let plan = plan_clip(&run(0, 6), 32_000, lead(1_000), 2_000).unwrap();
        assert_eq!((plan.first, plan.last), (3, 3));
        // The clip is 31 s to 34 s inside the segment that runs 30 s to 40 s.
        assert_eq!((plan.trim_head_ms, plan.trim_tail_ms), (1_000, 6_000));
    }

    #[test]
    fn a_clip_that_starts_exactly_on_a_segment_boundary_needs_no_trim_and_not_the_one_before() {
        let plan = plan_clip(&run(0, 6), 30_000, lead(10_000), 10_000).unwrap();
        assert_eq!((plan.first, plan.last), (2, 3));
        assert_eq!((plan.trim_head_ms, plan.trim_tail_ms), (0, 0));
    }

    #[test]
    fn a_whole_match_lead_up_of_a_minute_is_honoured() {
        let plan = plan_clip(&run(0, 12), 90_000, lead(60_000), 5_000).unwrap();
        assert_eq!((plan.start_ms, plan.end_ms), (30_000, 95_000));
        assert_eq!(plan.lead_up_got_ms, 60_000);
    }

    #[test]
    fn a_buffer_that_began_late_gives_a_shorter_lead_up_and_says_by_how_much() {
        // The buffer began at 28 s; the owner wanted 5 s before a trigger at 30 s.
        let plan = plan_clip(&run(28_000, 3), 30_000, lead(5_000), 3_000).unwrap();
        assert_eq!(plan.start_ms, 28_000);
        assert_eq!((plan.lead_up_got_ms, plan.short_by_ms), (2_000, 3_000));
    }

    #[test]
    fn a_trigger_near_the_start_of_the_clock_asks_for_no_time_before_zero() {
        let plan = plan_clip(&run(0, 3), 2_000, lead(5_000), 3_000).unwrap();
        assert_eq!(plan.start_ms, 0);
        assert_eq!((plan.lead_up_got_ms, plan.short_by_ms), (2_000, 3_000));
    }

    #[test]
    fn a_trigger_before_the_buffer_began_has_no_lead_up_at_all() {
        let plan = plan_clip(&run(20_000, 3), 10_000, lead(5_000), 15_000).unwrap();
        assert_eq!(plan.start_ms, 20_000);
        assert_eq!((plan.lead_up_got_ms, plan.short_by_ms), (0, 5_000));
    }

    #[test]
    fn the_end_is_limited_to_what_has_been_recorded() {
        let plan = plan_clip(&run(0, 3), 25_000, lead(5_000), 60_000).unwrap();
        assert_eq!(plan.end_ms, 30_000);
        assert_eq!(plan.trim_tail_ms, 0);
    }

    #[test]
    fn a_hole_inside_the_clip_is_reported() {
        let mut segments = run(0, 2); // 0..20 s
        segments.extend(run(25_000, 2)); // 25..45 s
        // 15 s to 35 s: the second segment before the hole, the hole itself, and the first one after it. The clip ends exactly
        // where that one ends, so the segment after it (35 s to 45 s) is not needed.
        let plan = plan_clip(&segments, 30_000, lead(15_000), 5_000).unwrap();
        assert_eq!((plan.first, plan.last), (1, 2));
        assert_eq!(plan.missing, [(20_000, 25_000)]);
        // One second longer reaches into the segment after that.
        let longer = plan_clip(&segments, 30_000, lead(15_000), 6_000).unwrap();
        assert_eq!((longer.first, longer.last), (1, 3));
        assert_eq!(longer.missing, [(20_000, 25_000)]);
        // A clip wholly after the hole does not report it.
        let after = plan_clip(&segments, 30_000, lead(2_000), 3_000).unwrap();
        assert!(after.missing.is_empty());
    }

    #[test]
    fn whatever_the_buffer_and_trigger_the_plan_is_consistent() {
        let buffers: [Vec<Segment>; 4] = [
            run(0, 8),
            run(35, 4),
            [run(0, 3), run(45, 3), run(100, 2)].concat(),
            run(0, 1),
        ];
        let mut planned = 0;
        for segments in &buffers {
            for trigger in (0..200).step_by(3) {
                for lead_ms in [0, 1, 5, 10, 25, 60] {
                    for tail in [0, 1, 5, 10, 33] {
                        let Ok(plan) = plan_clip(segments, trigger, lead(lead_ms), tail) else {
                            continue;
                        };
                        planned += 1;
                        let first = segments[plan.first];
                        let last = segments[plan.last];
                        let context =
                            format!("{plan:?} trigger {trigger} lead {lead_ms} tail {tail}");
                        assert!(plan.first <= plan.last, "{context}");
                        assert!(plan.start_ms < plan.end_ms, "{context}");
                        assert!(
                            plan.start_ms >= first.start_ms && plan.start_ms < first.end_ms(),
                            "{context}"
                        );
                        assert!(
                            plan.end_ms <= last.end_ms() && plan.end_ms > last.start_ms,
                            "{context}"
                        );
                        assert_eq!(
                            plan.trim_head_ms,
                            plan.start_ms - first.start_ms,
                            "{context}"
                        );
                        assert_eq!(plan.trim_tail_ms, last.end_ms() - plan.end_ms, "{context}");
                        assert_eq!(plan.lead_up_got_ms + plan.short_by_ms, lead_ms, "{context}");
                        assert!(
                            plan.start_ms >= trigger.saturating_sub(lead_ms),
                            "{context}"
                        );
                        assert!(plan.end_ms <= trigger + tail, "{context}");
                        for &(from, to) in &plan.missing {
                            assert!(
                                from < to && from >= plan.start_ms && to <= plan.end_ms,
                                "{context}"
                            );
                        }
                    }
                }
            }
        }
        assert!(
            planned > 500,
            "the sweep should reach many real plans, reached {planned}"
        );
    }

    #[test]
    fn nothing_buffered_for_that_moment_is_an_error() {
        assert_eq!(
            plan_clip(&run(0, 3), 200_000, lead(5_000), 5_000),
            Err(WindowError::NothingBuffered)
        );
        assert_eq!(
            plan_clip(&run(100_000, 3), 10_000, lead(0), 5_000),
            Err(WindowError::NothingBuffered)
        );
        assert_eq!(
            plan_clip(&[], 10_000, lead(5_000), 5_000),
            Err(WindowError::NothingBuffered)
        );
    }

    #[test]
    fn a_clip_of_no_length_is_an_error() {
        assert_eq!(
            plan_clip(&run(0, 3), 10_000, lead(0), 0),
            Err(WindowError::EmptyRequest)
        );
    }

    #[test]
    fn segments_that_are_empty_or_out_of_order_are_refused() {
        let empty = [Segment {
            start_ms: 0,
            len_ms: 0,
        }];
        assert_eq!(
            plan_clip(&empty, 0, lead(1), 1),
            Err(WindowError::EmptySegment(0))
        );
        let overlapping = [
            Segment {
                start_ms: 0,
                len_ms: 10,
            },
            Segment {
                start_ms: 9,
                len_ms: 10,
            },
        ];
        assert_eq!(
            plan_clip(&overlapping, 5, lead(1), 1),
            Err(WindowError::OutOfOrder(1))
        );
        let backwards = [
            Segment {
                start_ms: 100,
                len_ms: 10,
            },
            Segment {
                start_ms: 0,
                len_ms: 10,
            },
        ];
        assert_eq!(
            recover_tail(&backwards, 0, 10),
            Err(WindowError::OutOfOrder(1))
        );
        let touching = [
            Segment {
                start_ms: 0,
                len_ms: 10,
            },
            Segment {
                start_ms: 10,
                len_ms: 10,
            },
        ];
        assert!(plan_clip(&touching, 10, lead(5), 5).is_ok());
    }

    #[test]
    fn a_segment_that_runs_to_the_largest_time_does_not_wrap() {
        let huge = [Segment {
            start_ms: u64::MAX - 5,
            len_ms: 100,
        }];
        assert_eq!(huge[0].end_ms(), u64::MAX);
        assert!(plan_clip(&huge, u64::MAX - 2, lead(1), 1).is_ok());
    }

    #[test]
    fn recovery_takes_the_newest_run_back_until_it_covers_what_was_asked() {
        let recovery = recover_tail(&run(0, 10), 0, 25_000).unwrap().unwrap();
        // 25 s needs three 10 s segments: 70..100 s.
        assert_eq!((recovery.first, recovery.last), (7, 9));
        assert_eq!((recovery.start_ms, recovery.end_ms), (70_000, 100_000));
    }

    #[test]
    fn recovery_always_includes_the_newest_segment() {
        let recovery = recover_tail(&run(0, 4), 0, 0).unwrap().unwrap();
        assert_eq!((recovery.first, recovery.last), (3, 3));
        let exact = recover_tail(&run(0, 4), 0, 10_000).unwrap().unwrap();
        assert_eq!((exact.first, exact.last), (3, 3));
    }

    #[test]
    fn recovery_stops_at_a_hole_bigger_than_allowed_and_crosses_one_that_is_not() {
        let mut segments = run(0, 3); // 0..30 s
        segments.extend(run(40_000, 2)); // 40..60 s, a 10 s hole before it
        let stops = recover_tail(&segments, 9_999, 1_000_000).unwrap().unwrap();
        assert_eq!((stops.first, stops.last), (3, 4));
        let crosses = recover_tail(&segments, 10_000, 1_000_000).unwrap().unwrap();
        assert_eq!((crosses.first, crosses.last), (0, 4));
    }

    #[test]
    fn recovery_of_nothing_is_none_and_of_one_segment_is_that_segment() {
        assert_eq!(recover_tail(&[], 0, 10), Ok(None));
        let one = recover_tail(&run(5_000, 1), 0, 99_000).unwrap().unwrap();
        assert_eq!(
            (one.first, one.last, one.start_ms, one.end_ms),
            (0, 0, 5_000, 15_000)
        );
    }

    #[test]
    fn every_error_reads_as_a_sentence() {
        let errors = [
            WindowError::LeadUpTooLong {
                max_ms: 1,
                asked_ms: 2,
            },
            WindowError::EmptySegment(0),
            WindowError::OutOfOrder(1),
            WindowError::EmptyRequest,
            WindowError::NothingBuffered,
        ];
        for error in errors {
            let text = error.to_string();
            assert!(text.len() > 20 && !text.contains('{'), "{text}");
        }
    }
}
