//! The source-code provenance list (D-195): which files were written by whom, as recorded in the commit messages.
//!
//! A release builds this list from the commits (one `Agent:` line each), and the owner's release key signs it. SUL shows it on
//! the Security page and can say, for a file, "listed, unchanged, written by Claude and Flint" or "changed since the release".
//! The commit lines are written by the agents themselves, so the list reads "as recorded in the commit message", not "proved".
//!
//! Text form (LF only, ends with a newline, lines sorted by path so the same files always give the same bytes to sign):
//! ```text
//! sul-provenance/1
//! release=v0.1.0
//! commit=<40 lowercase hex>
//! <64 lowercase hex of the file's SHA-256> <maker,maker> <path>
//! ```
//! The path is last because it may hold spaces.

use sha2::{Digest, Sha256};

pub const MAX_ENTRIES: usize = 50_000;
pub const MAX_BYTES: usize = 8 * 1024 * 1024;
pub const MAX_PATH_LEN: usize = 240;
const HEADER: &str = "sul-provenance/1";

/// Declared in the order of their names, which is the order they are written.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Maker {
    Claude,
    Coder,
    Flint,
    Inkling,
    Jarvis,
    Owner,
    Unrecorded,
}

impl Maker {
    pub const ALL: [Maker; 7] = [
        Maker::Claude,
        Maker::Coder,
        Maker::Flint,
        Maker::Inkling,
        Maker::Jarvis,
        Maker::Owner,
        Maker::Unrecorded,
    ];

    pub fn token(self) -> &'static str {
        match self {
            Maker::Claude => "claude",
            Maker::Coder => "coder",
            Maker::Flint => "flint",
            Maker::Inkling => "inkling",
            Maker::Jarvis => "jarvis",
            Maker::Owner => "owner",
            Maker::Unrecorded => "unrecorded",
        }
    }

    fn from_token(t: &str) -> Option<Maker> {
        Maker::ALL.into_iter().find(|m| m.token() == t)
    }
}

/// Reads the single `Agent:` line of a commit message's last paragraph. No line, two lines, or a name that is not recognised
/// gives `Unrecorded`.
pub fn maker_from_commit_message(message: &str) -> Maker {
    let lines: Vec<&str> = message.trim_end().lines().collect();
    let start = lines
        .iter()
        .rposition(|l| l.trim().is_empty())
        .map_or(0, |i| i + 1);
    let mut agents = lines[start..]
        .iter()
        .filter_map(|l| l.strip_prefix("Agent:"));
    let (Some(value), None) = (agents.next(), agents.next()) else {
        return Maker::Unrecorded;
    };
    let v = value.trim().to_ascii_lowercase();
    if v.starts_with("claude") {
        Maker::Claude
    } else if v.starts_with("flint") {
        Maker::Flint
    } else if v.starts_with("inkling") {
        Maker::Inkling
    } else if v.starts_with("j.a.r.v.i.s") {
        Maker::Jarvis
    } else if v.starts_with("coding ai") {
        Maker::Coder
    } else if v == "owner" {
        Maker::Owner
    } else {
        Maker::Unrecorded
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    pub path: String,
    pub sha256: [u8; 32],
    pub makers: Vec<Maker>,
}

#[derive(Debug, PartialEq, Eq, thiserror::Error)]
pub enum ProvError {
    #[error("not a SUL provenance list")]
    Header,
    #[error("the release name is 1 to 32 characters of letters, digits, . _ -")]
    Release,
    #[error("the commit is 40 lowercase hex characters")]
    Commit,
    #[error("line {0} is not 'hash makers path'")]
    Line(usize),
    #[error("line {0}: bad hash")]
    Hash(usize),
    #[error("line {0}: makers must be known names, sorted, with no repeats")]
    Makers(usize),
    #[error("line {0}: bad path")]
    Path(usize),
    #[error("line {0}: paths must be in strict order with no repeats")]
    Order(usize),
    #[error("too many files")]
    TooMany,
    #[error("too big")]
    TooBig,
    #[error("the list must use LF line ends and end with a newline")]
    Ends,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct List {
    release: String,
    commit: String,
    entries: Vec<Entry>,
}

fn valid_release(r: &str) -> bool {
    (1..=32).contains(&r.len())
        && r.bytes()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'.' | b'_' | b'-'))
}

