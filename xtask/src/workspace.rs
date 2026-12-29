//! The workspace manifest guard (Ch. 1 §4: Edition 2024, MSRV 1.90, no Linux-only `io-uring` in a Windows workspace), and the
//! build-flags guard that keeps the one accepted dependency advisory true (D-183).
//!
//! It used to live in `main.rs` as a function that stopped at the first problem and said nothing when it passed. It has the
//! same shape as every other guard now: a pure function over the manifest text, and a `check()` that prints a verdict.
//!
//! MSRV was 1.85 until 2026-12-12, then 1.88 for the fixed releases of `time` and `plist` (which brings in the fixed
//! `quick-xml`). It is 1.90 since 2026-12-29 because Tauri 2.12 needs it, the first one whose window has its colour from the
//! first moment. The toolchain is `stable`, so the app is built exactly as before.

use crate::common::{ensure_repository_root, finish, read_text};
use miette::Result;
use std::path::Path;

pub const EDITION: &str = "2024";
pub const MSRV: &str = "1.90";

/// Build settings that would switch on the one code path of `curve25519-dalek` 4.1.3 that RUSTSEC-2026-0620 is about (its
/// AVX-512 backend). `deny.toml` accepts that advisory only because none of these is ever set; this keeps that true.
const FORBIDDEN_BUILD_FLAGS: [&str; 3] =
    ["avx512", "target-cpu=native", "curve25519_dalek_backend"];

/// Everything wrong with the build settings: `.cargo/config.toml` (text, `None` if it is missing) and `rust-toolchain.toml`
/// (text, `None` if it is missing). A missing file is a problem, not a pass.
pub fn build_flag_problems(cargo_config: Option<&str>, toolchain: Option<&str>) -> Vec<String> {
    let mut problems = Vec::new();
    match cargo_config {
        None => problems.push(".cargo/config.toml could not be read".to_owned()),
        Some(text) => {
            for flag in FORBIDDEN_BUILD_FLAGS {
                if text.contains(flag) {
                    problems.push(format!(
                        ".cargo/config.toml contains `{flag}`: that would compile in the AVX-512 backend of curve25519-dalek, which deny.toml accepts RUSTSEC-2026-0620 on the grounds that it is never built"
                    ));
                }
            }
        }
    }
    match toolchain {
        None => problems.push("rust-toolchain.toml could not be read".to_owned()),
        Some(text) => {
            let channel = toml::from_str::<toml::Value>(text)
                .ok()
                .and_then(|doc| {
                    doc.get("toolchain")?
                        .get("channel")?
                        .as_str()
                        .map(str::to_owned)
                })
                .unwrap_or_default();
            if channel != "stable" {
                problems.push(format!(
                    "rust-toolchain.toml channel must be \"stable\" (found {channel:?}): the accepted curve25519-dalek advisory needs a stable build"
                ));
            }
        }
    }
    problems
}

/// Everything wrong with the text of the workspace `Cargo.toml`.
pub fn manifest_problems(raw: &str) -> Vec<String> {
    let Ok(doc) = toml::from_str::<toml::Value>(raw) else {
        return vec!["Cargo.toml: not valid TOML".to_owned()];
    };
    let mut problems = Vec::new();
    match doc.get("workspace").and_then(|w| w.get("package")) {
        None => problems.push(
            "Cargo.toml has no [workspace.package]: the edition and rust-version cannot be checked"
                .to_owned(),
        ),
        Some(package) => {
            let edition = package
                .get("edition")
                .and_then(toml::Value::as_str)
                .unwrap_or("");
            if edition != EDITION {
                problems.push(format!(
                    "workspace.package.edition must be {EDITION} (found {edition:?})"
                ));
            }
            let msrv = package
                .get("rust-version")
                .and_then(toml::Value::as_str)
                .unwrap_or("");
            if msrv != MSRV {
                problems.push(format!(
                    "workspace.package.rust-version must be {MSRV} (found {msrv:?})"
                ));
            }
        }
    }
    if raw.contains("io-uring") {
        problems.push(
            "the Linux-only compio `io-uring` feature must not appear in the Windows workspace Cargo.toml"
                .to_owned(),
        );
    }
    problems
}

/// `workspace.package.version` from the text of the workspace `Cargo.toml`.
pub fn workspace_version(raw: &str) -> Option<String> {
    let doc: toml::Value = toml::from_str(raw).ok()?;
    doc.get("workspace")?
        .get("package")?
        .get("version")?
        .as_str()
        .map(str::to_owned)
}

