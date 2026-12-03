//! Resolution: what a configuration turns on, once everything that can say no has been asked.
//!
//! The order is fixed and every step can only turn a toggle off, never on:
//!
//! 1. **The file.** A boolean at the toggle's path is the person's setting; no value means the registry's default; any other
//!    type means the toggle is off and the configuration is rejected (`E_CFG`, once: the validator may have said so already).
//! 2. **The compatibility validator.** [`sul_compat::validate`] runs on the same configuration and its effective
//!    configuration (every refusal and automatic resolution applied) is read for the toggle. A toggle it switched off is off,
//!    whatever the file says.
//! 3. **The release class.** A toggle introduced by a later class than the installed binary is off, with
//!    `E_RELEASE_FEATURE_MISMATCH` (the ledger: "the feature is disabled and a warning is emitted").
//! 4. **The gate.** A gated toggle is off until its gate is in [`Context::gates_passed`]. A `[performance]` toggle shows "on"
//!    but falls back ([`State::intent`] is true, [`State::on`] is false): "use it if available", not "force it".
//! 5. **The approval.** An opt-in toggle is off until its Tier 1 event is in the [`Approvals`] given. Before that the report
//!    carries a `Confirm` finding naming the event, so the caller can open the modal and reload with the approval.
//!
//! Only the first of steps 3 to 5 that applies is reported, so a toggle that is later than the release and also gated is
//! one finding, not three. A fact that is missing is a fact that is false: no gates passed and no approvals means nothing
//! gated or opt-in is on. Nothing here reads a file, a clock or the network.
//!
//! A finding holds a registry path (written in this crate, never taken from the file), a gate id, a release class or a count.
//! The only names the file chooses are those of unregistered toggles, and they go through [`tidy`] and are capped.

use crate::registry::{Group, Registry, Toggle};
use std::collections::BTreeSet;
use sul_compat::finding::tidy;
use sul_compat::{CompatCode, Config, Context, Effect, Finding, Outcome, Report, Setting};
use sul_ipc_types::ReleaseClass;
use toml::Value;

/// The Tier 1 approvals the person has given: the ids of the events (`ai:enable_local_uncensored`), as the approvals store
/// records them. Whether an approval still stands is that store's to say; this crate is handed the set that does.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Approvals(BTreeSet<String>);

impl Approvals {
    pub fn from_ids<I, S>(ids: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
    {
        Self(ids.into_iter().map(Into::into).collect())
    }

    pub fn contains(&self, id: &str) -> bool {
        self.0.contains(id)
    }

    pub fn len(&self) -> usize {
        self.0.len()
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}

/// Why a toggle is what it is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Reason {
    /// No configuration has been loaded: everything is off.
    NotLoaded,
    /// The file does not set it and nothing stops it: the registry's default.
    Default,
    /// The file sets it and nothing stops it.
    Set,
    /// The file's value is not a boolean: off, and the configuration is rejected.
    Invalid,
    /// The compatibility validator switched it off.
    Compat,
    /// It belongs to a later release class than the installed binary.
    Release,
    /// Its gate has not passed.
    Gate,
    /// It is opt-in and its Tier 1 event has not been approved.
    Approval,
}

/// One toggle's answer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct State {
    /// What the configuration asks for (the file's value, else the default). False for a non-boolean value.
    pub intent: bool,
    /// What the program must do. Never true unless every step above allowed it.
    pub on: bool,
    pub reason: Reason,
}

impl State {
    pub(crate) const OFF: Self = Self {
        intent: false,
        on: false,
        reason: Reason::NotLoaded,
    };
}

/// The most unregistered names a resolution lists (the count is exact; the list is capped so a hostile file cannot grow it).
pub const UNREGISTERED_LISTED: usize = 64;
/// How many of those the finding itself names.
const UNREGISTERED_NAMED: usize = 5;

/// What resolving a configuration came to. Nothing has been applied: [`crate::Toggles::reload`] does that.
#[derive(Debug, Clone)]
pub struct Resolution {
    /// The validator's report with this crate's findings added after it, in registry order.
    pub report: Report,
    /// One state per registry row, in registry order.
    pub states: Vec<State>,
    /// The configuration after the validator's changes and this crate's: every toggle that was asked for and is off is false.
    pub effective: Config,
    /// Names under `[features]` and `[performance]` that the file sets to `true` and the registry does not have, made
    /// printable and capped at [`UNREGISTERED_LISTED`]. They are off.
    pub unregistered: Vec<String>,
    /// How many there were, exactly.
    pub unregistered_count: usize,
}

impl Resolution {
    /// Whether startup must abort (a rejection from the validator or from this crate).
    pub fn aborts(&self) -> bool {
        self.report.aborts()
    }
}

fn finding(
    rule: &'static str,
    code: Option<CompatCode>,
    outcome: Outcome,
    row: &Toggle,
    message: String,
    forced_off: bool,
    tier1: Option<&'static str>,
) -> Finding {
    Finding {
        rule,
        code,
        outcome,
        paths: vec![row.path.to_owned()],
        message,
        effect: forced_off.then(|| Effect {
            path: row.path.to_owned(),
            to: Setting::Bool(false),
        }),
        tier1,
    }
}

