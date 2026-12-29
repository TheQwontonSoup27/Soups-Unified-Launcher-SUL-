//! The invisible in-picture mark: what is stored, how a read-back is judged, and when a mark may be put in (D-195).
//!
//! The mark is a 256-bit number hidden in the picture by an embedder chosen in a trial. It is only a random number: it names
//! nobody. The owner's own sealed record maps each number to the export it went into, so only he can look it up. Reading a
//! mark back from a squeezed copy gives most of the 256 bits right but not all, so the answer is graded:
//!
//! * `Found`: 192 of 256 bits or more agree with one record. By chance this happens about 2 times in 10 billion for a library
//!   of a million records (`MAX_RECORDS`).
//! * `Weak`: 176 to 191 agree. Chance of a false match is under 1 in 1,000 at a million records: "may be yours, too damaged to
//!   be sure".
//! * `NotFound`: fewer, or nothing could be read. This is never proof that a file is not his: a cropped or crushed copy loses
//!   the mark.
//!
//! The rules that decide when a mark goes in never apply to anyone else's footage and never run during a game.

use std::ops::RangeInclusive;

pub const PAYLOAD_BITS: u16 = 256;
pub const FOUND_MIN: u16 = 192;
pub const WEAK_MIN: u16 = 176;
pub const MAX_RECORDS: usize = 1_000_000;
const ONES: RangeInclusive<u32> = 96..=160;

/// A mark number. Random bytes with a balanced number of 1 bits (96 to 160), so a stuck embedder cannot pass as one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Payload([u8; 32]);

#[derive(Debug, PartialEq, Eq, thiserror::Error)]
pub enum PayloadError {
    #[error("a mark number needs 96 to 160 one-bits out of 256")]
    Unbalanced,
}

impl Payload {
    pub fn new(bytes: [u8; 32]) -> Result<Payload, PayloadError> {
        let ones: u32 = bytes.iter().map(|b| b.count_ones()).sum();
        if ONES.contains(&ones) {
            Ok(Payload(bytes))
        } else {
            Err(PayloadError::Unbalanced)
        }
    }

    pub fn bytes(&self) -> &[u8; 32] {
        &self.0
    }
}

/// How many of the 256 bits agree.
pub fn matching_bits(a: &[u8; 32], b: &[u8; 32]) -> u16 {
    a.iter()
        .zip(b)
        .map(|(x, y)| 8 - (x ^ y).count_ones() as u16)
        .sum()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Verdict {
    Found { record: usize, matching: u16 },
    Weak { record: usize, matching: u16 },
    NotFound,
}

#[derive(Debug, PartialEq, Eq, thiserror::Error)]
pub enum MarkError {
    #[error(
        "the library holds more than 1,000,000 marks, and the thresholds were worked out for that many"
    )]
    TooManyRecords,
}