/// The `workspace-manifest` gate.
pub fn check() -> Result<()> {
    let root = Path::new(".");
    ensure_repository_root(root)?;
    let mut problems = match read_text(root, "Cargo.toml") {
        Some(raw) => manifest_problems(&raw),
        None => vec!["Cargo.toml could not be read".to_owned()],
    };
    problems.extend(build_flag_problems(
        read_text(root, ".cargo/config.toml").as_deref(),
        read_text(root, "rust-toolchain.toml").as_deref(),
    ));
    finish("workspace-manifest", &problems, || {
        format!(
            "edition {EDITION}, rust-version {MSRV}, no io-uring, stable toolchain, no AVX-512 or native-CPU build flags"
        )
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const GOOD: &str = "[workspace]\nmembers = []\n[workspace.package]\nversion = \"0.1.0\"\nedition = \"2024\"\nrust-version = \"1.90\"\n";
    const GOOD_CARGO_CONFIG: &str = "[alias]\nxtask = \"run --package xtask --\"\n[target.x86_64-pc-windows-msvc]\nrustflags = [\"-C\", \"target-cpu=x86-64-v3\", \"-C\", \"control-flow-guard\"]\n";
    const GOOD_TOOLCHAIN: &str =
        "[toolchain]\nchannel = \"stable\"\ncomponents = [\"rustfmt\", \"clippy\"]\n";

    #[test]
    fn the_msrv_is_1_90_the_oldest_rust_the_window_library_supports() {
        assert_eq!(MSRV, "1.90");
        assert!(
            manifest_problems(&GOOD.replace("1.90", "1.88"))
                .iter()
                .any(|p| p.contains("rust-version"))
        );
    }

    #[test]
    fn a_conforming_build_setup_has_no_problems() {
        assert!(build_flag_problems(Some(GOOD_CARGO_CONFIG), Some(GOOD_TOOLCHAIN)).is_empty());
    }

    #[test]
    fn each_forbidden_build_flag_is_reported() {
        for flag in [
            "-C target-feature=+avx512ifma",
            "-C target-cpu=native",
            "--cfg curve25519_dalek_backend=\"simd\"",
        ] {
            let config = format!("{GOOD_CARGO_CONFIG}# {flag}\n");
            let problems = build_flag_problems(Some(&config), Some(GOOD_TOOLCHAIN));
            assert_eq!(problems.len(), 1, "{flag}: {problems:?}");
            assert!(problems[0].contains(".cargo/config.toml"));
        }
    }

    #[test]
    fn a_non_stable_toolchain_is_reported() {
        for channel in ["nightly", "beta", "1.97.0"] {
            let toolchain = GOOD_TOOLCHAIN.replace("stable", channel);
            let problems = build_flag_problems(Some(GOOD_CARGO_CONFIG), Some(&toolchain));
            assert_eq!(problems.len(), 1, "{channel}");
            assert!(problems[0].contains("stable"));
        }
        assert_eq!(
            build_flag_problems(Some(GOOD_CARGO_CONFIG), Some("= not toml")).len(),
            1
        );
    }

    #[test]
    fn a_missing_build_file_is_a_problem_not_a_pass() {
        assert_eq!(build_flag_problems(None, Some(GOOD_TOOLCHAIN)).len(), 1);
        assert_eq!(build_flag_problems(Some(GOOD_CARGO_CONFIG), None).len(), 1);
        assert_eq!(build_flag_problems(None, None).len(), 2);
    }

    #[test]
    fn a_conforming_manifest_has_no_problems() {
        assert!(manifest_problems(GOOD).is_empty());
    }

    #[test]
    fn each_rule_is_checked_on_its_own() {
        let old_edition = GOOD.replace("2024", "2021");
        let problems = manifest_problems(&old_edition);
        assert_eq!(problems.len(), 1);
        assert!(problems[0].contains("edition"));

        let new_msrv = GOOD.replace("1.90", "1.95");
        let problems = manifest_problems(&new_msrv);
        assert_eq!(problems.len(), 1);
        assert!(problems[0].contains("rust-version"));

        let linux = format!(
            "{GOOD}\n[workspace.dependencies]\ncompio = {{ version = \"1\", features = [\"io-uring\"] }}\n"
        );
        let problems = manifest_problems(&linux);
        assert_eq!(problems.len(), 1);
        assert!(problems[0].contains("io-uring"));
    }

    #[test]
    fn every_problem_is_reported_not_only_the_first() {
        let bad = "[workspace.package]\nedition = \"2021\"\nrust-version = \"1.70\"\n# io-uring\n";
        assert_eq!(manifest_problems(bad).len(), 3);
    }

    #[test]
    fn a_missing_package_table_or_broken_toml_is_a_problem_not_a_pass() {
        assert_eq!(manifest_problems("[workspace]\nmembers = []\n").len(), 1);
        assert_eq!(manifest_problems("= not toml").len(), 1);
    }

    #[test]
    fn the_workspace_version_is_read() {
        assert_eq!(workspace_version(GOOD).as_deref(), Some("0.1.0"));
        assert_eq!(workspace_version("[workspace]\n"), None);
        assert_eq!(workspace_version("= not toml"), None);
    }
}
