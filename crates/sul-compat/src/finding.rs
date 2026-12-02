//! What the validator says: findings, and a report that can also say what the configuration comes to once resolved.
//!
//! A finding is built from static text, the paths the rule names and numbers. It never carries a value copied from the file
//! (a configuration can hold secrets) and never a game's title, so a report is safe to write to `compat.log` and to include in
//! a diagnostics bundle as it stands. The one dynamic part is a key name under `ai.speculative` or `features`, which the file
//! chooses; it is cut to a bounded length and any character outside letters, digits, `_`, `.` and `-` becomes `?` ([`tidy`]).

use crate::code::CompatCode;
use crate::config::Config;
use serde::Serialize;

/// What a finding means for the launch.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Outcome {
    /// The configuration is rejected and startup aborts (`E_CFG` or a rule's own code). Nothing degrades silently.
    Reject,
    /// A feature is refused and the rest continues (a structural refusal, a toggle from a later release). The finding carries
    /// the change that makes the refusal real.
    Refuse,
    /// A conflict the validator resolved by changing a value, with a warning. Only when `[compat] auto_disable_resolvable`
    /// is on; when it is off the same conflict is a `Reject`.
    Resolved,
    /// Worth knowing, nothing changed.
    Warn,
    /// Something the launch may not do without the person's Tier 1 confirmation.
    Confirm,
}

impl Outcome {
    /// The outcome as the compatibility log writes it.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Reject => "reject",
            Self::Refuse => "refuse",
            Self::Resolved => "resolved",
            Self::Warn => "warn",
            Self::Confirm => "confirm",
        }
    }
}

/// A value a rule sets in the effective configuration. Only values the rules themselves choose: never text from the file.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(untagged)]
pub enum Setting {
    Bool(bool),
    Text(&'static str),
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Effect {
    pub path: String,
    pub to: Setting,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Finding {
    /// The rule that raised it (`"4.2#6"`, `"5.1#M15"`, `"ES-1"`); see [`crate::coverage`] for what each cites.
    pub rule: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub code: Option<CompatCode>,
    pub outcome: Outcome,
    /// The configuration paths the finding is about.
    pub paths: Vec<String>,
    pub message: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub effect: Option<Effect>,
    /// The Tier 1-core event whose approval the finding is about (`"invariant:disable_destructive_action_always_thinking"`),
    /// so the caller can look the approval up in `tier1-approvals.json` before it opens a modal. Whether an earlier approval
    /// still stands is the approvals store's to say, not this crate's.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tier1: Option<&'static str>,
}

/// A rule that could not be applied because a fact it needs was not supplied (or the spec gives the key no default).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Skipped {
    pub rule: &'static str,
    pub missing: &'static str,
}

/// Where the VRAM footprint stands against the layered ceiling (rule 35). The ceiling is a cap, not a target: the headroom is
/// reported and never consumed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct VramLine {
    pub layer: &'static str,
    pub footprint_mb: u32,
    pub ceiling_mb: u32,
    /// Negative when over the ceiling.
    pub headroom_mb: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize)]
pub struct Report {
    pub findings: Vec<Finding>,
    pub skipped: Vec<Skipped>,
    pub vram: Option<VramLine>,
    pub rules_run: u32,
}

impl Report {
    /// Whether startup must abort.
    pub fn aborts(&self) -> bool {
        self.count(Outcome::Reject) > 0
    }

    /// Whether any finding needs the person's Tier 1 confirmation before the launch proceeds.
    pub fn needs_confirmation(&self) -> bool {
        self.count(Outcome::Confirm) > 0
    }

    pub fn count(&self, outcome: Outcome) -> usize {
        self.findings
            .iter()
            .filter(|f| f.outcome == outcome)
            .count()
    }

    pub fn of(&self, outcome: Outcome) -> impl Iterator<Item = &Finding> {
        self.findings.iter().filter(move |f| f.outcome == outcome)
    }

    /// The findings a rule raised.
    pub fn from_rule<'a>(&'a self, rule: &'a str) -> impl Iterator<Item = &'a Finding> {
        self.findings.iter().filter(move |f| f.rule == rule)
    }

