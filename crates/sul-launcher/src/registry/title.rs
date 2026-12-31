//! The name to show for a game that was unpacked into a folder.
//!
//! The program that packs a game names its folder: `SomeGame-1.0-pc`, `Some_Game_v0.5`. The version and the system are left
//! out, and words that were run together are taken apart. Only what is shown changes: a game's id comes from the folder.
//! What was left out as the version is what SUL knows of the version of such a game ([`version`]).

use super::letters_and_digits;

/// The systems a game is packed for, as they stand behind its name.
const SYSTEMS: [&str; 11] = [
    "pc", "win", "win32", "win64", "windows", "x64", "x86", "mac", "linux", "android", "market",
];

/// What can stand between a name and its version.
const BREAKS: [char; 7] = [' ', '_', '-', '.', '(', '[', '{'];

pub(super) fn title(folder: &str) -> String {
    let name = taken_out(folder).0;
    let words: Vec<String> = if name.contains([' ', '_']) {
        name.split([' ', '_']).map(str::to_owned).collect()
    } else {
        name.split('-').map(taken_apart).collect()
    };
    let shown: Vec<String> = words.into_iter().filter(|w| !w.is_empty()).collect();
    if shown.is_empty() {
        folder.to_owned()
    } else {
        shown.join(" ")
    }
}

/// The name of the game in `folder`, which lies in the folder `around`.
///
/// The outer one is often somebody's own. If it says the same name in more words, as `Some Good Game` does around
/// `SGG-1.0-pc`, it is the better name. A group's name says something else and is not used.
pub(super) fn title_in(folder: &str, around: &str) -> String {
    let (name, fuller) = (title(folder), title(around));
    let (short, long) = (name.to_lowercase(), fuller.to_lowercase());
    let few: Vec<&str> = short.split(' ').collect();
    let many: Vec<&str> = long.split(' ').collect();

    let same_letters = few.concat() == many.concat();
    let goes_on = few.len() > 1 && many.starts_with(&few);
    let initials = !name.contains(char::is_lowercase)
        && many
            .iter()
            .filter_map(|word| word.chars().next())
            .eq(short.chars());
    if many.len() > few.len() && (same_letters || goes_on || initials) {
        fuller
    } else {
        name
    }
}

/// The version of the game that was unpacked into `folder`, if its name tells it.
pub(super) fn version(folder: &str) -> Option<&str> {
    taken_out(folder).1
}

/// The version of the game in `folder`, which lies in the folder `around`. The outer one is asked too if it is called like
/// the game: unpacking `SomeGame-1.0-pc` can put a folder `SomeGame` into it.
pub(super) fn version_from<'a>(folder: &'a str, around: &'a str) -> Option<&'a str> {
    version(folder).or_else(|| {
        let game = letters_and_digits(&title_in(folder, around));
        version(around).filter(|_| game == letters_and_digits(&title(around)))
    })
}

/// Whether a folder is called after a version and not after a game: `v1.0`, `2.0-pc`.
pub(super) fn is_only_a_version(folder: &str) -> bool {
    let mut words = folder.split([' ', '_', '-']).filter(|w| !w.is_empty());
    let mut has_a_version = false;
    words.all(|word| {
        let is_a_version = version_in(word) == Some(0) || is_a_mark(word);
        has_a_version |= version_in(word) == Some(0);
        is_a_version || is_a_system(word) || is_a_number(word)
    }) && has_a_version
}

