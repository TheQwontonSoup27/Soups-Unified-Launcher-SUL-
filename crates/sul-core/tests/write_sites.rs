//! Tripwires for the Security & Trust page's claims about what SUL's own code writes and keeps.
//!
//! These read SUL's own Rust source as text (the part before each file's test code). They are an inventory that fails
//! when something new appears, so a person has to look at it and update the claim. They do not prove what the code does
//! at run time, and they cannot see inside other crates, the Rust standard library, Windows, or the WebView2 runtime.
//!
//! 1. Every place that creates, changes, moves or deletes a file is listed, with the file it is in. A new one fails the
//!    test until it is added here, which is where a reviewer is asked to decide whether it is safe.
//! 2. No field or JSON key in SUL's source is named like a secret, except the one type built to hold a webhook address.
//! 3. That type cannot be written to a file by accident: it does not derive `Serialize` or `Deserialize`.
//! 4. SUL goes online in one file, to the few places that the page names, and keeps its one key in Windows' own store for
//!    passwords in one other file (D-227). Both ask Windows itself, so no crate for either is declared. Whoever changes any of
//!    that must update the page's wording in the same change.
//! 5. The `test-support` feature of `sul-builds` and of `sul-net` (shared test fixtures) is only ever switched on from a
//!    `[dev-dependencies]` table, so no shipped package carries it.

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

fn repo() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join("..")
}

fn rust_files(dir: &Path, out: &mut Vec<PathBuf>) {
    for entry in fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            rust_files(&path, out);
        } else if path.extension().is_some_and(|e| e == "rs") {
            out.push(path);
        }
    }
}

/// The crates whose source the scan reads, lowest layer first. A crate that is not listed here is not scanned, so a new
/// one must be added (the next test names a file from each to prove it is covered).
const SCANNED_CRATES: &[&str] = &[
    "sul-core",
    "sul-trust",
    "sul-quarantine",
    "sul-stats",
    "sul-launcher",
    "sul-builds",
    "sul-mod",
    "sul-app",
    "sul-net",
];

/// Every production source file in the app: `src` of each crate in [`SCANNED_CRATES`] and `src-tauri/src`, as (path under the repo, text).
fn sources() -> Vec<(String, String)> {
    let root = repo();
    let mut files = Vec::new();
    for krate in SCANNED_CRATES {
        rust_files(&root.join("crates").join(krate).join("src"), &mut files);
    }
    rust_files(&root.join("src-tauri").join("src"), &mut files);
    files.sort();
    files
        .into_iter()
        .map(|p| {
            let name = p
                .strip_prefix(&root)
                .unwrap()
                .to_string_lossy()
                .replace('\\', "/");
            (name, fs::read_to_string(&p).unwrap().replace("\r\n", "\n"))
        })
        .collect()
}

/// The text before the file's test code, with `//` comments removed. A file with no test code is all production.
///
/// Test code starts at the first `#[cfg(test)]` or `#[cfg(all(test, ...))]` at the start of a line. Anything after that
/// point that is not a test module, an attribute, a closing brace or the one test helper is a mistake in this
/// convention (production code hiding in the test section), and fails here so it cannot escape the scan.
fn production(name: &str, text: &str) -> String {
    let lines: Vec<&str> = text.lines().collect();
    let cut = lines
        .iter()
        .position(|l| {
            l.starts_with("#[cfg(test)]")
                || l.starts_with("#[cfg(all(test")
                // Shared test fixtures that other crates' tests use (`sul-builds`' `testkit` and `roots::fake`).
                || l.starts_with("#[cfg(any(test, feature = \"test-support\"))]")
        })
        .unwrap_or(lines.len());
    for (i, line) in lines.iter().enumerate().skip(cut) {
        let ok = line.is_empty()
            || line.starts_with(' ')
            || line.starts_with('\t')
            || line.starts_with("#[")
            || line.starts_with("mod ")
            || line.starts_with("pub(crate) mod ")
            || line.starts_with("pub(crate) use ")
            || line.starts_with("pub mod ")
            || line.starts_with("pub use ")
            || line.starts_with("use ")
            || line.starts_with('}')
            || line.starts_with("//")
            || line.starts_with("pub(crate) fn make_junction");
        assert!(
            ok,
            "{name}:{}: production code after the test section starts, so the scan would skip it: {line}",
            i + 1
        );
    }
    lines[..cut]
        .iter()
        .map(|l| match l.find("//") {
            Some(i) if i == 0 || l[..i].ends_with(' ') => &l[..i],
            _ => l,
        })
        .collect::<Vec<_>>()
        .join("\n")
}

