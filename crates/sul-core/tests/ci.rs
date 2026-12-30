//! What GitHub's Windows machine checks (`.github/workflows/ci.yml`). It names every crate, because the jobs share them out, so a new
//! one is easily left out: `sul-net` was, with the part of it that only Windows can run.

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

fn repo() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// The names of all crates of the workspace.
fn crates() -> BTreeSet<String> {
    let manifest = fs::read_to_string(repo().join("Cargo.toml")).unwrap();
    let members = manifest
        .split_once("members = [")
        .unwrap()
        .1
        .split_once("\n]")
        .unwrap()
        .0;
    members
        .lines()
        .filter_map(|line| line.trim().strip_prefix('"')?.strip_suffix("\","))
        .map(|folder| {
            let manifest = fs::read_to_string(repo().join(folder).join("Cargo.toml")).unwrap();
            let name = manifest.lines().find_map(|l| l.strip_prefix("name = \""));
            name.unwrap().trim_end_matches('"').to_owned()
        })
        .collect()
}

/// The crates that the lines with `command` name.
fn named(command: &str) -> BTreeSet<String> {
    let jobs = fs::read_to_string(repo().join(".github/workflows/ci.yml")).unwrap();
    jobs.lines()
        .filter(|line| line.trim().starts_with(command))
        .flat_map(|line| line.split(" -p ").skip(1))
        .filter_map(|rest| rest.split_whitespace().next())
        .map(str::to_owned)
        .collect()
}

#[test]
fn the_windows_machine_tests_every_crate() {
    let crates = crates();
    assert!(crates.contains("sul-core") && crates.contains("xtask"));
    assert_eq!(named("cargo test "), crates);
    assert_eq!(named("cargo clippy "), crates);
}
