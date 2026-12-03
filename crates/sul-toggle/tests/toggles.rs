//! What `sul-toggle` decides, through its public API only.
//!
//! The table of rows is checked in `src/registry.rs`; here a configuration, some facts and some approvals go in, and the
//! states, findings and the live handle's behaviour come out. The exhaustive test at the end compares every built-in row
//! against a one-line oracle over every combination of setting, gate, approval and installed release.

use std::collections::BTreeSet;
use std::sync::atomic::{AtomicBool, Ordering};
use sul_compat::{CompatCode, Config, Context, DeviceFacts, Outcome};
use sul_ipc_types::ReleaseClass;
use sul_toggle::{Approvals, Group, Reason, Registry, Resolution, State, Toggle, Toggles};

const STEAM_IPC: &str = "features.launcher.steam_ipc";
const STEAM_LIB: &str = "features.launcher.steam_library_parsing";
const SHADOW: &str = "features.telemetry.save_shadowing";
const ROUTING: &str = "features.audio.routing_matrix";
const PLANNER: &str = "features.ai.planner_split";
const UNCENSORED: &str = "features.ai.uncensored";
const LOCAL_UNCENSORED: &str = "features.ai.local_uncensored";
const PERF_QUANT: &str = "performance.enable_quantization";

fn cfg(text: &str) -> Config {
    Config::parse(text).expect("the test configuration is valid TOML")
}

fn gates(passed: &[&str]) -> Context {
    Context {
        gates_passed: passed.iter().map(|g| (*g).to_owned()).collect(),
        ..Context::default()
    }
}

fn toggles(installed: ReleaseClass) -> Toggles {
    Toggles::builtin(installed).expect("the built-in table is valid")
}

fn state(t: &Toggles, res: &Resolution, path: &str) -> State {
    let index = t
        .registry()
        .iter()
        .position(|row| row.path == path)
        .expect("the path is in the registry");
    res.states[index]
}

fn about<'a>(res: &'a Resolution, rule: &'a str, path: &str) -> Vec<&'a sul_compat::Finding> {
    res.report
        .from_rule(rule)
        .filter(|f| f.paths.iter().any(|p| p == path))
        .collect()
}

fn none() -> Approvals {
    Approvals::default()
}

// ---- nothing is on before a configuration is loaded -------------------------------------------------------------------

#[test]
fn before_the_first_load_every_toggle_is_off_even_the_shipped_ones() {
    let t = toggles(ReleaseClass::R4);
    let snap = t.snapshot();
    assert_eq!(snap.generation(), 0);
    assert!(!t.is_on(STEAM_IPC) && !t.is_on(PERF_QUANT));
    assert!(
        snap.iter()
            .all(|(_, s)| !s.on && !s.intent && s.reason == Reason::NotLoaded),
        "{:?}",
        snap.iter().collect::<Vec<_>>()
    );
    assert_eq!(snap.iter().count(), t.registry().len());
}

// ---- defaults and the file's own setting ------------------------------------------------------------------------------

#[test]
fn an_empty_file_gives_the_defaults() {
    let t = toggles(ReleaseClass::R3);
    let res = t.resolve(&cfg(""), &Context::default(), &none());
    for path in [STEAM_IPC, STEAM_LIB, SHADOW, PERF_QUANT] {
        assert_eq!(
            state(&t, &res, path),
            State {
                intent: true,
                on: true,
                reason: Reason::Default
            },
            "{path}"
        );
    }
    for path in [ROUTING, PLANNER, UNCENSORED, LOCAL_UNCENSORED] {
        assert_eq!(
            state(&t, &res, path),
            State {
                intent: false,
                on: false,
                reason: Reason::Default
            },
            "{path}"
        );
    }
    // Nothing needed saying: a default configuration has no findings from this crate.
    assert!(res.report.findings.is_empty(), "{:?}", res.report.findings);
    assert_eq!(res.unregistered_count, 0);
    assert!(!res.aborts());
}

#[test]
fn the_file_can_turn_a_shipped_toggle_off_and_it_stays_off() {
    let t = toggles(ReleaseClass::R0);
    let res = t.resolve(
        &cfg(
            "[features.launcher]\nsteam_ipc = false\n[performance]\nenable_quantization = false\n",
        ),
        &Context::default(),
        &none(),
    );
    for path in [STEAM_IPC, PERF_QUANT] {
        assert_eq!(
            state(&t, &res, path),
            State {
                intent: false,
                on: false,
                reason: Reason::Set
            },
            "{path}"
        );
    }
    // The other shipped toggles are untouched.
    assert!(state(&t, &res, STEAM_LIB).on);
    assert!(res.report.findings.is_empty());
}

