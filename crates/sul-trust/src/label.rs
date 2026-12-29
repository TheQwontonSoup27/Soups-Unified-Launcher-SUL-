//! The signed "made by" label (D-194).
//!
//! Everything SUL or its AIs make can carry one line that says who made it (the owner, J.A.R.V.I.S., the coding AI or SUL's
//! own code), which agent and build, when, and the SHA-256 of the content, signed with one of SUL's keys. Checking a file
//! gives one of five plain answers. A label proves "this was made here and has not been edited since"; it is not a lock:
//! whoever holds a key can forge one, and a copy can lose its label (that is `NoLabel`, never "forged").
//!
//! The AIs never sign. SUL's own code writes the label with the device key (D-188), so only `Device` may sign for
//! `Jarvis` and `Coder`.

use ed25519_dalek::{Signer, SigningKey};
use sha2::{Digest, Sha256};

use crate::verify_ed25519;

const TAG: &str = "SULLABEL1";
/// Longest agent or build name, in characters.
pub const MAX_NAME: usize = 64;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Maker {
    Owner,
    Jarvis,
    Coder,
    Sul,
}

/// What a key is for. A key may only sign for the makers `Maker::may_be_signed_by` lists.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Role {
    Release,
    Device,
    Personal,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrustedKey {
    pub id: [u8; 8],
    pub public: [u8; 32],
    pub role: Role,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Label {
    pub maker: Maker,
    pub agent: String,
    pub build: String,
    pub made_at: u64,
    pub digest: [u8; 32],
}

#[derive(Debug, PartialEq, Eq, thiserror::Error)]
pub enum LabelError {
    #[error("a name must be 1 to 64 letters, digits, '.', '_' or '-'")]
    BadName,
}

/// The five answers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Verdict {
    /// Signed by a key that may sign for this maker, and the content is what was signed (or a recorded copy of it).
    MadeByUs { label: Label, recorded_copy: bool },
    /// Signed correctly, but the content is not what was signed and is not a recorded copy: edited since.
    EditedSince { label: Label },
    /// A label is there but no trusted key of the right role vouches for it.
    NotOurs,
    /// A label is there but it cannot be read.
    Unreadable,
    /// No label at all: made elsewhere, or the label was stripped.
    NoLabel,
}

impl Maker {
    fn word(self) -> &'static str {
        match self {
            Maker::Owner => "owner",
            Maker::Jarvis => "jarvis",
            Maker::Coder => "coder",
            Maker::Sul => "sul",
        }
    }

    fn from_word(word: &str) -> Option<Self> {
        [Maker::Owner, Maker::Jarvis, Maker::Coder, Maker::Sul]
            .into_iter()
            .find(|m| m.word() == word)
    }

    /// Which key roles may sign for this maker.
    pub fn may_be_signed_by(self, role: Role) -> bool {
        match self {
            Maker::Owner => matches!(role, Role::Release | Role::Personal),
            Maker::Sul => matches!(role, Role::Release | Role::Device),
            Maker::Jarvis | Maker::Coder => role == Role::Device,
        }
    }
}

fn valid_name(name: &str) -> bool {
    (1..=MAX_NAME).contains(&name.chars().count())
        && name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-'))
}

impl Label {
    pub fn new(
        maker: Maker,
        agent: &str,
        build: &str,
        made_at: u64,
        content: &[u8],
    ) -> Result<Self, LabelError> {
        if !valid_name(agent) || !valid_name(build) {
            return Err(LabelError::BadName);
        }
        Ok(Self {
            maker,
            agent: agent.to_owned(),
            build: build.to_owned(),
            made_at,
            digest: Sha256::digest(content).into(),
        })
    }

    /// The bytes that are signed. The tag and the key id are inside, so a signature cannot be reused for another purpose
    /// or another key.
    fn signed_bytes(&self, key_id: &[u8; 8]) -> Vec<u8> {
        format!(
            "{TAG}\n{}\n{}\n{}\n{}\n{}\n{}",
            self.maker.word(),
            self.agent,
            self.build,
            self.made_at,
            hex::encode(self.digest),
            hex::encode(key_id)
        )
        .into_bytes()
    }
}

/// Writes the one-line label text. SUL's own code calls this; an AI never holds the key.
pub fn seal(label: &Label, key_id: [u8; 8], signer: &SigningKey) -> String {
    let signature = signer.sign(&label.signed_bytes(&key_id)).to_bytes();
    format!(
        "{TAG} {} {} {} {} {} {} {}",
        label.maker.word(),
        label.agent,
        label.build,
        label.made_at,
        hex::encode(label.digest),
        hex::encode(key_id),
        hex::encode(signature)
    )
}

