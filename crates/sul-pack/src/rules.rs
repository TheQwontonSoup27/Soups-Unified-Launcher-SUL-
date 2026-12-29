//! What a `.sulpack` may hold, who may share it, and when it may load (D-195).
//!
//! Personal packs (the user packet, the persona, saved records of marked exports) never leave the owner's own places.
//! Shared packs (screen-reading templates, overlay layouts, game profiles, knowledge) may go to his hive-mind repository, so
//! they can hold nothing taken from his screen, voice or clips. Every pack holds only JSON and text: no code, no pictures,
//! no audio.

use std::collections::HashSet;

pub const MAX_SECTIONS: usize = 256;
pub const MAX_NAME_LEN: usize = 64;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PackType {
    Persona,
    UserProfile,
    CodingContext,
    Feature,
    KnowledgePack,
    TranslationPack,
    GameDb,
    TaskContext,
    OcrPack,
    OverlayLayout,
    GameProfile,
    MarkRecord,
}

impl PackType {
    pub const ALL: [PackType; 12] = [
        PackType::Persona,
        PackType::UserProfile,
        PackType::CodingContext,
        PackType::Feature,
        PackType::KnowledgePack,
        PackType::TranslationPack,
        PackType::GameDb,
        PackType::TaskContext,
        PackType::OcrPack,
        PackType::OverlayLayout,
        PackType::GameProfile,
        PackType::MarkRecord,
    ];

    pub fn name(self) -> &'static str {
        match self {
            PackType::Persona => "persona",
            PackType::UserProfile => "user_profile",
            PackType::CodingContext => "coding_context",
            PackType::Feature => "feature",
            PackType::KnowledgePack => "knowledge_pack",
            PackType::TranslationPack => "translation_pack",
            PackType::GameDb => "game_db",
            PackType::TaskContext => "task_context",
            PackType::OcrPack => "ocr_pack",
            PackType::OverlayLayout => "overlay_layout",
            PackType::GameProfile => "game_profile",
            PackType::MarkRecord => "mark_record",
        }
    }

    pub fn parse(text: &str) -> Option<PackType> {
        PackType::ALL.into_iter().find(|t| t.name() == text)
    }

    /// Types that may only ever be personal.
    pub fn personal_only(self) -> bool {
        matches!(
            self,
            PackType::Persona
                | PackType::UserProfile
                | PackType::CodingContext
                | PackType::Feature
                | PackType::TaskContext
                | PackType::MarkRecord
        )
    }

    /// The most a pack of this type may hold in total, in bytes.
    pub fn max_bytes(self) -> u64 {
        match self {
            PackType::OverlayLayout => 256 * 1024,
            PackType::GameProfile => 512 * 1024,
            PackType::OcrPack => 2 * 1024 * 1024,
            PackType::UserProfile => 4 * 1024 * 1024,
            PackType::MarkRecord => 16 * 1024 * 1024,
            _ => 8 * 1024 * 1024,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Scope {
    Personal,
    Shared,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Json,
    Text,
    /// Code, pictures, audio, clips or anything else that is not plain JSON or text.
    Binary,
}

#[derive(Debug, Clone, Copy)]
pub struct Section<'a> {
    pub name: &'a str,
    pub kind: Kind,
    pub bytes: u32,
    /// Taken from the owner's screen, voice or clips (screen text, a transcript, a sample).
    pub from_capture: bool,
}

#[derive(Debug, PartialEq, Eq, thiserror::Error)]
pub enum PackError {
    #[error("this kind of pack is personal only and cannot be shared")]
    PersonalOnly,
    #[error("a pack has 1 to 256 sections")]
    SectionCount,
    #[error(
        "a section name is 1 to 64 characters of a-z, 0-9, _ . - and does not start with a dot: {0}"
    )]
    BadName(String),
    #[error("two sections share the name {0}")]
    DuplicateName(String),
    #[error("a pack holds only JSON and text, never code, pictures, audio or clips: {0}")]
    Binary(String),
    #[error(
        "a shared pack cannot hold anything taken from the owner's screen, voice or clips: {0}"
    )]
    FromCapture(String),
    #[error("the pack is over its size limit")]
    TooBig,
}

fn valid_name(name: &str) -> bool {
    let b = name.as_bytes();
    (1..=MAX_NAME_LEN).contains(&b.len())
        && b[0] != b'.'
        && b.iter()
            .all(|c| matches!(c, b'a'..=b'z' | b'0'..=b'9' | b'_' | b'.' | b'-'))
}

