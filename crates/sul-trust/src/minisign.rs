//! Reading and checking Minisign keys and signatures (D-194).
//!
//! Minisign is the small signing format that Tauri's updater and SUL's packs use. A public key is two lines (a comment,
//! then the base64 of `Ed` + an 8-byte key id + the 32-byte Ed25519 key). A signature is four lines: an untrusted
//! comment, the base64 of an algorithm (`Ed` signs the message itself, `ED` signs its BLAKE2b-512 digest) + the key id +
//! the 64-byte signature, a trusted comment, and the base64 of a second 64-byte signature over the first signature and
//! the trusted comment. Both signatures are checked with the strict check `crate::verify_ed25519`.
//!
//! It checks; it does not decide whose key to trust. The caller holds the public key it already trusts.

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use blake2::{Blake2b512, Digest};

use crate::verify_ed25519;

/// Longest key or signature text read, in bytes. Real ones are under 400.
pub const MAX_TEXT: usize = 2048;
/// Longest trusted comment, in bytes.
pub const MAX_TRUSTED_COMMENT: usize = 1024;

const UNTRUSTED: &str = "untrusted comment:";
const TRUSTED: &str = "trusted comment:";

#[derive(Debug, PartialEq, Eq, thiserror::Error)]
pub enum MinisignError {
    #[error("the public key is not a Minisign Ed25519 key")]
    BadPublicKey,
    #[error("the signature text is not in the Minisign layout")]
    BadSignatureFormat,
    #[error("the signature uses an algorithm this check does not accept")]
    UnknownAlgorithm,
    #[error("the signature was made by a different key")]
    KeyIdMismatch,
    #[error("the signature does not match the message")]
    SignatureMismatch,
    #[error("the trusted comment does not match its signature")]
    CommentMismatch,
}

/// A Minisign public key.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MinisignKey {
    id: [u8; 8],
    key: [u8; 32],
}

/// What a good check proves. The untrusted comment is left out on purpose: nothing signs it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Verified {
    pub trusted_comment: String,
    /// True for `ED` (the digest was signed), false for the older `Ed` (the message itself was signed).
    pub prehashed: bool,
}

/// Split text into lines on `\n` or `\r\n`, allowing one final line ending (a final `\r` goes with its line). A blank line anywhere else makes the line
/// count or a base64 decode wrong, so the callers refuse it without a rule of its own.
fn lines(text: &str) -> Option<Vec<&str>> {
    if text.len() > MAX_TEXT {
        return None;
    }
    let body = text.strip_suffix('\n').unwrap_or(text);
    Some(
        body.split('\n')
            .map(|l| l.strip_suffix('\r').unwrap_or(l))
            .collect(),
    )
}

fn decode<const N: usize>(line: &str) -> Option<[u8; N]> {
    STANDARD.decode(line).ok()?.try_into().ok()
}

fn comment<'a>(line: &'a str, prefix: &str) -> Option<&'a str> {
    let rest = line.strip_prefix(prefix)?;
    Some(rest.strip_prefix(' ').unwrap_or(rest))
}

impl MinisignKey {
    /// Reads the two-line key file text, or the bare base64 line alone.
    pub fn parse(text: &str) -> Result<Self, MinisignError> {
        let bad = || MinisignError::BadPublicKey;
        let parts = lines(text).ok_or_else(bad)?;
        let key_line = match parts.as_slice() {
            [only] => only,
            [first, second] => {
                comment(first, UNTRUSTED).ok_or_else(bad)?;
                second
            }
            _ => return Err(bad()),
        };
        let raw: [u8; 42] = decode(key_line).ok_or_else(bad)?;
        if &raw[..2] != b"Ed" {
            return Err(bad());
        }
        let id = raw[2..10].try_into().map_err(|_| bad())?;
        let key = raw[10..].try_into().map_err(|_| bad())?;
        Ok(Self { id, key })
    }