/// Whether the validator already rejected this path (its own key registry covers some toggles), so the same mistake is not
/// reported twice.
fn already_rejected(report: &Report, path: &str) -> bool {
    report
        .of(Outcome::Reject)
        .any(|f| f.paths.iter().any(|p| p == path))
}

/// The first of release, gate and approval that stops a toggle the configuration asks for. `None`: nothing stops it.
fn limit(
    row: &Toggle,
    installed: ReleaseClass,
    ctx: &Context,
    approvals: &Approvals,
) -> Option<(State, Finding)> {
    let off = |reason| State {
        intent: true,
        on: false,
        reason,
    };
    if let Some(since) = row.since.filter(|since| *since > installed) {
        return Some((
            off(Reason::Release),
            finding(
                "toggle#release",
                Some(CompatCode::ReleaseFeatureMismatch),
                Outcome::Refuse,
                row,
                format!(
                    "{} first ships in {since:?} and this binary is {installed:?}: the toggle is switched off",
                    row.path
                ),
                true,
                None,
            ),
        ));
    }
    if let Some(gate) = row.gate.filter(|gate| !ctx.gate_passed(gate)) {
        let (outcome, message) = match row.group {
            Group::Feature => (
                Outcome::Refuse,
                format!(
                    "{} is gated on {gate}, which has not passed: the toggle stays off",
                    row.path
                ),
            ),
            Group::Performance => (
                Outcome::Warn,
                format!(
                    "{} is gated on {gate}, which has not passed: it reads as on and falls back until the gate passes",
                    row.path
                ),
            ),
        };
        return Some((
            off(Reason::Gate),
            finding(
                "toggle#gate",
                None,
                outcome,
                row,
                message,
                row.group == Group::Feature,
                None,
            ),
        ));
    }
    if let Some(event) = row.approval.filter(|event| !approvals.contains(event)) {
        return Some((
            off(Reason::Approval),
            finding(
                "toggle#approval",
                None,
                Outcome::Confirm,
                row,
                format!(
                    "{} is opt-in: enabling it needs the Tier 1 approval {event}, and it stays off until then",
                    row.path
                ),
                false,
                Some(event),
            ),
        ));
    }
    None
}

pub(crate) fn resolve(
    registry: &Registry,
    installed: ReleaseClass,
    config: &Config,
    ctx: &Context,
    approvals: &Approvals,
) -> Resolution {
    let mut report = sul_compat::validate(config, ctx);
    let after_compat = report.effective(config);
    let mut effective = after_compat.clone();
    let mut states = Vec::with_capacity(registry.len());
    let mut found = Vec::new();

    for row in registry.iter() {
        let set = match config.get(row.path) {
            None => None,
            Some(Value::Boolean(value)) => Some(*value),
            Some(_) => {
                states.push(State {
                    intent: false,
                    on: false,
                    reason: Reason::Invalid,
                });
                effective.set(row.path, Value::Boolean(false));
                if !already_rejected(&report, row.path) {
                    found.push(finding(
                        "toggle#type",
                        Some(CompatCode::Cfg),
                        Outcome::Reject,
                        row,
                        format!("{} must be true or false", row.path),
                        false,
                        None,
                    ));
                }
                continue;
            }
        };
        let intent = set.unwrap_or(row.default);
        let base = if set.is_some() {
            Reason::Set
        } else {
            Reason::Default
        };
        if !intent {
            states.push(State {
                intent: false,
                on: false,
                reason: base,
            });
            continue;
        }
        if after_compat.get(row.path) == Some(&Value::Boolean(false)) {
            states.push(State {
                intent: true,
                on: false,
                reason: Reason::Compat,
            });
            continue;
        }
        match limit(row, installed, ctx, approvals) {
            Some((state, finding)) => {
                effective.set(row.path, Value::Boolean(false));
                states.push(state);
                found.push(finding);
            }
            None => states.push(State {
                intent: true,
                on: true,
                reason: base,
            }),
        }
    }

    let mut names = Vec::new();
    let mut count = 0usize;
    for prefix in [Group::Feature.prefix(), Group::Performance.prefix()] {
        for (path, value) in config.leaves(prefix) {
            if matches!(value, Value::Boolean(true)) && registry.id(&path).is_none() {
                count += 1;
                if names.len() < UNREGISTERED_LISTED {
                    names.push(tidy(&path));
                }
            }
        }
    }
    if count > 0 {
        found.push(Finding {
            rule: "toggle#unregistered",
            code: None,
            outcome: Outcome::Warn,
            paths: names.iter().take(UNREGISTERED_NAMED).cloned().collect(),
            message: format!(
                "{count} toggle(s) set to true are not in the registry and stay off (this binary does not have their classification yet)"
            ),
            effect: None,
            tier1: None,
        });
    }

    report.findings.extend(found);
    Resolution {
        report,
        states,
        effective,
        unregistered: names,
        unregistered_count: count,
    }
}