pub fn check_pack(
    ptype: PackType,
    scope: Scope,
    sections: &[Section<'_>],
) -> Result<(), PackError> {
    if scope == Scope::Shared && ptype.personal_only() {
        return Err(PackError::PersonalOnly);
    }
    if sections.is_empty() || sections.len() > MAX_SECTIONS {
        return Err(PackError::SectionCount);
    }
    let mut seen = HashSet::new();
    let mut total: u64 = 0;
    for s in sections {
        if !valid_name(s.name) {
            return Err(PackError::BadName(s.name.to_string()));
        }
        if !seen.insert(s.name) {
            return Err(PackError::DuplicateName(s.name.to_string()));
        }
        if s.kind == Kind::Binary {
            return Err(PackError::Binary(s.name.to_string()));
        }
        if scope == Scope::Shared && s.from_capture {
            return Err(PackError::FromCapture(s.name.to_string()));
        }
        total += u64::from(s.bytes);
    }
    if total > ptype.max_bytes() {
        return Err(PackError::TooBig);
    }
    Ok(())
}

/// Who signed the pack. `Own` is the owner's personal key, `Hive` the key of his hive-mind repository.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Signature {
    Own,
    Hive,
    Missing,
    Bad,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Refusal {
    BadSignature,
    PersonalOnly,
    HiveCannotSupply,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Load {
    Now,
    Ask,
    WaitForGameEnd,
    Refuse(Refusal),
}

/// His own signed packs load by themselves, a new pack asks (never in a game), and a pack that cannot be trusted is refused.
pub fn decide_load(
    ptype: PackType,
    scope: Scope,
    sig: Signature,
    approved_before: bool,
    game_running: bool,
) -> Load {
    if matches!(sig, Signature::Missing | Signature::Bad) {
        return Load::Refuse(Refusal::BadSignature);
    }
    if scope == Scope::Shared && ptype.personal_only() {
        return Load::Refuse(Refusal::PersonalOnly);
    }
    if sig == Signature::Hive && ptype.personal_only() {
        return Load::Refuse(Refusal::HiveCannotSupply);
    }
    if sig == Signature::Own || approved_before {
        return Load::Now;
    }
    if game_running {
        Load::WaitForGameEnd
    } else {
        Load::Ask
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sec(name: &str) -> Section<'_> {
        Section {
            name,
            kind: Kind::Json,
            bytes: 10,
            from_capture: false,
        }
    }

    #[test]
    fn names_round_trip_and_unknown_is_refused() {
        for t in PackType::ALL {
            assert_eq!(PackType::parse(t.name()), Some(t));
        }
        assert_eq!(PackType::parse("Persona"), None);
        assert_eq!(PackType::parse("ocr"), None);
        assert_eq!(PackType::parse(""), None);
        let mut names: Vec<_> = PackType::ALL.iter().map(|t| t.name()).collect();
        names.sort_unstable();
        names.dedup();
        assert_eq!(names.len(), 12);
    }

    #[test]
    fn which_types_are_personal_only() {
        let personal: Vec<_> = PackType::ALL
            .into_iter()
            .filter(|t| t.personal_only())
            .map(PackType::name)
            .collect();
        assert_eq!(
            personal,
            [
                "persona",
                "user_profile",
                "coding_context",
                "feature",
                "task_context",
                "mark_record"
            ]
        );
    }

    #[test]
    fn size_limits() {
        assert_eq!(PackType::OverlayLayout.max_bytes(), 262_144);
        assert_eq!(PackType::GameProfile.max_bytes(), 524_288);
        assert_eq!(PackType::OcrPack.max_bytes(), 2_097_152);
        assert_eq!(PackType::UserProfile.max_bytes(), 4_194_304);
        assert_eq!(PackType::MarkRecord.max_bytes(), 16_777_216);
        assert_eq!(PackType::KnowledgePack.max_bytes(), 8_388_608);
    }

    #[test]
    fn a_plain_pack_passes_in_either_scope() {
        assert_eq!(
            check_pack(PackType::OcrPack, Scope::Shared, &[sec("game.hd2")]),
            Ok(())
        );
        assert_eq!(
            check_pack(PackType::OcrPack, Scope::Personal, &[sec("game.hd2")]),
            Ok(())
        );
    }

    #[test]
    fn personal_only_types_cannot_be_shared() {
        for t in PackType::ALL {
            let r = check_pack(t, Scope::Shared, &[sec("a")]);
            assert_eq!(r.is_err(), t.personal_only(), "{t:?}");
            if t.personal_only() {
                assert_eq!(r, Err(PackError::PersonalOnly));
            }
        }
        // The scope check comes before everything else.
        assert_eq!(
            check_pack(PackType::UserProfile, Scope::Shared, &[]),
            Err(PackError::PersonalOnly)
        );
    }

    #[test]
    fn section_counts() {
        assert_eq!(
            check_pack(PackType::OcrPack, Scope::Personal, &[]),
            Err(PackError::SectionCount)
        );
        let names: Vec<String> = (0..257).map(|i| format!("s{i}")).collect();
        let many: Vec<_> = names.iter().map(|n| sec(n)).collect();
        assert_eq!(
            check_pack(PackType::OcrPack, Scope::Personal, &many[..256]),
            Ok(())
        );
        assert_eq!(
            check_pack(PackType::OcrPack, Scope::Personal, &many),
            Err(PackError::SectionCount)
        );
    }

    #[test]
    fn section_names() {
        let ok = |n: &str| check_pack(PackType::OcrPack, Scope::Personal, &[sec(n)]);
        assert_eq!(ok("a"), Ok(()));
        assert_eq!(ok("a.b-c_9"), Ok(()));
        assert_eq!(ok(&"a".repeat(64)), Ok(()));
        for bad in [
            "",
            ".hidden",
            "A",
            "a b",
            "a/b",
            "a\\b",
            "é",
            &"a".repeat(65),
        ] {
            assert_eq!(ok(bad), Err(PackError::BadName(bad.to_string())), "{bad:?}");
        }
        for edge in ["0", "_", "-", "z", "a.", "9"] {
            assert_eq!(ok(edge), Ok(()), "{edge:?}");
        }
        for bad in ["{", "`", "@", "[", "/", ":", "\u{7f}"] {
            assert!(ok(bad).is_err(), "{bad:?}");
        }
    }

    #[test]
    fn duplicates_binary_and_captures() {
        let r = check_pack(
            PackType::OcrPack,
            Scope::Personal,
            &[sec("a"), sec("b"), sec("a")],
        );
        assert_eq!(r, Err(PackError::DuplicateName("a".into())));
        let bin = Section {
            kind: Kind::Binary,
            ..sec("clip")
        };
        assert_eq!(
            check_pack(PackType::OcrPack, Scope::Personal, &[bin]),
            Err(PackError::Binary("clip".into()))
        );
        let text = Section {
            kind: Kind::Text,
            ..sec("notes")
        };
        assert_eq!(
            check_pack(PackType::OcrPack, Scope::Personal, &[text]),
            Ok(())
        );
        let cap = Section {
            from_capture: true,
            ..sec("sample")
        };
        assert_eq!(
            check_pack(PackType::OcrPack, Scope::Shared, &[cap]),
            Err(PackError::FromCapture("sample".into()))
        );
        assert_eq!(
            check_pack(PackType::OcrPack, Scope::Personal, &[cap]),
            Ok(())
        );
    }

    #[test]
    fn total_size_boundary() {
        let big = |bytes| Section { bytes, ..sec("a") };
        let max = PackType::OverlayLayout.max_bytes() as u32;
        assert_eq!(
            check_pack(PackType::OverlayLayout, Scope::Personal, &[big(max)]),
            Ok(())
        );
        assert_eq!(
            check_pack(PackType::OverlayLayout, Scope::Personal, &[big(max + 1)]),
            Err(PackError::TooBig)
        );
        let two = [
            big(max / 2 + 1),
            Section {
                bytes: max / 2 + 1,
                ..sec("b")
            },
        ];
        assert_eq!(
            check_pack(PackType::OverlayLayout, Scope::Personal, &two),
            Err(PackError::TooBig)
        );
        let huge = [
            big(u32::MAX),
            Section {
                bytes: u32::MAX,
                ..sec("b")
            },
        ];
        assert_eq!(
            check_pack(PackType::MarkRecord, Scope::Personal, &huge),
            Err(PackError::TooBig)
        );
    }

    #[test]
    fn loading() {
        use Load::*;
        use PackType::*;
        use Refusal::*;
        use Scope::*;
        use Signature::*;
        let d = decide_load;
        for g in [false, true] {
            for approved in [false, true] {
                assert_eq!(
                    d(OcrPack, Shared, Missing, approved, g),
                    Refuse(BadSignature)
                );
                assert_eq!(
                    d(UserProfile, Personal, Bad, approved, g),
                    Refuse(BadSignature)
                );
                assert_eq!(
                    d(UserProfile, Personal, Hive, approved, g),
                    Refuse(HiveCannotSupply)
                );
                assert_eq!(
                    d(MarkRecord, Personal, Hive, approved, g),
                    Refuse(HiveCannotSupply)
                );
                assert_eq!(
                    d(UserProfile, Shared, Own, approved, g),
                    Refuse(PersonalOnly)
                );
                assert_eq!(
                    d(UserProfile, Shared, Hive, approved, g),
                    Refuse(PersonalOnly)
                );
                assert_eq!(d(UserProfile, Personal, Own, approved, g), Now);
                assert_eq!(d(OcrPack, Shared, Own, approved, g), Now);
            }
        }
        assert_eq!(d(OcrPack, Shared, Hive, false, false), Ask);
        assert_eq!(d(OcrPack, Shared, Hive, false, true), WaitForGameEnd);
        assert_eq!(d(OcrPack, Shared, Hive, true, false), Now);
        assert_eq!(d(OcrPack, Shared, Hive, true, true), Now);
        assert_eq!(d(GameDb, Personal, Hive, false, false), Ask);
    }
}