#[test]
fn setting_a_shipped_toggle_to_true_is_the_setting_not_the_default() {
    let t = toggles(ReleaseClass::R0);
    let res = t.resolve(
        &cfg("[features.launcher]\nsteam_ipc = true\n"),
        &Context::default(),
        &none(),
    );
    assert_eq!(
        state(&t, &res, STEAM_IPC),
        State {
            intent: true,
            on: true,
            reason: Reason::Set
        }
    );
}

// ---- the gate ---------------------------------------------------------------------------------------------------------

#[test]
fn a_gated_feature_the_file_turns_on_stays_off_until_its_gate_passes() {
    let t = toggles(ReleaseClass::R2);
    let config = cfg("[features.ai]\nplanner_split = true\n");
    let res = t.resolve(&config, &Context::default(), &none());
    assert_eq!(
        state(&t, &res, PLANNER),
        State {
            intent: true,
            on: false,
            reason: Reason::Gate
        }
    );
    let found = about(&res, "toggle#gate", PLANNER);
    assert_eq!(found.len(), 1, "{:?}", res.report.findings);
    let f = found[0];
    assert_eq!(f.outcome, Outcome::Refuse);
    assert_eq!(f.code, None);
    assert!(f.message.contains("A.47"), "{}", f.message);
    assert_eq!(f.effect.as_ref().map(|e| e.path.as_str()), Some(PLANNER));
    // The effective configuration says off, and the file's own value is untouched.
    assert_eq!(
        res.effective.get(PLANNER),
        Some(&toml::Value::Boolean(false))
    );
    assert_eq!(config.get(PLANNER), Some(&toml::Value::Boolean(true)));
    assert!(!res.aborts());

    // The gate passes: on.
    let res = t.resolve(&config, &gates(&["A.47"]), &none());
    assert_eq!(
        state(&t, &res, PLANNER),
        State {
            intent: true,
            on: true,
            reason: Reason::Set
        }
    );
    assert!(res.report.findings.is_empty());
    assert_eq!(
        res.effective.get(PLANNER),
        Some(&toml::Value::Boolean(true))
    );
    // A different gate does not do.
    let res = t.resolve(&config, &gates(&["A.87", "A.470", "A.4"]), &none());
    assert!(!state(&t, &res, PLANNER).on);
}

#[test]
fn a_gated_performance_toggle_reads_as_on_and_falls_back() {
    // The spec's one place where "on" and a gate meet: no gate in the built-in rows is on a performance toggle yet, so the
    // table is built here.
    let registry = Registry::new(vec![Toggle {
        path: "performance.audio.hrtf_fast_path",
        group: Group::Performance,
        default: true,
        gate: Some("A.12"),
        approval: None,
        since: None,
        spec: "test",
    }])
    .unwrap();
    let t = Toggles::new(registry, ReleaseClass::R1);
    let res = t.resolve(&cfg(""), &Context::default(), &none());
    assert_eq!(
        res.states[0],
        State {
            intent: true,
            on: false,
            reason: Reason::Gate
        }
    );
    let f = &res.report.from_rule("toggle#gate").collect::<Vec<_>>()[0].clone();
    // A fall-back is a warning with no effect on the configuration's value; the validator's rules are not triggered.
    assert_eq!(f.outcome, Outcome::Warn);
    assert!(f.effect.is_none());
    assert!(f.message.contains("falls back"), "{}", f.message);
    assert!(!res.aborts());
    // Once the gate has passed it is on.
    let res = t.resolve(&cfg(""), &gates(&["A.12"]), &none());
    assert_eq!(
        res.states[0],
        State {
            intent: true,
            on: true,
            reason: Reason::Default
        }
    );
}

// ---- the release class ------------------------------------------------------------------------------------------------

#[test]
fn a_feature_from_a_later_release_is_off_with_the_release_mismatch_code() {
    // routing_matrix first ships in R1. Its gate has passed, so only the release can be the reason.
    let t = toggles(ReleaseClass::R0);
    let res = t.resolve(
        &cfg("[features.audio]\nrouting_matrix = true\n"),
        &gates(&["A.87"]),
        &none(),
    );
    assert_eq!(
        state(&t, &res, ROUTING),
        State {
            intent: true,
            on: false,
            reason: Reason::Release
        }
    );
    let found = about(&res, "toggle#release", ROUTING);
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].outcome, Outcome::Refuse);
    assert_eq!(found[0].code, Some(CompatCode::ReleaseFeatureMismatch));
    assert_eq!(
        found[0].effect.as_ref().map(|e| e.path.as_str()),
        Some(ROUTING)
    );
    assert!(
        found[0].message.contains("R1") && found[0].message.contains("R0"),
        "{}",
        found[0].message
    );
    assert_eq!(
        res.effective.get(ROUTING),
        Some(&toml::Value::Boolean(false))
    );
    assert!(
        !res.aborts(),
        "a release mismatch disables the feature and the launch goes on"
    );

    // The release in which it first ships is enough (the comparison is strict).
    let t = toggles(ReleaseClass::R1);
    let res = t.resolve(
        &cfg("[features.audio]\nrouting_matrix = true\n"),
        &gates(&["A.87"]),
        &none(),
    );
    assert!(state(&t, &res, ROUTING).on);
    assert!(about(&res, "toggle#release", ROUTING).is_empty());
    // And so is a later one.
    let t = toggles(ReleaseClass::R4);
    let res = t.resolve(
        &cfg("[features.audio]\nrouting_matrix = true\n"),
        &gates(&["A.87"]),
        &none(),
    );
    assert!(state(&t, &res, ROUTING).on);
}