const KINDS: &[(&str, &[&str])] = &[
    (
        "create or overwrite a file",
        &["fs::write", "File::create", "File::create_new"],
    ),
    ("open a file or pipe with options", &["OpenOptions"]),
    ("copy a file", &["fs::copy"]),
    ("move or rename", &["fs::rename"]),
    ("create a folder", &["create_dir_all", "fs::create_dir("]),
    ("delete a file", &["remove_file"]),
    ("delete a folder", &["remove_dir_all", "remove_dir("]),
    (
        "change permissions, links or times",
        &[
            "set_permissions",
            "hard_link",
            "symlink_file",
            "symlink_dir",
            "set_times",
            "set_len",
        ],
    ),
];

/// The kinds of change one file's production code makes. A name inside a longer name (`overwrite_x`, `my_remove_file`)
/// and a function being declared (`fn remove_file(`) are not counted; a method call (`f.set_len(0)`) is.
fn kinds_in(code: &str) -> BTreeSet<&'static str> {
    let mut found = BTreeSet::new();
    for (kind, needles) in KINDS {
        for needle in *needles {
            for (at, _) in code.match_indices(needle) {
                let inside_longer_name = code[..at]
                    .chars()
                    .next_back()
                    .is_some_and(|c| c.is_alphanumeric() || c == '_');
                let is_declaration = code[..at].trim_end().ends_with("fn");
                if !inside_longer_name && !is_declaration {
                    found.insert(*kind);
                }
            }
        }
    }
    found
}

/// Where SUL's own code may change files, and what it does there. Updated by hand, on purpose.
const WRITE_SITES: &[(&str, &[&str], &str)] = &[
    (
        "crates/sul-builds/src/roots.rs",
        &["create or overwrite a file"],
        "writes the small marker file that names a library root, with create-new so an existing file is never overwritten; the list of roots itself is saved through the atomic write",
    ),
    (
        "crates/sul-core/src/drive.rs",
        &["open a file or pipe with options"],
        "changes nothing: opens the drive itself with no access rights, only to ask Windows whether it is a spinning disk",
    ),
    (
        "crates/sul-core/src/fsops.rs",
        &[
            "change permissions, links or times",
            "copy a file",
            "create a folder",
            "create or overwrite a file",
            "delete a file",
            "move or rename",
            "open a file or pipe with options",
        ],
        "the safe file operations: atomic write (temp file then rename), verified isolated copy, single-file atomic copy (streamed into a new file, flushed there, then put in place by a hard link that never replaces a file that is already there), a backup copy that never overwrites an existing one, moving a file aside into a recovery folder; the one thing it deletes is the temp file (`.<name>.sul-tmp`) that its own copy made, never any other file (a test checks every call)",
    ),
    (
        "crates/sul-core/src/journal.rs",
        &["create a folder", "open a file or pipe with options"],
        "appends one line per operation to the journal",
    ),
    (
        "crates/sul-core/src/logging.rs",
        &["create a folder", "open a file or pipe with options"],
        "appends to the log file; every line passes the redactor first",
    ),
    (
        "crates/sul-core/src/templates.rs",
        &["create a folder", "create or overwrite a file"],
        "writes a game-compatibility template the user asked for",
    ),
    (
        "crates/sul-core/src/updater.rs",
        &["create a folder", "create or overwrite a file"],
        "saves which updater version was last seen",
    ),
    (
        "crates/sul-launcher/src/discord.rs",
        &["open a file or pipe with options"],
        "opens Discord's local named pipe (\\\\.\\pipe\\discord-ipc-N) to send rich presence to the Discord app on this computer; it is not a disk file",
    ),
    (
        "crates/sul-launcher/src/library.rs",
        &[
            "create a folder",
            "create or overwrite a file",
            "move or rename",
        ],
        "saves the game library index atomically (temp file then rename)",
    ),
    (
        "crates/sul-launcher/src/own_pictures.rs",
        &["create a folder"],
        "makes the folder for the pictures of one game, inside SUL's own data folder, so that it can be shown to the owner; the pictures themselves are saved through the atomic write, and none is ever deleted",
    ),
    (
        "crates/sul-launcher/src/service.rs",
        &["move or rename"],
        "sets an unreadable library file aside under a new name instead of deleting it",
    ),
    (
        "crates/sul-quarantine/src/keys.rs",
        &["delete a file", "open a file or pipe with options"],
        "the default key source (D-155): writes the 32-byte key of one quarantined item to `key.bin` in that item's own folder (created with create-new, so it never replaces a key) and removes that one file when the item is restored or never finished; it touches nothing else, and `seal.rs`, which makes and opens the sealed bytes, touches no file at all",
    ),
    (
        "crates/sul-quarantine/src/quarantine.rs",
        &[
            "create a folder",
            "delete a file",
            "delete a folder",
            "open a file or pipe with options",
        ],
        "the quarantine: a sealed copy into its own folder (created with create-new, so it never overwrites, and a half-written copy that this call made is taken away again), the original removed only after the copy is proven by opening it, a restore that never overwrites; the folder removal is only for a copy that did not finish; no purge",
    ),
    (
        "src-tauri/src/ipc_tests.rs",
        &[
            "create a folder",
            "create or overwrite a file",
            "move or rename",
        ],
        "test code only (the whole file is `#[cfg(test)]` in lib.rs, so the scan cannot cut it off): makes made-up game and library folders inside a temporary folder and moves one of them; it deletes nothing, and the temporary folder removes itself",
    ),
    (
        "src-tauri/src/lib.rs",
        &["create a folder"],
        "creates the app's own data folder at start-up",
    ),
];

