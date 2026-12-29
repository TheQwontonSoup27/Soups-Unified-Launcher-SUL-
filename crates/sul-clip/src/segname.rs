//! The file names of the rolling buffer's segments: making them, and reading them back after a crash.
//!
//! In plain words: a segment that is still being written is called `seg-<start>.part`. Once it is complete it is renamed to
//! `seg-<start>-<length>.seg`. So after a crash the name alone says which files are whole. Numbers are milliseconds.
//!
//! Reading is strict on purpose: a name that is not exactly one of the two forms is not a segment, and is left alone.

use crate::window::Segment;

/// What a file name in the buffer folder says.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Name {
    /// A complete segment.
    Finished(Segment),
    /// One that was still being written.
    Partial {
        /// When it starts.
        start_ms: u64,
    },
}

/// The name of a segment while it is being written.
pub fn partial_name(start_ms: u64) -> String {
    format!("seg-{start_ms}.part")
}

/// The name of a complete segment.
pub fn finished_name(segment: Segment) -> String {
    format!("seg-{}-{}.seg", segment.start_ms, segment.len_ms)
}

/// A plain decimal number: digits only, no leading zero, no sign, and small enough.
fn number(text: &str) -> Option<u64> {
    let plain = !text.is_empty() && text.bytes().all(|b| b.is_ascii_digit());
    let padded = text.len() > 1 && text.starts_with('0');
    if !plain || padded {
        return None;
    }
    text.parse().ok()
}

/// Read a file name (not a path). `None` when it is neither of the two forms.
pub fn parse(file_name: &str) -> Option<Name> {
    let rest = file_name.strip_prefix("seg-")?;
    if let Some(start) = rest.strip_suffix(".part") {
        let start_ms = number(start)?;
        return Some(Name::Partial { start_ms });
    }
    let (start, len) = rest.strip_suffix(".seg")?.split_once('-')?;
    let segment = Segment {
        start_ms: number(start)?,
        len_ms: number(len)?,
    };
    (segment.len_ms > 0).then_some(Name::Finished(segment))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn seg(start_ms: u64, len_ms: u64) -> Segment {
        Segment { start_ms, len_ms }
    }

    #[test]
    fn both_forms_round_trip_at_the_edges() {
        for n in [0, 1, u64::MAX] {
            assert_eq!(parse(&partial_name(n)), Some(Name::Partial { start_ms: n }));
            for len in [1, 5000, u64::MAX] {
                let s = seg(n, len);
                assert_eq!(parse(&finished_name(s)), Some(Name::Finished(s)));
            }
        }
    }

    #[test]
    fn the_names_are_exactly_these() {
        assert_eq!(partial_name(1200), "seg-1200.part");
        assert_eq!(finished_name(seg(1200, 2000)), "seg-1200-2000.seg");
    }

    #[test]
    fn a_segment_of_no_length_is_not_a_segment() {
        assert_eq!(parse("seg-5-0.seg"), None);
    }

    #[test]
    fn everything_else_is_refused() {
        for name in [
            "",
            "seg-",
            "seg-.part",
            "seg-5",
            "seg-5.seg",
            "seg-5-.seg",
            "seg--5.seg",
            "seg-5-6-7.seg",
            "seg-5-6.part",
            "seg-5-6.mp4",
            "seg-5-6.seg.bak",
            "clip-5-6.seg",
            "SEG-5-6.seg",
            "seg-5-6.SEG",
            "seg-05-6.seg",
            "seg-5-06.seg",
            "seg-00.part",
            "seg-+5.part",
            "seg- 5.part",
            "seg-5 .part",
            "seg-5a.part",
            "seg-٥.part",
            "seg-18446744073709551616.part",
            "folder/seg-5-6.seg",
            "folder\\seg-5-6.seg",
        ] {
            assert_eq!(parse(name), None, "{name:?}");
        }
    }
}
