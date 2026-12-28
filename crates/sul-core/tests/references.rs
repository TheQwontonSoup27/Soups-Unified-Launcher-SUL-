//! `REFERENCES.md` in the repository the owner's projects share is the one list of links and named sources (D-199). These
//! tests keep it complete for this repository, which keeps no copy.
//!
//! They read the repository's Markdown documents as text. A document that carries a web address which the list does not
//! contain fails the test, so whoever writes the link has to say what it is and whether anyone opened it. They do not
//! check that an address still works (nothing here reaches the network), and they cannot see a link that was never written
//! down. The list is read from a clone of the shared repository beside this one; without it the tests that need it are
//! skipped and say so.

use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};

/// The repository that holds the shared list.
const SHARED_REPOSITORY: &str = "AI-Information-Handoff-Repository";

/// The links the owner sent (eight on 2026-11-05, ten on 2026-11-09, one on 2026-11-24). Each must stay in the list with
/// its status and a plain description of what it is and does.
const OWNER_LINKS: [&str; 19] = [
    "https://github.com/morluto/rea",
    "https://github.com/Zagitta/gpu-unlock",
    "https://github.com/Raphire/Win11Debloat",
    "https://github.com/Gathin23/cleanyourtv",
    "https://github.com/yuliskov/SmartTube",
    "https://github.com/yuliskov/SmartTube/releases",
    "https://github.com/ReVanced/revanced-manager",
    "https://github.com/pi-hole/pi-hole",
    "https://github.com/yt-dlp/yt-dlp",
    "https://github.com/ollama/ollama",
    "https://github.com/immich-app/immich",
    "https://github.com/openai/whisper",
    "https://github.com/plausible/analytics",
    "https://github.com/appflowy-io/appflowy",
    "https://github.com/penpot/penpot",
    "https://github.com/n8n-io",
    "https://github.com/calendly",
    "https://gist.github.com/aamiaa/204cd9d42013ded9faf646fae7f89fbb",
    "https://nosignups.net",
];

/// Addresses that are made-up examples or local development addresses. They are described in section 8 of the list and
/// are not links to follow.
const NOT_REFERENCES: [&str; 6] = [
    "https://discord.com/api/webhooks",
    "https://relay.example",
    "https://example.com",
    "https://github.com/owner/repo",
    "http://localhost",
    "http://tauri.localhost",
];

fn repo() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join("..")
}

/// The shared list, from a clone beside this repository. The folder name is matched without case: some clones are lowercase.
fn shared_list() -> Option<String> {
    let clone = fs::read_dir(repo().join(".."))
        .ok()?
        .flatten()
        .find(|entry| {
            entry
                .file_name()
                .to_string_lossy()
                .eq_ignore_ascii_case(SHARED_REPOSITORY)
        })?;
    fs::read_to_string(clone.path().join("REFERENCES.md")).ok()
}

/// The shared list for `test`, or a visible note that the test did not run. The note is written straight to standard
/// error because the test harness hides what a passing test prints with `eprintln!`.
fn references(test: &str) -> Option<String> {
    let list = shared_list();
    if list.is_none() {
        let _ = writeln!(
            std::io::stderr(),
            "SKIPPED {test}: clone {SHARED_REPOSITORY} beside this repository to run it"
        );
    }
    list
}

fn markdown_files(dir: &Path, out: &mut Vec<PathBuf>) {
    for entry in fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            markdown_files(&path, out);
        } else if path.extension().is_some_and(|e| e == "md") {
            out.push(path);
        }
    }
}

/// The documents that are written by hand: the root documents and everything under `docs/`.
fn documents() -> Vec<PathBuf> {
    let root = repo();
    // The V5.1 build's PROJECT_SPEC.md, PROJECT_STATUS.md and ROADMAP.md are gone from the working tree (they are in git
    // history at commit 131ca0c). The new spec files (SUL-*.md) carry their own reference chapter and are not scanned here.
    let mut files: Vec<PathBuf> = ["README.md", "CLAUDE.md"]
        .iter()
        .map(|f| root.join(f))
        .collect();
    markdown_files(&root.join("docs"), &mut files);
    files
}

/// Every web address in `text`, without the punctuation that ends a sentence or closes a link.
fn addresses(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    for token in text.split(|c: char| c.is_whitespace() || "()<>\"'`[]|".contains(c)) {
        for scheme in ["https://", "http://"] {
            if let Some(start) = token.find(scheme) {
                let address = token[start..].trim_end_matches(['.', ',', ';', ':', '*', '!', '?']);
                if address.len() > scheme.len() {
                    out.push(address.to_owned());
                }
                break;
            }
        }
    }
    out
}

fn is_example(address: &str) -> bool {
    NOT_REFERENCES
        .iter()
        .any(|prefix| address.starts_with(prefix))
}