#[test]
fn the_scan_covers_the_source_it_is_meant_to() {
    let all = sources();
    assert!(all.len() >= 25, "found {} files", all.len());
    for must in [
        "crates/sul-core/src/fsops.rs",
        "crates/sul-quarantine/src/quarantine.rs",
        "crates/sul-quarantine/src/keys.rs",
        "crates/sul-quarantine/src/seal.rs",
        "src-tauri/src/lib.rs",
        "crates/sul-core/src/logging.rs",
        // One file from each of the other crates the old `sul-core` was split into.
        "crates/sul-trust/src/webhook.rs",
        "crates/sul-stats/src/book.rs",
        "crates/sul-launcher/src/steam.rs",
        "crates/sul-builds/src/process.rs",
        "crates/sul-mod/src/mods/deploy.rs",
        "crates/sul-app/src/manager.rs",
        "crates/sul-net/src/online.rs",
    ] {
        assert!(all.iter().any(|(n, _)| n == must), "{must} was not scanned");
    }
}

#[test]
fn the_detector_sees_each_kind_and_skips_look_alikes() {
    let samples = [
        ("create or overwrite a file", "std::fs::write(p, b)?;"),
        (
            "create or overwrite a file",
            "let f = std::fs::File::create(&tmp)?;",
        ),
        (
            "create or overwrite a file",
            "let f = File::create_new(p)?;",
        ),
        (
            "open a file or pipe with options",
            "std::fs::OpenOptions::new().append(true)",
        ),
        ("copy a file", "fs::copy(&a, &b)?;"),
        ("move or rename", "std::fs::rename(&a, &b)"),
        ("create a folder", "fs::create_dir_all(dir)"),
        ("create a folder", "std::fs::create_dir(dir)"),
        ("delete a file", "let _ = fs::remove_file(p);"),
        ("delete a file", "remove_file(p)"),
        ("delete a folder", "fs::remove_dir_all(p)"),
        ("delete a folder", "fs::remove_dir(p)"),
        (
            "change permissions, links or times",
            "fs::set_permissions(p, perms)",
        ),
        ("change permissions, links or times", "f.set_len(0)?;"),
    ];
    for (kind, code) in samples {
        assert!(kinds_in(code).contains(kind), "{kind}: {code}");
    }
    for harmless in [
        "f.write(b)",
        "fn write(&self)",
        "self.io.write_all(&bytes)",
        "overwrite(x)",
        "rewrite(x)",
        "fn remove_file(&self, p: &Path)",
        "my_remove_file(p)",
        "fs::read(p)",
        "fs::read_to_string(p)",
        "fs::metadata(p)",
        "fs::read_dir(p)",
        "File::open(p)",
    ] {
        assert!(kinds_in(harmless).is_empty(), "{harmless} was counted");
    }
    assert_eq!(
        production("x.rs", "let a = 1; // fs::write(p)\nfs::remove_file(p);\n"),
        "let a = 1; \nfs::remove_file(p);"
    );
    assert_eq!(
        production(
            "x.rs",
            "a();\n#[cfg(test)]\nmod tests {\n    fs::write(p);\n}\n"
        ),
        "a();"
    );
}

