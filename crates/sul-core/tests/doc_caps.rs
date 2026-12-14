//! The reading files for a model with a small context window keep to their size caps, and the start-up cards stay in
//! order.
//!
//! A model that has only about 15,000 tokens for the whole conversation (decision D-186, `docs/boot/00-START-HERE.md`)
//! cannot read a file that has grown past its cap, and a card that is not in the table of card 00 or has no "Next card:"
//! line is a card that gets skipped. These tests read the files as text and count characters. They do not measure tokens
//! (that depends on the model's own tokenizer) and they do not judge whether a file is well written.
//!
//! Every check is a pure function over `(path, text)` pairs, so the tests below can feed it made-up files and prove that
//! it really reports a file that is too long, a card without a next-card line, a card missing from the table and a reused
//! session number. One more test runs the same function over the real repository.

use std::fs;
use std::path::{Path, PathBuf};

/// A file the checks have read: its path from the repository root with `/` separators, and its text.
type File = (String, String);

fn repo() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join("..")
}

/// The size cap in characters for a file, and what to do when it is over. `None` means the file is not one of the
/// reading files and has no cap. Paths use `/`.
fn cap_for(path: &str) -> Option<(usize, &'static str)> {
    let name = path.rsplit('/').next().unwrap_or(path);
    let in_dir = |dir: &str| {
        path.strip_prefix(dir)
            .is_some_and(|rest| !rest.contains('/'))
    };
    match path {
        "docs/SESSION_STATE.md" => Some((
            5_000,
            "move its oldest block, word for word, into docs/session-log/ (the rule is in docs/session-log/README.md)",
        )),
        "docs/boot/CORE.md" => Some((
            3_000,
            "tighten the wording; a rule may move to a card only if CORE.md keeps a one-line pointer",
        )),
        "docs/handoff/BATON.md" => Some((
            2_000,
            "rewrite it shorter: only who holds the repo, the last session, the next step, what is unverified and the gotchas",
        )),
        "docs/handoff/TASKS.md" => Some((
            4_000,
            "drop the oldest Done line (its card stays in docs/handoff/tasks/)",
        )),
        "docs/handoff/REVIEW.md" => Some((
            2_500,
            "keep only the last reviewed commit, the open FIX cards and the latest review file",
        )),
        _ if in_dir("docs/boot/") && name.ends_with(".md") => Some((
            4_000,
            "split the card in two and add the new card to the table in docs/boot/00-START-HERE.md",
        )),
        _ if in_dir("docs/handoff/tasks/") && name.ends_with(".md") => Some((
            2_500,
            "cut the task into two cards, each small enough for a model with a small context",
        )),
        _ if in_dir("docs/handoff/sessions/") && name.ends_with(".md") => Some((
            2_500,
            "write a shorter journal: what was done, the exact commands and results, what was not finished, the next step",
        )),
        _ if in_dir("docs/handoff/reviews/") && name.ends_with(".md") => {
            Some((3_500, "split the review: one file per group of commits"))
        }
        _ if in_dir("docs/session-log/") && name.ends_with(".md") => Some((
            7_500,
            "split the file at a paragraph boundary, word for word, and update docs/session-log/README.md",
        )),
        _ => None,
    }
}

/// Characters in `text`, counting a Windows line ending (CRLF) as one, because the repository may be checked out with
/// either line ending and a cap should not depend on that.
fn char_count(text: &str) -> usize {
    text.replace("\r\n", "\n").chars().count()
}

/// Whether `token` looks like a card id: two digits, optionally followed by `a` or `b` (`01`, `10a`, `13b`).
fn is_card_id(token: &str) -> bool {
    let bytes = token.as_bytes();
    match bytes.len() {
        2 => bytes.iter().all(u8::is_ascii_digit),
        3 => bytes[..2].iter().all(u8::is_ascii_digit) && matches!(bytes[2], b'a' | b'b'),
        _ => false,
    }
}