#[test]
fn a_toggle_that_is_later_and_gated_is_one_finding_the_release() {
    let t = toggles(ReleaseClass::R0);
    let res = t.resolve(
        &cfg("[features.audio]\nrouting_matrix = true\n"),
        &Context::default(),
        &none(),
    );
    assert_eq!(state(&t, &res, ROUTING).reason, Reason::Release);
    assert_eq!(about(&res, "toggle#release", ROUTING).len(), 1);
    assert!(about(&res, "toggle#gate", ROUTING).is_empty());
    assert!(about(&res, "toggle#approval", ROUTING).is_empty());
}

// ---- the approval -----------------------------------------------------------------------------------------------------

#[test]
fn an_opt_in_feature_needs_its_gate_and_then_its_tier_1_approval() {
    let t = toggles(ReleaseClass::R3);
    let config = cfg("[features.ai]\nlocal_uncensored = true\n");

    // Gate not passed: the gate is the reason, and nobody is asked to approve something that cannot run.
    let res = t.resolve(
        &config,
        &Context::default(),
        &Approvals::from_ids(["ai:enable_local_uncensored"]),
    );
    assert_eq!(state(&t, &res, LOCAL_UNCENSORED).reason, Reason::Gate);
    assert!(about(&res, "toggle#approval", LOCAL_UNCENSORED).is_empty());
    assert!(!res.report.needs_confirmation());

    // Gate passed, not approved: off, and a Confirm names the event.
    let res = t.resolve(&config, &gates(&["A.145"]), &none());
    assert_eq!(
        state(&t, &res, LOCAL_UNCENSORED),
        State {
            intent: true,
            on: false,
            reason: Reason::Approval
        }
    );
    let found = about(&res, "toggle#approval", LOCAL_UNCENSORED);
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].outcome, Outcome::Confirm);
    assert_eq!(found[0].tier1, Some("ai:enable_local_uncensored"));
    // Nothing is changed in the configuration for a question that is still open.
    assert!(found[0].effect.is_none());
    assert!(res.report.needs_confirmation());
    assert!(
        !res.aborts(),
        "a pending confirmation does not abort the launch"
    );
    assert_eq!(
        res.effective.get(LOCAL_UNCENSORED),
        Some(&toml::Value::Boolean(false))
    );

    // Approved: on. Another event's approval does not do.
    let res = t.resolve(
        &config,
        &gates(&["A.145"]),
        &Approvals::from_ids(["ai:enable_uncensored"]),
    );
    assert!(!state(&t, &res, LOCAL_UNCENSORED).on);
    let res = t.resolve(
        &config,
        &gates(&["A.145"]),
        &Approvals::from_ids(["ai:enable_local_uncensored"]),
    );
    assert_eq!(
        state(&t, &res, LOCAL_UNCENSORED),
        State {
            intent: true,
            on: true,
            reason: Reason::Set
        }
    );
    assert!(!res.report.needs_confirmation());
}

#[test]
fn an_approval_without_the_setting_turns_nothing_on() {
    let t = toggles(ReleaseClass::R3);
    let res = t.resolve(
        &cfg(""),
        &gates(&["A.144", "A.145"]),
        &Approvals::from_ids(["ai:enable_uncensored", "ai:enable_local_uncensored"]),
    );
    assert!(!state(&t, &res, UNCENSORED).on && !state(&t, &res, LOCAL_UNCENSORED).on);
    assert!(res.report.findings.is_empty());
}

// ---- a value that is not a boolean ------------------------------------------------------------------------------------

#[test]
fn a_toggle_that_is_not_a_boolean_is_off_and_rejects_the_configuration() {
    let t = toggles(ReleaseClass::R0);
    let res = t.resolve(
        &cfg("[features.launcher]\nsteam_ipc = \"yes\"\n"),
        &Context::default(),
        &none(),
    );
    assert_eq!(
        state(&t, &res, STEAM_IPC),
        State {
            intent: false,
            on: false,
            reason: Reason::Invalid
        }
    );
    let found = about(&res, "toggle#type", STEAM_IPC);
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].outcome, Outcome::Reject);
    assert_eq!(found[0].code, Some(CompatCode::Cfg));
    assert!(res.aborts());
    assert_eq!(
        res.effective.get(STEAM_IPC),
        Some(&toml::Value::Boolean(false))
    );
    // An integer and an array are no better.
    for text in ["steam_ipc = 1", "steam_ipc = [true]"] {
        let res = t.resolve(
            &cfg(&format!("[features.launcher]\n{text}\n")),
            &Context::default(),
            &none(),
        );
        assert_eq!(state(&t, &res, STEAM_IPC).reason, Reason::Invalid, "{text}");
    }
}

