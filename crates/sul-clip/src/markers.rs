//! Labelled markers on one clip's timeline.
//!
//! In plain words: while recording, a hotkey or J.A.R.V.I.S. drops a marker ("kill", "extraction"). The library and the editor
//! show them. When a clip is cut shorter, [`MarkerSet::trimmed`] keeps the markers that are still inside and moves them.

use thiserror::Error;

/// The most markers one clip can hold.
pub const MAX_MARKERS: usize = 500;

/// The longest label, in characters.
pub const MAX_LABEL_CHARS: usize = 80;

/// One marker.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Marker {
    /// Where it is, in milliseconds from the start of the clip.
    pub at_ms: u64,
    /// What it says.
    pub label: String,
}

/// Why a marker was refused.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum MarkerError {
    /// Nothing but spaces.
    #[error("a marker needs a label")]
    EmptyLabel,
    /// Over [`MAX_LABEL_CHARS`].
    #[error("a marker label can be at most 80 characters")]
    LabelTooLong,
    /// A line break, a tab or another control character.
    #[error("a marker label cannot hold line breaks or other control characters")]
    ControlCharacter,
    /// Already [`MAX_MARKERS`].
    #[error("a clip can hold at most 500 markers")]
    TooMany,
    /// No marker has that number.
    #[error("there is no such marker")]
    NoSuchMarker,
}

/// The markers of one clip, always in time order.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct MarkerSet {
    list: Vec<Marker>,
}

impl MarkerSet {
    /// No markers yet.
    pub fn new() -> Self {
        Self::default()
    }

    /// Add one. Spaces around the label are dropped. A marker at a time that is already taken goes after the others there.
    pub fn add(&mut self, at_ms: u64, label: &str) -> Result<(), MarkerError> {
        let label = label.trim();
        if label.is_empty() {
            return Err(MarkerError::EmptyLabel);
        }
        if label.chars().count() > MAX_LABEL_CHARS {
            return Err(MarkerError::LabelTooLong);
        }
        if label.chars().any(char::is_control) {
            return Err(MarkerError::ControlCharacter);
        }
        if self.list.len() >= MAX_MARKERS {
            return Err(MarkerError::TooMany);
        }
        let place = self.list.partition_point(|m| m.at_ms <= at_ms);
        let label = label.to_owned();
        self.list.insert(place, Marker { at_ms, label });
        Ok(())
    }

    /// Remove the marker at `index` in [`markers`](Self::markers).
    pub fn remove(&mut self, index: usize) -> Result<(), MarkerError> {
        if index >= self.list.len() {
            return Err(MarkerError::NoSuchMarker);
        }
        self.list.remove(index);
        Ok(())
    }

    /// All markers, earliest first.
    pub fn markers(&self) -> &[Marker] {
        &self.list
    }

    /// The markers of the piece from `start_ms` up to (not including) `end_ms`, timed from the piece's own start.
    pub fn trimmed(&self, start_ms: u64, end_ms: u64) -> MarkerSet {
        let inside = |m: &&Marker| (start_ms..end_ms).contains(&m.at_ms);
        let list = self.list.iter().filter(inside).map(|m| Marker {
            at_ms: m.at_ms - start_ms,
            label: m.label.clone(),
        });
        MarkerSet {
            list: list.collect(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn three() -> MarkerSet {
        let mut set = MarkerSet::new();
        for (at, label) in [(50, "b"), (10, "a"), (50, "c")] {
            set.add(at, label).unwrap();
        }
        set
    }

    fn shown(set: &MarkerSet) -> Vec<(u64, &str)> {
        set.markers()
            .iter()
            .map(|m| (m.at_ms, m.label.as_str()))
            .collect()
    }

    #[test]
    fn markers_stay_in_time_order_and_equal_times_keep_their_order() {
        assert_eq!(shown(&three()), [(10, "a"), (50, "b"), (50, "c")]);
    }

    #[test]
    fn a_label_is_trimmed_and_a_bad_one_changes_nothing() {
        let mut set = three();
        let before = set.clone();
        assert_eq!(set.add(1, "  \t "), Err(MarkerError::EmptyLabel));
        assert_eq!(set.add(1, "x\ny"), Err(MarkerError::ControlCharacter));
        assert_eq!(
            set.add(1, &"é".repeat(MAX_LABEL_CHARS + 1)),
            Err(MarkerError::LabelTooLong)
        );
        assert_eq!(set, before);
        set.add(1, "  kill  ").unwrap();
        assert_eq!(set.markers()[0].label, "kill");
        set.add(1, &"é".repeat(MAX_LABEL_CHARS)).unwrap();
    }

    #[test]
    fn the_five_hundredth_fits_and_the_next_does_not() {
        let mut set = MarkerSet::new();
        for i in 0..MAX_MARKERS {
            set.add(i as u64, "m").unwrap();
        }
        assert_eq!(set.add(0, "m"), Err(MarkerError::TooMany));
        assert_eq!(set.markers().len(), MAX_MARKERS);
    }

    #[test]
    fn removing_takes_the_right_one_and_refuses_a_missing_one() {
        let mut set = three();
        assert_eq!(set.remove(3), Err(MarkerError::NoSuchMarker));
        set.remove(1).unwrap();
        assert_eq!(shown(&set), [(10, "a"), (50, "c")]);
    }

    #[test]
    fn a_cut_keeps_its_start_and_drops_its_end() {
        let set = three();
        assert_eq!(shown(&set.trimmed(10, 50)), [(0, "a")]);
        assert_eq!(shown(&set.trimmed(11, 51)), [(39, "b"), (39, "c")]);
        assert!(set.trimmed(50, 50).markers().is_empty());
        assert!(set.trimmed(60, 10).markers().is_empty());
    }
}
