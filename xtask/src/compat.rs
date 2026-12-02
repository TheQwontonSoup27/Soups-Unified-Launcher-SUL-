//! The compatibility validator (`sul-compat`) on the shipped `config.toml` (Ch. 1 §4.2 and §5).
//!
//! `cargo xtask config-check` and `pipeline` hand the text of the file to [`review`]. The validator needs facts the file cannot
//! hold: the game registry, the gates that passed on a machine, the release plan, the Tauri capabilities, a measured VRAM
//! footprint. A CI run has none of them and supplies none, so every rule that needs one is reported as skipped and none is
//! passed on a guess. What a shipped file may not do, whatever the machine: be rejected by a rule, or need a Tier 1
//! confirmation to launch (the spec wants the hardened WebView settings and the destructive-action invariant on in the shipped
//! file). Warnings, resolutions and skips are printed and do not fail the gate.
//!
//! The validator reports where a file is wrong and never echoes its text (a configuration holds secrets), and neither does this.

use crate::common::finish;
use miette::Result;
use std::path::Path;
use sul_compat::{Context, Outcome, coverage, validate_text};

/// What the gate prints and what it fails on.
#[derive(Debug, PartialEq, Eq)]
pub struct Review {
    /// One line per finding, skipped rule and VRAM line, as the validator's log writes them.
    pub notes: Vec<String>,
    /// A finding the shipped file may not have: `<rule> <paths>: <message>`.
    pub problems: Vec<String>,
    pub rules_run: u32,
    pub skipped: usize,
}

/// Runs the validator on `text` with no facts supplied. The only error is a syntax error.
pub fn review(text: &str) -> Result<Review, sul_compat::ConfigError> {
    let report = validate_text(text, &Context::default())?;
    let problems = report
        .findings
        .iter()
        .filter(|f| matches!(f.outcome, Outcome::Reject | Outcome::Confirm))
        .map(|f| format!("{} {}: {}", f.rule, f.paths.join(","), f.message))
        .collect();
    Ok(Review {
        notes: report.log_lines(),
        problems,
        rules_run: report.rules_run,
        skipped: report.skipped.len(),
    })
}

/// The `config-toml` gate, for a file that exists.
pub fn check_text(label: &str, text: &str) -> Result<()> {
    let review = match review(text) {
        Ok(review) => review,
        Err(error) => return finish("config-toml", &[format!("{label}: {error}")], String::new),
    };
    for note in &review.notes {
        println!("[xtask] config-toml: {note}");
    }
    let not_built = coverage::counts().not_built;
    finish("config-toml", &review.problems, || {
        format!(
            "{label} is valid TOML; the compatibility validator ran {} rules and skipped {} for lack of facts a CI run does not have (game registry, passed gates, release plan, Tauri capabilities, VRAM footprint); {not_built} items of Ch. 1 §4 and §5 are not built, and crates/sul-compat/src/coverage.rs says why",
            review.rules_run, review.skipped
        )
    })
}

/// The gate for the repository's own file, if there is one.
pub fn check(config: &Path) -> Result<()> {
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
    check_text(&config.display().to_string(), &raw)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_clean_file_has_no_problems_and_says_what_it_could_not_check() {
        let review = review("[audio.dsp]\nstability_check_on_load = true\n").unwrap();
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
        let review = review("[frame_gen]\nbase_fps_gate = 10\n").unwrap();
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
            let review = review(text).unwrap();
            assert_eq!(review.problems.len(), 1, "{text}: {:?}", review.problems);
        }
    }

    #[test]
    fn warnings_and_resolutions_are_printed_and_do_not_fail_the_gate() {
        // A fixed profile with the invariant on (a warning); a crossfade next to gapless (a resolution); sul_quant when no
        // gate has passed (a warning).
        let text = "[ai.combat]\nprofile = \"instruct\"\n[music.playback]\ncrossfade_ms = 500\n[ai.optimization]\nquant = \"sul_quant\"\n";
        let review = review(text).unwrap();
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
        let error =
            review("[webhook]\nurl = \"https://discord.com/api/webhooks/SECRETSECRET\"\nx = = 1\n")
                .unwrap_err();
        assert_eq!(error.line, 3);
        assert!(!format!("{error}").contains("SECRETSECRET"));
    }

    #[test]
    fn what_the_gate_prints_never_holds_a_value_from_the_file() {
        let text = "[net.search]\nbackend = \"SECRET_BACKEND\"\n[vault]\nextra_paths = [\"C:/Users/SECRET_PERSON\"]\n";
        let review = review(text).unwrap();
        assert!(!review.problems.is_empty());
        let shown = format!("{:?} {:?}", review.notes, review.problems);
        assert!(
            !shown.contains("SECRET_BACKEND") && !shown.contains("SECRET_PERSON"),
            "{shown}"
        );
    }

    #[test]
    fn the_gate_fails_on_a_problem_and_passes_a_clean_file() {
        assert!(check_text("test.toml", "[audio.dsp]\nstability_check_on_load = true\n").is_ok());
        assert!(check_text("test.toml", "[frame_gen]\nbase_fps_gate = 10\n").is_err());
        assert!(check_text("test.toml", "x = = 1\n").is_err());
    }

    #[test]
    fn a_missing_file_is_not_an_error_and_a_file_that_is_there_is_read() {
        let dir = tempfile_dir();
        assert!(check(&dir.join("absent.toml")).is_ok());
        std::fs::write(dir.join("config.toml"), "[frame_gen]\nbase_fps_gate = 10\n").unwrap();
        assert!(check(&dir.join("config.toml")).is_err());
        std::fs::write(dir.join("config.toml"), "").unwrap();
        assert!(check(&dir.join("config.toml")).is_ok());
        let _ = std::fs::remove_dir_all(&dir);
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