#[test]
fn a_mistake_the_validator_already_rejected_is_not_reported_twice() {
    // `features.audio.routing_matrix` is also a key of the validator's own registry, which rejects a non-boolean.
    let t = toggles(ReleaseClass::R1);
    let res = t.resolve(
        &cfg("[features.audio]\nrouting_matrix = \"yes\"\n"),
        &Context::default(),
        &none(),
    );
    assert_eq!(state(&t, &res, ROUTING).reason, Reason::Invalid);
    let rejections = res
        .report
        .of(Outcome::Reject)
        .filter(|f| f.paths.iter().any(|p| p == ROUTING))
        .count();
    assert_eq!(rejections, 1, "{:?}", res.report.findings);
    assert!(res.aborts());
    // The one that is ours is reported when the validator does not know the key.
    let res = t.resolve(
        &cfg("[features.telemetry]\nsave_shadowing = \"yes\"\n"),
        &Context::default(),
        &none(),
    );
    assert_eq!(about(&res, "toggle#type", SHADOW).len(), 1);
}

// ---- the compatibility validator ---------------------------------------------------------------------------------------

#[test]
fn a_toggle_the_validator_switches_off_is_off_whatever_the_file_says() {
    // M12: the routing matrix without a virtual cable is switched off by the validator.
    let t = toggles(ReleaseClass::R1);
    let ctx = Context {
        devices: DeviceFacts {
            virtual_cable_detected: Some(false),
            ..DeviceFacts::default()
        },
        ..gates(&["A.87"])
    };
    let res = t.resolve(
        &cfg("[features.audio]\nrouting_matrix = true\n"),
        &ctx,
        &none(),
    );
    assert_eq!(
        state(&t, &res, ROUTING),
        State {
            intent: true,
            on: false,
            reason: Reason::Compat
        }
    );
    assert_eq!(res.report.from_rule("5.1#M12").count(), 1);
    // This crate adds nothing of its own for it.
    assert!(
        about(&res, "toggle#gate", ROUTING).is_empty()
            && about(&res, "toggle#release", ROUTING).is_empty()
    );
    assert_eq!(
        res.effective.get(ROUTING),
        Some(&toml::Value::Boolean(false))
    );
    assert!(!res.aborts());

    // With a cable it is on.
    let ctx = Context {
        devices: DeviceFacts {
            virtual_cable_detected: Some(true),
            ..DeviceFacts::default()
        },
        ..gates(&["A.87"])
    };
    let res = t.resolve(
        &cfg("[features.audio]\nrouting_matrix = true\n"),
        &ctx,
        &none(),
    );
    assert!(state(&t, &res, ROUTING).on);
}

#[test]
fn the_validators_rejection_aborts_whatever_the_toggles_say() {
    let t = toggles(ReleaseClass::R0);
    // Rule 4.2#7 rejects a frame-generation base-fps gate below 20.
    let res = t.resolve(
        &cfg("[frame_gen]\nbase_fps_gate = 10\n"),
        &Context::default(),
        &none(),
    );
    assert!(res.aborts());
    assert_eq!(res.report.from_rule("4.2#7").count(), 1);
}

// ---- toggles the table does not have ----------------------------------------------------------------------------------

#[test]
fn a_toggle_the_registry_does_not_have_is_off_and_counted() {
    let t = toggles(ReleaseClass::R4);
    let res = t.resolve(
        &cfg(
            "[features.audio]\nvoice_fx = true\nvoice_isolation = false\n[performance.audio]\ndsp_freeze = true\nbuffer_ms = 20\n[features.launcher]\nsteam_ipc = true\n",
        ),
        &Context::default(),
        &none(),
    );
    // Two toggles set to true that the table lacks; a false one, a number and a registered one are not counted.
    assert_eq!(res.unregistered_count, 2);
    assert_eq!(
        res.unregistered,
        vec![
            "features.audio.voice_fx".to_owned(),
            "performance.audio.dsp_freeze".to_owned()
        ]
    );
    let found: Vec<_> = res.report.from_rule("toggle#unregistered").collect();
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].outcome, Outcome::Warn);
    assert!(
        found[0].message.starts_with("2 toggle(s)"),
        "{}",
        found[0].message
    );
    assert_eq!(found[0].paths, res.unregistered);
    assert!(!res.aborts());
    // Off, by construction: the table has no row to be on.
    assert!(t.snapshot().state_of("features.audio.voice_fx").is_none());
    assert!(!t.is_on("features.audio.voice_fx"));
}

