//! The manifest of one save copy (D-196): what the copy holds, with a SHA-256 per file, so a restore can prove the copy
//! is whole before it touches the live save. Plain text, strict, one reading only.
//!
//! ```text
//! sul-save-copy/1
//! game=<1..64 of a-z 0-9 _ ->
//! build=<1..64 of A-Za-z0-9._-, or - for none>
//! version=<1..32 of A-Za-z0-9._-, or - for not known>
//! taken=<seconds since 1970 (UTC), plain digits>
//! <sha256 hex> <bytes> <kind> <path>      (one line per file, sorted by path; the path is last and may hold spaces)
//! ```
//!
//! No secret goes in a manifest. The signed "made by" label (T-021) is attached by the caller.

use std::collections::{BTreeMap, BTreeSet};

use sha2::{Digest, Sha256};

pub const HEADER: &str = "sul-save-copy/1";
pub const MAX_ENTRIES: usize = 100_000;
pub const MAX_BYTES: usize = 8 * 1024 * 1024;
pub const MAX_PATH_LEN: usize = 240;

/// What a file is for. The owner chose all four to be copyable (D-196).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Kind {
    ModList,
    Saves,
    Screenshots,
    Settings,
}

impl Kind {
    pub const ALL: [Kind; 4] = [
        Kind::ModList,
        Kind::Saves,
        Kind::Screenshots,
        Kind::Settings,
    ];

    pub fn token(self) -> &'static str {
        match self {
            Kind::ModList => "modlist",
            Kind::Saves => "saves",
            Kind::Screenshots => "screenshots",
            Kind::Settings => "settings",
        }
    }

    pub fn from_token(t: &str) -> Option<Kind> {
        Kind::ALL.into_iter().find(|k| k.token() == t)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    pub path: String,
    pub sha256: [u8; 32],
    pub bytes: u64,
    pub kind: Kind,
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ManifestError {
    #[error("not a SUL save-copy manifest")]
    Header,
    #[error("the game id is 1 to 64 characters of a-z, 0-9, _ and -")]
    Game,
    #[error("the build is 1 to 64 characters of letters, digits, . _ - (or - for none)")]
    Build,
    #[error(
        "the save version is 1 to 32 characters of letters, digits, . _ - (or - for not known)"
    )]
    Version,
    #[error("the time is plain digits")]
    Taken,
    #[error("line {0} is not 'hash bytes kind path'")]
    Line(usize),
    #[error("line {0}: bad hash")]
    Hash(usize),
    #[error("line {0}: bad size")]
    Size(usize),
    #[error("line {0}: unknown kind")]
    Kind(usize),
    #[error("line {0}: bad path")]
    Path(usize),
    #[error("line {0}: paths must be in strict order with no repeats")]
    Order(usize),
    #[error("a copy holds at least one file")]
    NoFiles,
    #[error("too many files")]
    TooMany,
    #[error("too big")]
    TooBig,
    #[error("the manifest must use LF line ends and end with a newline")]
    Ends,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Manifest {
    game: String,
    build: Option<String>,
    save_version: Option<String>,
    taken_at: u64,
    entries: Vec<Entry>,
}

fn valid_game(g: &str) -> bool {
    (1..=64).contains(&g.len())
        && g.bytes()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || matches!(c, b'_' | b'-'))
}

fn valid_token(t: &str, max: usize) -> bool {
    (1..=max).contains(&t.len())
        && t.bytes()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'.' | b'_' | b'-'))
}

fn valid_path(p: &str) -> bool {
    p.len() <= MAX_PATH_LEN
        && !p.starts_with(' ')
        && !p.ends_with(' ')
        && !p.contains('\\')
        && !p.chars().any(char::is_control)
        && p.split('/').all(|c| !c.is_empty() && c != "." && c != "..")
}

fn decode_hash(h: &str) -> Option<[u8; 32]> {
    if !h.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f')) {
        return None;
    }
    hex::decode(h).ok()?.try_into().ok()
}

/// A plain decimal: no sign, no leading zeros (except "0" itself).
fn decimal(s: &str) -> Option<u64> {
    let v: u64 = s.parse().ok()?;
    (v.to_string() == s).then_some(v)
}

fn dash(v: Option<&str>) -> &str {
    v.unwrap_or("-")
}

fn undash(v: &str) -> Option<&str> {
    (v != "-").then_some(v)
}

