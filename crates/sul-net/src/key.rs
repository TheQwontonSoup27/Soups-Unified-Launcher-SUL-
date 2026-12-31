//! The owner's keys, one for IGDB and one for SteamGridDB, and keeping what is secret about them out of every place where it could
//! leak.

use std::fmt;

use zeroize::Zeroizing;

/// A text that opens something. It is never printed, never written into a file, and wiped from memory when it is no longer needed.
#[derive(Clone, PartialEq, Eq)]
pub struct Hidden(Zeroizing<String>);

impl Hidden {
    pub fn new(text: impl Into<String>) -> Self {
        Self(Zeroizing::new(text.into()))
    }

    /// The text itself. Named so that every use of it is easy to find.
    pub fn expose(&self) -> &str {
        &self.0
    }
}

impl fmt::Debug for Hidden {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("[hidden]")
    }
}

/// The two texts that Twitch gives to whoever registers a program there: the Client ID says who asks, the Client Secret proves it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Key {
    id: String,
    proof: Hidden,
}

/// Why a text cannot be a key. The message never repeats the text, because it may be a real one.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum NotAKey {
    #[error(
        "The Client ID is not complete: it has about 30 small letters and digits, and nothing else."
    )]
    Id,
    #[error(
        "The Client Secret is not complete: it has about 30 small letters and digits, and nothing else."
    )]
    Proof,
    #[error(
        "The same text is in both fields. The Client Secret comes from the button “New Secret”."
    )]
    Twice,
    #[error(
        "This is not the whole key: it is one word of about 30 letters and digits, without spaces."
    )]
    Fan,
}

/// The one text that SteamGridDB gives to whoever has an account there.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FanKey(Hidden);

impl FanKey {
    /// Takes the text as it was copied, with spaces or line breaks around it.
    pub fn new(text: &str) -> Result<Self, NotAKey> {
        let text = text.trim();
        let of_a_key = |b: u8| b.is_ascii_alphanumeric() || b"-._~+/=".contains(&b);
        let whole = (20..=200).contains(&text.len()) && text.bytes().all(of_a_key);
        whole.then(|| Self(Hidden::new(text))).ok_or(NotAKey::Fan)
    }

    pub(crate) fn proof(&self) -> &Hidden {
        &self.0
    }
}

impl Key {
    /// Takes the texts as they were copied, with spaces or line breaks around them.
    pub fn new(id: &str, proof: &str) -> Result<Self, NotAKey> {
        let whole = |text: &str| {
            (20..=64).contains(&text.len())
                && text
                    .bytes()
                    .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit())
        };
        let (id, proof) = (id.trim(), proof.trim());
        if !whole(id) {
            return Err(NotAKey::Id);
        }
        if !whole(proof) {
            return Err(NotAKey::Proof);
        }
        if id == proof {
            return Err(NotAKey::Twice);
        }
        Ok(Self {
            id: id.to_owned(),
            proof: Hidden::new(proof),
        })
    }

    /// Not a secret: it goes along with every question.
    pub fn id(&self) -> &str {
        &self.id
    }

    pub(crate) fn proof(&self) -> &Hidden {
        &self.proof
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ID: &str = "abcdefghij0123456789abcdefghij";
    const PROOF: &str = "zyxwvutsrq9876543210zyxwvutsrq";

    #[test]
    fn a_key_is_taken_as_it_was_copied() {
        let key = Key::new(&format!("  {ID}\r\n"), &format!("\t{PROOF} ")).unwrap();
        assert_eq!(key.id(), ID);
        assert_eq!(key.proof().expose(), PROOF);
    }

    #[test]
    fn a_text_that_cannot_be_a_key_is_refused_without_repeating_it() {
        let cut = &ID[..12];
        let long = ID.repeat(3);
        for (id, proof, why) in [
            ("", PROOF, NotAKey::Id),
            (cut, PROOF, NotAKey::Id),
            (&long, PROOF, NotAKey::Id),
            ("abcdefghij 0123456789abcdefghij", PROOF, NotAKey::Id),
            ("ABCDEFGHIJ0123456789ABCDEFGHIJ", PROOF, NotAKey::Id),
            ("abcdefghij0123456789\r\nHost: example", PROOF, NotAKey::Id),
            (ID, "", NotAKey::Proof),
            (ID, cut, NotAKey::Proof),
            (ID, &long, NotAKey::Proof),
            (ID, "******************************", NotAKey::Proof),
            (ID, ID, NotAKey::Twice),
        ] {
            assert_eq!(Key::new(id, proof), Err(why), "{id:?} {proof:?}");
            assert!(!why.to_string().contains(cut), "{why}");
        }
    }

    #[test]
    fn a_key_for_steamgriddb_is_one_text_as_it_was_copied() {
        for text in [
            "0123456789abcdef0123456789abcdef",
            "AbC-._~+/0123456789xyz==",
        ] {
            let key = FanKey::new(&format!(" {text}\r\n")).unwrap();
            assert_eq!(key.proof().expose(), text);
            assert!(!format!("{key:?}").contains(&text[..6]), "{key:?}");
        }
        let long = "0123456789".repeat(21);
        for text in [
            "",
            "0123456789abcdef",
            &long,
            "0123456789abcdef 0123456789abcdef",
            "0123456789abcdef\r\nHost: example",
            "********************************",
            "https://example.org/key?0123456789abcdef",
        ] {
            assert_eq!(FanKey::new(text), Err(NotAKey::Fan), "{text:?}");
        }
        assert!(!NotAKey::Fan.to_string().contains("0123"));
    }

    #[test]
    fn a_key_never_shows_its_secret_half() {
        let key = Key::new(ID, PROOF).unwrap();
        let shown = format!("{key:?} {:?}", key.proof());
        assert!(!shown.contains(&PROOF[..6]), "{shown}");
        assert!(shown.contains("[hidden]"), "{shown}");
    }
}