/// `folder` up to its version or system, and the version by itself. What stands first is always part of the name, so the name
/// is never empty.
fn taken_out(folder: &str) -> (&str, Option<&str>) {
    let mut words = Vec::new();
    let mut at = 0;
    for word in folder.split([' ', '_', '-']) {
        words.push((at, word));
        at += word.len() + 1;
    }

    for (i, &(at, word)) in words.iter().enumerate() {
        let before = &folder[..at];
        let (name, version) = if let Some(begins) = version_in(word) {
            let (name, version) = folder[..at + word.len()].split_at(at + begins);
            (without_mark(name), Some(only_the_number(version)))
        } else if is_a_system(word)
            && before.ends_with(['_', '-'])
            && words[i..]
                .iter()
                .all(|(_, w)| is_a_system(w) || is_a_number(w))
        {
            (before, None)
        } else {
            continue;
        };
        let name = name.trim_end_matches(BREAKS);
        if !name.is_empty() {
            return (name, version);
        }
    }
    (folder, None)
}

/// `1.0` of `v1.0`, and of `(v1.0)`.
fn only_the_number(version: &str) -> &str {
    version
        .trim_start_matches(|c: char| !c.is_ascii_digit())
        .trim_end_matches([')', ']', '}', '.', ','])
}

fn is_a_system(word: &str) -> bool {
    SYSTEMS.contains(&word.to_ascii_lowercase().as_str())
}

fn is_a_number(word: &str) -> bool {
    word.bytes().all(|b| b.is_ascii_digit())
}

/// What is written in front of a version.
fn is_a_mark(word: &str) -> bool {
    ["v", "ver", "version"].contains(&word.to_ascii_lowercase().as_str())
}

/// Where the version begins in a word: `1.0` and `v20` are nothing else, in `Demo0.3` it is stuck to the name. A bracket
/// around it belongs to it.
fn version_in(word: &str) -> Option<usize> {
    if let Some(inside) = word.strip_prefix(['(', '[', '{']) {
        return version_in(inside).map(|_| 0);
    }
    let number = word.find(|c: char| c.is_ascii_digit())?;
    if is_a_mark(word[..number].trim_end_matches('.')) {
        return Some(0);
    }
    word.match_indices('.').find_map(|(dot, _)| {
        let digits = word[..dot]
            .bytes()
            .rev()
            .take_while(u8::is_ascii_digit)
            .count();
        let goes_on = word[dot + 1..].starts_with(|c: char| c.is_ascii_digit());
        (digits > 0 && goes_on).then_some(dot - digits)
    })
}

/// The text before a version, without the "v" that belongs to the number: `Some Game v 1.0`, `SomeGameV1.0`.
fn without_mark(name: &str) -> &str {
    let name = name.trim_end_matches(BREAKS);
    for mark in ["version", "Version", "ver", "Ver", "v"] {
        if let Some(rest) = name.strip_suffix(mark)
            && rest.ends_with(BREAKS)
        {
            return rest;
        }
    }
    match name.strip_suffix('V') {
        Some(rest) if rest.ends_with(char::is_lowercase) => rest,
        _ => name,
    }
}