/// The first card id named on the card's "Next card:" line, or `None` when the card has no such line.
fn next_card_id(text: &str) -> Option<String> {
    let line = text
        .lines()
        .find(|l| l.trim_start().starts_with("Next card:"))?;
    line.split_whitespace()
        .skip(2)
        .map(|t| t.trim_matches(|c: char| !c.is_ascii_alphanumeric()))
        .find(|t| is_card_id(t))
        .map(str::to_owned)
}

/// The file names in the table of card 00 (`| [01](01-the-project.md) | ... |`).
fn table_files(card_zero: &str) -> Vec<String> {
    card_zero
        .lines()
        .filter(|l| l.starts_with("| ["))
        .filter_map(|l| {
            let start = l.find("](")? + 2;
            let end = l[start..].find(')')? + start;
            Some(l[start..end].to_owned())
        })
        .collect()
}

/// The four-digit session number at the start of a journal's file name, if the name has the form
/// `NNNN-model-YYYY-MM-DD.md`.
fn journal_number(name: &str) -> Option<&str> {
    let stem = name.strip_suffix(".md")?;
    let number = stem.get(..4)?;
    let date = stem.get(stem.len().checked_sub(10)?..)?;
    let shaped = |s: &str, dashes: [usize; 2]| {
        s.len() == 10
            && s.bytes().enumerate().all(|(i, b)| {
                if dashes.contains(&i) {
                    b == b'-'
                } else {
                    b.is_ascii_digit()
                }
            })
    };
    let middle = stem.get(4..stem.len() - 10)?;
    (number.bytes().all(|b| b.is_ascii_digit())
        && middle.starts_with('-')
        && middle.ends_with('-')
        && middle.len() > 2
        && shaped(date, [4, 7]))
    .then_some(number)
}

/// The file name of a start-up card (a Markdown file directly under `docs/boot/`), or `None` for any other path.
fn boot(path: &str) -> Option<&str> {
    path.strip_prefix("docs/boot/")
        .filter(|name| !name.contains('/') && name.ends_with(".md"))
}

/// Every problem found in `files`, in plain words. An empty list means the files pass.
fn problems(files: &[File]) -> Vec<String> {
    let mut found = Vec::new();

    for (path, text) in files {
        if let Some((cap, advice)) = cap_for(path) {
            let count = char_count(text);
            if count > cap {
                found.push(format!(
                    "{path} has {count} characters; the cap is {cap}. Fix: {advice}."
                ));
            }
        }
    }

    // The start-up cards: each has a next-card line that names a card that exists.
    let cards: Vec<&File> = files
        .iter()
        .filter(|(p, _)| boot(p).is_some_and(|n| n != "CORE.md"))
        .collect();
    let card_exists = |id: &str| {
        cards
            .iter()
            .any(|(p, _)| boot(p).is_some_and(|n| n.starts_with(&format!("{id}-"))))
    };
    for (path, text) in &cards {
        match next_card_id(text) {
            None => found.push(format!(
                "{path} has no \"Next card:\" line that names a card (end the card with one, as the others do)."
            )),
            Some(id) if !card_exists(&id) => found.push(format!(
                "{path} says the next card is {id}, but no file docs/boot/{id}-....md exists."
            )),
            Some(_) => {}
        }
    }

    // Card 00 lists every card, and only cards that exist.
    if let Some((_, zero)) = cards
        .iter()
        .find(|(p, _)| boot(p).is_some_and(|n| n.starts_with("00-")))
    {
        let listed = table_files(zero);
        for (path, _) in &cards {
            let name = boot(path).unwrap_or_default();
            if !name.starts_with("00-") && !listed.iter().any(|l| l == name) {
                found.push(format!(
                    "{path} is not in the table of docs/boot/00-START-HERE.md (add a row for it)."
                ));
            }
        }
        for name in &listed {
            if !cards.iter().any(|(p, _)| boot(p) == Some(name.as_str())) {
                found.push(format!(
                    "the table of docs/boot/00-START-HERE.md lists {name}, but that file does not exist."
                ));
            }
        }
    } else {
        found.push("docs/boot/00-START-HERE.md is missing.".to_owned());
    }

    // Session journals: named NNNN-model-date.md, and two journals never share a number.
    let mut numbers: Vec<(&str, &str)> = Vec::new();
    for (path, _) in files {
        let Some(name) = path.strip_prefix("docs/handoff/sessions/") else {
            continue;
        };
        if name.contains('/') || !name.ends_with(".md") {
            continue;
        }
        match journal_number(name) {
            Some(number) => numbers.push((number, path)),
            None => found.push(format!(
                "{path} is not named like a session journal (NNNN-model-YYYY-MM-DD.md)."
            )),
        }
    }
    numbers.sort_unstable();
    for pair in numbers.windows(2) {
        if pair[0].0 == pair[1].0 {
            found.push(format!(
                "{} and {} use the same session number {}; the next session takes the next free number.",
                pair[0].1, pair[1].1, pair[0].0
            ));
        }
    }

    found
}

