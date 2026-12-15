//! The "made by" tag: which AI made this clip, screenshot or other output.
//!
//! In plain words: anything an AI makes (J.A.R.V.I.S., the coding AI, and so on) carries a short tag that says so, the way a
//! commit made by an AI carries an `Agent:` line. The tag is written by SUL's own code, never by the AI, into the file's
//! metadata, and the owner's library shows it as a badge.
//!
//! * The tag holds **who** (the agent's name), **which build** of it, **which instruction** caused it (an id, not the owner's
//!   words) and **when**. The owner's words stay in the local, sealed library record: a tag travels with a shared clip, and
//!   his words should not.
//! * It is for honesty, not security. Anyone can remove a tag from a copy of a file. What this module guarantees is narrower:
//!   a tag written here reads back exactly, a damaged or odd tag is refused instead of guessed at, and AI output without a tag
//!   is not accepted into the library ([`require_tag`]).
//! * The text uses a small fixed alphabet (letters, digits, space and `. - _ + ( ) / :`), so a tag never needs escaping and
//!   cannot carry a stray separator, a line break or a control character.
//!
//! The written form is one line: `sul-madeby/1;agent=J.A.R.V.I.S.;build=2026.12;instruction=7;at=1765700000000`.

use thiserror::Error;

/// The start of every tag, and the version of its layout.
pub const TAG_PREFIX: &str = "sul-madeby/1";

/// The longest agent name or build name, in characters.
pub const MAX_TEXT_LEN: usize = 64;

/// Why a tag could not be made or read.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum TagError {
    /// The text does not start like a tag of this version.
    #[error("this is not a SUL \"made by\" tag (or it is a newer version)")]
    NotATag,
    /// The parts are missing, extra, or in the wrong order.
    #[error("the \"made by\" tag is damaged: its parts are missing, extra or out of order")]
    Malformed,
    /// A name has a character outside the allowed alphabet, is empty, too long, or has spaces at its ends.
    #[error(
        "the {0} in a \"made by\" tag must be 1 to 64 characters from letters, digits, spaces and . - _ + ( ) / :"
    )]
    BadText(&'static str),
    /// A number is not plain digits that fit.
    #[error("the {0} in a \"made by\" tag is not a plain whole number")]
    BadNumber(&'static str),
    /// Output an AI made has no tag.
    #[error("output made by an AI must carry a \"made by\" tag, and this has none")]
    Missing,
}

/// The tag.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MadeBy {
    agent: String,
    build: String,
    instruction_id: u64,
    at_ms: u64,
}

impl MadeBy {
    /// A tag for output made by `agent` (for example `J.A.R.V.I.S.`), build `build`, because of instruction number
    /// `instruction_id`, at `at_ms` milliseconds on the caller's clock.
    pub fn new(
        agent: &str,
        build: &str,
        instruction_id: u64,
        at_ms: u64,
    ) -> Result<Self, TagError> {
        if !valid_text(agent) {
            return Err(TagError::BadText("agent"));
        }
        if !valid_text(build) {
            return Err(TagError::BadText("build"));
        }
        Ok(Self {
            agent: agent.to_owned(),
            build: build.to_owned(),
            instruction_id,
            at_ms,
        })
    }

    /// The tag as one line of text, ready for a file's metadata.
    pub fn encode(&self) -> String {
        format!(
            "{TAG_PREFIX};agent={};build={};instruction={};at={}",
            self.agent, self.build, self.instruction_id, self.at_ms
        )
    }

    /// Reads a tag back. Strict: only text that [`encode`](Self::encode) can produce is accepted.
    pub fn decode(text: &str) -> Result<Self, TagError> {
        let mut parts = text.split(';');
        if parts.next() != Some(TAG_PREFIX) {
            return Err(TagError::NotATag);
        }
        let agent = field(parts.next(), "agent")?;
        let build = field(parts.next(), "build")?;
        let instruction = field(parts.next(), "instruction")?;
        let at = field(parts.next(), "at")?;
        if parts.next().is_some() {
            return Err(TagError::Malformed);
        }
        Self::new(
            agent,
            build,
            number(instruction, "instruction")?,
            number(at, "at")?,
        )
    }