#[test]
fn one_unregistered_toggle_is_reported_in_the_singular_count() {
    let t = toggles(ReleaseClass::R4);
    let res = t.resolve(
        &cfg("[features.audio]\nvoice_fx = true\n"),
        &Context::default(),
        &none(),
    );
    assert_eq!(res.unregistered_count, 1);
    let found: Vec<_> = res.report.from_rule("toggle#unregistered").collect();
    assert_eq!(found.len(), 1, "{:?}", res.report.findings);
    assert!(
        found[0].message.starts_with("1 toggle(s)"),
        "{}",
        found[0].message
    );
    assert_eq!(found[0].paths, vec!["features.audio.voice_fx".to_owned()]);
}

#[test]
fn a_hostile_file_cannot_grow_the_unregistered_list_or_print_what_it_likes() {
    let t = toggles(ReleaseClass::R0);
    let mut text = String::from("[features.spam]\n");
    for i in 0..1000 {
        text.push_str(&format!("k{i} = true\n"));
    }
    text.push_str("\"a\\nb\\\"c d\" = true\n");
    let res = t.resolve(&cfg(&text), &Context::default(), &none());
    assert_eq!(res.unregistered_count, 1001);
    assert_eq!(res.unregistered.len(), sul_toggle::UNREGISTERED_LISTED);
    let found: Vec<_> = res.report.from_rule("toggle#unregistered").collect();
    assert_eq!(found.len(), 1);
    assert!(found[0].paths.len() <= 5, "{}", found[0].paths.len());
    assert!(
        found[0].message.starts_with("1001 toggle(s)"),
        "{}",
        found[0].message
    );
    // The odd name sorts among the others, so look for it in a smaller file.
    let res = t.resolve(
        &cfg("[features.spam]\n\"a\\nb\\\"c d\" = true\n"),
        &Context::default(),
        &none(),
    );
    assert_eq!(res.unregistered, vec!["features.spam.a?b?c?d".to_owned()]);
    for line in res.report.log_lines() {
        assert!(!line.contains('\n') && !line.contains('"'), "{line:?}");
    }
}

// ---- nothing from the file is repeated ----------------------------------------------------------------------------------

#[test]
fn no_finding_or_log_line_repeats_a_value_from_the_file() {
    let t = toggles(ReleaseClass::R0);
    let mut text = String::new();
    for row in t.registry().iter() {
        text.push_str(&format!("{} = \"MARKER-hunter2\"\n", row.path));
    }
    text.push_str("[features.spam]\nsecret = \"MARKER-hunter2\"\ntoken = true\n");
    let res = t.resolve(&cfg(&text), &Context::default(), &none());
    assert!(res.aborts(), "every registered toggle is the wrong type");
    let mut lines = res.report.log_lines();
    lines.extend(res.report.findings.iter().map(|f| format!("{f:?}")));
    assert!(
        lines
            .iter()
            .all(|l| !l.contains("MARKER") && !l.contains("hunter2")),
        "{lines:?}"
    );
    // Every path a finding of this crate names is a path of the registry or a tidy unregistered name.
    for f in res
        .report
        .findings
        .iter()
        .filter(|f| f.rule.starts_with("toggle#"))
    {
        for p in &f.paths {
            assert!(
                t.registry().by_path(p).is_some() || res.unregistered.contains(p),
                "{p}"
            );
        }
    }
}

// ---- the live handle ---------------------------------------------------------------------------------------------------

#[test]
fn reload_makes_the_resolution_live_and_counts_generations() {
    let t = toggles(ReleaseClass::R3);
    let first = t
        .reload(&cfg(""), &Context::default(), &none())
        .expect("accepted");
    assert_eq!(first.generation, 1);
    assert!(t.is_on(STEAM_IPC) && t.is_on(PERF_QUANT));
    assert!(!t.is_on(UNCENSORED));
    let snap = t.snapshot();
    assert_eq!(snap.generation(), 1);
    assert_eq!(
        snap.state_of(STEAM_IPC).map(|s| s.reason),
        Some(Reason::Default)
    );

    let second = t
        .reload(
            &cfg("[features.launcher]\nsteam_ipc = false\n"),
            &Context::default(),
            &none(),
        )
        .expect("accepted");
    assert_eq!(second.generation, 2);
    assert!(!t.is_on(STEAM_IPC));
    // A snapshot taken before the reload does not change under the reader.
    assert!(snap.is_on(STEAM_IPC));
    assert_eq!(snap.generation(), 1);
    assert_eq!(t.snapshot().generation(), 2);
}