impl Manifest {
    /// Builds a manifest from files in any order.
    pub fn new(
        game: &str,
        build: Option<&str>,
        save_version: Option<&str>,
        taken_at: u64,
        mut entries: Vec<Entry>,
    ) -> Result<Manifest, ManifestError> {
        if !valid_game(game) {
            return Err(ManifestError::Game);
        }
        if build.is_some_and(|b| !valid_token(b, 64) || b == "-") {
            return Err(ManifestError::Build);
        }
        if save_version.is_some_and(|v| !valid_token(v, 32) || v == "-") {
            return Err(ManifestError::Version);
        }
        if taken_at.to_string().len() > 12 {
            return Err(ManifestError::Taken);
        }
        if entries.is_empty() {
            return Err(ManifestError::NoFiles);
        }
        if entries.len() > MAX_ENTRIES {
            return Err(ManifestError::TooMany);
        }
        for (i, e) in entries.iter().enumerate() {
            if !valid_path(&e.path) {
                return Err(ManifestError::Path(i + 6));
            }
        }
        entries.sort_by(|a, b| a.path.cmp(&b.path));
        if let Some(i) = entries.windows(2).position(|w| w[0].path == w[1].path) {
            return Err(ManifestError::Order(i + 7));
        }
        Ok(Manifest {
            game: game.to_string(),
            build: build.map(str::to_string),
            save_version: save_version.map(str::to_string),
            taken_at,
            entries,
        })
    }

    pub fn render(&self) -> String {
        let mut out = format!(
            "{HEADER}\ngame={}\nbuild={}\nversion={}\ntaken={}\n",
            self.game,
            dash(self.build.as_deref()),
            dash(self.save_version.as_deref()),
            self.taken_at
        );
        for e in &self.entries {
            out.push_str(&format!(
                "{} {} {} {}\n",
                hex::encode(e.sha256),
                e.bytes,
                e.kind.token(),
                e.path
            ));
        }
        out
    }

    pub fn parse(text: &str) -> Result<Manifest, ManifestError> {
        if text.len() > MAX_BYTES {
            return Err(ManifestError::TooBig);
        }
        if text.contains('\r') || !text.ends_with('\n') {
            return Err(ManifestError::Ends);
        }
        let mut lines = text.split_terminator('\n');
        if lines.next() != Some(HEADER) {
            return Err(ManifestError::Header);
        }
        let mut field = |name: &str, err: ManifestError| {
            lines.next().and_then(|l| l.strip_prefix(name)).ok_or(err)
        };
        let game = field("game=", ManifestError::Game)?;
        let build = field("build=", ManifestError::Build)?;
        let version = field("version=", ManifestError::Version)?;
        let taken = field("taken=", ManifestError::Taken)?;
        let taken_at = decimal(taken).ok_or(ManifestError::Taken)?;
        let mut entries: Vec<Entry> = Vec::new();
        for (i, line) in lines.enumerate() {
            let n = i + 6;
            let mut parts = line.splitn(4, ' ');
            let (Some(h), Some(b), Some(k), Some(path)) =
                (parts.next(), parts.next(), parts.next(), parts.next())
            else {
                return Err(ManifestError::Line(n));
            };
            let sha256 = decode_hash(h).ok_or(ManifestError::Hash(n))?;
            let bytes = decimal(b).ok_or(ManifestError::Size(n))?;
            let kind = Kind::from_token(k).ok_or(ManifestError::Kind(n))?;
            if !valid_path(path) {
                return Err(ManifestError::Path(n));
            }
            if entries.last().is_some_and(|p| p.path.as_str() >= path) {
                return Err(ManifestError::Order(n));
            }
            entries.push(Entry {
                path: path.to_string(),
                sha256,
                bytes,
                kind,
            });
        }
        Manifest::new(game, undash(build), undash(version), taken_at, entries)
    }

    pub fn game(&self) -> &str {
        &self.game
    }

    pub fn build(&self) -> Option<&str> {
        self.build.as_deref()
    }

    pub fn save_version(&self) -> Option<&str> {
        self.save_version.as_deref()
    }

    pub fn taken_at(&self) -> u64 {
        self.taken_at
    }

    pub fn entries(&self) -> &[Entry] {
        &self.entries
    }

    /// The kinds the copy holds, in the written order.
    pub fn kinds(&self) -> Vec<Kind> {
        self.entries
            .iter()
            .map(|e| e.kind)
            .collect::<BTreeSet<_>>()
            .into_iter()
            .collect()
    }

