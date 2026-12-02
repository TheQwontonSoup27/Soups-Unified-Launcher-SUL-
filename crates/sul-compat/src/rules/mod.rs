//! The rules, in the order the spec gives them: the type pass, the cross-cutting rules (Ch. 1 §4.2), the matrix (§5) and
//! the layered VRAM ceiling (§4.2 #35, §5.3).
//!
//! Every rule is a small function of `(Config, Context)` that records what it found through [`Run`]. A rule that cannot be
//! applied because a fact it needs was not supplied records a skip and does not guess; a rule that finds the configuration
//! says nothing about its subject (a key with no default that the file does not set) has nothing to report and says so by
//! saying nothing. [`crate::coverage`] lists every rule of the spec, built or not.

use crate::code::CompatCode;
use crate::config::Config;
use crate::context::Context;
use crate::finding::{Effect, Finding, Outcome, Report, Setting, Skipped};
use crate::keys as k;
use sul_ipc_types::Tier1Event;

mod budget;
mod cross;
mod matrix;
mod types;

/// Runs every rule once.
pub(crate) fn run_all(config: &Config, context: &Context) -> Report {
    let mut run = Run::new(config, context);
    types::run(&mut run);
    cross::run(&mut run);
    matrix::run(&mut run);
    budget::run(&mut run);
    run.report
}

/// The state of one validation: the inputs, the `[compat]` switches, and the report being built.
pub(crate) struct Run<'a> {
    pub cfg: &'a Config,
    pub ctx: &'a Context,
    pub report: Report,
    /// `[compat] auto_disable_resolvable`: a conflict the validator can resolve is resolved (with a warning) when this is on,
    /// and rejected when it is off.
    resolve_conflicts: bool,
    /// `[compat] warn_missing_dependencies`.
    warn_missing: bool,
}

impl<'a> Run<'a> {
    fn new(cfg: &'a Config, ctx: &'a Context) -> Self {
        Self {
            cfg,
            ctx,
            report: Report::default(),
            // A switch of the wrong type is rejected by the type pass; it reads as its default here so the other rules
            // still run and the report is complete.
            resolve_conflicts: cfg.flag(&k::COMPAT_AUTO_DISABLE).unwrap_or(true),
            warn_missing: cfg.flag(&k::COMPAT_WARN_MISSING).unwrap_or(true),
        }
    }

    /// A rule was evaluated (it found something or it did not).
    pub fn ran(&mut self) {
        self.report.rules_run += 1;
    }

    /// A rule could not be evaluated because `missing` was not supplied. It does not count as run.
    pub fn skip(&mut self, rule: &'static str, missing: &'static str) {
        self.report.skipped.push(Skipped { rule, missing });
    }

    fn push(&mut self, finding: Finding) {
        self.report.findings.push(finding);
    }

    /// The configuration is rejected with `E_CFG`.
    pub fn cfg_error(&mut self, rule: &'static str, paths: &[&str], message: impl Into<String>) {
        self.push(finding(
            rule,
            Some(CompatCode::Cfg),
            Outcome::Reject,
            paths,
            message.into(),
        ));
    }

    /// As [`Self::cfg_error`], for a rule about a Tier 1 event.
    pub fn cfg_error_tier1(
        &mut self,
        rule: &'static str,
        paths: &[&str],
        tier1: Tier1Event,
        message: impl Into<String>,
    ) {
        let mut f = finding(
            rule,
            Some(CompatCode::Cfg),
            Outcome::Reject,
            paths,
            message.into(),
        );
        f.tier1 = Some(tier1.id());
        self.push(f);
    }

    /// The configuration is rejected with the rule's own code.
    pub fn reject(
        &mut self,
        rule: &'static str,
        code: CompatCode,
        paths: &[&str],
        message: impl Into<String>,
    ) {
        self.push(finding(
            rule,
            Some(code),
            Outcome::Reject,
            paths,
            message.into(),
        ));
    }

    pub fn warn(&mut self, rule: &'static str, paths: &[&str], message: impl Into<String>) {
        self.push(finding(rule, None, Outcome::Warn, paths, message.into()));
    }

    /// A missing dependency: a warning when `[compat] warn_missing_dependencies` is on, nothing when it is off.
    pub fn dependency(&mut self, rule: &'static str, paths: &[&str], message: impl Into<String>) {
        if self.warn_missing {
            self.warn(rule, paths, message);
        }
    }

    /// The launch needs the person's Tier 1 confirmation.
    pub fn confirm(
        &mut self,
        rule: &'static str,
        paths: &[&str],
        tier1: Option<Tier1Event>,
        message: impl Into<String>,
    ) {
        let mut f = finding(rule, None, Outcome::Confirm, paths, message.into());
        f.tier1 = tier1.map(Tier1Event::id);
        self.push(f);
    }

    /// A structural refusal. With `to`, the effective configuration has `path` set to that value; without it (a refusal about
    /// a game, which the configuration cannot hold) the finding only reports.
    pub fn refuse(
        &mut self,
        rule: &'static str,
        code: Option<CompatCode>,
        path: &str,
        to: Option<Setting>,
        message: impl Into<String>,
    ) {
        let mut f = finding(rule, code, Outcome::Refuse, &[path], message.into());
        f.effect = to.map(|to| Effect {
            path: path.to_owned(),
            to,
        });
        self.push(f);
    }

    /// A conflict the validator can settle by changing one value. With `[compat] auto_disable_resolvable` on, the value is
    /// changed in the effective configuration and the finding is a warning; with it off, the same conflict rejects the
    /// configuration.
    pub fn resolve(
        &mut self,
        rule: &'static str,
        code: Option<CompatCode>,
        path: &str,
        to: Setting,
        message: &str,
    ) {
        if self.resolve_conflicts {
            let mut f = finding(rule, code, Outcome::Resolved, &[path], message.to_owned());
            f.effect = Some(Effect {
                path: path.to_owned(),
                to,
            });
            self.push(f);
        } else {
            let message =
                format!("{message} (not resolved: `compat.auto_disable_resolvable` is off)");
            self.push(finding(
                rule,
                Some(code.unwrap_or(CompatCode::Cfg)),
                Outcome::Reject,
                &[path],
                message,
            ));
        }
    }
}

/// A finding with no effect and no Tier 1 event.
fn finding(
    rule: &'static str,
    code: Option<CompatCode>,
    outcome: Outcome,
    paths: &[&str],
    message: String,
) -> Finding {
    Finding {
        rule,
        code,
        outcome,
        paths: paths.iter().map(|p| (*p).to_owned()).collect(),
        message,
        effect: None,
        tier1: None,
    }
}
