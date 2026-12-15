//! Whether the drive has room before a long recording starts.
//!
//! In plain words: a whole-match clip can run for half an hour or more, so before it starts SUL works out how much room it
//! may need and refuses, with a clear message, if the drive is too full. The answer is only as good as the bitrate it is
//! given, so the function says "may need": the real encoder's output varies.
//!
//! A bitrate in kilobits per second (1 kbps is 1,000 bits per second) turns into bytes as `kbps * 1,000 / 8 = kbps * 125`
//! bytes per second. At 20,000 kbps that is 150,000,000 bytes a minute and 4,500,000,000 bytes (4.5 GB) for 30 minutes.

use thiserror::Error;

/// The most bytes a recording of `seconds` at `bitrate_kbps` can take. A result too large for a `u64` stops at `u64::MAX`.
pub fn bytes_for(bitrate_kbps: u32, seconds: u64) -> u64 {
    u64::from(bitrate_kbps)
        .saturating_mul(125)
        .saturating_mul(seconds)
}

/// The drive is too full for the recording.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
#[error(
    "not enough room: {free} bytes free, {needed} needed plus {reserve} kept free for the system; {short_by} bytes short"
)]
pub struct SpaceRefusal {
    /// The bytes free on the drive.
    pub free: u64,
    /// The bytes the recording may need.
    pub needed: u64,
    /// The bytes that must stay free after it.
    pub reserve: u64,
    /// How many bytes short the drive is.
    pub short_by: u64,
}

/// Whether `free_bytes` covers `needed_bytes` and still leaves `reserve_bytes`. Exactly enough is enough.
pub fn check_space(
    free_bytes: u64,
    needed_bytes: u64,
    reserve_bytes: u64,
) -> Result<(), SpaceRefusal> {
    let required = needed_bytes.saturating_add(reserve_bytes);
    if free_bytes >= required {
        Ok(())
    } else {
        Err(SpaceRefusal {
            free: free_bytes,
            needed: needed_bytes,
            reserve: reserve_bytes,
            short_by: required - free_bytes,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_numbers_in_the_design_note_come_out() {
        // 20 Mbps for a minute is 150 MB, for 30 minutes 4.5 GB; five minutes is 750 MB.
        assert_eq!(bytes_for(20_000, 60), 150_000_000);
        assert_eq!(bytes_for(20_000, 30 * 60), 4_500_000_000);
        assert_eq!(bytes_for(20_000, 5 * 60), 750_000_000);
    }

    #[test]
    fn a_zero_bitrate_or_length_needs_nothing() {
        assert_eq!(bytes_for(0, 3_600), 0);
        assert_eq!(bytes_for(20_000, 0), 0);
    }

    #[test]
    fn a_huge_recording_stops_at_the_largest_number_instead_of_wrapping() {
        assert_eq!(bytes_for(u32::MAX, u64::MAX), u64::MAX);
    }

    #[test]
    fn exactly_enough_room_is_enough() {
        assert_eq!(check_space(1_100, 1_000, 100), Ok(()));
    }

    #[test]
    fn one_byte_short_is_refused_and_says_how_short() {
        assert_eq!(
            check_space(1_099, 1_000, 100),
            Err(SpaceRefusal {
                free: 1_099,
                needed: 1_000,
                reserve: 100,
                short_by: 1
            })
        );
    }

    #[test]
    fn a_requirement_that_overflows_is_refused_not_wrapped() {
        let refusal = check_space(10, u64::MAX, 5).unwrap_err();
        assert_eq!(refusal.short_by, u64::MAX - 10);
    }

    #[test]
    fn the_refusal_reads_as_a_sentence_with_every_number() {
        let text = check_space(5, 100, 20).unwrap_err().to_string();
        for number in [
            "5 bytes free",
            "100 needed",
            "20 kept free",
            "115 bytes short",
        ] {
            assert!(text.contains(number), "{text}");
        }
    }
}