#[test]
fn the_scan_finds_addresses_and_trims_what_is_not_part_of_them() {
    let text = "See https://rustup.rs. Also [x](https://github.com/a/b/releases), <http://localhost:5173/> and \"https://discord.com/api/webhooks/1/x\"; **https://a.example/p**: end";
    assert_eq!(
        addresses(text),
        [
            "https://rustup.rs",
            "https://github.com/a/b/releases",
            "http://localhost:5173/",
            "https://discord.com/api/webhooks/1/x",
            "https://a.example/p"
        ]
    );
    assert!(
        is_example("http://localhost:5173/") && is_example("https://discord.com/api/webhooks/1/x")
    );
    assert!(!is_example("https://github.com/morluto/rea") && !is_example("https://rustup.rs"));
    assert!(addresses("no links here, only https:// and http://").is_empty());
}

#[test]
fn the_scan_reaches_the_documents_it_is_meant_to() {
    let files = documents();
    let names: Vec<String> = files
        .iter()
        .map(|p| p.file_name().unwrap().to_string_lossy().into_owned())
        .collect();
    for expected in [
        "README.md",
        "CLAUDE.md",
        "steamcmd-acquisition-2026-11-03.md",
        "audio-modding-2026-11-01.md",
        "discord.md",
        "SETUP-WINDOWS.md",
    ] {
        assert!(
            names.iter().any(|n| n == expected),
            "{expected} is not scanned: {names:?}"
        );
    }
    let found: usize = files
        .iter()
        .filter(|p| !p.ends_with("references.md"))
        .map(|p| {
            addresses(&fs::read_to_string(p).unwrap())
                .into_iter()
                .filter(|a| !is_example(a))
                .count()
        })
        .sum();
    assert!(
        found >= 6,
        "only {found} addresses found in the documents; the scan is probably reading the wrong place"
    );
}

#[test]
fn every_web_address_in_the_documents_is_in_the_list() {
    let Some(list) = references("every_web_address_in_the_documents_is_in_the_list") else {
        return;
    };
    let mut missing = Vec::new();
    for file in documents() {
        if file.ends_with("references.md") {
            continue;
        }
        let text = fs::read_to_string(&file).unwrap();
        for address in addresses(&text) {
            if !is_example(&address) && !list.contains(&address) {
                missing.push(format!(
                    "{} (in {})",
                    address,
                    file.strip_prefix(repo()).unwrap().display()
                ));
            }
        }
    }
    assert!(
        missing.is_empty(),
        "add these to REFERENCES.md in the shared repository with their status:\n{}",
        missing.join("\n")
    );
}

#[test]
fn the_owner_links_are_listed_with_a_status_and_none_is_called_investigated() {
    let Some(list) = references("the_owner_links_are_listed_with_a_status") else {
        return;
    };
    for link in OWNER_LINKS {
        let line = list
            .lines()
            .find(|l| l.contains(link))
            .unwrap_or_else(|| panic!("{link} is missing from the shared list"));
        assert!(
            line.contains("Not investigated") || line.contains("Front page only"),
            "{link} needs its status on its row: {line}"
        );
        assert!(
            !line.contains("Supported and tested"),
            "{link} must not be claimed as tested: {line}"
        );
    }
}

#[test]
fn every_owner_link_row_has_a_plain_description_of_what_it_is_and_does() {
    let Some(list) = references("every_owner_link_row_has_a_plain_description") else {
        return;
    };
    for link in OWNER_LINKS {
        let line = list
            .lines()
            .find(|l| l.starts_with('|') && l.contains(link))
            .unwrap_or_else(|| panic!("{link} has no table row in the shared list"));
        // | Link | tagline | What it is and does | Could be used for | Licence | Status | Notes for SUL |
        let cells: Vec<&str> = line.split('|').map(str::trim).collect();
        assert_eq!(
            cells.len(),
            9,
            "{link}: the row must have the seven columns of its table: {line}"
        );
        assert!(
            cells[3].chars().count() >= 60,
            "{link} needs a plain description of what it is and does (column 3): {line}"
        );
    }
}

#[test]
fn the_list_says_what_its_status_words_mean_and_that_no_code_is_copied() {
    let Some(list) = references("the_list_says_what_its_status_words_mean") else {
        return;
    };
    for needle in [
        "Status words",
        "Not investigated",
        "Listed, not read",
        "no code is copied",
        "undecided",
    ] {
        assert!(
            list.contains(needle),
            "the shared list lost its explanation: {needle}"
        );
    }
}

#[test]
fn this_repository_keeps_no_second_copy_of_the_list() {
    let pointer = fs::read_to_string(repo().join("docs").join("references.md"))
        .expect("docs/references.md points to the shared list");
    assert!(
        pointer.contains(SHARED_REPOSITORY),
        "docs/references.md must name the shared repository (D-199)"
    );
    assert!(
        addresses(&pointer).len() <= 1 && !pointer.lines().any(|l| l.starts_with('|')),
        "docs/references.md is only a pointer (D-199): add links to REFERENCES.md in the shared repository"
    );
}