#[test]
fn std_fs_is_only_imported_by_names_the_scan_understands() {
    // `use std::fs::write;` would let a bare `write(p, b)` through the scan above, so such imports are refused.
    let known = [
        "self",
        "File",
        "OpenOptions",
        "read_dir",
        "read_to_string",
        "read",
        "metadata",
        "symlink_metadata",
        "canonicalize",
        "Metadata",
        "ReadDir",
        "DirEntry",
    ];
    for (name, text) in sources() {
        for line in production(&name, &text).lines().filter(|l| {
            l.trim_start().starts_with("use std::fs::")
                || l.trim_start().starts_with("use std::fs;")
        }) {
            let names = line
                .trim()
                .trim_end_matches(';')
                .trim_start_matches("use std::fs")
                .trim_start_matches("::")
                .trim_matches(|c| c == '{' || c == '}');
            for item in names.split(',').map(str::trim).filter(|i| !i.is_empty()) {
                assert!(
                    known.contains(&item),
                    "{name}: imports std::fs::{item}; add it to the scan before using it"
                );
            }
        }
    }
}

#[test]
fn only_three_files_start_another_program() {
    // `steam.rs` asks the Steam app to start a game or to show a page about it (steam:// addresses). `process.rs` is the one place
    // that starts a game build or a registered tool: directly, with an argument list and never through a shell, after the
    // checks in that file.
    // `play.rs` opens the program of an installed game as a double-click does: only an .exe inside the folder of that game,
    // with no arguments, and through the shell, so that Windows can ask its own questions first (D-216). The same way it shows
    // the owner one of SUL's own folders in the Explorer, and nothing but a folder (D-228).
    let may_start = [
        "crates/sul-builds/src/process.rs",
        "crates/sul-launcher/src/play.rs",
        "crates/sul-launcher/src/steam.rs",
    ];
    for (name, text) in sources() {
        let code = production(&name, &text);
        let spawns = code.contains("Command::new")
            || code.contains(".spawn(")
            || code.contains("ShellExecute");
        assert_eq!(spawns, may_start.contains(&name.as_str()), "{name}");
    }
}

#[test]
fn only_the_listed_files_change_files_and_only_in_the_listed_ways() {
    let mut found: Vec<(String, BTreeSet<&str>)> = Vec::new();
    for (name, text) in sources() {
        let kinds = kinds_in(&production(&name, &text));
        if !kinds.is_empty() {
            found.push((name, kinds));
        }
    }
    let mut problems = Vec::new();
    for (name, kinds) in &found {
        match WRITE_SITES.iter().find(|(n, _, _)| n == name) {
            None => problems.push(format!(
                "{name} changes files ({kinds:?}) and is not in WRITE_SITES"
            )),
            Some((_, allowed, _)) => {
                for k in kinds {
                    if !allowed.contains(k) {
                        problems.push(format!(
                            "{name} now also does \"{k}\", which WRITE_SITES does not allow"
                        ));
                    }
                }
                for k in *allowed {
                    if !kinds.contains(k) {
                        problems.push(format!("{name} no longer does \"{k}\"; remove it from WRITE_SITES so the list stays true"));
                    }
                }
            }
        }
    }
    for (name, allowed, _) in WRITE_SITES {
        if !allowed.is_empty() && !found.iter().any(|(n, _)| n == name) {
            problems.push(format!(
                "{name} is in WRITE_SITES but does not change any file"
            ));
        }
    }
    assert!(problems.is_empty(), "\n{}\n", problems.join("\n"));
}

