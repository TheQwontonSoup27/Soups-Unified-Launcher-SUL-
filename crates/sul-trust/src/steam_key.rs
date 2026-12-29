//! A Steam Web API key: check it, and keep it out of every place it could leak.

use std::fmt;
use sul_core::{Error, Result};

fn err(why: &str) -> Error {
    // The message never includes the text that was checked: it may be a real key.
    Error::Invalid(format!("not a Steam Web API key: {why}"))
}

/// A checked key: exactly 32 hexadecimal characters. It is reachable only through `expose_secret`.
#[derive(Clone, PartialEq, Eq)]
pub struct SteamKey(String);

impl SteamKey {
    /// Check `text`. Spaces or line breaks around it are refused, not trimmed.
    pub fn parse(text: &str) -> Result<Self> {
        if text.len() != 32 {
            return Err(err("it must be 32 characters long"));
        }
        if !text.chars().all(|c| c.is_ascii_hexdigit()) {
            return Err(err("it must use only 0-9 and A-F"));
        }
        Ok(Self(text.to_string()))
    }

    /// The key itself, for the one place that sends it to Steam. Never log or show it.
    pub fn expose_secret(&self) -> &str {
        &self.0
    }
}

impl fmt::Debug for SteamKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("SteamKey([hidden])")
    }
}

impl fmt::Display for SteamKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("[steam key]")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const GOOD: &str = "0123456789ABCDEF0123456789abcdef";

    #[test]
    fn thirty_two_hex_characters_in_either_case_are_accepted() {
        let k = SteamKey::parse(GOOD).unwrap();
        assert_eq!(k.expose_secret(), GOOD);
    }

    #[test]
    fn other_lengths_characters_and_padding_are_refused() {
        for bad in [
            "",
            &GOOD[..31],
            &format!("{GOOD}0"),
            "0123456789ABCDEF0123456789abcdeg",
            "0123456789ABCDEF0123456789abcde ",
            &format!(" {}", &GOOD[..31]),
            &format!("{GOOD}\n"),
            "0123456789ABCDEF0123456789abcdé",
        ] {
            assert!(SteamKey::parse(bad).is_err(), "{bad:?}");
        }
    }

    #[test]
    fn debug_display_and_errors_never_show_the_key() {
        let k = SteamKey::parse(GOOD).unwrap();
        assert!(!format!("{k:?}").contains("0123"));
        assert!(!format!("{k}").contains("0123"));
        assert!(!format!("{k:#?}").contains("0123"));
        let e = SteamKey::parse("0123456789ABCDEF0123456789abcdeg").unwrap_err();
        assert!(!e.to_string().contains("0123"));
        let e = SteamKey::parse(&format!("{GOOD}0")).unwrap_err();
        assert!(!e.to_string().contains("0123"));
    }
}