    /// The agent's name.
    pub fn agent(&self) -> &str {
        &self.agent
    }

    /// The agent's build.
    pub fn build(&self) -> &str {
        &self.build
    }

    /// The number of the instruction that caused the output; the owner's words are in the library record under this number.
    pub const fn instruction_id(&self) -> u64 {
        self.instruction_id
    }

    /// When it was made, in milliseconds on the caller's clock.
    pub const fn at_ms(&self) -> u64 {
        self.at_ms
    }
}

/// Accepts output only if it is allowed in: output made by an AI needs a tag; output made by the owner does not.
pub fn require_tag(made_by_ai: bool, tag: Option<&MadeBy>) -> Result<(), TagError> {
    if made_by_ai && tag.is_none() {
        Err(TagError::Missing)
    } else {
        Ok(())
    }
}

fn valid_text(text: &str) -> bool {
    !text.is_empty()
        && text.chars().count() <= MAX_TEXT_LEN
        && text == text.trim()
        && text
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || " ._-+()/:".contains(c))
}

/// The value of the part `key=value`, or [`TagError::Malformed`] if the part is missing or has another key.
fn field<'a>(part: Option<&'a str>, key: &str) -> Result<&'a str, TagError> {
    part.and_then(|p| p.strip_prefix(key))
        .and_then(|p| p.strip_prefix('='))
        .ok_or(TagError::Malformed)
}