    /// The configuration once the validator's own changes are made: every auto-resolution and every refusal applied. The
    /// file is not touched; the caller uses this as the effective configuration for the session. Rejections change nothing
    /// (a rejected configuration does not run).
    pub fn effective(&self, config: &Config) -> Config {
        let mut effective = config.clone();
        for finding in &self.findings {
            if !matches!(finding.outcome, Outcome::Resolved | Outcome::Refuse) {
                continue;
            }
            if let Some(effect) = &finding.effect {
                effective.set(
                    &effect.path,
                    match &effect.to {
                        Setting::Bool(b) => toml::Value::Boolean(*b),
                        Setting::Text(s) => toml::Value::String((*s).to_owned()),
                    },
                );
            }
        }
        effective
    }

    /// One line per finding, for `[compat] log_path` (`compat.log`): `[compat] <outcome> <rule> [<code>] <paths>: <message>`.
    /// Writing the file is the caller's: this crate does no I/O.
    pub fn log_lines(&self) -> Vec<String> {
        let mut lines: Vec<String> = self
            .findings
            .iter()
            .map(|f| {
                let code = f.code.map_or(String::new(), |c| format!(" {}", c.as_str()));
                let tier1 = f.tier1.map_or(String::new(), |id| format!(" [tier1 {id}]"));
                format!(
                    "[compat] {} {}{} {}: {}{}",
                    f.outcome.as_str(),
                    f.rule,
                    code,
                    f.paths.join(","),
                    f.message,
                    tier1
                )
            })
            .collect();
        for s in &self.skipped {
            lines.push(format!("[compat] skipped {}: {}", s.rule, s.missing));
        }
        if let Some(v) = &self.vram {
            lines.push(format!(
                "[compat] vram {}: {} MB of {} MB, headroom {} MB",
                v.layer, v.footprint_mb, v.ceiling_mb, v.headroom_mb
            ));
        }
        lines
    }
}

