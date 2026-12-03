//! The compatibility validator (`sul-compat`) and the toggle registry (`sul-toggle`) on the shipped `config.toml` (Ch. 1 §2.4, §4.2
//! and §5).
//!
//! `cargo xtask config-check` and `pipeline` hand the text of the file to [`review`]. The validator needs facts the file cannot
//! hold: the game registry, the gates that passed on a machine, the release plan, the Tauri capabilities, a measured VRAM
//! footprint. A CI run has none of them and supplies none, so every rule that needs one is reported as skipped and none is
//! passed on a guess. What a shipped file may not do, whatever the machine: be rejected by a rule, or need a Tier 1
//! confirmation to launch (the spec wants the hardened WebView settings and the destructive-action invariant on in the shipped
//! file), or turn on a toggle that is not on by default: one that is gated (its gate has not passed in a CI run), one from a later
//! release than the one being checked, or an opt-in (`sul-toggle`; the A.115 harness is this gate). Warnings, resolutions, skips
//! and toggles the registry does not have yet are printed and do not fail the gate.
//!
//! The validator reports where a file is wrong and never echoes its text (a configuration holds secrets), and neither does this.

use crate::common::finish;
use miette::Result;
use std::path::Path;
use sul_compat::{Config, Context, Outcome, coverage};
use sul_ipc_types::ReleaseClass;
use sul_toggle::{Approvals, Toggles};

/// What the gate prints and what it fails on.
#[derive(Debug, PartialEq, Eq)]
pub struct Review {
    /// One line per finding, skipped rule and VRAM line, as the validator's log writes them.
    pub notes: Vec<String>,
    /// A finding the shipped file may not have: `<rule> <paths>: <message>`.
    pub problems: Vec<String>,
    pub rules_run: u32,
    pub skipped: usize,
    /// How many toggles the registry has, and how many the file sets to `true` that it does not have (they stay off).
    pub toggles: usize,
    pub unregistered: usize,
}

/// The release class a command-line name stands for (`R0` to `R4`).
pub fn release_class(name: &str) -> Option<ReleaseClass> {
    match name {
        "R0" => Some(ReleaseClass::R0),
        "R1" => Some(ReleaseClass::R1),
        "R2" => Some(ReleaseClass::R2),
        "R3" => Some(ReleaseClass::R3),
        "R4" => Some(ReleaseClass::R4),
        _ => None,
    }
}

/// Runs the validator and the toggle registry on `text` as a binary of release class `installed`, with no facts supplied (no
/// gate has passed, no Tier 1 event is approved). The only error is a syntax error.
pub fn review(text: &str, installed: ReleaseClass) -> Result<Review, sul_compat::ConfigError> {
    let config = Config::parse(text)?;
    let toggles = match Toggles::builtin(installed) {
        Ok(toggles) => toggles,
        Err(error) => {
            return Ok(Review {
                notes: Vec::new(),
                problems: vec![format!("the built-in toggle table is invalid: {error}")],
                rules_run: 0,
                skipped: 0,
                toggles: 0,
                unregistered: 0,
            });
        }
    };
    let resolution = toggles.resolve(&config, &Context::default(), &Approvals::default());
    let report = &resolution.report;
    let problems = report
        .findings
        .iter()
        .filter(|f| {
            matches!(f.outcome, Outcome::Reject | Outcome::Confirm)
                // A shipped file that switches on a gated toggle, or one from a later release, is wrong whatever machine reads it.
                || (f.outcome == Outcome::Refuse && f.rule.starts_with("toggle#"))
        })
        .map(|f| format!("{} {}: {}", f.rule, f.paths.join(","), f.message))
        .collect();
    Ok(Review {
        notes: report.log_lines(),
        problems,
        rules_run: report.rules_run,
        skipped: report.skipped.len(),
        toggles: toggles.registry().len(),
        unregistered: resolution.unregistered_count,
    })
}

/// The `config-toml` gate, for a file that exists, checked as a binary of release class `release` (`R0` to `R4`).
pub fn check_text(label: &str, text: &str, release: &str) -> Result<()> {
    let Some(installed) = release_class(release) else {
        return finish(
            "config-toml",
            &[format!("`{release}` is not a release class (R0 to R4)")],
            String::new,
        );
    };
    let review = match review(text, installed) {
        Ok(review) => review,
        Err(error) => return finish("config-toml", &[format!("{label}: {error}")], String::new),
    };
    for note in &review.notes {
        println!("[xtask] config-toml: {note}");
    }
    let not_built = coverage::counts().not_built;
    finish("config-toml", &review.problems, || {
        format!(
            "{label} is valid TOML; the compatibility validator ran {} rules and skipped {} for lack of facts a CI run does not have (game registry, passed gates, release plan, Tauri capabilities, VRAM footprint); {not_built} items of Ch. 1 §4 and §5 are not built, and crates/sul-compat/src/coverage.rs says why; the toggle registry (sul-toggle, as {release}) has {} toggles and {} toggles the file sets to true are not in it and stay off",
            review.rules_run, review.skipped, review.toggles, review.unregistered
        )
    })
}