#[test]
fn every_write_site_says_why() {
    for (name, kinds, why) in WRITE_SITES {
        assert!(why.len() >= 20, "{name}: say what it is for");
        assert!(
            Path::new(&repo()).join(name).is_file(),
            "{name} does not exist"
        );
        let mut sorted = kinds.to_vec();
        sorted.sort_unstable();
        assert_eq!(
            &sorted, kinds,
            "{name}: keep the kinds in alphabetical order"
        );
    }
}

#[test]
fn only_the_quarantine_and_the_copys_own_temp_file_are_ever_deleted() {
    // Deletion is the dangerous operation. The quarantine may do it, and only after a verified copy (its own tests
    // and its guard test list the exact five places). Its key source, `keys.rs`, may remove the one `key.bin` of an item
    // (its own guard test lists the single call). The safe file copy in `fsops.rs` may remove the temp file that
    // it made itself and nothing else (the next test checks every call). No other file may delete anything.
    for (name, text) in sources() {
        let kinds = kinds_in(&production(&name, &text));
        let deletes = kinds.contains("delete a file") || kinds.contains("delete a folder");
        assert!(
            !deletes
                || name == "crates/sul-quarantine/src/quarantine.rs"
                || name == "crates/sul-quarantine/src/keys.rs"
                || name == "crates/sul-core/src/fsops.rs",
            "{name} deletes"
        );
    }
}

#[test]
fn the_only_deletion_in_fsops_is_the_temp_file_the_copy_made_itself() {
    let name = "crates/sul-core/src/fsops.rs";
    let (_, text) = sources()
        .into_iter()
        .find(|(n, _)| n == name)
        .expect("fsops.rs is scanned");
    let code = production(name, &text);
    assert!(!code.contains("remove_dir"), "fsops removes no folder");
    assert!(
        code.contains(".sul-tmp"),
        "the temp name is no longer made here"
    );
    let mut calls = 0;
    for (at, _) in code.match_indices("remove_file(") {
        let rest = &code[at + "remove_file(".len()..];
        let arg = rest[..rest.find(')').expect("a closing bracket")].trim();
        assert!(
            arg == "&tmp" || arg == "tmp",
            "fsops removes {arg:?}; only the temp file the copy made may be removed"
        );
        calls += 1;
    }
    assert!(
        calls >= 1,
        "found no deletion; this test would pass without checking anything"
    );
}

/// Names that look like a secret when used as a field or key (`name:` or `"name"`).
const SECRET_WORDS: &[&str] = &[
    "token",
    "secret",
    "secrets",
    "password",
    "passwords",
    "passwd",
    "credential",
    "credentials",
    "apikey",
    "api_key",
    "bearer",
    "authorization",
    "webhook_url",
    "webhookurl",
];

/// True when `word` appears in `line` as a field (`word: Type`, not `Word::Variant`) or a quoted key (`"word"`).
fn looks_like_field(line: &str, word: &str) -> bool {
    let lower = line.to_ascii_lowercase();
    lower.match_indices(word).any(|(at, _)| {
        let before = lower[..at].chars().next_back();
        let rest = &lower[at + word.len()..];
        let own_word = !before.is_some_and(|c| c.is_alphanumeric() || c == '_')
            && !rest.starts_with(|c: char| c.is_alphanumeric() || c == '_');
        let field = rest.starts_with(':') && !rest.starts_with("::");
        let key = before == Some('"') && rest.starts_with('"');
        let binding = lower[..at].trim_end().ends_with("let")
            || lower[..at].trim_end().ends_with("pub")
            || lower[..at].trim_end().ends_with("mut");
        own_word && (field || key || binding)
    })
}