    /// The size of all files together, for the free-space check.
    pub fn total_bytes(&self) -> u64 {
        self.entries
            .iter()
            .fold(0u64, |t, e| t.saturating_add(e.bytes))
    }

    /// Checks the files found in a copy folder against the manifest. Empty means the copy is whole.
    /// Order: listed files first (in manifest order), then files nobody listed (sorted by path).
    pub fn verify(&self, present: &[(&str, &[u8])]) -> Vec<Problem> {
        let found: BTreeMap<&str, &[u8]> = present.iter().copied().collect();
        let mut out = Vec::new();
        for e in &self.entries {
            match found.get(e.path.as_str()) {
                None => out.push(Problem::Missing(e.path.clone())),
                Some(bytes) if Sha256::digest(bytes).as_slice() != e.sha256 => {
                    out.push(Problem::Changed(e.path.clone()));
                }
                Some(_) => {}
            }
        }
        for path in found.keys() {
            if self
                .entries
                .binary_search_by(|e| e.path.as_str().cmp(path))
                .is_err()
            {
                out.push(Problem::Extra((*path).to_string()));
            }
        }
        out
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Problem {
    Missing(String),
    Changed(String),
    Extra(String),
}

#[cfg(test)]
mod tests {
    use super::*;

    fn h(bytes: &[u8]) -> [u8; 32] {
        Sha256::digest(bytes).into()
    }

    fn entry(path: &str, body: &[u8], kind: Kind) -> Entry {
        Entry {
            path: path.into(),
            sha256: h(body),
            bytes: body.len() as u64,
            kind,
        }
    }

    fn small() -> Manifest {
        Manifest::new(
            "terraria",
            Some("steam-1.4.4"),
            Some("279"),
            1_766_000_000,
            vec![
                entry("Worlds/b world.wld", b"world", Kind::Saves),
                entry("Players/a.plr", b"player", Kind::Saves),
                entry("config.json", b"{}", Kind::Settings),
            ],
        )
        .unwrap()
    }

    #[test]
    fn sha256_of_abc() {
        assert_eq!(
            hex::encode(h(b"abc")),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
    }

    #[test]
    fn renders_exactly() {
        let m = small();
        let want = format!(
            "sul-save-copy/1\ngame=terraria\nbuild=steam-1.4.4\nversion=279\ntaken=1766000000\n{} 6 saves Players/a.plr\n{} 5 saves Worlds/b world.wld\n{} 2 settings config.json\n",
            hex::encode(h(b"player")),
            hex::encode(h(b"world")),
            hex::encode(h(b"{}")),
        );
        assert_eq!(m.render(), want);
    }

    #[test]
    fn round_trip() {
        let m = small();
        assert_eq!(Manifest::parse(&m.render()).unwrap(), m);
    }

    #[test]
    fn unknown_build_and_version_round_trip_as_dashes() {
        let m =
            Manifest::new("hd2", None, None, 0, vec![entry("a", b"x", Kind::Settings)]).unwrap();
        let text = m.render();
        assert!(text.contains("\nbuild=-\nversion=-\ntaken=0\n"));
        let back = Manifest::parse(&text).unwrap();
        assert_eq!(back.build(), None);
        assert_eq!(back.save_version(), None);
        assert_eq!(back, m);
    }

    #[test]
    fn getters() {
        let m = small();
        assert_eq!(m.game(), "terraria");
        assert_eq!(m.build(), Some("steam-1.4.4"));
        assert_eq!(m.save_version(), Some("279"));
        assert_eq!(m.taken_at(), 1_766_000_000);
        assert_eq!(m.entries().len(), 3);
        assert_eq!(m.entries()[0].path, "Players/a.plr");
        assert_eq!(m.kinds(), vec![Kind::Saves, Kind::Settings]);
        assert_eq!(m.total_bytes(), 2 + 6 + 5);
    }

    #[test]
    fn kinds_are_in_written_order() {
        let m = Manifest::new(
            "g",
            None,
            None,
            1,
            vec![
                entry("a", b"1", Kind::Settings),
                entry("b", b"2", Kind::Screenshots),
                entry("c", b"3", Kind::ModList),
                entry("d", b"4", Kind::Saves),
            ],
        )
        .unwrap();
        assert_eq!(
            m.kinds(),
            vec![
                Kind::ModList,
                Kind::Saves,
                Kind::Screenshots,
                Kind::Settings
            ]
        );
        for k in Kind::ALL {
            assert_eq!(Kind::from_token(k.token()), Some(k));
        }
        assert_eq!(Kind::from_token("Saves"), None);
    }

    #[test]
    fn total_bytes_saturates() {
        let mut a = entry("a", b"x", Kind::Saves);
        a.bytes = u64::MAX;
        let mut b = entry("b", b"y", Kind::Saves);
        b.bytes = 5;
        let m = Manifest::new("g", None, None, 1, vec![a, b]).unwrap();
        assert_eq!(m.total_bytes(), u64::MAX);
    }

    #[test]
    fn header_lines_are_checked() {
        let good = small().render();
        let bad = |from: &str, to: &str| Manifest::parse(&good.replacen(from, to, 1));
        assert_eq!(
            bad("sul-save-copy/1", "sul-save-copy/2"),
            Err(ManifestError::Header)
        );
        assert_eq!(
            bad("game=terraria", "game=Terraria"),
            Err(ManifestError::Game)
        );
        assert_eq!(bad("game=terraria", "game="), Err(ManifestError::Game));
        assert_eq!(
            bad("game=terraria", "gam=terraria"),
            Err(ManifestError::Game)
        );
        assert_eq!(
            bad("build=steam-1.4.4", "build=a b"),
            Err(ManifestError::Build)
        );
        assert_eq!(
            bad("build=steam-1.4.4", "build="),
            Err(ManifestError::Build)
        );
        assert_eq!(
            bad("version=279", "version=a/b"),
            Err(ManifestError::Version)
        );
        assert_eq!(bad("version=279", "version="), Err(ManifestError::Version));
        assert_eq!(
            bad("taken=1766000000", "taken=17x"),
            Err(ManifestError::Taken)
        );
        assert_eq!(
            bad("taken=1766000000", "taken=0176"),
            Err(ManifestError::Taken)
        );
        assert_eq!(
            bad("taken=1766000000", "taken=+5"),
            Err(ManifestError::Taken)
        );
        assert_eq!(bad("taken=1766000000", "taken="), Err(ManifestError::Taken));
        assert_eq!(
            bad("taken=1766000000", "taken=1000000000000"),
            Err(ManifestError::Taken)
        );
        assert!(bad("taken=1766000000", "taken=999999999999").is_ok());
    }

    #[test]
    fn field_limits() {
        let e = || vec![entry("a", b"x", Kind::Saves)];
        assert!(Manifest::new(&"a".repeat(64), None, None, 1, e()).is_ok());
        assert_eq!(
            Manifest::new(&"a".repeat(65), None, None, 1, e()),
            Err(ManifestError::Game)
        );
        assert_eq!(
            Manifest::new("", None, None, 1, e()),
            Err(ManifestError::Game)
        );
        assert_eq!(
            Manifest::new("a_b-c9", None, None, 1, e()).map(|_| ()),
            Ok(())
        );
        assert_eq!(
            Manifest::new("a.b", None, None, 1, e()),
            Err(ManifestError::Game)
        );
        assert!(Manifest::new("g", Some(&"B".repeat(64)), None, 1, e()).is_ok());
        assert_eq!(
            Manifest::new("g", Some(&"B".repeat(65)), None, 1, e()),
            Err(ManifestError::Build)
        );
        assert_eq!(
            Manifest::new("g", Some("-"), None, 1, e()),
            Err(ManifestError::Build)
        );
        assert!(Manifest::new("g", None, Some(&"1".repeat(32)), 1, e()).is_ok());
        assert_eq!(
            Manifest::new("g", None, Some(&"1".repeat(33)), 1, e()),
            Err(ManifestError::Version)
        );
        assert_eq!(
            Manifest::new("g", None, Some("-"), 1, e()),
            Err(ManifestError::Version)
        );
        assert_eq!(
            Manifest::new("g", None, Some(""), 1, e()),
            Err(ManifestError::Version)
        );
        assert_eq!(
            Manifest::new("g", Some(""), None, 1, e()),
            Err(ManifestError::Build)
        );
    }

    #[test]
    fn a_copy_has_files() {
        assert_eq!(
            Manifest::new("g", None, None, 1, vec![]),
            Err(ManifestError::NoFiles)
        );
        let text = "sul-save-copy/1\ngame=g\nbuild=-\nversion=-\ntaken=1\n";
        assert_eq!(Manifest::parse(text), Err(ManifestError::NoFiles));
    }

    #[test]
    fn each_line_shape_is_checked() {
        let hash = hex::encode(h(b"x"));
        let head = "sul-save-copy/1\ngame=g\nbuild=-\nversion=-\ntaken=1\n";
        let p = |line: &str| Manifest::parse(&format!("{head}{line}\n"));
        assert!(p(&format!("{hash} 1 saves a b")).is_ok());
        assert_eq!(p(&format!("{hash} 1 saves")), Err(ManifestError::Line(6)));
        assert_eq!(p(&format!("{hash} 1")), Err(ManifestError::Line(6)));
        assert_eq!(p(""), Err(ManifestError::Line(6)));
        assert_eq!(
            p(&format!("{} 1 saves a", hash.to_uppercase())),
            Err(ManifestError::Hash(6))
        );
        assert_eq!(
            p(&format!("{} 1 saves a", &hash[1..])),
            Err(ManifestError::Hash(6))
        );
        assert_eq!(
            p(&format!("{hash}0 1 saves a")),
            Err(ManifestError::Hash(6))
        );
        assert_eq!(
            p(&format!("{} 1 saves a", "g".repeat(64))),
            Err(ManifestError::Hash(6))
        );
        assert_eq!(
            p(&format!("{hash} 01 saves a")),
            Err(ManifestError::Size(6))
        );
        assert_eq!(
            p(&format!("{hash} +1 saves a")),
            Err(ManifestError::Size(6))
        );
        assert_eq!(
            p(&format!("{hash} -1 saves a")),
            Err(ManifestError::Size(6))
        );
        assert_eq!(p(&format!("{hash} x saves a")), Err(ManifestError::Size(6)));
        assert!(p(&format!("{hash} 0 saves a")).is_ok());
        assert!(p(&format!("{hash} 18446744073709551615 saves a")).is_ok());
        assert_eq!(
            p(&format!("{hash} 18446744073709551616 saves a")),
            Err(ManifestError::Size(6))
        );
        assert_eq!(p(&format!("{hash} 1 Saves a")), Err(ManifestError::Kind(6)));
        assert_eq!(p(&format!("{hash} 1 other a")), Err(ManifestError::Kind(6)));
    }

    #[test]
    fn paths_are_checked() {
        let e = |p: &str| vec![entry(p, b"x", Kind::Saves)];
        let new = |p: &str| Manifest::new("g", None, None, 1, e(p));
        assert!(new("a b/c d.plr").is_ok());
        assert!(new(&"a".repeat(MAX_PATH_LEN)).is_ok());
        assert_eq!(
            new(&"a".repeat(MAX_PATH_LEN + 1)),
            Err(ManifestError::Path(6))
        );
        for bad in [
            " a", "a ", "", "/a", "a/", "a//b", "./a", "a/./b", "../a", "a/..", "a\\b", "a\tb",
            "a\nb", "a\u{7f}b",
        ] {
            assert_eq!(new(bad), Err(ManifestError::Path(6)), "{bad:?}");
        }
    }

    #[test]
    fn order_must_be_strict() {
        let hash = hex::encode(h(b"x"));
        let head = "sul-save-copy/1\ngame=g\nbuild=-\nversion=-\ntaken=1\n";
        let a = format!("{hash} 1 saves a\n");
        let b = format!("{hash} 1 saves b\n");
        assert!(Manifest::parse(&format!("{head}{a}{b}")).is_ok());
        assert_eq!(
            Manifest::parse(&format!("{head}{b}{a}")),
            Err(ManifestError::Order(7))
        );
        assert_eq!(
            Manifest::parse(&format!("{head}{a}{a}")),
            Err(ManifestError::Order(7))
        );
        // new() sorts, and refuses repeats
        let two = vec![entry("b", b"1", Kind::Saves), entry("a", b"2", Kind::Saves)];
        assert_eq!(
            Manifest::new("g", None, None, 1, two).unwrap().entries()[0].path,
            "a"
        );
        let dup = vec![entry("a", b"1", Kind::Saves), entry("a", b"2", Kind::Saves)];
        assert_eq!(
            Manifest::new("g", None, None, 1, dup),
            Err(ManifestError::Order(7))
        );
    }

    #[test]
    fn line_ends_and_limits() {
        let good = small().render();
        assert_eq!(
            Manifest::parse(&good.replace('\n', "\r\n")),
            Err(ManifestError::Ends)
        );
        assert_eq!(Manifest::parse(good.trim_end()), Err(ManifestError::Ends));
        assert_eq!(
            Manifest::parse(&"x".repeat(MAX_BYTES + 1)),
            Err(ManifestError::TooBig)
        );
        let many: Vec<Entry> = (0..=MAX_ENTRIES)
            .map(|i| Entry {
                path: format!("f{i:06}"),
                sha256: [0; 32],
                bytes: 0,
                kind: Kind::Saves,
            })
            .collect();
        assert_eq!(
            Manifest::new("g", None, None, 1, many.clone()),
            Err(ManifestError::TooMany)
        );
        let ok = Manifest::new("g", None, None, 1, many[..MAX_ENTRIES].to_vec()).unwrap();
        // 100,000 short lines are still under the text limit, so they parse back
        let text = ok.render();
        assert!(text.len() < MAX_BYTES);
        assert_eq!(Manifest::parse(&text).unwrap(), ok);
        // one line more than the limit is refused by the parser even though the text is small enough
        let extra = format!("{}{} 0 saves g000000\n", text, hex::encode([0u8; 32]));
        assert!(Manifest::parse(&extra).is_err());
    }

    #[test]
    fn verify_finds_each_kind_of_problem() {
        let m = small();
        let whole: Vec<(&str, &[u8])> = vec![
            ("Players/a.plr", b"player"),
            ("Worlds/b world.wld", b"world"),
            ("config.json", b"{}"),
        ];
        assert_eq!(m.verify(&whole), vec![]);
        let broken: Vec<(&str, &[u8])> = vec![
            ("Players/a.plr", b"playeR"),
            ("zzz.txt", b"?"),
            ("Another.txt", b"?"),
            ("config.json", b"{}"),
        ];
        assert_eq!(
            m.verify(&broken),
            vec![
                Problem::Changed("Players/a.plr".into()),
                Problem::Missing("Worlds/b world.wld".into()),
                Problem::Extra("Another.txt".into()),
                Problem::Extra("zzz.txt".into()),
            ]
        );
        assert_eq!(m.verify(&[]).len(), 3);
    }

    #[test]
    fn verify_order_follows_the_manifest() {
        let m = small(); // order: Players/a.plr, Worlds/b world.wld, config.json
        let none: Vec<(&str, &[u8])> = vec![];
        assert_eq!(
            m.verify(&none),
            vec![
                Problem::Missing("Players/a.plr".into()),
                Problem::Missing("Worlds/b world.wld".into()),
                Problem::Missing("config.json".into()),
            ]
        );
    }

    #[test]
    fn the_numbers_are_the_ones_on_the_card() {
        assert_eq!(
            (MAX_ENTRIES, MAX_BYTES, MAX_PATH_LEN),
            (100_000, 8 * 1024 * 1024, 240)
        );
    }

    #[test]
    fn kind_tokens_are_fixed() {
        let all: Vec<&str> = Kind::ALL.iter().map(|k| k.token()).collect();
        assert_eq!(all, ["modlist", "saves", "screenshots", "settings"]);
        for k in Kind::ALL {
            assert_eq!(Kind::from_token(k.token()), Some(k));
        }
        for bad in ["", "save", "Saves", "mods", "shots", "config", "saves "] {
            assert_eq!(Kind::from_token(bad), None, "{bad:?}");
        }
    }

    #[test]
    fn build_and_version_may_hold_letters_digits_dot_underscore_and_dash() {
        let e = || vec![entry("a", b"x", Kind::Saves)];
        for ok in ["a", "Z", "7", "a.b", "a_b", "a-b", "1.4.4_x-y"] {
            let m = Manifest::new("g", Some(ok), Some(ok), 1, e()).unwrap();
            assert_eq!(Manifest::parse(&m.render()).unwrap(), m, "{ok}");
        }
        for bad in ["a b", "a/b", "a:b", "\u{e9}", "a\n"] {
            assert_eq!(
                Manifest::new("g", Some(bad), None, 1, e()),
                Err(ManifestError::Build),
                "{bad:?}"
            );
            assert_eq!(
                Manifest::new("g", None, Some(bad), 1, e()),
                Err(ManifestError::Version),
                "{bad:?}"
            );
        }
    }

    #[test]
    fn text_of_exactly_the_limit_is_not_too_big() {
        assert_eq!(
            Manifest::parse(&"x".repeat(MAX_BYTES)),
            Err(ManifestError::Ends)
        );
        let almost = format!("{}\n", "x".repeat(MAX_BYTES - 1));
        assert_eq!(Manifest::parse(&almost), Err(ManifestError::Header));
    }
}