#[test]
fn a_rejected_configuration_changes_nothing_that_is_running() {
    let t = toggles(ReleaseClass::R0);
    // The first load is rejected: nothing is on, the generation is still 0.
    let err = t
        .reload(
            &cfg("[frame_gen]\nbase_fps_gate = 10\n"),
            &Context::default(),
            &none(),
        )
        .expect_err("rejected");
    assert_eq!(err.kept_generation, 0);
    assert!(err.resolution.aborts());
    assert!(!t.is_on(STEAM_IPC));
    assert_eq!(t.snapshot().generation(), 0);

    // Accept one, then a bad one: the good answer stays.
    t.reload(&cfg(""), &Context::default(), &none())
        .expect("accepted");
    assert!(t.is_on(STEAM_IPC));
    let err = t
        .reload(
            &cfg("[features.launcher]\nsteam_ipc = \"false\"\n"),
            &Context::default(),
            &none(),
        )
        .expect_err("a non-boolean toggle is rejected");
    assert_eq!(err.kept_generation, 1);
    assert!(
        t.is_on(STEAM_IPC),
        "the rejected file did not switch the feature off"
    );
    assert_eq!(t.snapshot().generation(), 1);
    // A later good one is generation 2, not 3: a rejection does not count.
    let ok = t
        .reload(&cfg(""), &Context::default(), &none())
        .expect("accepted");
    assert_eq!(ok.generation, 2);
}

#[test]
fn a_pending_confirmation_is_accepted_with_the_toggle_off_and_a_reload_with_the_approval_turns_it_on()
 {
    let t = toggles(ReleaseClass::R3);
    let config = cfg("[features.ai]\nuncensored = true\n");
    let ctx = gates(&["A.144"]);
    let applied = t.reload(&config, &ctx, &none()).expect("accepted");
    assert!(applied.resolution.report.needs_confirmation());
    assert!(!t.is_on(UNCENSORED));
    let applied = t
        .reload(
            &config,
            &ctx,
            &Approvals::from_ids(["ai:enable_uncensored"]),
        )
        .expect("accepted");
    assert_eq!(applied.generation, 2);
    assert!(t.is_on(UNCENSORED));
    // Revoking the approval turns it off at the next reload.
    t.reload(&config, &ctx, &none()).expect("accepted");
    assert!(!t.is_on(UNCENSORED));
}

#[test]
fn resolve_previews_without_changing_what_is_live() {
    let t = toggles(ReleaseClass::R0);
    t.reload(&cfg(""), &Context::default(), &none()).unwrap();
    let before = t.snapshot();
    let res = t.resolve(
        &cfg("[features.launcher]\nsteam_ipc = false\n"),
        &Context::default(),
        &none(),
    );
    assert!(!state(&t, &res, STEAM_IPC).on);
    assert!(t.is_on(STEAM_IPC));
    assert!(std::sync::Arc::ptr_eq(&before, &t.snapshot()));
}

#[test]
fn ids_are_fast_lookups_and_an_id_from_another_registry_is_off() {
    let a = toggles(ReleaseClass::R0);
    let b = toggles(ReleaseClass::R0);
    a.reload(&cfg(""), &Context::default(), &none()).unwrap();
    b.reload(&cfg(""), &Context::default(), &none()).unwrap();
    let id = a.id(STEAM_IPC).expect("registered");
    assert!(a.snapshot().on(id));
    assert_eq!(a.snapshot().state(id).map(|s| s.on), Some(true));
    // The same index in a table with the same rows, but not the same table: off, never another toggle's state.
    assert!(!b.snapshot().on(id));
    assert!(b.snapshot().state(id).is_none());
    assert!(a.registry().get(id).is_some() && b.registry().get(id).is_none());
    assert_eq!(a.id("features.nope"), None);
    assert!(!a.snapshot().is_on("features.nope"));
    assert_eq!(
        a.registry().by_path(STEAM_IPC).map(|r| r.default),
        Some(true)
    );
}

#[test]
fn the_handle_can_be_shared_between_threads() {
    fn needs_send_and_sync<T: Send + Sync>() {}
    needs_send_and_sync::<Toggles>();
    needs_send_and_sync::<sul_toggle::Snapshot>();
}