/// The gate for the repository's own file, if there is one.
pub fn check(config: &Path, release: &str) -> Result<()> {
    if !config.exists() {
        println!(
            "[xtask] config-toml: {} not found, so no shipped-config rule was checked (the repository has no shipped config.toml yet; the validator, sul-compat, has nothing to read)",
            config.display()
        );
        return Ok(());
    }
    let raw = std::fs::read_to_string(config).map_err(|error| {
        miette::miette!("failed to read {}: {}", config.display(), error.kind())
    })?;
    check_text(&config.display().to_string(), &raw, release)
}

#[cfg(test)]
mod tests {
    use super::*;

    const R0: ReleaseClass = ReleaseClass::R0;

    #[test]
    fn a_clean_file_has_no_problems_and_says_what_it_could_not_check() {
        let review = review("[audio.dsp]\nstability_check_on_load = true\n", R0).unwrap();
        assert!(review.problems.is_empty(), "{:?}", review.problems);
        assert!(review.rules_run > 30, "{} rules ran", review.rules_run);
        // The facts a CI run does not have are named as skipped, not passed.
        assert!(review.skipped >= 4);
        assert!(
            review
                .notes
                .iter()
                .any(|n| n.starts_with("[compat] skipped 4.2#6")),
            "{:?}",
            review.notes
        );
    }

    #[test]
    fn a_rejected_file_is_a_problem_naming_the_rule_and_the_key() {
        let review = review("[frame_gen]\nbase_fps_gate = 10\n", R0).unwrap();
        assert_eq!(review.problems.len(), 1);
        assert!(
            review.problems[0].starts_with("4.2#7 frame_gen.base_fps_gate: "),
            "{:?}",
            review.problems
        );
    }

    #[test]
    fn a_shipped_file_that_needs_a_tier_1_confirmation_is_a_problem() {
        for text in [
            "[webview]\nisolation_pattern = false\n",
            "[webview]\nenhanced_security_mode = \"off\"\n",
            "[ai.combat]\ndestructive_action_always_thinking = false\n",
        ] {
            let review = review(text, R0).unwrap();
            assert_eq!(review.problems.len(), 1, "{text}: {:?}", review.problems);
        }
    }

    #[test]
    fn warnings_and_resolutions_are_printed_and_do_not_fail_the_gate() {
        // A fixed profile with the invariant on (a warning); a crossfade next to gapless (a resolution); sul_quant when no
        // gate has passed (a warning).
        let text = "[ai.combat]\nprofile = \"instruct\"\n[music.playback]\ncrossfade_ms = 500\n[ai.optimization]\nquant = \"sul_quant\"\n";
        let review = review(text, R0).unwrap();
        assert!(review.problems.is_empty(), "{:?}", review.problems);
        for rule in ["4.2#14", "5.1#M15", "4.2#24"] {
            assert!(
                review.notes.iter().any(|n| n.contains(rule)),
                "{rule} not printed: {:?}",
                review.notes
            );
        }
    }

    #[test]
    fn a_syntax_error_has_a_line_and_never_the_text() {
        let error = review(
            "[webhook]\nurl = \"https://discord.com/api/webhooks/SECRETSECRET\"\nx = = 1\n",
            R0,
        )
        .unwrap_err();
        assert_eq!(error.line, 3);
        assert!(!format!("{error}").contains("SECRETSECRET"));
    }

    #[test]
    fn what_the_gate_prints_never_holds_a_value_from_the_file() {
        let text = "[net.search]\nbackend = \"SECRET_BACKEND\"\n[vault]\nextra_paths = [\"C:/Users/SECRET_PERSON\"]\n";
        let review = review(text, R0).unwrap();
        assert!(!review.problems.is_empty());
        let shown = format!("{:?} {:?}", review.notes, review.problems);
        assert!(
            !shown.contains("SECRET_BACKEND") && !shown.contains("SECRET_PERSON"),
            "{shown}"
        );
    }

    #[test]
    fn the_gate_fails_on_a_problem_and_passes_a_clean_file() {
        assert!(
            check_text(
                "test.toml",
                "[audio.dsp]\nstability_check_on_load = true\n",
                "R0"
            )
            .is_ok()
        );
        assert!(check_text("test.toml", "[frame_gen]\nbase_fps_gate = 10\n", "R0").is_err());
        assert!(check_text("test.toml", "x = = 1\n", "R0").is_err());
    }