/// `read` is what the embedder read back (`None`: no mark found). The best record wins; on a tie the earliest.
pub fn judge(read: Option<&[u8; 32]>, records: &[Payload]) -> Result<Verdict, MarkError> {
    if records.len() > MAX_RECORDS {
        return Err(MarkError::TooManyRecords);
    }
    let Some(read) = read else {
        return Ok(Verdict::NotFound);
    };
    let mut best: Option<(usize, u16)> = None;
    for (i, r) in records.iter().enumerate() {
        let m = matching_bits(read, r.bytes());
        if best.is_none_or(|(_, bm)| m > bm) {
            best = Some((i, m));
        }
    }
    Ok(match best {
        Some((record, matching)) if matching >= FOUND_MIN => Verdict::Found { record, matching },
        Some((record, matching)) if matching >= WEAK_MIN => Verdict::Weak { record, matching },
        _ => Verdict::NotFound,
    })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Output {
    RawRecording,
    Export,
    Share,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SkipWhy {
    NotYours,
    RawRecording,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mark {
    Apply,
    WaitForGameEnd,
    Skip(SkipWhy),
}

/// `ours`: recorded by SUL's own recorder on this PC, not imported from anyone else.
pub fn may_mark(output: Output, ours: bool, game_running: bool) -> Mark {
    if !ours {
        return Mark::Skip(SkipWhy::NotYours);
    }
    if output == Output::RawRecording {
        return Mark::Skip(SkipWhy::RawRecording);
    }
    if game_running {
        Mark::WaitForGameEnd
    } else {
        Mark::Apply
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MarkState {
    Marked,
    Pending,
    NotMarked,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Post {
    Go,
    WaitForMark,
    AskUnmarked,
}

/// A clip of his that should carry a mark is not posted without one unless he says so.
pub fn post_gate(state: MarkState, ours: bool) -> Post {
    match (ours, state) {
        (false, _) | (_, MarkState::Marked) => Post::Go,
        (true, MarkState::Pending) => Post::WaitForMark,
        (true, MarkState::NotMarked) => Post::AskUnmarked,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn p(fill: impl Fn(usize) -> u8) -> Payload {
        let mut b = [0u8; 32];
        for (i, x) in b.iter_mut().enumerate() {
            *x = fill(i);
        }
        Payload::new(b).unwrap()
    }

    /// 128 one-bits, a different pattern per seed.
    fn rec(seed: u8) -> Payload {
        p(|i| {
            if (i + usize::from(seed)) % 2 == 0 {
                0xF0
            } else {
                0x0F
            }
        })
    }

    /// `bits` bits of `base` flipped, counting from the first bit.
    fn flipped(base: &Payload, bits: usize) -> [u8; 32] {
        let mut b = *base.bytes();
        for k in 0..bits {
            b[k / 8] ^= 1 << (k % 8);
        }
        b
    }

    #[test]
    fn matching() {
        let a = *rec(0).bytes();
        assert_eq!(matching_bits(&a, &a), 256);
        let inv: Vec<u8> = a.iter().map(|b| !b).collect();
        assert_eq!(matching_bits(&a, &inv.try_into().unwrap()), 0);
        assert_eq!(matching_bits(&a, &flipped(&rec(0), 1)), 255);
        assert_eq!(matching_bits(&a, &flipped(&rec(0), 9)), 247);
        assert_eq!(matching_bits(&[0; 32], &[0xFF; 32]), 0);
        let mut one = [0u8; 32];
        one[31] = 1;
        assert_eq!(matching_bits(&[0; 32], &one), 255);
    }

    #[test]
    fn payloads_must_be_balanced() {
        let ones = |n: usize| {
            let mut b = [0u8; 32];
            for k in 0..n {
                b[k / 8] |= 1 << (k % 8);
            }
            Payload::new(b)
        };
        assert_eq!(ones(0), Err(PayloadError::Unbalanced));
        assert_eq!(ones(95), Err(PayloadError::Unbalanced));
        assert!(ones(96).is_ok());
        assert!(ones(128).is_ok());
        assert!(ones(160).is_ok());
        assert_eq!(ones(161), Err(PayloadError::Unbalanced));
        assert_eq!(ones(256), Err(PayloadError::Unbalanced));
        assert_eq!(*ones(100).unwrap().bytes(), ones(100).unwrap().0);
    }

    #[test]
    fn grading_at_the_edges() {
        let records = [rec(0)];
        let j = |flips| judge(Some(&flipped(&records[0], flips)), &records).unwrap();
        assert_eq!(
            j(0),
            Verdict::Found {
                record: 0,
                matching: 256
            }
        );
        assert_eq!(
            j(64),
            Verdict::Found {
                record: 0,
                matching: 192
            }
        );
        assert_eq!(
            j(65),
            Verdict::Weak {
                record: 0,
                matching: 191
            }
        );
        assert_eq!(
            j(80),
            Verdict::Weak {
                record: 0,
                matching: 176
            }
        );
        assert_eq!(j(81), Verdict::NotFound);
        assert_eq!(j(128), Verdict::NotFound);
    }

    #[test]
    fn the_best_record_wins_and_ties_go_to_the_earliest() {
        let records = [rec(1), rec(0), rec(0)];
        let read = flipped(&rec(0), 10);
        assert_eq!(
            judge(Some(&read), &records).unwrap(),
            Verdict::Found {
                record: 1,
                matching: 246
            }
        );
        let worse_first = [rec(1), rec(0)];
        assert_eq!(
            judge(Some(rec(0).bytes()), &worse_first).unwrap(),
            Verdict::Found {
                record: 1,
                matching: 256
            }
        );
        // rec(1) is the exact opposite pattern of rec(0): it matches nothing, so it never wins.
        assert_eq!(matching_bits(rec(0).bytes(), rec(1).bytes()), 0);
    }

    #[test]
    fn nothing_read_or_no_records() {
        assert_eq!(judge(None, &[rec(0)]).unwrap(), Verdict::NotFound);
        assert_eq!(judge(Some(rec(0).bytes()), &[]).unwrap(), Verdict::NotFound);
        assert_eq!(judge(None, &[]).unwrap(), Verdict::NotFound);
    }

    #[test]
    fn library_size_limit() {
        let full = vec![rec(0); MAX_RECORDS];
        assert!(judge(None, &full).is_ok());
        let over = vec![rec(0); MAX_RECORDS + 1];
        assert_eq!(judge(None, &over), Err(MarkError::TooManyRecords));
        assert_eq!(
            judge(Some(rec(0).bytes()), &over),
            Err(MarkError::TooManyRecords)
        );
    }

    /// P(at least `t` of 256 fair coin flips agree), by the exact recurrence.
    fn tail(t: u32) -> f64 {
        let mut pmf = 0.5f64.powi(256);
        let mut sum = 0.0;
        for k in 0..=256u32 {
            if k >= t {
                sum += pmf;
            }
            pmf *= f64::from(256 - k) / f64::from(k + 1);
        }
        sum
    }

    #[test]
    fn the_thresholds_keep_false_matches_rare() {
        // The thresholds were worked out for a library of this size.
        assert_eq!(MAX_RECORDS, 1_000_000);
        let n = MAX_RECORDS as f64;
        assert_eq!(u32::from(FOUND_MIN) * 4, 3 * u32::from(PAYLOAD_BITS));
        assert!(tail(u32::from(FOUND_MIN)) * n < 1e-9);
        assert!(tail(u32::from(FOUND_MIN) - 1) * n > 1e-10);
        assert!(tail(u32::from(WEAK_MIN)) * n < 1e-3);
        assert!(tail(u32::from(WEAK_MIN) - 8) * n > 1e-2);
        assert!((tail(0) - 1.0).abs() < 1e-9);
    }

    #[test]
    fn when_a_mark_may_go_in() {
        use Mark::*;
        use Output::*;
        for game in [false, true] {
            assert_eq!(may_mark(Export, false, game), Skip(SkipWhy::NotYours));
            assert_eq!(may_mark(RawRecording, false, game), Skip(SkipWhy::NotYours));
            assert_eq!(
                may_mark(RawRecording, true, game),
                Skip(SkipWhy::RawRecording)
            );
        }
        assert_eq!(may_mark(Export, true, false), Apply);
        assert_eq!(may_mark(Share, true, false), Apply);
        assert_eq!(may_mark(Export, true, true), WaitForGameEnd);
        assert_eq!(may_mark(Share, true, true), WaitForGameEnd);
    }

    #[test]
    fn posting_without_a_mark() {
        use MarkState::*;
        assert_eq!(post_gate(Marked, true), Post::Go);
        assert_eq!(post_gate(Pending, true), Post::WaitForMark);
        assert_eq!(post_gate(NotMarked, true), Post::AskUnmarked);
        assert_eq!(post_gate(Marked, false), Post::Go);
        assert_eq!(post_gate(Pending, false), Post::Go);
        assert_eq!(post_gate(NotMarked, false), Post::Go);
    }
}
