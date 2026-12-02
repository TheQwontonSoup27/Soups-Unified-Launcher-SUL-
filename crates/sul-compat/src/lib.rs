//! `sul-compat`: the compatibility validator of Ch. 1 §4 and §5 (gates A.115 and A.117).
//!
//! It reads `config.toml` as a table, applies the rules of the spec's validator and matrix, and returns a [`Report`]:
//! what was found, what the configuration comes to once the validator's own changes are made ([`Report::effective`]), what
//! could not be checked and why ([`Report::skipped`]), and where the VRAM footprint stands against the layered ceiling. It
//! does no I/O: the caller reads the file, gathers the facts the file cannot hold ([`Context`]: the game registry, the gates
//! that passed, the release plan, the devices) and writes the log ([`Report::log_lines`]).
//!
//! ```
//! use sul_compat::{validate, Config, Context};
//!
//! let config = Config::parse("[frame_gen]\nbase_fps_gate = 20\n").unwrap();
//! let report = validate(&config, &Context::default());
//! assert!(report.aborts());
//! assert_eq!(report.findings[0].rule, "4.2#7");
//! ```
//!
//! ## What is built, and what is not
//!
//! [`coverage::ENTRIES`] lists every item of §4.2 (35 rules), §5.1 (28 conflicts), §5.2 (23 dependency chains), §5.3 to §5.6
//! and gives each a status and, where it is not built, the reason. In short: a rule is built when the keys it reads are
//! defined by a chapter and the facts it needs are either in the configuration or in the [`Context`]. It is not built when it
//! names a key no chapter defines (this crate does not invent one), when it needs a fact only the running system has, when
//! it needs the release plan (`releases.md` is a placeholder, D-150), or when the module that owns the behaviour decides it
//! at run time. The module chapters' own rules (A-*, B-*, M-*, and so on) are not here yet: they plug in as the modules are
//! built.
//!
//! ## Rules that go beyond the spec's words
//!
//! They are the places where the spec disagrees with itself or is silent, and each is recorded in decision D-161:
//! contexts must be strictly larger, not merely not smaller (Gate A writes `>`); a ring of three slots is enough for
//! run-ahead of two frames (rule ES-1; the matrix row also says four); a per-game frame-generation engine that is not
//! `"off"` on a kernel-level title is rejected whether or not the global switch is on (Ch. 3 says the validator rejects it);
//! `refuse_over_budget_pct` is bounded to 0..=100; `auto_disable_resolvable = false` turns every resolvable conflict into a
//! rejection; a `[features]` entry that is not a boolean is rejected rather than read as off.
//!
//! ## What a finding never holds
//!
//! A value copied from the file, or a game's name. Findings are built from fixed text, the registered key paths, counts, and
//! the key names the file chose under `[features]` and `[ai.speculative]`, made printable by [`finding::tidy`]. A report can
//! be written to `compat.log` and into the diagnostics bundle as it stands.

#![forbid(unsafe_code)]

pub mod code;
pub mod config;
pub mod context;
pub mod coverage;
pub mod finding;
pub mod keys;
mod rules;

pub use code::CompatCode;
pub use config::{Config, ConfigError};
pub use context::{Context, DeviceFacts, GameFacts, ReleasePlan, RuntimeState};
pub use finding::{Effect, Finding, Outcome, Report, Setting, Skipped, VramLine};

/// Validates a configuration against the spec's rules and the facts in `context`.
pub fn validate(config: &Config, context: &Context) -> Report {
    rules::run_all(config, context)
}

/// Parses `text` as `config.toml` and validates it. A syntax error is the only error: everything else is in the report.
pub fn validate_text(text: &str, context: &Context) -> Result<Report, ConfigError> {
    Ok(validate(&Config::parse(text)?, context))
}