fn valid_commit(c: &str) -> bool {
    c.len() == 40 && c.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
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

impl List {
    /// Builds a list from entries in any order. Makers are sorted and repeats dropped; paths are sorted.
    pub fn new(release: &str, commit: &str, mut entries: Vec<Entry>) -> Result<List, ProvError> {
        if !valid_release(release) {
            return Err(ProvError::Release);
        }
        if !valid_commit(commit) {
            return Err(ProvError::Commit);
        }
        if entries.len() > MAX_ENTRIES {
            return Err(ProvError::TooMany);
        }
        for (i, e) in entries.iter_mut().enumerate() {
            if !valid_path(&e.path) {
                return Err(ProvError::Path(i + 4));
            }
            e.makers.sort_unstable();
            e.makers.dedup();
            if e.makers.is_empty() {
                return Err(ProvError::Makers(i + 4));
            }
        }
        entries.sort_by(|a, b| a.path.cmp(&b.path));
        if let Some(i) = entries.windows(2).position(|w| w[0].path == w[1].path) {
            return Err(ProvError::Order(i + 5));
        }
        Ok(List {
            release: release.to_string(),
            commit: commit.to_string(),
            entries,
        })
    }

    pub fn render(&self) -> String {
        let mut out = format!(
            "{HEADER}\nrelease={}\ncommit={}\n",
            self.release, self.commit
        );
        for e in &self.entries {
            let makers: Vec<&str> = e.makers.iter().map(|m| m.token()).collect();
            out.push_str(&format!(
                "{} {} {}\n",
                hex::encode(e.sha256),
                makers.join(","),
                e.path
            ));
        }
        out
    }

    pub fn parse(text: &str) -> Result<List, ProvError> {
        if text.len() > MAX_BYTES {
            return Err(ProvError::TooBig);
        }
        if text.contains('\r') || !text.ends_with('\n') {
            return Err(ProvError::Ends);
        }
        let mut lines = text.split_terminator('\n');
        if lines.next() != Some(HEADER) {
            return Err(ProvError::Header);
        }
        let release = lines
            .next()
            .and_then(|l| l.strip_prefix("release="))
            .ok_or(ProvError::Release)?;
        let commit = lines
            .next()
            .and_then(|l| l.strip_prefix("commit="))
            .ok_or(ProvError::Commit)?;
        let mut entries: Vec<Entry> = Vec::new();
        for (i, line) in lines.enumerate() {
            let n = i + 4;
            let mut parts = line.splitn(3, ' ');
            let (Some(h), Some(m), Some(path)) = (parts.next(), parts.next(), parts.next()) else {
                return Err(ProvError::Line(n));
            };
            let sha256 = decode_hash(h).ok_or(ProvError::Hash(n))?;
            let makers: Option<Vec<Maker>> = m.split(',').map(Maker::from_token).collect();
            let makers = makers
                .filter(|v| v.windows(2).all(|w| w[0] < w[1]))
                .ok_or(ProvError::Makers(n))?;
            if !valid_path(path) {
                return Err(ProvError::Path(n));
            }
            if entries.last().is_some_and(|p| p.path.as_str() >= path) {
                return Err(ProvError::Order(n));
            }
            entries.push(Entry {
                path: path.to_string(),
                sha256,
                makers,
            });
        }
        List::new(release, commit, entries)
    }

    pub fn release(&self) -> &str {
        &self.release
    }

    pub fn commit(&self) -> &str {
        &self.commit
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    pub fn check_file(&self, path: &str, bytes: &[u8]) -> Check {
        match self.entries.binary_search_by(|e| e.path.as_str().cmp(path)) {
            Err(_) => Check::NotListed,
            Ok(i) => {
                let e = &self.entries[i];
                if Sha256::digest(bytes).as_slice() == e.sha256 {
                    Check::Match(e.makers.clone())
                } else {
                    Check::Changed
                }
            }
        }
    }

    /// For each maker, how many listed files it wrote or changed.
    pub fn counts(&self) -> Vec<(Maker, usize)> {
        Maker::ALL
            .into_iter()
            .map(|m| {
                (
                    m,
                    self.entries
                        .iter()
                        .filter(|e| e.makers.contains(&m))
                        .count(),
                )
            })
            .collect()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Check {
    Match(Vec<Maker>),
    Changed,
    NotListed,
}

#[cfg(test)]
mod tests {
    use super::*;

    const COMMIT: &str = "0123456789abcdef0123456789abcdef01234567";

    fn h(bytes: &[u8]) -> [u8; 32] {
        Sha256::digest(bytes).into()
    }

    fn entry(path: &str, body: &[u8], makers: &[Maker]) -> Entry {
        Entry {
            path: path.into(),
            sha256: h(body),
            makers: makers.to_vec(),
        }
    }

    fn small() -> List {
        List::new(
            "v0.1.0",
            COMMIT,
            vec![
                entry(
                    "b/two.rs",
                    b"two",
                    &[Maker::Flint, Maker::Claude, Maker::Claude],
                ),
                entry("a.rs", b"abc", &[Maker::Owner]),
            ],
        )
        .unwrap()
    }

    #[test]
    fn the_hash_is_sha256() {
        assert_eq!(
            hex::encode(h(b"abc")),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
    }

    #[test]
    fn rendering_is_sorted_and_exact() {
        let text = small().render();
        assert_eq!(
            text,
            format!(
                "sul-provenance/1\nrelease=v0.1.0\ncommit={COMMIT}\n{} owner a.rs\n{} claude,flint b/two.rs\n",
                hex::encode(h(b"abc")),
                hex::encode(h(b"two"))
            )
        );
        assert_eq!(List::parse(&text).unwrap(), small());
        assert_eq!(List::parse(&text).unwrap().render(), text);
    }

    #[test]
    fn checking_a_file() {
        let l = small();
        assert_eq!(
            l.check_file("a.rs", b"abc"),
            Check::Match(vec![Maker::Owner])
        );
        assert_eq!(l.check_file("a.rs", b"abd"), Check::Changed);
        assert_eq!(
            l.check_file("b/two.rs", b"two"),
            Check::Match(vec![Maker::Claude, Maker::Flint])
        );
        assert_eq!(l.check_file("c.rs", b"abc"), Check::NotListed);
        assert_eq!(l.check_file("A.rs", b"abc"), Check::NotListed);
        assert_eq!(l.len(), 2);
        assert!(!l.is_empty());
        assert_eq!((l.release(), l.commit()), ("v0.1.0", COMMIT));
    }

    #[test]
    fn counting() {
        let c = small().counts();
        assert_eq!(c.len(), 7);
        let get = |m| c.iter().find(|(x, _)| *x == m).unwrap().1;
        assert_eq!(
            (
                get(Maker::Claude),
                get(Maker::Flint),
                get(Maker::Owner),
                get(Maker::Unrecorded)
            ),
            (1, 1, 1, 0)
        );
    }

    #[test]
    fn maker_tokens_are_in_sorted_order() {
        let t: Vec<_> = Maker::ALL.iter().map(|m| m.token()).collect();
        let mut s = t.clone();
        s.sort_unstable();
        assert_eq!(t, s);
        assert!(Maker::ALL.windows(2).all(|w| w[0] < w[1]));
        for m in Maker::ALL {
            assert_eq!(Maker::from_token(m.token()), Some(m));
        }
        assert_eq!(Maker::from_token("Claude"), None);
    }

    #[test]
    fn release_and_commit() {
        let go = |r: &str, c: &str| List::new(r, c, vec![]).map(|_| ());
        assert_eq!(go("v1", COMMIT), Ok(()));
        assert_eq!(go("v0.1-rc.1_x", COMMIT), Ok(()));
        assert_eq!(go(&"a".repeat(32), COMMIT), Ok(()));
        assert_eq!(go("", COMMIT), Err(ProvError::Release));
        assert_eq!(go(&"a".repeat(33), COMMIT), Err(ProvError::Release));
        assert_eq!(go("a b", COMMIT), Err(ProvError::Release));
        assert_eq!(go("a/b", COMMIT), Err(ProvError::Release));
        assert_eq!(go("v", &COMMIT[..39]), Err(ProvError::Commit));
        assert_eq!(go("v", &format!("{COMMIT}0")), Err(ProvError::Commit));
        assert_eq!(go("v", &COMMIT.to_uppercase()), Err(ProvError::Commit));
        assert_eq!(go("v", &"g".repeat(40)), Err(ProvError::Commit));
    }

    #[test]
    fn paths() {
        let ok = |p: &str| List::new("v", COMMIT, vec![entry(p, b"", &[Maker::Owner])]).map(|_| ());
        assert_eq!(ok("a"), Ok(()));
        assert_eq!(
            ok("SUL-ARCHITECTURE/Ch. 11 — Data Pack Strategy and .sulpack Format.md"),
            Ok(())
        );
        assert_eq!(ok(&"a".repeat(240)), Ok(()));
        assert!(ok(&"a".repeat(241)).is_err());
        for bad in [
            "", "/a", "a/", "a//b", "./a", "a/./b", "../a", "a/../b", "a\\b", " a", "a ", "a\tb",
            "a\nb", "a\u{7f}",
        ] {
            assert_eq!(ok(bad), Err(ProvError::Path(4)), "{bad:?}");
        }
        assert_eq!(ok("a..b"), Ok(()));
    }

    #[test]
    fn building_refuses_repeats_and_empty_makers() {
        let dup = List::new(
            "v",
            COMMIT,
            vec![
                entry("a", b"", &[Maker::Owner]),
                entry("a", b"x", &[Maker::Owner]),
            ],
        );
        assert_eq!(dup, Err(ProvError::Order(5)));
        let none = List::new("v", COMMIT, vec![entry("a", b"", &[])]);
        assert_eq!(none, Err(ProvError::Makers(4)));
        let many = (0..=MAX_ENTRIES)
            .map(|i| entry(&format!("f{i}"), b"", &[Maker::Owner]))
            .collect();
        assert_eq!(List::new("v", COMMIT, many), Err(ProvError::TooMany));
        let max = (0..MAX_ENTRIES)
            .map(|i| entry(&format!("f{i}"), b"", &[Maker::Owner]))
            .collect();
        assert_eq!(List::new("v", COMMIT, max).unwrap().len(), MAX_ENTRIES);
    }

    fn base() -> String {
        small().render()
    }

    #[test]
    fn reading_refuses_damaged_text() {
        let good = base();
        let hash_a = hex::encode(h(b"abc"));
        let with = |lines: &str| format!("sul-provenance/1\nrelease=v\ncommit={COMMIT}\n{lines}");
        assert!(List::parse(&good).is_ok());
        assert_eq!(
            List::parse(&good.replace('\n', "\r\n")),
            Err(ProvError::Ends)
        );
        assert_eq!(List::parse(good.trim_end()), Err(ProvError::Ends));
        assert_eq!(List::parse(""), Err(ProvError::Ends));
        assert_eq!(List::parse("\n"), Err(ProvError::Header));
        assert_eq!(
            List::parse(&good.replacen("sul-provenance/1", "sul-provenance/2", 1)),
            Err(ProvError::Header)
        );
        assert_eq!(List::parse("sul-provenance/1\n"), Err(ProvError::Release));
        assert_eq!(
            List::parse("sul-provenance/1\nrelease=v\n"),
            Err(ProvError::Commit)
        );
        assert_eq!(
            List::parse(&format!("sul-provenance/1\nrelease=v\ncommit={COMMIT}\n"))
                .map(|l| l.len()),
            Ok(0)
        );
        assert_eq!(List::parse(&with("onlyone\n")), Err(ProvError::Line(4)));
        assert_eq!(
            List::parse(&with(&format!("{hash_a} owner\n"))),
            Err(ProvError::Line(4))
        );
        assert_eq!(
            List::parse(&with(&format!("{} owner a\n", &hash_a[..63]))),
            Err(ProvError::Hash(4))
        );
        assert_eq!(
            List::parse(&with(&format!("{} owner a\n", hash_a.to_uppercase()))),
            Err(ProvError::Hash(4))
        );
        assert_eq!(
            List::parse(&with(&format!("{} owner a\n", "g".repeat(64)))),
            Err(ProvError::Hash(4))
        );
        assert_eq!(
            List::parse(&with(&format!("{hash_a} bob a\n"))),
            Err(ProvError::Makers(4))
        );
        assert_eq!(
            List::parse(&with(&format!("{hash_a}  a\n"))),
            Err(ProvError::Makers(4))
        );
        assert_eq!(
            List::parse(&with(&format!("{hash_a} flint,claude a\n"))),
            Err(ProvError::Makers(4))
        );
        assert_eq!(
            List::parse(&with(&format!("{hash_a} claude,claude a\n"))),
            Err(ProvError::Makers(4))
        );
        assert_eq!(
            List::parse(&with(&format!("{hash_a} claude, a\n"))),
            Err(ProvError::Makers(4))
        );
        assert_eq!(
            List::parse(&with(&format!("{hash_a} owner  a\n"))),
            Err(ProvError::Path(4))
        );
        assert_eq!(
            List::parse(&with(&format!("{hash_a} owner ../a\n"))),
            Err(ProvError::Path(4))
        );
        let two = |a: &str, b: &str| with(&format!("{hash_a} owner {a}\n{hash_a} owner {b}\n"));
        assert!(List::parse(&two("a", "b")).is_ok());
        assert_eq!(List::parse(&two("b", "a")), Err(ProvError::Order(5)));
        assert_eq!(List::parse(&two("a", "a")), Err(ProvError::Order(5)));
        assert_eq!(List::parse(&format!("{good}x")), Err(ProvError::Ends));
        let big = format!("{good}{}", " ".repeat(MAX_BYTES));
        assert_eq!(List::parse(&big), Err(ProvError::TooBig));
    }

    #[test]
    fn the_text_size_limit() {
        // Exactly at the limit the size is accepted (and the text fails for another reason); one over is too big.
        assert_eq!(List::parse(&"x".repeat(MAX_BYTES)), Err(ProvError::Ends));
        assert_eq!(
            List::parse(&"x".repeat(MAX_BYTES + 1)),
            Err(ProvError::TooBig)
        );
    }

    #[test]
    fn paths_with_spaces_round_trip() {
        let l = List::new(
            "v",
            COMMIT,
            vec![entry(
                "docs/Ch. 11 — Packs and Format.md",
                b"x",
                &[Maker::Claude, Maker::Owner],
            )],
        )
        .unwrap();
        let text = l.render();
        assert!(text.ends_with(" claude,owner docs/Ch. 11 — Packs and Format.md\n"));
        assert_eq!(List::parse(&text).unwrap(), l);
        assert!(matches!(
            l.check_file("docs/Ch. 11 — Packs and Format.md", b"x"),
            Check::Match(_)
        ));
    }

    #[test]
    fn reading_stops_at_the_entry_limit() {
        let mut text = format!("sul-provenance/1\nrelease=v\ncommit={COMMIT}\n");
        let hash = hex::encode(h(b""));
        for i in 0..=MAX_ENTRIES {
            text.push_str(&format!("{hash} owner f{i:06}\n"));
        }
        assert_eq!(List::parse(&text), Err(ProvError::TooMany));
    }

    fn msg(trailer: &str) -> String {
        format!("Record D-195\n\nBody text here.\n\n{trailer}\nCo-Authored-By: someone\n")
    }

    #[test]
    fn who_made_a_commit() {
        let m = |t: &str| maker_from_commit_message(&msg(t));
        assert_eq!(m("Agent: Claude Sonnet 5.5"), Maker::Claude);
        assert_eq!(m("Agent: Flint 1.1"), Maker::Flint);
        assert_eq!(m("Agent: Inkling 2 Mini"), Maker::Inkling);
        assert_eq!(m("Agent: J.A.R.V.I.S."), Maker::Jarvis);
        assert_eq!(m("Agent: Coding AI 0.1"), Maker::Coder);
        assert_eq!(m("Agent: owner"), Maker::Owner);
        assert_eq!(m("Agent:   CLAUDE"), Maker::Claude);
        assert_eq!(m("Agent: something else"), Maker::Unrecorded);
        assert_eq!(m("Agent:"), Maker::Unrecorded);
        assert_eq!(m("agent: Claude"), Maker::Unrecorded);
        assert_eq!(m("Agent: owner of the repo"), Maker::Unrecorded);
        // Near misses and a name that only contains a known one.
        for near in [
            "Claud",
            "Flin",
            "Ink",
            "Coding",
            "J.A.R.V.I",
            "Sonnet by Claude",
            "not Flint",
            "Own",
        ] {
            assert_eq!(m(&format!("Agent: {near}")), Maker::Unrecorded, "{near}");
        }
        assert_eq!(m("  Agent: Claude"), Maker::Unrecorded);
        assert_eq!(m("Agent: Claude\nAgent: Flint"), Maker::Unrecorded);
        assert_eq!(
            maker_from_commit_message("Just a subject"),
            Maker::Unrecorded
        );
        assert_eq!(maker_from_commit_message(""), Maker::Unrecorded);
        assert_eq!(
            maker_from_commit_message("Agent: Claude Sonnet 5.5"),
            Maker::Claude
        );
        assert_eq!(
            maker_from_commit_message("Subject\r\n\r\nAgent: Flint 1.1\r\n"),
            Maker::Flint
        );
        assert_eq!(
            maker_from_commit_message("Subject\n\nAgent: Claude\n\nA later paragraph.\n"),
            Maker::Unrecorded
        );
    }
}