fn hex_fixed<const N: usize>(text: &str) -> Option<[u8; N]> {
    // Lower case only, so one label has one spelling.
    if text.bytes().any(|b| b.is_ascii_uppercase()) {
        return None;
    }
    hex::decode(text).ok()?.try_into().ok()
}

fn parse(text: &str) -> Option<(Label, [u8; 8], [u8; 64])> {
    // At most nine pieces are made, so a huge text costs a scan, not a huge list; nine is one too many and is refused below.
    let parts: Vec<&str> = text.splitn(9, ' ').collect();
    let [tag, maker, agent, build, made_at, digest, key_id, signature] = parts.as_slice() else {
        return None;
    };
    if *tag != TAG || !valid_name(agent) || !valid_name(build) {
        return None;
    }
    // A plain decimal: no sign, no leading zero, so one time has one spelling.
    if made_at.starts_with('0') && made_at.len() > 1 || !made_at.bytes().all(|b| b.is_ascii_digit())
    {
        return None;
    }
    let label = Label {
        maker: Maker::from_word(maker)?,
        agent: (*agent).to_owned(),
        build: (*build).to_owned(),
        made_at: made_at.parse().ok()?,
        digest: hex_fixed(digest)?,
    };
    Some((label, hex_fixed(key_id)?, hex_fixed(signature)?))
}

