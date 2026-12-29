//! Model files: what SUL checks before it hands one to llama.cpp, and which model may be J.A.R.V.I.S.'s brain (D-195).
//!
//! * A model file is data from outside. Before the AI process opens a GGUF file, SUL checks its first 24 bytes (the format's
//!   own header) and that the file is one it knows: listed with its hash in the signed model list, or approved once by the
//!   owner, by name and hash (a file he placed himself). The whole-file hash is computed by the caller.
//! * Every model says where it came from. Only `Own` and `OwnFromOpen` models can be J.A.R.V.I.S.'s brain in a release; a
//!   `StandIn` is for developers and is never shipped or loaded in a release build.
//! * A model made from someone else's weights needs its licence recorded first (the licence ledger, D-174).

/// Where a model came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Origin {
    /// Trained by SUL from a random start.
    Own,
    /// Trained further from, shrunk from or distilled from an open model.
    OwnFromOpen,
    /// Someone else's model, used as it is.
    Adopted,
    /// An open model developers test against while the first own model trains.
    StandIn,
}

impl Origin {
    pub fn label(self) -> &'static str {
        match self {
            Origin::Own => "SUL's own",
            Origin::OwnFromOpen => "SUL's own, made from an open model",
            Origin::Adopted => "adopted open model",
            Origin::StandIn => "developer stand-in",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Build {
    Release,
    Dev,
}

pub const GGUF_HEADER_LEN: usize = 24;
pub const GGUF_VERSION: u32 = 3;
pub const MAX_TENSORS: u64 = 100_000;
pub const MAX_KEYS: u64 = 100_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Header {
    pub tensors: u64,
    pub keys: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum GgufError {
    #[error("the file is shorter than a GGUF header")]
    TooShort,
    #[error("the file does not start with GGUF")]
    BadMagic,
    #[error("GGUF version {0} is not the one SUL knows (3)")]
    BadVersion(u32),
    #[error("the header claims more than 100,000 tensors")]
    TooManyTensors,
    #[error("the header claims more than 100,000 keys")]
    TooManyKeys,
}

/// The header: `GGUF`, a version (u32), the tensor count (u64) and the key count (u64), all little-endian.
pub fn parse_gguf_header(head: &[u8]) -> Result<Header, GgufError> {
    let Some(h) = head.get(..GGUF_HEADER_LEN) else {
        return Err(GgufError::TooShort);
    };
    if &h[..4] != b"GGUF" {
        return Err(GgufError::BadMagic);
    }
    let version = u32::from_le_bytes(h[4..8].try_into().unwrap());
    if version != GGUF_VERSION {
        return Err(GgufError::BadVersion(version));
    }
    let tensors = u64::from_le_bytes(h[8..16].try_into().unwrap());
    let keys = u64::from_le_bytes(h[16..24].try_into().unwrap());
    if tensors > MAX_TENSORS {
        return Err(GgufError::TooManyTensors);
    }
    if keys > MAX_KEYS {
        return Err(GgufError::TooManyKeys);
    }
    Ok(Header { tensors, keys })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Refusal {
    StandInNotShipped,
    NotGguf(GgufError),
    NoLicence,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Load {
    Now,
    Ask,
    WaitForGameEnd,
    Refuse(Refusal),
}

/// `hash_listed`: the whole file's SHA-256 is in the signed model list. `approved`: the owner approved this exact file (by
/// name and hash) before; SUL's own training registers its own output this way.
pub fn decide_gguf_load(
    origin: Origin,
    licence_recorded: bool,
    head: &[u8],
    hash_listed: bool,
    approved: bool,
    build: Build,
    game_running: bool,
) -> Load {
    if origin == Origin::StandIn && build == Build::Release {
        return Load::Refuse(Refusal::StandInNotShipped);
    }
    if let Err(e) = parse_gguf_header(head) {
        return Load::Refuse(Refusal::NotGguf(e));
    }
    if origin != Origin::Own && !licence_recorded {
        return Load::Refuse(Refusal::NoLicence);
    }
    if hash_listed || approved {
        return Load::Now;
    }
    if game_running {
        Load::WaitForGameEnd
    } else {
        Load::Ask
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BrainEntry {
    pub origin: Origin,
    /// Passed the readiness test the owner set for this job.
    pub passed_bar: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BrainStatus {
    Ready(usize),
    DevStandIn(usize),
    WaitingForOwnModel,
}

pub fn brain(entries: &[BrainEntry], build: Build) -> BrainStatus {
    if let Some(i) = entries
        .iter()
        .position(|e| matches!(e.origin, Origin::Own | Origin::OwnFromOpen) && e.passed_bar)
    {
        return BrainStatus::Ready(i);
    }
    if build == Build::Dev
        && let Some(i) = entries.iter().position(|e| e.origin == Origin::StandIn)
    {
        return BrainStatus::DevStandIn(i);
    }
    BrainStatus::WaitingForOwnModel
}

#[cfg(test)]
mod tests {
    use super::*;

    fn head(version: u32, tensors: u64, keys: u64) -> Vec<u8> {
        let mut h = b"GGUF".to_vec();
        h.extend(version.to_le_bytes());
        h.extend(tensors.to_le_bytes());
        h.extend(keys.to_le_bytes());
        h
    }

    #[test]
    fn the_header() {
        assert_eq!(
            parse_gguf_header(&head(3, 291, 25)),
            Ok(Header {
                tensors: 291,
                keys: 25
            })
        );
        let mut longer = head(3, 1, 2);
        longer.extend([9u8; 100]);
        assert_eq!(
            parse_gguf_header(&longer),
            Ok(Header {
                tensors: 1,
                keys: 2
            })
        );
        assert_eq!(parse_gguf_header(&[]), Err(GgufError::TooShort));
        assert_eq!(
            parse_gguf_header(&head(3, 1, 1)[..23]),
            Err(GgufError::TooShort)
        );
        let mut bad = head(3, 1, 1);
        bad[0] = b'g';
        assert_eq!(parse_gguf_header(&bad), Err(GgufError::BadMagic));
        let mut bad = head(3, 1, 1);
        bad[3] = b'X';
        assert_eq!(parse_gguf_header(&bad), Err(GgufError::BadMagic));
        assert_eq!(
            parse_gguf_header(&head(2, 1, 1)),
            Err(GgufError::BadVersion(2))
        );
        assert_eq!(
            parse_gguf_header(&head(4, 1, 1)),
            Err(GgufError::BadVersion(4))
        );
        assert_eq!(
            parse_gguf_header(&head(0x0300_0000, 1, 1)),
            Err(GgufError::BadVersion(0x0300_0000))
        );
        assert_eq!(
            parse_gguf_header(&head(3, 100_000, 100_000)),
            Ok(Header {
                tensors: 100_000,
                keys: 100_000
            })
        );
        assert_eq!(
            parse_gguf_header(&head(3, 100_001, 1)),
            Err(GgufError::TooManyTensors)
        );
        assert_eq!(
            parse_gguf_header(&head(3, 1, 100_001)),
            Err(GgufError::TooManyKeys)
        );
        assert_eq!(
            parse_gguf_header(&head(3, u64::MAX, 1)),
            Err(GgufError::TooManyTensors)
        );
    }

    #[test]
    fn labels() {
        assert_eq!(Origin::Own.label(), "SUL's own");
        assert_eq!(
            Origin::OwnFromOpen.label(),
            "SUL's own, made from an open model"
        );
        assert_eq!(Origin::Adopted.label(), "adopted open model");
        assert_eq!(Origin::StandIn.label(), "developer stand-in");
    }

    #[test]
    fn loading() {
        use Build::*;
        use Load::*;
        use Origin::*;
        let good = head(3, 10, 10);
        let d = decide_gguf_load;
        // A stand-in is never loaded in a release, whatever else is true.
        for g in [false, true] {
            assert_eq!(
                d(StandIn, true, &good, true, true, Release, g),
                Refuse(Refusal::StandInNotShipped)
            );
            assert_eq!(
                d(StandIn, true, &[], true, true, Release, g),
                Refuse(Refusal::StandInNotShipped)
            );
            assert_eq!(d(StandIn, true, &good, true, false, Dev, g), Now);
        }
        // The header comes before the licence and the approval.
        assert_eq!(
            d(Own, true, &head(2, 1, 1), true, true, Release, false),
            Refuse(Refusal::NotGguf(GgufError::BadVersion(2)))
        );
        assert_eq!(
            d(Adopted, false, &[], true, true, Release, false),
            Refuse(Refusal::NotGguf(GgufError::TooShort))
        );
        // Someone else's weights need a recorded licence; our own do not.
        for o in [OwnFromOpen, Adopted] {
            assert_eq!(
                d(o, false, &good, true, true, Release, false),
                Refuse(Refusal::NoLicence)
            );
            assert_eq!(d(o, true, &good, true, false, Release, false), Now);
        }
        assert_eq!(
            d(StandIn, false, &good, true, true, Dev, false),
            Refuse(Refusal::NoLicence)
        );
        assert_eq!(d(Own, false, &good, true, false, Release, false), Now);
        // Listed or approved loads; anything else asks, and waits for the game to end.
        assert_eq!(d(Adopted, true, &good, false, true, Release, true), Now);
        assert_eq!(d(Adopted, true, &good, false, false, Release, false), Ask);
        assert_eq!(
            d(Adopted, true, &good, false, false, Release, true),
            WaitForGameEnd
        );
        assert_eq!(d(Own, false, &good, false, false, Dev, false), Ask);
    }

    fn e(origin: Origin, passed_bar: bool) -> BrainEntry {
        BrainEntry { origin, passed_bar }
    }

    #[test]
    fn the_brain() {
        use BrainStatus::*;
        use Build::*;
        use Origin::*;
        assert_eq!(brain(&[], Release), WaitingForOwnModel);
        assert_eq!(brain(&[], Dev), WaitingForOwnModel);
        // Not yet passed, adopted and stand-in models never count in a release.
        let none = [
            e(Own, false),
            e(OwnFromOpen, false),
            e(Adopted, true),
            e(StandIn, true),
        ];
        assert_eq!(brain(&none, Release), WaitingForOwnModel);
        assert_eq!(brain(&none, Dev), DevStandIn(3));
        assert_eq!(brain(&[e(Adopted, true)], Dev), WaitingForOwnModel);
        // An own model that passed wins, in either build, over a stand-in; the first one that passed is used.
        let some = [
            e(StandIn, true),
            e(Own, false),
            e(OwnFromOpen, true),
            e(Own, true),
        ];
        assert_eq!(brain(&some, Release), Ready(2));
        assert_eq!(brain(&some, Dev), Ready(2));
        assert_eq!(brain(&[e(Own, true)], Release), Ready(0));
    }
}