#[test]
fn the_secret_name_detector_sees_fields_and_keys_and_skips_look_alikes() {
    for yes in [
        "pub token: String,",
        "    secret: Option<String>,",
        "let password = read();",
        "json!({\"api_key\": 1})",
        "struct A { webhook_url: String }",
        "pub authorization: x",
    ] {
        assert!(
            SECRET_WORDS.iter().any(|w| looks_like_field(yes, w)),
            "{yes}"
        );
    }
    for no in [
        "tokens.push(Token::Open)",
        "Some(Token::Str(key))",
        "let tokens = tokenize(text)?;",
        "// the token",
        "fn tokenize(t: &str)",
        "let credentials_ok = true;",
        "Err(Error::Unauthorized)",
    ] {
        assert!(
            !SECRET_WORDS.iter().any(|w| looks_like_field(no, w)),
            "{no}"
        );
    }
}

/// Where such a name has to stand: the file and the line. It is what the web calls the header that shows IGDB SUL's pass, which is in
/// memory only, and SteamGridDB the owner's key. Both keys are in Windows' store for passwords
/// (`sul_goes_online_in_one_file_and_keeps_its_key_in_one_other`).
const NAMED_BUT_NOT_KEPT: [(&str, &str); 2] = [
    (
        "crates/sul-net/src/igdb.rs",
        "headers: &[(\"Client-ID\", key.id()), (\"Authorization\", &says)],",
    ),
    (
        "crates/sul-net/src/steamgriddb.rs",
        "headers: &[(\"Authorization\", &says)],",
    ),
];

#[test]
fn no_field_or_key_is_named_like_a_secret_except_the_webhook_type() {
    let mut hits = Vec::new();
    for (name, text) in sources() {
        // The webhook type is the one place built to hold a secret. The log redactor lists secret-like names so it can
        // hide their values; that is its job.
        if name == "crates/sul-trust/src/webhook.rs" || name == "crates/sul-core/src/logging.rs" {
            continue;
        }
        for (n, line) in production(&name, &text).lines().enumerate() {
            if !NAMED_BUT_NOT_KEPT.contains(&(name.as_str(), line.trim()))
                && SECRET_WORDS.iter().any(|w| looks_like_field(line, w))
            {
                hits.push(format!("{name}:{}: {}", n + 1, line.trim()));
            }
        }
    }
    assert!(
        hits.is_empty(),
        "a field or key looks like a secret: {hits:#?}"
    );
}

#[test]
fn the_webhook_type_cannot_be_written_to_a_file_by_accident() {
    let (name, text) = sources()
        .into_iter()
        .find(|(n, _)| n == "crates/sul-trust/src/webhook.rs")
        .unwrap();
    let code = production(&name, &text);
    assert!(
        !code.contains("Serialize") && !code.contains("Deserialize"),
        "WebhookUrl must not derive serde traits"
    );
    assert!(
        !code.contains("fs::") && !code.contains("File"),
        "the webhook module must not touch files"
    );
    // Its derive list is exactly what the module's own tests (Debug and Display never show the token) rely on.
    for derive in code
        .lines()
        .filter(|l| l.trim_start().starts_with("#[derive("))
    {
        assert!(
            !derive.contains("Debug") && !derive.contains("Display"),
            "Debug and Display are written by hand so they can mask: {derive}"
        );
    }
}

#[test]
fn no_crate_for_a_credential_store_or_a_network_client_is_declared() {
    // Sending to a webhook is decided but not built (docs/decisions/0004). When a crate for it is added, this test must be changed
    // together with the Security & Trust page text and the capability matrix.
    let root = repo();
    for manifest in [
        "Cargo.toml",
        "crates/sul-core/Cargo.toml",
        "crates/sul-trust/Cargo.toml",
        "crates/sul-quarantine/Cargo.toml",
        "crates/sul-launcher/Cargo.toml",
        "crates/sul-builds/Cargo.toml",
        "crates/sul-mod/Cargo.toml",
        "crates/sul-app/Cargo.toml",
        "crates/sul-net/Cargo.toml",
        "src-tauri/Cargo.toml",
    ] {
        let text = fs::read_to_string(root.join(manifest)).unwrap();
        for line in text.lines().map(str::trim).filter(|l| !l.starts_with('#')) {
            let name = line
                .split(['=', '.', ' '])
                .next()
                .unwrap_or("")
                .to_ascii_lowercase();
            for banned in [
                "keyring",
                "wincred",
                "credential",
                "secret-service",
                "security-framework",
                "reqwest",
                "ureq",
                "hyper",
                "curl",
                "isahc",
                "attohttpc",
                "minreq",
                "surf",
            ] {
                assert!(
                    !name.contains(banned),
                    "{manifest} declares \"{name}\": update the page and the matrix with it"
                );
            }
        }
    }
}