    #[test]
    fn a_missing_file_is_not_an_error_and_a_file_that_is_there_is_read() {
        let dir = tempfile_dir();
        assert!(check(&dir.join("absent.toml"), "R0").is_ok());
        std::fs::write(dir.join("config.toml"), "[frame_gen]\nbase_fps_gate = 10\n").unwrap();
        assert!(check(&dir.join("config.toml"), "R0").is_err());
        std::fs::write(dir.join("config.toml"), "").unwrap();
        assert!(check(&dir.join("config.toml"), "R0").is_ok());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_shipped_file_that_turns_on_a_gated_toggle_is_a_problem() {
        // In a CI run no gate has passed, and a shipped file must not depend on one that has.
        let review = review("[features.ai]\nplanner_split = true\n", ReleaseClass::R2).unwrap();
        assert_eq!(review.problems.len(), 1, "{:?}", review.problems);
        assert!(
            review.problems[0].starts_with("toggle#gate features.ai.planner_split: "),
            "{:?}",
            review.problems
        );
        // Turning a shipped toggle off, or leaving a gated one at its default, is fine.
        let review = self::review(
            "[features.launcher]\nsteam_ipc = false\n[features.ai]\nplanner_split = false\n[performance]\nenable_quantization = false\n",
            ReleaseClass::R2,
        )
        .unwrap();
        assert!(review.problems.is_empty(), "{:?}", review.problems);
    }

    #[test]
    fn a_shipped_file_with_a_toggle_from_a_later_release_is_a_problem_for_an_earlier_one() {
        let text = "[features.audio]\nrouting_matrix = true\n";
        let review = review(text, ReleaseClass::R0).unwrap();
        assert_eq!(review.problems.len(), 1, "{:?}", review.problems);
        assert!(
            review.problems[0].starts_with("toggle#release features.audio.routing_matrix: "),
            "{:?}",
            review.problems
        );
        // The release of the gate and the checked release decide: R1 sees the gate, not the release.
        let review = self::review(text, ReleaseClass::R1).unwrap();
        assert!(
            review.problems[0].starts_with("toggle#gate "),
            "{:?}",
            review.problems
        );
    }

    #[test]
    fn a_toggle_that_is_not_a_boolean_is_a_problem() {
        let review = review("[features.launcher]\nsteam_ipc = \"yes\"\n", R0).unwrap();
        assert_eq!(review.problems.len(), 1, "{:?}", review.problems);
        assert!(
            review.problems[0].starts_with("toggle#type "),
            "{:?}",
            review.problems
        );
    }

    #[test]
    fn toggles_the_registry_does_not_have_are_counted_and_printed_and_do_not_fail_the_gate() {
        let review = review("[features.audio]\nvoice_fx = true\nhrtf = false\n", R0).unwrap();
        assert!(review.problems.is_empty(), "{:?}", review.problems);
        assert_eq!(review.unregistered, 1);
        assert_eq!(review.toggles, 16);
        assert!(
            review
                .notes
                .iter()
                .any(|n| n.contains("toggle#unregistered") && n.contains("features.audio.voice_fx")),
            "{:?}",
            review.notes
        );
        assert!(check_text("test.toml", "[features.audio]\nvoice_fx = true\n", "R0").is_ok());
    }

    #[test]
    fn the_release_a_file_is_checked_as_is_named_r0_to_r4_and_nothing_else() {
        for (name, class) in [
            ("R0", ReleaseClass::R0),
            ("R1", ReleaseClass::R1),
            ("R2", ReleaseClass::R2),
            ("R3", ReleaseClass::R3),
            ("R4", ReleaseClass::R4),
        ] {
            assert_eq!(release_class(name), Some(class), "{name}");
        }
        for bad in ["", "r0", "R5", "R00", "R", "0", " R0", "R0 "] {
            assert_eq!(release_class(bad), None, "{bad:?}");
            assert!(check_text("test.toml", "", bad).is_err(), "{bad:?}");
        }
    }

    #[test]
    fn what_the_toggle_findings_print_never_holds_a_value_from_the_file() {
        let text = "[features.launcher]\nsteam_ipc = \"SECRET_TOGGLE\"\n[features.ai]\nplanner_split = true\n[features.spam]\n\"SECRET_NAME x\" = true\n";
        let review = review(text, ReleaseClass::R2).unwrap();
        assert!(!review.problems.is_empty());
        let shown = format!("{:?} {:?}", review.notes, review.problems);
        assert!(!shown.contains("SECRET_TOGGLE"), "{shown}");
        // A name the file chooses is printable and bounded, never its value; here the name itself is tidied.
        assert!(!shown.contains("SECRET_NAME x"), "{shown}");
    }

    fn tempfile_dir() -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "sul-xtask-compat-{}-{}",
            std::process::id(),
            line!()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }
}