/// The Markdown files the checks look at, read from disk, with `/` separators in the paths.
fn repository_files() -> Vec<File> {
    fn walk(root: &Path, dir: &Path, out: &mut Vec<File>) {
        let Ok(entries) = fs::read_dir(dir) else {
            return;
        };
        for entry in entries {
            let path = entry.expect("a directory entry").path();
            if path.is_dir() {
                walk(root, &path, out);
            } else if path.extension().is_some_and(|e| e == "md") {
                let rel = path
                    .strip_prefix(root)
                    .expect("inside the repository")
                    .to_string_lossy()
                    .replace('\\', "/");
                let text = fs::read_to_string(&path).expect("a Markdown file is UTF-8 text");
                out.push((rel, text));
            }
        }
    }
    let root = repo();
    let mut files = Vec::new();
    for dir in ["docs/boot", "docs/handoff", "docs/session-log"] {
        walk(&root, &root.join(dir), &mut files);
    }
    let front = root.join("docs").join("SESSION_STATE.md");
    files.push((
        "docs/SESSION_STATE.md".to_owned(),
        fs::read_to_string(front).expect("docs/SESSION_STATE.md exists"),
    ));
    files
}

fn file(path: &str, text: &str) -> File {
    (path.to_owned(), text.to_owned())
}

/// A small, correct set of files: card 00 with a table, one card, `CORE.md`, a baton and one journal.
fn good_files() -> Vec<File> {
    vec![
        file(
            "docs/boot/00-START-HERE.md",
            "# Start\n\n| Card | What | Chars |\n|---|---|---:|\n| [01](01-the-project.md) | x | 9 |\n\nNext card: 01.\n",
        ),
        file(
            "docs/boot/01-the-project.md",
            "# One\n\nNext card: back to card 00.\n",
        ),
        file("docs/boot/CORE.md", "# Core\n"),
        file("docs/handoff/BATON.md", "# Baton\n"),
        file(
            "docs/handoff/sessions/0001-claude-2026-12-13.md",
            "# Session 0001\n",
        ),
    ]
}

#[test]
fn the_repository_keeps_to_its_caps_and_its_card_order() {
    let files = repository_files();
    // A wrong folder name must not quietly switch the guard off: these files have to have been read.
    for expected in [
        "docs/SESSION_STATE.md",
        "docs/boot/CORE.md",
        "docs/boot/00-START-HERE.md",
        "docs/handoff/BATON.md",
        "docs/handoff/TASKS.md",
        "docs/handoff/REVIEW.md",
    ] {
        assert!(
            files.iter().any(|(p, _)| p == expected),
            "the size check did not find {expected}; was a reading file moved or renamed?"
        );
    }
    assert!(
        files
            .iter()
            .any(|(p, _)| p.starts_with("docs/session-log/")),
        "the size check found no file in docs/session-log/"
    );
    assert!(
        files
            .iter()
            .any(|(p, _)| p.starts_with("docs/handoff/sessions/")),
        "the size check found no session journal in docs/handoff/sessions/"
    );
    let found = problems(&files);
    assert!(
        found.is_empty(),
        "the reading files for a small-context model are out of shape (decision D-186):\n- {}",
        found.join("\n- ")
    );
}