/// The dependency lines of a manifest (everything under any `[...dependencies...]` table), comments and blanks removed.
fn dependency_lines(manifest: &str) -> Vec<String> {
    let mut in_deps = false;
    let mut out = Vec::new();
    for line in manifest.lines().map(str::trim) {
        if line.starts_with('[') {
            in_deps = line.contains("dependencies");
            if in_deps && line.matches('.').count() > 0 && !line.ends_with("dependencies]") {
                // `[dependencies.foo]` or `[target.'cfg(...)'.dependencies.foo]` is itself a dependency declaration.
                out.push(line.to_owned());
            }
        } else if in_deps && !line.is_empty() && !line.starts_with('#') {
            out.push(line.to_owned());
        }
    }
    out
}

#[test]
fn the_dependency_line_reader_sees_every_way_to_declare_one() {
    let manifest = "[package]\nname = \"x\"\n[dependencies]\n# a comment\n\nfoo = \"1\"\n[dev-dependencies]\nbar.workspace = true\n\
                    [build-dependencies]\n[target.'cfg(windows)'.dependencies]\nbaz = \"2\"\n[dependencies.qux]\nversion = \"3\"\n";
    let lines = dependency_lines(manifest);
    for want in [
        "foo = \"1\"",
        "bar.workspace = true",
        "baz = \"2\"",
        "[dependencies.qux]",
        "version = \"3\"",
    ] {
        assert!(
            lines.iter().any(|l| l == want),
            "{want} not seen in {lines:?}"
        );
    }
    assert!(dependency_lines("[package]\nname = \"x\"\n[dependencies]\n# nothing\n").is_empty());
}

/// What SUL has one way to: what it is, the one file that may name it, and its names.
const ONE_WAY: &[(&str, &str, &[&str])] = &[
    (
        "the internet",
        "crates/sul-net/src/windows_client.rs",
        &[
            "WinHttp",
            "InternetOpen",
            "URLDownload",
            "WSAStartup",
            "name = \"winhttp\"",
            "name = \"wininet\"",
            "name = \"urlmon\"",
            "name = \"ws2_32\"",
            "std::net",
            "TcpStream",
            "TcpListener",
            "UdpSocket",
            "ToSocketAddrs",
        ],
    ),
    (
        "Windows' store for passwords",
        "crates/sul-net/src/windows_vault.rs",
        &[
            "CredRead",
            "CredWrite",
            "CredDelete",
            "CredEnumerate",
            "PasswordVault",
            "CryptProtect",
            "CryptUnprotect",
        ],
    ),
];

#[test]
fn sul_goes_online_in_one_file_and_keeps_its_key_in_one_other() {
    for (what, way, names) in ONE_WAY {
        let uses = |(name, text): &(String, String)| {
            let code = production(name, text);
            names.iter().any(|n| code.contains(n))
        };
        let found: Vec<String> = sources().into_iter().filter(uses).map(|(n, _)| n).collect();
        assert_eq!(found, [*way], "{what}");
    }
}

#[test]
fn the_places_on_the_internet_are_asked_the_safe_way_only() {
    let (_, way, _) = ONE_WAY[0];
    let text = fs::read_to_string(repo().join(way)).unwrap();
    let asks: Vec<String> = production(way, &text)
        .lines()
        .filter(|line| line.contains(".send("))
        .map(|line| line.trim().to_owned())
        .collect();
    assert_eq!(asks, ["self.send(question.to.host(), 443, true, question)"]);
}

