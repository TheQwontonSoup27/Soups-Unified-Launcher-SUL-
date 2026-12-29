//! The clip recorder's cost meter (D-194): live cost against the prediction.
//!
//! "Live" is the plain average of the samples from the last 10 seconds (the wireframe said "10 s EMA"; a window average is
//! easier to explain and to test, and needs no tuning). Costs are in permille (tenths of a percent) of the whole machine.

use std::collections::VecDeque;

pub const WINDOW_MS: u64 = 10_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Cost {
    pub cpu_permille: u16,
    pub gpu_permille: u16,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Sample {
    pub at_ms: u64,
    pub cost: Cost,
}

/// Live minus predicted, in permille. Negative is cheaper than predicted.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Delta {
    pub cpu_permille: i32,
    pub gpu_permille: i32,
}

#[derive(Debug, Clone)]
pub struct Meter {
    predicted: Cost,
    samples: VecDeque<Sample>,
}

fn clamp(cost: Cost) -> Cost {
    Cost {
        cpu_permille: cost.cpu_permille.min(1000),
        gpu_permille: cost.gpu_permille.min(1000),
    }
}

impl Meter {
    pub fn new(predicted: Cost) -> Self {
        Self {
            predicted: clamp(predicted),
            samples: VecDeque::new(),
        }
    }

    /// Adds a sample. One that is older than the newest is refused (false). Values above 1000 count as 1000.
    pub fn push(&mut self, sample: Sample) -> bool {
        if self
            .samples
            .back()
            .is_some_and(|last| sample.at_ms < last.at_ms)
        {
            return false;
        }
        self.samples.push_back(Sample {
            at_ms: sample.at_ms,
            cost: clamp(sample.cost),
        });
        while self
            .samples
            .front()
            .is_some_and(|first| sample.at_ms - first.at_ms >= WINDOW_MS)
        {
            self.samples.pop_front();
        }
        true
    }

    /// The average of the last 10 seconds, rounded to the nearest permille (halves round up). None before any sample.
    pub fn live(&self) -> Option<Cost> {
        let n = self.samples.len() as u64;
        if n == 0 {
            return None;
        }
        let mean = |pick: fn(&Cost) -> u16| {
            let sum: u64 = self.samples.iter().map(|s| u64::from(pick(&s.cost))).sum();
            ((sum * 2 + n) / (2 * n)) as u16
        };
        Some(Cost {
            cpu_permille: mean(|c| c.cpu_permille),
            gpu_permille: mean(|c| c.gpu_permille),
        })
    }

    pub fn delta(&self) -> Option<Delta> {
        let live = self.live()?;
        Some(Delta {
            cpu_permille: i32::from(live.cpu_permille) - i32::from(self.predicted.cpu_permille),
            gpu_permille: i32::from(live.gpu_permille) - i32::from(self.predicted.gpu_permille),
        })
    }
}

/// `5` becomes "0.5%", `1000` becomes "100.0%"; above 1000 shows as 100.0%.
pub fn percent_text(permille: u16) -> String {
    let p = permille.min(1000);
    format!("{}.{}%", p / 10, p % 10)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cost(cpu: u16, gpu: u16) -> Cost {
        Cost {
            cpu_permille: cpu,
            gpu_permille: gpu,
        }
    }

    fn at(ms: u64, cpu: u16, gpu: u16) -> Sample {
        Sample {
            at_ms: ms,
            cost: cost(cpu, gpu),
        }
    }

    #[test]
    fn nothing_is_shown_before_a_sample() {
        let m = Meter::new(cost(4, 10));
        assert_eq!(m.live(), None);
        assert_eq!(m.delta(), None);
    }

    #[test]
    fn live_is_the_average_and_delta_is_live_minus_predicted() {
        let mut m = Meter::new(cost(4, 100));
        assert!(m.push(at(0, 2, 90)));
        assert!(m.push(at(1_000, 8, 120)));
        assert_eq!(m.live(), Some(cost(5, 105)));
        assert_eq!(
            m.delta(),
            Some(Delta {
                cpu_permille: 1,
                gpu_permille: 5
            })
        );
        // cheaper than predicted gives a negative delta
        let mut m = Meter::new(cost(50, 50));
        m.push(at(0, 10, 0));
        assert_eq!(
            m.delta(),
            Some(Delta {
                cpu_permille: -40,
                gpu_permille: -50
            })
        );
    }

    #[test]
    fn the_average_rounds_to_nearest_with_halves_up() {
        let mut m = Meter::new(cost(0, 0));
        m.push(at(0, 1, 0));
        m.push(at(1, 2, 0));
        assert_eq!(m.live().unwrap().cpu_permille, 2); // 1.5
        let mut m = Meter::new(cost(0, 0));
        m.push(at(0, 1, 0));
        m.push(at(1, 1, 0));
        m.push(at(2, 2, 0));
        assert_eq!(m.live().unwrap().cpu_permille, 1); // 1.33
        let mut m = Meter::new(cost(0, 0));
        m.push(at(0, 1, 0));
        m.push(at(1, 2, 0));
        m.push(at(2, 2, 0));
        assert_eq!(m.live().unwrap().cpu_permille, 2); // 1.67
    }

    #[test]
    fn only_the_last_ten_seconds_count() {
        let mut m = Meter::new(cost(0, 0));
        m.push(at(0, 100, 100));
        m.push(at(9_999, 0, 0));
        // 9,999 ms apart: both inside the window
        assert_eq!(m.live(), Some(cost(50, 50)));
        m.push(at(10_000, 0, 0));
        // the first is now exactly 10 s old and drops out
        assert_eq!(m.live(), Some(cost(0, 0)));
    }

    #[test]
    fn an_older_sample_is_refused_and_a_same_time_sample_is_kept() {
        let mut m = Meter::new(cost(0, 0));
        assert!(m.push(at(5_000, 10, 10)));
        assert!(!m.push(at(4_999, 500, 500)));
        assert_eq!(m.live(), Some(cost(10, 10)));
        assert!(m.push(at(5_000, 20, 20)));
        assert_eq!(m.live(), Some(cost(15, 15)));
    }

    #[test]
    fn costs_above_a_thousand_count_as_a_thousand() {
        let mut m = Meter::new(cost(u16::MAX, u16::MAX));
        m.push(at(0, u16::MAX, u16::MAX));
        assert_eq!(m.live(), Some(cost(1000, 1000)));
        assert_eq!(
            m.delta(),
            Some(Delta {
                cpu_permille: 0,
                gpu_permille: 0
            })
        );
    }

    #[test]
    fn percent_text_has_one_decimal() {
        for (p, text) in [
            (0, "0.0%"),
            (5, "0.5%"),
            (10, "1.0%"),
            (123, "12.3%"),
            (1000, "100.0%"),
            (u16::MAX, "100.0%"),
        ] {
            assert_eq!(percent_text(p), text);
        }
    }
}