#[test]
fn a_small_correct_set_of_files_passes() {
    assert_eq!(problems(&good_files()), Vec::<String>::new());
}

#[test]
fn a_file_over_its_cap_is_reported_with_what_to_do() {
    for (path, cap) in [
        ("docs/boot/01-the-project.md", 4_000),
        ("docs/boot/CORE.md", 3_000),
        ("docs/handoff/BATON.md", 2_000),
        ("docs/SESSION_STATE.md", 5_000),
        ("docs/handoff/sessions/0001-claude-2026-12-13.md", 2_500),
    ] {
        let mut files = good_files();
        files.retain(|(p, _)| p != path);
        // Keep the card's next-card line so only the length is wrong.
        let body = format!("Next card: 01.\n{}", "x".repeat(cap));
        files.push(file(path, &body));
        let found = problems(&files);
        assert!(
            found
                .iter()
                .any(|p| p.starts_with(path) && p.contains("the cap is") && p.contains("Fix:")),
            "{path} one character over its cap was not reported: {found:?}"
        );
    }
}

#[test]
fn a_file_exactly_at_its_cap_passes() {
    let mut files = good_files();
    files.retain(|(p, _)| p != "docs/handoff/BATON.md");
    files.push(file("docs/handoff/BATON.md", &"x".repeat(2_000)));
    assert_eq!(problems(&files), Vec::<String>::new());
}

#[test]
fn a_windows_line_ending_does_not_count_as_two_characters() {
    assert_eq!(char_count("ab\r\ncd\r\n"), 6);
    assert_eq!(char_count("ab\ncd\n"), 6);
    let mut files = good_files();
    files.retain(|(p, _)| p != "docs/handoff/BATON.md");
    let line = "x".repeat(99);
    let lf = format!("{line}\n").repeat(20); // 2,000 characters with LF
    files.push(file("docs/handoff/BATON.md", &lf.replace('\n', "\r\n")));
    assert_eq!(problems(&files), Vec::<String>::new());
}

#[test]
fn characters_are_counted_not_bytes() {
    // 1,500 two-byte characters are 3,000 bytes but 1,500 characters, under the 2,000 cap.
    let mut files = good_files();
    files.retain(|(p, _)| p != "docs/handoff/BATON.md");
    files.push(file("docs/handoff/BATON.md", &"\u{00e9}".repeat(1_500)));
    assert_eq!(problems(&files), Vec::<String>::new());
}

#[test]
fn a_card_without_a_next_card_line_is_reported() {
    let mut files = good_files();
    files.retain(|(p, _)| p != "docs/boot/01-the-project.md");
    files.push(file("docs/boot/01-the-project.md", "# One\n\nNo ending.\n"));
    let found = problems(&files);
    assert!(
        found
            .iter()
            .any(|p| p.starts_with("docs/boot/01-the-project.md") && p.contains("Next card:")),
        "{found:?}"
    );
}

#[test]
fn a_next_card_line_that_points_nowhere_is_reported() {
    let mut files = good_files();
    files.retain(|(p, _)| p != "docs/boot/01-the-project.md");
    files.push(file(
        "docs/boot/01-the-project.md",
        "# One\n\nNext card: 07.\n",
    ));
    let found = problems(&files);
    assert!(
        found
            .iter()
            .any(|p| p.contains("next card is 07") && p.contains("no file")),
        "{found:?}"
    );
}

#[test]
fn a_card_missing_from_the_table_of_card_zero_is_reported() {
    let mut files = good_files();
    files.push(file(
        "docs/boot/02-owner-constraints.md",
        "# Two\n\nNext card: 01.\n",
    ));
    let found = problems(&files);
    assert!(
        found
            .iter()
            .any(|p| p.starts_with("docs/boot/02-owner-constraints.md")
                && p.contains("not in the table")),
        "{found:?}"
    );
}