/// On Windows a test that opened the real thing would ask the PC it runs on for the owner's key, and use it.
#[test]
fn only_the_app_that_the_owner_opened_goes_online_and_no_test_does() {
    let mut found = Vec::new();
    for (name, text) in sources() {
        for line in text.lines().map(str::trim) {
            if line.contains("sul_net::system") || line.contains("AppState::open(") {
                found.push(format!("{name}: {line}"));
            }
        }
    }
    let opened = "src-tauri/src/commands.rs: online: online(library_file, sul_net::system),";
    let by_the_app = "src-tauri/src/lib.rs: ";
    assert_eq!(found.len(), 2, "{found:?}");
    assert_eq!(found[0], opened);
    assert!(found[1].starts_with(by_the_app), "{found:?}");
}

#[test]
fn the_page_names_every_place_that_sul_can_ask() {
    let root = repo();
    let places = fs::read_to_string(root.join("crates/sul-net/src/place.rs")).unwrap();
    let hosts: Vec<&str> = places
        .lines()
        .filter_map(|line| line.split('"').nth(1))
        .collect();
    assert_eq!(
        hosts,
        [
            "id.twitch.tv",
            "api.igdb.com",
            "images.igdb.com",
            "www.steamgriddb.com",
            "cdn2.steamgriddb.com",
            "api.steampowered.com",
        ]
    );
    let page = fs::read_to_string(root.join("ui/src/security.ts")).unwrap();
    for host in hosts {
        assert!(page.contains(host), "the page does not name {host}");
    }
}

#[test]
fn only_the_app_uses_sul_net_and_nothing_comes_in_with_it() {
    let root = repo();
    let read = |manifest: &str| fs::read_to_string(root.join(manifest)).unwrap();
    let mut needs = dependency_lines(&read("crates/sul-net/Cargo.toml"));
    needs.sort();
    assert_eq!(
        needs,
        [
            "serde.workspace = true",
            "serde_json.workspace = true",
            "sul-core.workspace = true",
            "sul-launcher.workspace = true",
            "tempfile = \"3\"",
            "thiserror.workspace = true",
            "tracing.workspace = true",
            "zeroize.workspace = true",
        ],
        "look at what a new one can do before you add it here"
    );
    for krate in SCANNED_CRATES.iter().filter(|krate| **krate != "sul-net") {
        let manifest = read(&format!("crates/{krate}/Cargo.toml"));
        let uses = dependency_lines(&manifest)
            .iter()
            .any(|line| line.contains("sul-net"));
        assert!(!uses, "{krate} depends on sul-net, and only the app may");
    }
}

#[test]
fn the_test_support_feature_is_only_ever_a_dev_dependency() {
    // `sul-builds` has a `test-support` feature that compiles its test fixtures for the tests of crates above it. Those
    // fixtures create files and folders. A package that turned the feature on outside `[dev-dependencies]` would ship
    // them, and the scan above skips them as test code, so this is what keeps that from happening unseen. The one of
    // `sul-net` is a made-up internet with a made-up key.
    let defined_in = ["crates/sul-builds/Cargo.toml", "crates/sul-net/Cargo.toml"];
    let root = repo();
    let mut manifests = vec!["Cargo.toml".to_owned(), "src-tauri/Cargo.toml".to_owned()];
    for krate in SCANNED_CRATES {
        manifests.push(format!("crates/{krate}/Cargo.toml"));
    }
    let mut seen_definitions = 0;
    for manifest in &manifests {
        let text = fs::read_to_string(root.join(manifest)).unwrap();
        let mut table = String::new();
        for line in text.lines().map(str::trim) {
            if line.starts_with('[') {
                table = line.to_owned();
                continue;
            }
            if line.starts_with('#') || !line.contains("test-support") {
                continue;
            }
            let is_the_definition = defined_in.contains(&manifest.as_str())
                && table == "[features]"
                && line.starts_with("test-support");
            if is_the_definition {
                seen_definitions += 1;
                continue;
            }
            assert!(
                table.starts_with("[dev-dependencies"),
                "{manifest}: `test-support` is switched on in {table}; only [dev-dependencies] may do that"
            );
        }
    }
    assert_eq!(
        seen_definitions,
        defined_in.len(),
        "the feature is no longer defined in one of them; take that one off the list"
    );
}