#[test]
fn readers_never_see_a_mixture_of_two_configurations() {
    // Two toggles that every configuration sets the same: any snapshot must have them equal, and a reader's generation
    // never goes backwards.
    let t = toggles(ReleaseClass::R0);
    let all_on = cfg("[features.launcher]\nsteam_ipc = true\nsteam_library_parsing = true\n");
    let all_off = cfg("[features.launcher]\nsteam_ipc = false\nsteam_library_parsing = false\n");
    t.reload(&all_on, &Context::default(), &none()).unwrap();
    let stop = AtomicBool::new(false);
    std::thread::scope(|scope| {
        for _ in 0..4 {
            scope.spawn(|| {
                let mut last = 0;
                while !stop.load(Ordering::Relaxed) {
                    let snap = t.snapshot();
                    assert_eq!(snap.is_on(STEAM_IPC), snap.is_on(STEAM_LIB));
                    assert!(snap.generation() >= last);
                    last = snap.generation();
                }
            });
        }
        for i in 0..400 {
            let config = if i % 2 == 0 { &all_off } else { &all_on };
            t.reload(config, &Context::default(), &none()).unwrap();
        }
        stop.store(true, Ordering::Relaxed);
    });
    assert_eq!(t.snapshot().generation(), 401);
}

#[test]
fn concurrent_reloads_get_distinct_generations() {
    let t = toggles(ReleaseClass::R0);
    let seen = std::sync::Mutex::new(BTreeSet::new());
    std::thread::scope(|scope| {
        for _ in 0..4 {
            scope.spawn(|| {
                for _ in 0..50 {
                    let applied = t.reload(&cfg(""), &Context::default(), &none()).unwrap();
                    assert!(
                        seen.lock().unwrap().insert(applied.generation),
                        "duplicate generation"
                    );
                }
            });
        }
    });
    assert_eq!(seen.lock().unwrap().len(), 200);
    assert_eq!(t.snapshot().generation(), 200);
}

// ---- everything at once ------------------------------------------------------------------------------------------------

/// The whole rule, once, written plainly: on when asked for, not later than the binary, gate passed, approval given. (The
/// validator never changes these rows with the facts the test supplies, so it is left out of the oracle.)
fn oracle(
    row: &Toggle,
    set: Option<bool>,
    installed: ReleaseClass,
    gate_passed: bool,
    approved: bool,
) -> bool {
    set.unwrap_or(row.default)
        && row.since.is_none_or(|since| since <= installed)
        && (row.gate.is_none() || gate_passed)
        && (row.approval.is_none() || approved)
}

#[test]
fn every_built_in_toggle_matches_the_oracle_in_every_combination() {
    let releases = [
        ReleaseClass::R0,
        ReleaseClass::R1,
        ReleaseClass::R2,
        ReleaseClass::R3,
        ReleaseClass::R4,
    ];
    let mut checked = 0;
    for installed in releases {
        let t = toggles(installed);
        for set in [None, Some(true), Some(false)] {
            for gate_passed in [false, true] {
                for approved in [false, true] {
                    // One configuration per combination sets every toggle the same way; the facts are the same for all rows.
                    let mut text = String::new();
                    if let Some(value) = set {
                        for row in t.registry().iter() {
                            text.push_str(&format!("{} = {value}\n", row.path));
                        }
                    }
                    let gate_ids: BTreeSet<String> = t
                        .registry()
                        .iter()
                        .filter_map(|r| r.gate)
                        .filter(|_| gate_passed)
                        .map(str::to_owned)
                        .collect();
                    let ctx = Context {
                        gates_passed: gate_ids,
                        ..Context::default()
                    };
                    let approvals = if approved {
                        Approvals::from_ids(t.registry().iter().filter_map(|r| r.approval))
                    } else {
                        none()
                    };
                    let res = t.resolve(&cfg(&text), &ctx, &approvals);
                    assert!(!res.aborts(), "{:?}", res.report.findings);
                    for (index, row) in t.registry().iter().enumerate() {
                        let want = oracle(row, set, installed, gate_passed, approved);
                        let got = res.states[index];
                        assert_eq!(
                            got.on, want,
                            "{} set={set:?} installed={installed:?} gate={gate_passed} approved={approved}",
                            row.path
                        );
                        // A toggle is never on without being asked for, and an off toggle that was asked for says why.
                        assert!(!got.on || got.intent, "{}", row.path);
                        assert_eq!(
                            got.intent,
                            set.unwrap_or(row.default),
                            "{} set={set:?}",
                            row.path
                        );
                        if got.intent && !got.on {
                            assert!(
                                matches!(
                                    got.reason,
                                    Reason::Release | Reason::Gate | Reason::Approval
                                ),
                                "{} {:?}",
                                row.path,
                                got.reason
                            );
                        }
                        // The effective configuration agrees with the state for every toggle that was forced off.
                        if got.intent && !got.on {
                            assert_eq!(
                                res.effective.get(row.path),
                                Some(&toml::Value::Boolean(false)),
                                "{}",
                                row.path
                            );
                        }
                        checked += 1;
                    }
                }
            }
        }
    }
    assert_eq!(checked, 5 * 3 * 2 * 2 * 16);
}

// ---- the table against the rest of the repository ----------------------------------------------------------------------