#[test]
fn a_table_row_for_a_card_that_does_not_exist_is_reported() {
    let mut files = good_files();
    files.retain(|(p, _)| p != "docs/boot/00-START-HERE.md");
    files.push(file(
        "docs/boot/00-START-HERE.md",
        "# Start\n\n| [01](01-the-project.md) | x | 9 |\n| [05](05-gone.md) | y | 9 |\n\nNext card: 01.\n",
    ));
    let found = problems(&files);
    assert!(
        found
            .iter()
            .any(|p| p.contains("05-gone.md") && p.contains("does not exist")),
        "{found:?}"
    );
}

#[test]
fn a_missing_card_zero_is_reported() {
    let files = vec![file(
        "docs/boot/01-the-project.md",
        "# One\n\nNext card: 01.\n",
    )];
    let found = problems(&files);
    assert!(
        found
            .iter()
            .any(|p| p.contains("00-START-HERE.md is missing")),
        "{found:?}"
    );
}

#[test]
fn two_journals_with_the_same_session_number_are_reported() {
    let mut files = good_files();
    files.push(file(
        "docs/handoff/sessions/0001-flint-2026-12-14.md",
        "# Session\n",
    ));
    let found = problems(&files);
    assert!(
        found.iter().any(|p| p.contains("same session number 0001")),
        "{found:?}"
    );
}

#[test]
fn a_journal_that_is_not_named_like_one_is_reported() {
    let mut files = good_files();
    files.push(file("docs/handoff/sessions/notes.md", "# Notes\n"));
    files.push(file(
        "docs/handoff/sessions/0002-flint-14-12-2026.md",
        "# Bad date\n",
    ));
    let found = problems(&files);
    assert!(
        found
            .iter()
            .any(|p| p.starts_with("docs/handoff/sessions/notes.md")),
        "{found:?}"
    );
    assert!(
        found
            .iter()
            .any(|p| p.starts_with("docs/handoff/sessions/0002-flint-14-12-2026.md")),
        "{found:?}"
    );
}

#[test]
fn card_ids_and_journal_names_are_read_exactly() {
    assert!(is_card_id("01") && is_card_id("10a") && is_card_id("13b"));
    assert!(!is_card_id("1") && !is_card_id("10c") && !is_card_id("100") && !is_card_id("ab"));
    assert_eq!(
        next_card_id("x\nNext card: 13b (Claude's part) or back to card 00.\n").as_deref(),
        Some("13b")
    );
    assert_eq!(
        next_card_id("Next card: back to card 00.").as_deref(),
        Some("00")
    );
    assert_eq!(next_card_id("no ending"), None);
    assert_eq!(journal_number("0007-flint-1.1-2026-12-14.md"), Some("0007"));
    assert_eq!(journal_number("0007-2026-12-14.md"), None);
    assert_eq!(journal_number("7-flint-2026-12-14.md"), None);
    assert_eq!(journal_number("0007-flint-2026-12-14.txt"), None);
}

#[test]
fn only_the_reading_files_have_caps() {
    assert_eq!(
        cap_for("docs/boot/04-state-now.md").map(|c| c.0),
        Some(4_000)
    );
    assert_eq!(cap_for("docs/boot/CORE.md").map(|c| c.0), Some(3_000));
    assert_eq!(
        cap_for("docs/handoff/tasks/TEMPLATE.md").map(|c| c.0),
        Some(2_500)
    );
    assert_eq!(
        cap_for("docs/session-log/05-known-gaps-p1.md").map(|c| c.0),
        Some(7_500)
    );
    assert_eq!(cap_for("docs/references.md"), None);
    assert_eq!(cap_for("docs/decisions/0030-x.md"), None);
    assert_eq!(cap_for("SUL-DECISIONS.md"), None);
    assert_eq!(cap_for("docs/boot/sub/deeper.md"), None);
}
