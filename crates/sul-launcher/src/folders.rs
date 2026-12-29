//! The folders the owner told SUL to search, and what kind of games are in them.
//!
//! The scan knows the folders launchers use and folders called "Games" ([`crate::registry`]). Games anywhere else are found
//! once their folder is added here. Every game in such a folder is of the folder's kind, whoever found the game.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::registry::{is_inside, path_key, paths};
use sul_core::{Error, Result};

/// The most characters a kind of games may have.
pub const MAX_KIND_LEN: usize = 40;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GameFolder {
    /// Made from the path, so a folder that is added again is changed and not listed twice.
    pub id: String,
    pub path: PathBuf,
    /// In the owner's words, for example "Puzzle games". The library can be filtered by it.
    pub kind: String,
    /// Games for adults: they are kept apart from all others.
    pub adult: bool,
}

impl GameFolder {
    /// Checks what was typed. Whether the folder is there is not looked at.
    pub fn new(path: &str, kind: &str, adult: bool) -> Result<Self> {
        let path = folder_on_a_drive(path)?;
        let kind = kind.trim();
        if kind.is_empty()
            || kind.chars().count() > MAX_KIND_LEN
            || kind.chars().any(char::is_control)
        {
            return Err(Error::Invalid(format!(
                "say what kind of games are in the folder, in 1 to {MAX_KIND_LEN} characters"
            )));
        }
        Ok(Self {
            id: format!("folder-{}", paths::short_hash(&path_key(&path))),
            path,
            kind: kind.to_owned(),
            adult,
        })
    }

    /// Whether `dir` is this folder or lies in it.
    pub fn holds(&self, dir: &Path) -> bool {
        is_inside(dir, &self.path)
    }
}

/// The folder that was typed or pasted, written the way Windows does.
fn folder_on_a_drive(typed: &str) -> Result<PathBuf> {
    let refused = |why: &str| Err(Error::Invalid(why.to_owned()));
    let typed = typed.trim().trim_matches('"').trim().replace('/', "\\");
    // A path like this makes Windows sign in to the computer it names.
    if typed.starts_with(r"\\") {
        return refused("only a folder on this PC can be searched");
    }
    let parts: Vec<&str> = typed.split('\\').filter(|p| !p.is_empty()).collect();
    match parts.as_slice() {
        [drive, rest @ ..] if drive.len() == 2 && paths::drive_letter(drive).is_some() => {
            if rest.is_empty() {
                return refused("choose the folder the games are in, not the whole drive");
            }
            if rest.iter().any(|part| matches!(*part, "." | "..")) {
                return refused("type the path without . and .. in it");
            }
        }
        _ => {
            return refused(
                r"type the path of the folder with its drive letter, for example D:\My games",
            );
        }
    }
    Ok(PathBuf::from(parts.join("\\")))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn folder(path: &str) -> GameFolder {
        GameFolder::new(path, "Puzzle games", false).unwrap()
    }

    fn refusal(path: &str, kind: &str) -> String {
        GameFolder::new(path, kind, false).unwrap_err().to_string()
    }

    #[test]
    fn a_folder_is_taken_the_way_windows_shows_or_copies_it() {
        for typed in [
            r"D:\My games",
            r"D:\My games\",
            "D:/My games/",
            r#"  "D:\My games"  "#,
        ] {
            assert_eq!(
                folder(typed).path,
                PathBuf::from(r"D:\My games"),
                "{typed:?}"
            );
        }
        let made = GameFolder::new(r"D:\My games", "  Puzzle games ", true).unwrap();
        assert_eq!((made.kind.as_str(), made.adult), ("Puzzle games", true));
    }

    #[test]
    fn the_same_folder_has_the_same_id_however_it_is_typed() {
        assert_eq!(folder(r"D:\My games").id, folder("d:/MY GAMES/").id);
        assert_ne!(folder(r"D:\My games").id, folder(r"E:\My games").id);
    }

    #[test]
    fn a_path_that_is_not_one_folder_on_a_drive_is_refused_with_the_reason() {
        for (path, reason) in [
            ("", "type the path"),
            ("   ", "type the path"),
            ("My games", "type the path"),
            (r"\My games", "type the path"),
            ("D:My games", "type the path"),
            ("D:", "not the whole drive"),
            (r"D:\", "not the whole drive"),
            ("d:/", "not the whole drive"),
            // Another computer: asking it would send it this PC's sign-in.
            (r"\\server\share\Games", "on this PC"),
            (r"\\?\D:\Games", "on this PC"),
            // Two ways to write one folder would make two entries of it.
            (r"D:\Games\..\Other", "without"),
            (r"D:\Games\.\Other", "without"),
        ] {
            let told = refusal(path, "Puzzle games");
            assert!(told.contains(reason), "{path:?}: {told}");
        }
    }

    #[test]
    fn a_kind_is_one_short_line() {
        for kind in ["", "  ", "a\nb", &"x".repeat(MAX_KIND_LEN + 1)] {
            let told = refusal(r"D:\My games", kind);
            assert!(told.contains("what kind of games"), "{kind:?}: {told}");
        }
        let longest = "ä".repeat(MAX_KIND_LEN);
        assert_eq!(
            GameFolder::new(r"D:\My games", &longest, false)
                .unwrap()
                .kind,
            longest
        );
    }

    #[test]
    fn a_folder_holds_itself_and_what_lies_in_it() {
        let games = folder(r"D:\My games");
        for inside in [r"D:\My games", r"d:\my GAMES\Foo", "D:/My games/Group/Foo/"] {
            assert!(games.holds(Path::new(inside)), "{inside}");
        }
        for outside in [r"D:\", r"D:\My games 2\Foo", r"E:\My games\Foo", ""] {
            assert!(!games.holds(Path::new(outside)), "{outside}");
        }
    }
}