/// A key name the file chose, made safe to print: at most 80 characters, and anything but letters, digits, `_`, `.` and `-`
/// replaced by `?`.
pub fn tidy(name: &str) -> String {
    const MAX: usize = 80;
    let mut out: String = name
        .chars()
        .take(MAX)
        .map(|c| {
            if c.is_ascii_alphanumeric() || matches!(c, '_' | '.' | '-') {
                c
            } else {
                '?'
            }
        })
        .collect();
    if name.chars().count() > MAX {
        out.push('~');
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn finding(outcome: Outcome, effect: Option<Effect>) -> Finding {
        Finding {
            rule: "t",
            code: Some(CompatCode::Cfg),
            outcome,
            paths: vec!["a.b".into()],
            message: "m".into(),
            effect,
            tier1: None,
        }
    }

    #[test]
    fn only_a_reject_aborts_and_only_a_confirm_asks() {
        let mut r = Report::default();
        assert!(!r.aborts() && !r.needs_confirmation());
        for o in [Outcome::Refuse, Outcome::Resolved, Outcome::Warn] {
            r.findings.push(finding(o, None));
        }
        assert!(!r.aborts() && !r.needs_confirmation());
        r.findings.push(finding(Outcome::Confirm, None));
        assert!(!r.aborts() && r.needs_confirmation());
        r.findings.push(finding(Outcome::Reject, None));
        assert!(r.aborts());
        assert_eq!((r.count(Outcome::Reject), r.count(Outcome::Warn)), (1, 1));
        assert_eq!(r.of(Outcome::Refuse).count(), 1);
        assert_eq!(r.from_rule("t").count(), 5);
        assert_eq!(r.from_rule("x").count(), 0);
    }

    #[test]
    fn effective_applies_resolutions_and_refusals_and_nothing_else() {
        let cfg =
            Config::parse("[music.playback]\ngapless = true\nexclusive_mode = true\n").unwrap();
        let eff = |path: &str, to: Setting| {
            Some(Effect {
                path: path.into(),
                to,
            })
        };
        let mut r = Report::default();
        r.findings.push(finding(
            Outcome::Resolved,
            eff("music.playback.gapless", Setting::Bool(false)),
        ));
        r.findings.push(finding(
            Outcome::Refuse,
            eff("features.x.y", Setting::Bool(false)),
        ));
        // A warning or a rejection that carries an effect (it should not) is not applied.
        r.findings.push(finding(
            Outcome::Warn,
            eff("music.playback.exclusive_mode", Setting::Bool(false)),
        ));
        r.findings.push(finding(
            Outcome::Reject,
            eff("emu.gb.core", Setting::Text("libretro_gambatte")),
        ));
        let after = r.effective(&cfg);
        assert_eq!(
            after.get("music.playback.gapless"),
            Some(&toml::Value::Boolean(false))
        );
        assert_eq!(
            after.get("features.x.y"),
            Some(&toml::Value::Boolean(false))
        );
        assert_eq!(
            after.get("music.playback.exclusive_mode"),
            Some(&toml::Value::Boolean(true))
        );
        assert_eq!(after.get("emu.gb.core"), None);
        // The input is not changed.
        assert_eq!(
            cfg.get("music.playback.gapless"),
            Some(&toml::Value::Boolean(true))
        );
        // A text effect.
        let mut t = Report::default();
        t.findings.push(finding(
            Outcome::Resolved,
            eff("emu.gb.core", Setting::Text("libretro_gambatte")),
        ));
        assert_eq!(
            t.effective(&cfg).get("emu.gb.core"),
            Some(&toml::Value::String("libretro_gambatte".into()))
        );
    }

    #[test]
    fn the_log_has_one_line_per_finding_then_the_skips_and_the_vram_line() {
        let mut r = Report::default();
        r.findings.push(finding(Outcome::Reject, None));
        r.skipped.push(Skipped {
            rule: "4.2#5",
            missing: "the Tauri capabilities were not read",
        });
        r.vram = Some(VramLine {
            layer: "idle",
            footprint_mb: 400,
            ceiling_mb: 500,
            headroom_mb: 100,
        });
        assert_eq!(
            r.log_lines(),
            vec![
                "[compat] reject t E_CFG a.b: m".to_owned(),
                "[compat] skipped 4.2#5: the Tauri capabilities were not read".to_owned(),
                "[compat] vram idle: 400 MB of 500 MB, headroom 100 MB".to_owned(),
            ]
        );
        // A finding with no code has none in its line.
        let mut n = finding(Outcome::Warn, None);
        n.code = None;
        let mut q = Report::default();
        q.findings.push(n);
        assert_eq!(q.log_lines(), vec!["[compat] warn t a.b: m".to_owned()]);
        // A finding about a Tier 1 event names it, so the caller can find the approval.
        let mut t = finding(Outcome::Confirm, None);
        t.code = None;
        t.tier1 = Some("webview:disable_isolation_pattern");
        let mut u = Report::default();
        u.findings.push(t);
        assert_eq!(
            u.log_lines(),
            vec!["[compat] confirm t a.b: m [tier1 webview:disable_isolation_pattern]".to_owned()]
        );
    }

    #[test]
    fn a_report_serialises_with_codes_as_their_ledger_names() {
        let mut r = Report::default();
        r.findings.push(finding(
            Outcome::Reject,
            Some(Effect {
                path: "x".into(),
                to: Setting::Text("y"),
            }),
        ));
        let json = serde_json::to_string(&r).unwrap();
        assert!(
            json.contains(r#""code":"E_CFG""#) && json.contains(r#""outcome":"reject""#),
            "{json}"
        );
        assert!(json.contains(r#""to":"y""#), "{json}");
    }

    #[test]
    fn a_key_the_file_chose_is_made_safe_to_print() {
        assert_eq!(tidy("combat_chain"), "combat_chain");
        assert_eq!(tidy("a\nb\"c d"), "a?b?c?d");
        assert_eq!(tidy("é"), "?");
        let long = tidy(&"x".repeat(500));
        assert_eq!(long.chars().count(), 81);
        assert!(long.ends_with('~'));
        assert_eq!(tidy(&"x".repeat(80)), "x".repeat(80));
    }
}