    /// Checks `signature_text` over `message`. Both signatures must hold.
    pub fn verify(&self, signature_text: &str, message: &[u8]) -> Result<Verified, MinisignError> {
        let bad = || MinisignError::BadSignatureFormat;
        let parts = lines(signature_text).ok_or_else(bad)?;
        let [first, sig_line, third, global_line] = parts.as_slice() else {
            return Err(bad());
        };
        comment(first, UNTRUSTED).ok_or_else(bad)?;
        let trusted = comment(third, TRUSTED).ok_or_else(bad)?;
        if trusted.len() > MAX_TRUSTED_COMMENT || trusted.chars().any(char::is_control) {
            return Err(bad());
        }
        let raw: [u8; 74] = decode(sig_line).ok_or_else(bad)?;
        let global: [u8; 64] = decode(global_line).ok_or_else(bad)?;
        let prehashed = match &raw[..2] {
            b"ED" => true,
            b"Ed" => false,
            _ => return Err(MinisignError::UnknownAlgorithm),
        };
        if raw[2..10] != self.id {
            return Err(MinisignError::KeyIdMismatch);
        }
        let signature: [u8; 64] = raw[10..].try_into().map_err(|_| bad())?;
        let outcome = if prehashed {
            verify_ed25519(&Blake2b512::digest(message), &signature, &self.key)
        } else {
            verify_ed25519(message, &signature, &self.key)
        };
        outcome.map_err(|_| MinisignError::SignatureMismatch)?;
        let mut signed = signature.to_vec();
        signed.extend_from_slice(trusted.as_bytes());
        verify_ed25519(&signed, &global, &self.key).map_err(|_| MinisignError::CommentMismatch)?;
        Ok(Verified {
            trusted_comment: trusted.to_owned(),
            prehashed,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ed25519_dalek::{Signer, SigningKey};

    // A key, a message and a signature made by the independent `minisign` crate (prehashed, `ED`).
    const REAL_KEY: &str = "untrusted comment: minisign public key: CB8568A1C47F1049\nRWRJEH/EoWiFy1NVexsKjg5UY2GxjSuGK+iGZPQK/2y/oComGNP/toLi\n";
    const REAL_SIG: &str = "untrusted comment: untrusted one\nRURJEH/EoWiFy61mVVPAjSPTRB9pIgiLb+gTceX9Gr4rnzdMaN1YYmOPEH6FCpLPlNKu1E+ckdDOyKWjNChuLnQ3AiOZ5hPWlwQ=\ntrusted comment: trusted one\nZ0E1NfIL9SsRiGR/rg5LC55PpzCnFUa6Bo5Ddsv8A2/+6re0d/0q2MMt1A/k3nfYSJKxX+Vp0MweIb41nUswCA==\n";
    const REAL_MSG: &[u8] = b"hello world";

    const ID: [u8; 8] = [1, 2, 3, 4, 5, 6, 7, 8];

    fn signer(seed: u8) -> SigningKey {
        SigningKey::from_bytes(&[seed; 32])
    }

    fn key_text(sk: &SigningKey, id: [u8; 8]) -> String {
        let mut raw = b"Ed".to_vec();
        raw.extend_from_slice(&id);
        raw.extend_from_slice(sk.verifying_key().as_bytes());
        format!("untrusted comment: test key\n{}\n", STANDARD.encode(raw))
    }

    /// Builds a signature text by hand, so the tests can make shapes a real signer never would.
    fn make_sig(
        sk: &SigningKey,
        id: [u8; 8],
        alg: &[u8; 2],
        message: &[u8],
        trusted: &str,
    ) -> String {
        let signed = if alg == b"ED" {
            Blake2b512::digest(message).to_vec()
        } else {
            message.to_vec()
        };
        let sig = sk.sign(&signed).to_bytes();
        let mut raw = alg.to_vec();
        raw.extend_from_slice(&id);
        raw.extend_from_slice(&sig);
        let mut over = sig.to_vec();
        over.extend_from_slice(trusted.as_bytes());
        let global = sk.sign(&over).to_bytes();
        format!(
            "untrusted comment: made in a test\n{}\ntrusted comment: {}\n{}\n",
            STANDARD.encode(raw),
            trusted,
            STANDARD.encode(global)
        )
    }

    fn good() -> (MinisignKey, String) {
        let sk = signer(7);
        (
            MinisignKey::parse(&key_text(&sk, ID)).unwrap(),
            make_sig(&sk, ID, b"ED", b"the message", "file=sul.exe"),
        )
    }

    #[test]
    fn a_signature_from_an_independent_signer_is_accepted() {
        let key = MinisignKey::parse(REAL_KEY).unwrap();
        let ok = key.verify(REAL_SIG, REAL_MSG).unwrap();
        assert_eq!(ok.trusted_comment, "trusted one");
        assert!(ok.prehashed);
    }

    #[test]
    fn a_real_signature_over_another_message_is_refused() {
        let key = MinisignKey::parse(REAL_KEY).unwrap();
        assert_eq!(
            key.verify(REAL_SIG, b"hello worlD"),
            Err(MinisignError::SignatureMismatch)
        );
        assert_eq!(
            key.verify(REAL_SIG, b""),
            Err(MinisignError::SignatureMismatch)
        );
    }

    #[test]
    fn both_algorithms_are_accepted_and_reported() {
        let sk = signer(7);
        let key = MinisignKey::parse(&key_text(&sk, ID)).unwrap();
        let new = make_sig(&sk, ID, b"ED", b"m", "c");
        let old = make_sig(&sk, ID, b"Ed", b"m", "c");
        assert!(key.verify(&new, b"m").unwrap().prehashed);
        assert!(!key.verify(&old, b"m").unwrap().prehashed);
    }

    #[test]
    fn the_algorithm_cannot_be_swapped_after_signing() {
        let sk = signer(7);
        let key = MinisignKey::parse(&key_text(&sk, ID)).unwrap();
        // A real digest signature relabelled as the plain kind, and the other way round: both must fail on the first signature.
        let sig = make_sig(&sk, ID, b"ED", b"m", "c");
        let mut lines: Vec<String> = sig.lines().map(str::to_owned).collect();
        let mut raw = STANDARD.decode(&lines[1]).unwrap();
        raw[1] = b'd';
        lines[1] = STANDARD.encode(raw);
        assert_eq!(
            key.verify(&lines.join("\n"), b"m"),
            Err(MinisignError::SignatureMismatch)
        );
        let sig = make_sig(&sk, ID, b"Ed", b"m", "c");
        let mut lines: Vec<String> = sig.lines().map(str::to_owned).collect();
        let mut raw = STANDARD.decode(&lines[1]).unwrap();
        raw[1] = b'D';
        lines[1] = STANDARD.encode(raw);
        assert_eq!(
            key.verify(&lines.join("\n"), b"m"),
            Err(MinisignError::SignatureMismatch)
        );
    }

    #[test]
    fn an_unknown_algorithm_is_refused_before_any_maths() {
        let sk = signer(7);
        let key = MinisignKey::parse(&key_text(&sk, ID)).unwrap();
        let sig = make_sig(&sk, ID, b"XX", b"m", "c");
        assert_eq!(key.verify(&sig, b"m"), Err(MinisignError::UnknownAlgorithm));
    }

    #[test]
    fn a_signature_by_another_key_id_is_refused() {
        let sk = signer(7);
        let key = MinisignKey::parse(&key_text(&sk, ID)).unwrap();
        let sig = make_sig(&sk, [9; 8], b"ED", b"m", "c");
        assert_eq!(key.verify(&sig, b"m"), Err(MinisignError::KeyIdMismatch));
    }

    #[test]
    fn a_signature_by_another_key_with_the_same_id_is_refused() {
        let key = MinisignKey::parse(&key_text(&signer(7), ID)).unwrap();
        let sig = make_sig(&signer(8), ID, b"ED", b"m", "c");
        assert_eq!(
            key.verify(&sig, b"m"),
            Err(MinisignError::SignatureMismatch)
        );
    }

    #[test]
    fn the_trusted_comment_is_covered_by_the_second_signature() {
        let (key, sig) = good();
        let changed = sig.replace(
            "trusted comment: file=sul.exe",
            "trusted comment: file=evil.exe",
        );
        assert_eq!(
            key.verify(&changed, b"the message"),
            Err(MinisignError::CommentMismatch)
        );
    }

    #[test]
    fn the_second_signature_alone_is_not_enough() {
        // A valid second signature taken from another message does not rescue a bad first one, and a bad second one fails a good first.
        let sk = signer(7);
        let key = MinisignKey::parse(&key_text(&sk, ID)).unwrap();
        let a = make_sig(&sk, ID, b"ED", b"a", "c");
        let b = make_sig(&sk, ID, b"ED", b"b", "c");
        let al: Vec<&str> = a.lines().collect();
        let bl: Vec<&str> = b.lines().collect();
        let first_of_a_global_of_b = [al[0], al[1], al[2], bl[3]].join("\n");
        assert_eq!(
            key.verify(&first_of_a_global_of_b, b"a"),
            Err(MinisignError::CommentMismatch)
        );
        let first_of_b_global_of_a = [bl[0], bl[1], bl[2], al[3]].join("\n");
        assert_eq!(
            key.verify(&first_of_b_global_of_a, b"a"),
            Err(MinisignError::SignatureMismatch)
        );
    }

    #[test]
    fn the_untrusted_comment_changes_nothing_and_is_not_returned() {
        let (key, sig) = good();
        let changed = sig.replace("made in a test", "anything at all");
        let ok = key.verify(&changed, b"the message").unwrap();
        assert_eq!(ok.trusted_comment, "file=sul.exe");
    }

    #[test]
    fn a_weak_key_cannot_sign_for_anyone() {
        // The identity point as the key, the identity point as R and S = 0: the plain RFC 8032 check accepts this for every message.
        let mut raw = b"Ed".to_vec();
        raw.extend_from_slice(&ID);
        let mut weak = [0u8; 32];
        weak[0] = 1;
        raw.extend_from_slice(&weak);
        let key = MinisignKey::parse(&format!("{}\n", STANDARD.encode(raw))).unwrap();
        let mut sig = b"Ed".to_vec();
        sig.extend_from_slice(&ID);
        let mut zero_sig = [0u8; 64];
        zero_sig[0] = 1;
        sig.extend_from_slice(&zero_sig);
        let text = format!(
            "untrusted comment: x\n{}\ntrusted comment: c\n{}\n",
            STANDARD.encode(sig),
            STANDARD.encode(zero_sig)
        );
        assert_eq!(
            key.verify(&text, b"anything"),
            Err(MinisignError::SignatureMismatch)
        );
    }

    #[test]
    fn the_signature_layout_is_exact() {
        let (key, sig) = good();
        let l: Vec<&str> = sig.lines().collect();
        let m = b"the message";
        assert!(key.verify(&sig, m).is_ok());
        // line endings and one final newline are fine
        assert!(key.verify(&sig.replace('\n', "\r\n"), m).is_ok());
        assert!(key.verify(sig.trim_end(), m).is_ok());
        let bad = |text: String| key.verify(&text, m);
        let f = MinisignError::BadSignatureFormat;
        assert_eq!(bad(l[..3].join("\n")), Err(f));
        assert_eq!(
            bad([&l[..], &["extra"]].concat().join("\n")),
            Err(MinisignError::BadSignatureFormat)
        );
        assert_eq!(
            bad(format!("\n{sig}")),
            Err(MinisignError::BadSignatureFormat)
        );
        assert_eq!(
            bad(format!("{sig}\n")),
            Err(MinisignError::BadSignatureFormat)
        );
        assert_eq!(
            bad(sig.replace("untrusted comment:", "comment:")),
            Err(MinisignError::BadSignatureFormat)
        );
        assert_eq!(
            bad(sig.replace("\ntrusted comment:", "\nnote:")),
            Err(MinisignError::BadSignatureFormat)
        );
        assert_eq!(bad(String::new()), Err(MinisignError::BadSignatureFormat));
    }

    #[test]
    fn the_signature_bytes_must_be_exactly_74_and_64_and_canonical_base64() {
        let (key, sig) = good();
        let l: Vec<String> = sig.lines().map(str::to_owned).collect();
        let m = b"the message";
        let with = |i: usize, new: String| {
            let mut v = l.clone();
            v[i] = new;
            key.verify(&v.join("\n"), m)
        };
        let raw = STANDARD.decode(&l[1]).unwrap();
        let f = Err(MinisignError::BadSignatureFormat);
        assert_eq!(with(1, STANDARD.encode(&raw[..73])), f);
        let mut longer = raw.clone();
        longer.push(0);
        assert_eq!(with(1, STANDARD.encode(longer)), f);
        let g = STANDARD.decode(&l[3]).unwrap();
        assert_eq!(with(3, STANDARD.encode(&g[..63])), f);
        assert_eq!(with(1, l[1].trim_end_matches('=').to_owned()), f);
        assert_eq!(with(1, "not base64 !!".to_owned()), f);
    }

    #[test]
    fn a_trusted_comment_with_control_characters_or_too_long_is_refused() {
        let sk = signer(7);
        let key = MinisignKey::parse(&key_text(&sk, ID)).unwrap();
        let tab = make_sig(&sk, ID, b"ED", b"m", "a\tb");
        assert_eq!(
            key.verify(&tab, b"m"),
            Err(MinisignError::BadSignatureFormat)
        );
        let at_limit = "x".repeat(MAX_TRUSTED_COMMENT);
        assert!(
            key.verify(&make_sig(&sk, ID, b"ED", b"m", &at_limit), b"m")
                .is_ok()
        );
        let over = "x".repeat(MAX_TRUSTED_COMMENT + 1);
        assert_eq!(
            key.verify(&make_sig(&sk, ID, b"ED", b"m", &over), b"m"),
            Err(MinisignError::BadSignatureFormat)
        );
    }

    #[test]
    fn text_over_the_size_limit_is_refused() {
        let (key, sig) = good();
        // The untrusted comment is unsigned and may be any length, so it pads the text to exactly the limit.
        let pad = |extra: usize| {
            sig.replacen(
                "made in a test",
                &"x".repeat("made in a test".len() + extra),
                1,
            )
        };
        let exact = MAX_TEXT - sig.len();
        assert_eq!(pad(exact).len(), MAX_TEXT);
        assert!(key.verify(&pad(exact), b"the message").is_ok());
        assert_eq!(
            key.verify(&pad(exact + 1), b"the message"),
            Err(MinisignError::BadSignatureFormat)
        );
        assert_eq!(
            MinisignKey::parse(&"A".repeat(MAX_TEXT + 1)),
            Err(MinisignError::BadPublicKey)
        );
    }

    #[test]
    fn keys_parse_from_the_file_text_or_the_bare_line_and_nothing_else() {
        let sk = signer(7);
        let text = key_text(&sk, ID);
        let bare = text.lines().nth(1).unwrap();
        let a = MinisignKey::parse(&text).unwrap();
        assert_eq!(a, MinisignKey::parse(bare).unwrap());
        assert_eq!(a, MinisignKey::parse(&text.replace('\n', "\r\n")).unwrap());
        let e = Err(MinisignError::BadPublicKey);
        assert_eq!(MinisignKey::parse(""), e);
        assert_eq!(MinisignKey::parse(&format!("{text}third line\n")), e);
        assert_eq!(
            MinisignKey::parse(&text.replace("untrusted comment:", "x:")),
            e
        );
        assert_eq!(MinisignKey::parse("not base64 !!"), e);
        let raw = STANDARD.decode(bare).unwrap();
        assert_eq!(MinisignKey::parse(&STANDARD.encode(&raw[..41])), e);
        let mut wrong_alg = raw.clone();
        wrong_alg[0] = b'X';
        assert_eq!(MinisignKey::parse(&STANDARD.encode(wrong_alg)), e);
        let mut extra = raw;
        extra.push(0);
        assert_eq!(MinisignKey::parse(&STANDARD.encode(extra)), e);
    }

    #[test]
    fn a_key_that_is_not_a_curve_point_never_verifies() {
        let mut raw = b"Ed".to_vec();
        raw.extend_from_slice(&ID);
        raw.extend_from_slice(&[0xff; 32]);
        let key = MinisignKey::parse(&STANDARD.encode(raw)).unwrap();
        let sk = signer(7);
        let sig = make_sig(&sk, ID, b"ED", b"m", "c");
        assert_eq!(
            key.verify(&sig, b"m"),
            Err(MinisignError::SignatureMismatch)
        );
    }
}