/// Checks `label_text` (None when the file has no label) against `content`.
///
/// `recorded_copies` are the SHA-256 digests of copies SUL itself made from the labelled original (a clip squeezed for
/// Discord, say), taken from SUL's own sealed record. A file whose digest is listed there is still ours.
pub fn check(
    label_text: Option<&str>,
    content: &[u8],
    recorded_copies: &[[u8; 32]],
    keys: &[TrustedKey],
) -> Verdict {
    let Some(text) = label_text else {
        return Verdict::NoLabel;
    };
    let Some((label, key_id, signature)) = parse(text) else {
        return Verdict::Unreadable;
    };
    let signed = label.signed_bytes(&key_id);
    let vouched = keys.iter().any(|k| {
        k.id == key_id
            && label.maker.may_be_signed_by(k.role)
            && verify_ed25519(&signed, &signature, &k.public).is_ok()
    });
    if !vouched {
        return Verdict::NotOurs;
    }
    let now: [u8; 32] = Sha256::digest(content).into();
    if now == label.digest {
        Verdict::MadeByUs {
            label,
            recorded_copy: false,
        }
    } else if recorded_copies.contains(&now) {
        Verdict::MadeByUs {
            label,
            recorded_copy: true,
        }
    } else {
        Verdict::EditedSince { label }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn signer(seed: u8) -> SigningKey {
        SigningKey::from_bytes(&[seed; 32])
    }

    fn key(seed: u8, role: Role) -> TrustedKey {
        TrustedKey {
            id: [seed; 8],
            public: signer(seed).verifying_key().to_bytes(),
            role,
        }
    }

    const RELEASE: u8 = 1;
    const DEVICE: u8 = 2;
    const PERSONAL: u8 = 3;

    fn keys() -> Vec<TrustedKey> {
        vec![
            key(RELEASE, Role::Release),
            key(DEVICE, Role::Device),
            key(PERSONAL, Role::Personal),
        ]
    }

    const CONTENT: &[u8] = b"a clip, a pack or a program";

    fn label(maker: Maker) -> Label {
        Label::new(maker, "SUL-clip", "0.1.0", 1_766_000_000, CONTENT).unwrap()
    }

    fn sealed(maker: Maker, seed: u8) -> String {
        seal(&label(maker), [seed; 8], &signer(seed))
    }

    fn verdict(text: &str, content: &[u8]) -> Verdict {
        check(Some(text), content, &[], &keys())
    }

    #[test]
    fn each_maker_is_vouched_for_only_by_the_roles_it_allows() {
        // (maker, signing key, is it vouched for?) written out one by one.
        let rows = [
            (Maker::Owner, RELEASE, true),
            (Maker::Owner, DEVICE, false),
            (Maker::Owner, PERSONAL, true),
            (Maker::Sul, RELEASE, true),
            (Maker::Sul, DEVICE, true),
            (Maker::Sul, PERSONAL, false),
            (Maker::Jarvis, RELEASE, false),
            (Maker::Jarvis, DEVICE, true),
            (Maker::Jarvis, PERSONAL, false),
            (Maker::Coder, RELEASE, false),
            (Maker::Coder, DEVICE, true),
            (Maker::Coder, PERSONAL, false),
        ];
        for (maker, seed, vouched) in rows {
            let got = verdict(&sealed(maker, seed), CONTENT);
            if vouched {
                assert_eq!(
                    got,
                    Verdict::MadeByUs {
                        label: label(maker),
                        recorded_copy: false
                    },
                    "{maker:?} signed by key {seed}"
                );
            } else {
                assert_eq!(got, Verdict::NotOurs, "{maker:?} signed by key {seed}");
            }
        }
    }

    #[test]
    fn edited_content_is_reported_with_the_label_it_had() {
        let text = sealed(Maker::Sul, DEVICE);
        for edited in [
            &b"a clip, a pack or a programme"[..],
            b"",
            b"A clip, a pack or a program",
        ] {
            assert_eq!(
                verdict(&text, edited),
                Verdict::EditedSince {
                    label: label(Maker::Sul)
                }
            );
        }
    }

    #[test]
    fn a_recorded_copy_is_still_ours_but_only_under_a_good_label() {
        let squeezed = b"the squeezed copy";
        let copy: [u8; 32] = Sha256::digest(squeezed).into();
        let text = sealed(Maker::Jarvis, DEVICE);
        assert_eq!(
            check(Some(&text), squeezed, &[copy], &keys()),
            Verdict::MadeByUs {
                label: label(Maker::Jarvis),
                recorded_copy: true
            }
        );
        // not listed: edited
        assert_eq!(
            check(Some(&text), squeezed, &[], &keys()),
            Verdict::EditedSince {
                label: label(Maker::Jarvis)
            }
        );
        // the original is the original even when a list is given
        let other: [u8; 32] = [9; 32];
        assert_eq!(
            check(Some(&text), CONTENT, &[other, copy], &keys()),
            Verdict::MadeByUs {
                label: label(Maker::Jarvis),
                recorded_copy: false
            }
        );
        // a listed digest does not rescue a label nobody vouches for
        let forged = sealed(Maker::Jarvis, PERSONAL);
        assert_eq!(
            check(Some(&forged), squeezed, &[copy], &keys()),
            Verdict::NotOurs
        );
    }

    #[test]
    fn changing_any_part_of_the_label_breaks_it() {
        let text = sealed(Maker::Owner, RELEASE);
        let parts: Vec<&str> = text.split(' ').collect();
        let digest_other = hex::encode(Sha256::digest(b"other"));
        let changes: [(usize, String); 8] = [
            (1, "sul".to_owned()),
            (2, "someone-else".to_owned()),
            (3, "9.9.9".to_owned()),
            (4, "1766000001".to_owned()),
            (5, digest_other),
            (6, hex::encode([PERSONAL; 8])),
            (6, hex::encode([DEVICE; 8])),
            (7, format!("{:0>128}", "1")),
        ];
        for (i, new) in changes {
            let mut p: Vec<String> = parts.iter().map(|s| s.to_string()).collect();
            p[i] = new;
            assert_eq!(verdict(&p.join(" "), CONTENT), Verdict::NotOurs, "part {i}");
        }
        // one flipped signature bit
        let mut sig = hex::decode(parts[7]).unwrap();
        sig[10] ^= 1;
        let mut p: Vec<String> = parts.iter().map(|s| s.to_string()).collect();
        p[7] = hex::encode(sig);
        assert_eq!(verdict(&p.join(" "), CONTENT), Verdict::NotOurs);
    }

    #[test]
    fn an_unknown_key_or_no_keys_vouch_for_nothing() {
        let text = sealed(Maker::Sul, 9);
        assert_eq!(verdict(&text, CONTENT), Verdict::NotOurs);
        assert_eq!(
            check(Some(&sealed(Maker::Sul, DEVICE)), CONTENT, &[], &[]),
            Verdict::NotOurs
        );
        // another key that claims the trusted key's id
        let impostor = seal(&label(Maker::Sul), [DEVICE; 8], &signer(9));
        assert_eq!(verdict(&impostor, CONTENT), Verdict::NotOurs);
    }

    #[test]
    fn the_key_id_in_the_label_must_be_one_that_is_trusted_and_cannot_be_moved() {
        // A genuine signature by a trusted key, but the label names an id nobody trusts.
        let text = seal(&label(Maker::Sul), [9; 8], &signer(DEVICE));
        assert_eq!(verdict(&text, CONTENT), Verdict::NotOurs);
        // The same public key listed under two ids with two roles (a setup the rules forbid, but the check must not depend on it):
        // a signature made under the id whose role may not sign for this maker cannot be moved to the other id.
        let mut as_personal = key(DEVICE, Role::Personal);
        as_personal.id = [7; 8];
        let mut as_device = key(DEVICE, Role::Device);
        as_device.id = [8; 8];
        let both = [as_personal, as_device];
        let made_under_personal = seal(&label(Maker::Sul), [7; 8], &signer(DEVICE));
        assert_eq!(
            check(Some(&made_under_personal), CONTENT, &[], &both),
            Verdict::NotOurs
        );
        let moved = made_under_personal.replacen(&hex::encode([7u8; 8]), &hex::encode([8u8; 8]), 1);
        assert_eq!(check(Some(&moved), CONTENT, &[], &both), Verdict::NotOurs);
    }

    #[test]
    fn two_keys_with_one_id_are_both_tried_and_each_keeps_its_role() {
        let text = seal(&label(Maker::Owner), [5; 8], &signer(PERSONAL));
        let mut a = key(PERSONAL, Role::Device); // right key, wrong role, listed first
        a.id = [5; 8];
        let mut b = key(PERSONAL, Role::Personal);
        b.id = [5; 8];
        assert!(matches!(
            check(Some(&text), CONTENT, &[], &[a.clone(), b]),
            Verdict::MadeByUs { .. }
        ));
        assert_eq!(check(Some(&text), CONTENT, &[], &[a]), Verdict::NotOurs);
    }

    #[test]
    fn no_label_and_unreadable_are_different_from_forged() {
        assert_eq!(check(None, CONTENT, &[], &keys()), Verdict::NoLabel);
        assert_eq!(check(Some(""), CONTENT, &[], &keys()), Verdict::Unreadable);
        assert_eq!(
            check(Some("hello"), CONTENT, &[], &keys()),
            Verdict::Unreadable
        );
    }

    #[test]
    fn badly_shaped_labels_are_unreadable() {
        let good = sealed(Maker::Sul, DEVICE);
        let p: Vec<&str> = good.split(' ').collect();
        let with = |i: usize, new: &str| {
            let mut v: Vec<&str> = p.clone();
            v[i] = new;
            v.join(" ")
        };
        let upper = p[5].to_uppercase();
        let short = &p[5][..62];
        let long_name = "x".repeat(MAX_NAME + 1);
        let cases = [
            good.replacen("SULLABEL1", "SULLABEL2", 1),
            format!("{good} extra"),
            p[..7].join(" "),
            good.replacen(' ', "  ", 1),
            format!("{good} "),
            with(5, &upper),
            with(5, short),
            with(6, &p[6][..14]),
            with(7, &p[7][..126]),
            with(1, "OWNER"),
            with(1, "robot"),
            with(2, "a/b"),
            with(3, &long_name),
            with(4, "+5"),
            with(4, "05"),
            with(4, "1e3"),
            with(4, "18446744073709551616"),
            with(4, "-1"),
            with(4, "٣"),
        ];
        for text in cases {
            assert_eq!(verdict(&text, CONTENT), Verdict::Unreadable, "{text}");
        }
        // a very long text is refused too, and so is one with many pieces
        let long = format!("{good}{}", " x".repeat(100_000));
        assert_eq!(verdict(&long, CONTENT), Verdict::Unreadable);
    }

    #[test]
    fn the_time_may_be_zero_or_the_largest_number() {
        for t in [0, u64::MAX] {
            let l = Label::new(Maker::Sul, "a", "b", t, CONTENT).unwrap();
            let text = seal(&l, [DEVICE; 8], &signer(DEVICE));
            assert_eq!(
                verdict(&text, CONTENT),
                Verdict::MadeByUs {
                    label: l,
                    recorded_copy: false
                }
            );
        }
    }

    #[test]
    fn names_have_edges() {
        let ok = |n: &str| Label::new(Maker::Sul, n, "b", 1, b"").is_ok();
        assert!(ok("a"));
        assert!(ok(&"a".repeat(MAX_NAME)));
        assert!(!ok(&"a".repeat(MAX_NAME + 1)));
        assert!(!ok(""));
        assert!(ok("A.b_c-9"));
        for bad in ["a b", "é", "a/b", "a\n", "a:b"] {
            assert!(!ok(bad), "{bad}");
        }
        // the build name is held to the same rule
        assert_eq!(
            Label::new(Maker::Sul, "a", "b c", 1, b""),
            Err(LabelError::BadName)
        );
    }

    #[test]
    fn the_digest_is_sha256_of_the_content() {
        let l = Label::new(Maker::Sul, "a", "b", 1, b"abc").unwrap();
        assert_eq!(
            hex::encode(l.digest),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
    }

    #[test]
    fn a_signature_over_the_same_fields_without_the_tag_is_not_accepted() {
        let l = label(Maker::Sul);
        let id = [DEVICE; 8];
        let bare = format!(
            "sul\n{}\n{}\n{}\n{}\n{}",
            l.agent,
            l.build,
            l.made_at,
            hex::encode(l.digest),
            hex::encode(id)
        );
        let sig = signer(DEVICE).sign(bare.as_bytes()).to_bytes();
        let text = format!(
            "{TAG} sul {} {} {} {} {} {}",
            l.agent,
            l.build,
            l.made_at,
            hex::encode(l.digest),
            hex::encode(id),
            hex::encode(sig)
        );
        assert_eq!(verdict(&text, CONTENT), Verdict::NotOurs);
    }
}