/// `SomeGame2` as `Some Game 2`. A name that begins with a small letter is written the way its maker wants it.
fn taken_apart(word: &str) -> String {
    let letters: Vec<char> = word.chars().collect();
    if letters.first().is_none_or(|c| c.is_lowercase()) {
        return word.to_owned();
    }
    let mut out = String::with_capacity(word.len() + 4);
    for (i, &c) in letters.iter().enumerate() {
        let before = if i == 0 { ' ' } else { letters[i - 1] };
        let small_follows = letters.get(i + 1).is_some_and(|n| n.is_lowercase());
        let begins_a_word = if c.is_uppercase() {
            before.is_lowercase() || (before.is_alphanumeric() && small_follows)
        } else {
            c.is_ascii_digit() && before.is_lowercase()
        };
        if begins_a_word {
            out.push(' ');
        }
        out.push(c);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::{is_only_a_version, title, title_in, version, version_from};

    #[track_caller]
    fn check(cases: &[(&str, &str)]) {
        for (folder, name) in cases {
            assert_eq!(title(folder), *name, "{folder:?}");
        }
    }

    #[test]
    fn the_version_and_the_system_are_left_out() {
        check(&[
            ("SomeGame-1.0-pc", "Some Game"),
            ("SomeGame-0.9.2b-win", "Some Game"),
            ("SomeGame-pc", "Some Game"),
            ("SomeGame-version0.5-market", "Some Game"),
            ("Some_Game_v0.5", "Some Game"),
            ("Some_Game_v1.0_Windows", "Some Game"),
            ("Some Game v20", "Some Game"),
            ("Some Game v 1.0", "Some Game"),
            ("Some Game (v1.0) (PC)", "Some Game"),
            ("Some Game ver.1.02 [Some Maker]", "Some Game"),
            ("Some Game - 1.0", "Some Game"),
            ("Some Game (Demo1.0)", "Some Game"),
            ("Some Game [[1.0]]", "Some Game"),
            // Whatever stands behind the version tells about the version.
            ("SomeGame-1.0-pc-Patch2", "Some Game"),
            ("SomeGame-pc-2026-01-05", "Some Game"),
        ]);
    }

    #[test]
    fn a_version_can_be_stuck_to_the_name() {
        check(&[
            ("SomeGame0.3.1-0.3.1-pc", "Some Game"),
            ("SomeGameV1.0.2", "Some Game"),
            ("Some Game DemoV1.0", "Some Game Demo"),
            ("SomeGame.v.0.12-pc", "Some Game"),
            ("SomeGame2Demo0.3", "Some Game 2 Demo"),
        ]);
    }

    #[test]
    fn numbers_and_words_that_belong_to_the_name_stay() {
        check(&[
            ("Some Game", "Some Game"),
            ("Some Game 2", "Some Game 2"),
            ("Some_Game_2", "Some Game 2"),
            ("Some Game V 1.0", "Some Game V"),
            ("Some Game (Demo)", "Some Game (Demo)"),
            ("Kiev-1.0-pc", "Kiev"),
            ("2.0 Worlds-1.3-pc", "2.0 Worlds"),
            ("Some Game Vol.2-1.0-pc", "Some Game Vol.2"),
            ("Some Area51.Returns", "Some Area51.Returns"),
            ("Space 2077", "Space 2077"),
            ("Football-2024", "Football 2024"),
            ("Jumping-Man 3", "Jumping-Man 3"),
            ("Jumping-Man_3_v1.0", "Jumping-Man 3"),
            ("PC Building Game", "PC Building Game"),
            ("Build Your PC", "Build Your PC"),
            ("Some_Win_Story", "Some Win Story"),
            ("Vera", "Vera"),
        ]);
    }

    #[test]
    fn words_that_were_run_together_are_taken_apart() {
        check(&[
            ("SomeGoodGame", "Some Good Game"),
            ("AGoodDay", "A Good Day"),
            ("RPGQuest", "RPG Quest"),
            ("SomeGameIII", "Some Game III"),
            ("Chapter1Part2", "Chapter 1 Part 2"),
            ("Some-GoodGame", "Some Good Game"),
            ("3DMaze", "3D Maze"),
        ]);
    }

    #[test]
    fn a_name_that_has_its_own_word_breaks_is_not_taken_apart() {
        check(&[
            ("McFoo and CoBar", "McFoo and CoBar"),
            ("McFoo_Quest", "McFoo Quest"),
            // Written the way its maker wants it.
            ("iFooBar", "iFooBar"),
            ("somegame", "somegame"),
            ("SOMEGAME", "SOMEGAME"),
        ]);
    }

    #[test]
    fn a_name_is_never_empty() {
        for folder in ["1.0", "v2", "pc", "1.0-pc", "-", "_", "-99", "(1.0)", "..."] {
            assert!(!title(folder).trim().is_empty(), "{folder:?}");
        }
    }

    #[test]
    fn the_folder_around_gives_the_name_if_it_says_the_same_in_more_words() {
        for (folder, around, name) in [
            // The same letters, taken apart by a person.
            ("Somegoodgame-1.0-pc", "Some Good Game", "Some Good Game"),
            // Goes on where the inner one stops.
            (
                "Some Game",
                "Some Game Second Edition",
                "Some Game Second Edition",
            ),
            // Initials nobody would search for.
            ("SGG-0.5-pc", "Some Good Game", "Some Good Game"),
            // The other way round it does not.
            ("Some Good Game-1.0-pc", "Some Goodgame", "Some Good Game"),
            // Unpacking often makes two folders of one name.
            ("SomeGame-1.0-pc", "SomeGame-1.0-pc", "Some Game"),
            // A group is called something else, even if it sounds like the game.
            ("SomeGame-1.0-pc", "Puzzle games", "Some Game"),
            ("Space", "Space games", "Space"),
            ("Some Game", "Some Games and more", "Some Game"),
            ("Sgg", "Some Good Games", "Sgg"),
            ("S", "Stories", "S"),
        ] {
            assert_eq!(title_in(folder, around), name, "{folder:?} in {around:?}");
        }
    }

    #[test]
    fn a_version_alone_names_no_game() {
        for folder in [
            "v1.0",
            "1.0",
            "V2",
            "[1.0]",
            "2.0-pc",
            "version 0.5",
            "v1.0_win64",
            "2026-01-05 v1.0",
        ] {
            assert!(is_only_a_version(folder), "{folder:?}");
        }
        for folder in [
            "2048",
            "Some Game",
            "SomeGame-1.0-pc",
            "pc",
            "V",
            "Part 2",
            "",
        ] {
            assert!(!is_only_a_version(folder), "{folder:?}");
        }
    }

    #[test]
    fn the_name_of_a_folder_tells_the_version() {
        for (folder, is) in [
            ("SomeGame-1.0-pc", Some("1.0")),
            ("SomeGame-0.9.2b-win", Some("0.9.2b")),
            ("SomeGame-version0.5-market", Some("0.5")),
            ("Some_Game_v1.0_Windows", Some("1.0")),
            ("Some Game v20", Some("20")),
            ("Some Game v 1.0", Some("1.0")),
            ("Some Game (v1.0) (PC)", Some("1.0")),
            ("Some Game ver.1.02 [Some Maker]", Some("1.02")),
            ("Some Game [[1.0]]", Some("1.0")),
            ("Some Game (Demo1.0)", Some("1.0")),
            ("SomeGame0.3.1-0.3.1-pc", Some("0.3.1")),
            ("SomeGameV1.0.2", Some("1.0.2")),
            ("SomeGame.v.0.12-pc", Some("0.12")),
            // The same words that stay in the name are no version.
            ("2.0 Worlds-1.3-pc", Some("1.3")),
            ("2.0 Worlds", None),
            ("Some Game 2", None),
            ("Space 2077", None),
            ("Some Area51.Returns", None),
            ("SomeGame-pc-2026-01-05", None),
            ("Some Game", None),
            ("1.0", None),
            ("", None),
        ] {
            assert_eq!(version(folder), is, "{folder:?}");
        }
    }

    #[test]
    fn the_folder_around_tells_the_version_if_it_is_called_like_the_game() {
        for (folder, around, is) in [
            ("SomeGame", "SomeGame-1.0-pc", Some("1.0")),
            ("Some Game", "Some Game Second Edition v1.1", Some("1.1")),
            ("SGG", "Some Good Game 0.5", Some("0.5")),
            // Its own name counts more.
            ("SomeGame-1.0-pc", "Some Game 0.9", Some("1.0")),
            // A group of games has a version of its own.
            ("SomeGame", "Puzzle games v2", None),
            ("SomeGame", "Some Game", None),
        ] {
            assert_eq!(version_from(folder, around), is, "{folder:?} in {around:?}");
        }
    }

    #[test]
    fn letters_of_every_script_are_kept() {
        check(&[
            ("ゲーム_v1.0", "ゲーム"),
            ("Über_Spiel-1.0", "Über Spiel"),
            ("ЕщёИгра-0.2-pc", "Ещё Игра"),
        ]);
    }
}