fn repo(file: &str) -> String {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join(file);
    std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

/// `gate id -> release class` from `SUL-LEDGER/gates.md`: the `Release:` of the `Bucket:` line that follows an `A.<n> ·` title.
fn ledger_releases() -> std::collections::BTreeMap<String, String> {
    let mut map = std::collections::BTreeMap::new();
    let mut open: Option<String> = None;
    for line in repo("SUL-LEDGER/gates.md").lines() {
        let line = line.trim();
        if let Some(rest) = line.strip_prefix("A.") {
            if let Some((number, _)) = rest.split_once(" · ") {
                if !number.is_empty() && number.bytes().all(|b| b.is_ascii_digit()) {
                    open = Some(format!("A.{number}"));
                    continue;
                }
            }
        }
        if line.starts_with("Bucket:") {
            if let (Some(gate), Some(release)) = (open.take(), line.split("Release: ").nth(1)) {
                let release: String = release
                    .chars()
                    .take_while(|c| c.is_ascii_alphanumeric())
                    .collect();
                map.entry(gate).or_insert(release);
            }
        }
    }
    map
}

#[test]
fn the_ledger_has_every_gate_a_row_names_and_its_release_is_the_rows() {
    let ledger = ledger_releases();
    assert!(
        ledger.len() > 100,
        "the ledger parse found {} gates",
        ledger.len()
    );
    let t = toggles(ReleaseClass::R4);
    let mut gated = 0;
    for row in t.registry().iter().filter(|r| r.gate.is_some()) {
        let gate = row.gate.unwrap();
        let release = ledger
            .get(gate)
            .unwrap_or_else(|| panic!("{} names {gate}, which gates.md does not have", row.path));
        assert_eq!(
            Some(release.as_str()),
            row.since.map(|s| format!("{s:?}")).as_deref(),
            "{} ships in the release of its gate {gate}",
            row.path
        );
        gated += 1;
    }
    assert_eq!(gated, 4);
}

#[test]
fn the_validators_own_key_registry_agrees_with_the_defaults_here() {
    let t = toggles(ReleaseClass::R4);
    let mut shared = 0;
    for key in sul_compat::keys::ALL
        .iter()
        .filter(|k| k.path.starts_with("features."))
    {
        if let Some(row) = t.registry().by_path(key.path) {
            assert_eq!(
                key.default,
                sul_compat::keys::Fallback::Bool(row.default),
                "{} has two defaults",
                key.path
            );
            shared += 1;
        }
    }
    assert!(
        shared >= 2,
        "the registry shares {shared} keys with the validator"
    );
}

#[test]
fn the_tier_1_events_are_the_ones_the_spec_writes() {
    let spec = repo("SUL-ARCHITECTURE.md");
    let t = toggles(ReleaseClass::R4);
    let mut events = 0;
    for row in t.registry().iter() {
        if let Some(event) = row.approval {
            assert!(
                spec.contains(event),
                "{} needs {event}, which the spec does not write",
                row.path
            );
            events += 1;
        }
    }
    assert_eq!(events, 2);
}

#[test]
fn every_built_in_default_is_the_value_the_spec_writes() {
    // The spec's own line for each toggle with a one-line statement of its default. A change to a row without a change here
    // (or the other way round) fails.
    let spec = repo("SUL-ARCHITECTURE.md").replace("\\_", "_");
    let lines = [
        (
            "features.launcher.steam_ipc",
            "[features] launcher.steam_ipc = true",
        ),
        (
            "features.launcher.steam_library_parsing",
            "[features] launcher.steam_library_parsing = true",
        ),
        (
            "features.telemetry.save_shadowing",
            "[features] telemetry.save_shadowing = true",
        ),
        (
            "features.audio.routing_matrix",
            "audio.routing_matrix = false",
        ),
        ("features.ai.planner_split", "ai.planner_split = false"),
        ("features.ai.uncensored", "ai.uncensored = false"),
        (
            "features.ai.local_uncensored",
            "ai.local_uncensored = false",
        ),
    ];
    let t = toggles(ReleaseClass::R4);
    for (path, text) in lines {
        assert!(spec.contains(text), "the spec no longer says `{text}`");
        let default = text.ends_with("= true");
        assert_eq!(
            t.registry().by_path(path).map(|r| r.default),
            Some(default),
            "{path}"
        );
    }
    for name in [
        "enable_quantization",
        "enable_kv_compression",
        "enable_speculation",
        "enable_vision_compression",
        "enable_audio_optimizations",
        "enable_runtime_optimizations",
        "enable_emulator_optimizations",
        "enable_music_optimizations",
        "enable_broadcast_optimizations",
    ] {
        assert!(spec.contains(&format!("{name} = true")), "{name}");
        assert_eq!(
            t.registry()
                .by_path(&format!("performance.{name}"))
                .map(|r| (r.default, r.group)),
            Some((true, Group::Performance))
        );
    }
}