/// A whole number written the one way [`MadeBy::encode`] writes it: digits only, no sign, no leading zero.
fn number(text: &str, name: &'static str) -> Result<u64, TagError> {
    let plain = !text.is_empty()
        && text.bytes().all(|b| b.is_ascii_digit())
        && (text == "0" || !text.starts_with('0'));
    if !plain {
        return Err(TagError::BadNumber(name));
    }
    text.parse().map_err(|_| TagError::BadNumber(name))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tag() -> MadeBy {
        MadeBy::new(
            "J.A.R.V.I.S.",
            "Combat 2026.12 (Q4_K_S)",
            7,
            1_765_700_000_000,
        )
        .unwrap()
    }

    #[test]
    fn a_tag_reads_back_exactly() {
        let t = tag();
        assert_eq!(MadeBy::decode(&t.encode()), Ok(t.clone()));
        assert_eq!(
            t.encode(),
            "sul-madeby/1;agent=J.A.R.V.I.S.;build=Combat 2026.12 (Q4_K_S);instruction=7;at=1765700000000"
        );
    }

    #[test]
    fn the_accessors_return_what_was_given() {
        let t = tag();
        assert_eq!(
            (t.agent(), t.build(), t.instruction_id(), t.at_ms()),
            (
                "J.A.R.V.I.S.",
                "Combat 2026.12 (Q4_K_S)",
                7,
                1_765_700_000_000
            )
        );
    }

    #[test]
    fn the_extreme_numbers_round_trip() {
        for (id, at) in [(0, 0), (u64::MAX, u64::MAX), (1, u64::MAX)] {
            let t = MadeBy::new("Coding AI", "1", id, at).unwrap();
            assert_eq!(MadeBy::decode(&t.encode()), Ok(t));
        }
    }

    #[test]
    fn a_name_outside_the_alphabet_is_refused() {
        for bad in [
            "",
            " lead",
            "trail ",
            "semi;colon",
            "equals=sign",
            "per%cent",
            "new\nline",
            "tab\t",
            "caf\u{e9}",
            "a\u{0}b",
        ] {
            assert_eq!(
                MadeBy::new(bad, "1", 1, 1),
                Err(TagError::BadText("agent")),
                "{bad:?}"
            );
            assert_eq!(
                MadeBy::new("a", bad, 1, 1),
                Err(TagError::BadText("build")),
                "{bad:?}"
            );
        }
    }

    #[test]
    fn a_name_of_exactly_the_longest_length_is_allowed_and_one_more_is_not() {
        let longest = "a".repeat(MAX_TEXT_LEN);
        assert!(MadeBy::new(&longest, "1", 1, 1).is_ok());
        let too_long = "a".repeat(MAX_TEXT_LEN + 1);
        assert_eq!(
            MadeBy::new(&too_long, "1", 1, 1),
            Err(TagError::BadText("agent"))
        );
    }

    #[test]
    fn text_that_is_not_a_tag_is_refused() {
        assert_eq!(MadeBy::decode(""), Err(TagError::NotATag));
        assert_eq!(MadeBy::decode("hello"), Err(TagError::NotATag));
        assert_eq!(
            MadeBy::decode("sul-madeby/2;agent=a;build=b;instruction=1;at=1"),
            Err(TagError::NotATag)
        );
        assert_eq!(
            MadeBy::decode("SUL-MADEBY/1;agent=a;build=b;instruction=1;at=1"),
            Err(TagError::NotATag)
        );
    }

    #[test]
    fn a_damaged_tag_is_refused_not_guessed_at() {
        let damaged = [
            "sul-madeby/1",
            "sul-madeby/1;agent=a;build=b;instruction=1",
            "sul-madeby/1;build=b;agent=a;instruction=1;at=1",
            "sul-madeby/1;agent=a;build=b;instruction=1;at=1;extra=2",
            "sul-madeby/1;agent=a;build=b;instruction=1;at=1;",
            "sul-madeby/1;agent a;build=b;instruction=1;at=1",
            "sul-madeby/1;agent=a;build=b;instruction;at=1",
        ];
        for text in damaged {
            assert_eq!(MadeBy::decode(text), Err(TagError::Malformed), "{text}");
        }
    }

    #[test]
    fn a_tag_with_a_bad_name_or_number_says_which() {
        assert_eq!(
            MadeBy::decode("sul-madeby/1;agent=;build=b;instruction=1;at=1"),
            Err(TagError::BadText("agent"))
        );
        assert_eq!(
            MadeBy::decode("sul-madeby/1;agent=a;build=b%;instruction=1;at=1"),
            Err(TagError::BadText("build"))
        );
        for bad in [
            "",
            "+1",
            "-1",
            "01",
            "1.5",
            "1e3",
            " 1",
            "99999999999999999999999",
        ] {
            assert_eq!(
                MadeBy::decode(&format!(
                    "sul-madeby/1;agent=a;build=b;instruction={bad};at=1"
                )),
                Err(TagError::BadNumber("instruction")),
                "{bad:?}"
            );
            assert_eq!(
                MadeBy::decode(&format!(
                    "sul-madeby/1;agent=a;build=b;instruction=1;at={bad}"
                )),
                Err(TagError::BadNumber("at")),
                "{bad:?}"
            );
        }
    }

    #[test]
    fn output_an_ai_made_needs_a_tag_and_the_owners_own_does_not() {
        let t = tag();
        assert_eq!(require_tag(true, Some(&t)), Ok(()));
        assert_eq!(require_tag(true, None), Err(TagError::Missing));
        assert_eq!(require_tag(false, None), Ok(()));
        assert_eq!(require_tag(false, Some(&t)), Ok(()));
    }

    #[test]
    fn the_tag_never_holds_the_owners_words() {
        // The instruction is an id. A name that looks like a sentence is allowed by the alphabet, but the type has no
        // place to put free text from the owner: the only strings are the agent and build.
        let encoded = tag().encode();
        assert_eq!(encoded.matches(';').count(), 4);
        assert!(!encoded.contains('\n'));
    }

    #[test]
    fn every_error_reads_as_a_sentence() {
        let errors = [
            TagError::NotATag,
            TagError::Malformed,
            TagError::BadText("agent"),
            TagError::BadNumber("at"),
            TagError::Missing,
        ];
        for error in errors {
            let text = error.to_string();
            assert!(text.len() > 20 && !text.contains('{'), "{text}");
        }
    }
}
