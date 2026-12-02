//! Every rule of the validator, through the public API: each built rule has a case that makes it fire, and the
//! boundaries and the neighbouring cases that must stay quiet are tested next to it.

use std::collections::{BTreeMap, BTreeSet};
use sul_compat::coverage;
use sul_compat::{
    CompatCode, Config, Context, DeviceFacts, Finding, GameFacts, Outcome, ReleasePlan, Report,
    RuntimeState, Setting, validate, validate_text,
};
use sul_ipc_types::ReleaseClass;

// ----------------------------------------------------------------------------------------------------------------
// helpers
// ----------------------------------------------------------------------------------------------------------------

fn report(text: &str, ctx: &Context) -> Report {
    validate_text(text, ctx).expect("the test configuration is valid TOML")
}

fn ids(report: &Report) -> Vec<&'static str> {
    report.findings.iter().map(|f| f.rule).collect()
}

fn of<'a>(report: &'a Report, rule: &str) -> Vec<&'a Finding> {
    report.findings.iter().filter(|f| f.rule == rule).collect()
}

fn fires(rule: &str, text: &str, ctx: &Context) -> bool {
    !of(&report(text, ctx), rule).is_empty()
}

#[track_caller]
fn assert_fires(rule: &str, text: &str, ctx: &Context) {
    let r = report(text, ctx);
    assert!(
        !of(&r, rule).is_empty(),
        "{rule} did not fire for {text:?}; findings: {:?}",
        ids(&r)
    );
}

#[track_caller]
fn assert_quiet(rule: &str, text: &str, ctx: &Context) {
    let r = report(text, ctx);
    assert!(
        of(&r, rule).is_empty(),
        "{rule} fired for {text:?}: {:?}",
        of(&r, rule)
    );
}

fn none() -> Context {
    Context::default()
}

fn game(kernel_level: bool, engine: Option<&str>, run_ahead: u8) -> GameFacts {
    GameFacts {
        kernel_level,
        frame_gen_engine: engine.map(str::to_owned),
        run_ahead_frames: run_ahead,
    }
}

fn games(list: Vec<GameFacts>) -> Context {
    Context {
        games: Some(list),
        ..Context::default()
    }
}

fn kernel_ac() -> Context {
    games(vec![game(true, None, 0)])
}

fn gates(passed: &[&str]) -> Context {
    Context {
        gates_passed: passed.iter().map(|g| (*g).to_owned()).collect(),
        ..Context::default()
    }
}

fn plan(installed: ReleaseClass, features: &[(&str, ReleaseClass)]) -> Context {
    Context {
        release: Some(ReleasePlan {
            installed,
            feature_release: features
                .iter()
                .map(|(p, c)| ((*p).to_owned(), *c))
                .collect::<BTreeMap<_, _>>(),
        }),
        ..Context::default()
    }
}

fn devices(cable: Option<bool>, loopback: Option<bool>) -> Context {
    Context {
        devices: DeviceFacts {
            virtual_cable_detected: cable,
            loopback_on_music_device: loopback,
        },
        ..Context::default()
    }
}

fn vram(mb: u32, state: RuntimeState) -> Context {
    Context {
        vram_mb: Some(mb),
        state,
        ..Context::default()
    }
}

fn caps(list: &[&str]) -> Context {
    Context {
        capabilities: Some(list.iter().map(|c| (*c).to_owned()).collect()),
        ..Context::default()
    }
}

/// Everything supplied and nothing in the way: a configuration checked with this has no skipped rule.
fn everything_known() -> Context {
    Context {
        release: Some(ReleasePlan {
            installed: ReleaseClass::R0,
            feature_release: BTreeMap::new(),
        }),
        games: Some(vec![game(false, None, 0)]),
        capabilities: Some(["sul-wire:default".to_owned()].into_iter().collect()),
        vram_mb: Some(400),
        devices: DeviceFacts {
            virtual_cable_detected: Some(true),
            loopback_on_music_device: Some(false),
        },
        ..Context::default()
    }
}

// ----------------------------------------------------------------------------------------------------------------
// a clean configuration, determinism, and the shape of a report
// ----------------------------------------------------------------------------------------------------------------

#[test]
fn an_empty_configuration_is_clean_and_with_every_fact_supplied_nothing_is_skipped() {
    let r = report("", &everything_known());
    assert!(r.findings.is_empty(), "{:?}", r.findings);
    assert!(r.skipped.is_empty(), "{:?}", r.skipped);
    assert!(!r.aborts() && !r.needs_confirmation());
    assert!(r.rules_run >= 40, "only {} rules ran", r.rules_run);
    // The footprint of 400 MB is reported against the idle ceiling.
    let v = r.vram.expect("a footprint was supplied");
    assert_eq!(
        (v.layer, v.footprint_mb, v.ceiling_mb, v.headroom_mb),
        ("idle", 400, 500, 100)
    );
}

#[test]
fn what_is_not_supplied_is_skipped_and_named_not_assumed() {
    let r = report("", &none());
    assert!(r.findings.is_empty());
    let skipped: BTreeSet<&str> = r.skipped.iter().map(|s| s.rule).collect();
    // The rules whose facts are never in the file: the Tauri capabilities, the registry, the release plan, the footprint.
    for rule in ["4.2#5", "4.2#6", "4.2#29", "4.2#32", "4.2#35"] {
        assert!(
            skipped.contains(rule),
            "{rule} should have been skipped: {skipped:?}"
        );
    }
    assert!(r.skipped.iter().all(|s| !s.missing.is_empty()));
}

#[test]
fn the_same_input_gives_the_same_report() {
    let text = "[frame_gen]\nbase_fps_gate = 1\n[audio.governor]\nmax_buffer_samples = 9999\n[features]\nz = true\na = 3\n";
    let ctx = plan(ReleaseClass::R0, &[]);
    assert_eq!(report(text, &ctx), report(text, &ctx));
}

#[test]
fn a_syntax_error_is_the_only_error_and_it_has_a_position() {
    let err = validate_text("a = = 1\n", &none()).unwrap_err();
    assert_eq!(err.line, 1);
}

// ----------------------------------------------------------------------------------------------------------------
// the type pass
// ----------------------------------------------------------------------------------------------------------------

#[test]
fn a_value_of_the_wrong_kind_is_one_finding_naming_the_key_and_the_rule_that_reads_it_does_not_pass_silently()
 {
    let r = report(
        "[audio.dsp]\nstability_check_on_load = \"false\"\n",
        &none(),
    );
    let f = of(&r, "4.1#types");
    assert_eq!(f.len(), 1);
    assert_eq!(f[0].paths, vec!["audio.dsp.stability_check_on_load"]);
    assert_eq!(
        (f[0].outcome, f[0].code),
        (Outcome::Reject, Some(CompatCode::Cfg))
    );
    // The value was not understood, so rule 4 had nothing to check: the type finding is what aborts.
    assert!(of(&r, "4.2#4").is_empty() && r.aborts());
}

#[test]
fn each_kind_of_wrong_value_is_caught() {
    for text in [
        "[frame_gen]\nbase_fps_gate = 30.5\n",
        "[frame_gen]\nbase_fps_gate = \"30\"\n",
        "[frame_gen]\nenabled = 1\n",
        "[webview]\nenhanced_security_mode = true\n",
        "[emu.gb]\ncore = \"bogus\"\n",
        "[net.search]\nbackend = 3\n",
        "[ai.combat]\nprofile = \"Auto\"\n",
    ] {
        assert_fires("4.1#types", text, &none());
    }
    // And the listed values are named, so the person can fix it.
    let r = report("[emu.gb]\ncore = \"bogus\"\n", &none());
    assert!(
        r.findings[0]
            .message
            .contains("auto, sul_gb, libretro_gambatte"),
        "{}",
        r.findings[0].message
    );
}

#[test]
fn a_plain_value_where_a_section_belongs_is_caught() {
    for text in [
        "ai = 5\n",
        "features = true\n",
        "vault = 1\n",
        "[ai]\ncombat_full = 2\n",
        "[audio]\ndsp = \"x\"\n",
    ] {
        assert_fires("4.1#types", text, &none());
    }
    assert_quiet(
        "4.1#types",
        "[ai]\n[ai.combat]\nprofile = \"auto\"\n[ai.combat_router]\nenabled = true\n",
        &none(),
    );
}

#[test]
fn the_refuse_over_budget_percentage_is_bounded_to_a_percentage() {
    for ok in ["0", "10", "100"] {
        assert_quiet(
            "4.1#compat",
            &format!("[compat]\nrefuse_over_budget_pct = {ok}\n"),
            &none(),
        );
    }
    for bad in ["-1", "101", "1000"] {
        assert_fires(
            "4.1#compat",
            &format!("[compat]\nrefuse_over_budget_pct = {bad}\n"),
            &none(),
        );
    }
}

// ----------------------------------------------------------------------------------------------------------------
// speculation chains (rules 1 and 9)
// ----------------------------------------------------------------------------------------------------------------

#[test]
fn a_chain_must_end_in_none() {
    for ok in [
        r#"["medusa", "phrase", "unispec", "ngram", "none"]"#,
        r#"["none"]"#,
        r#"["chainflow", "none"]"#,
    ] {
        assert_quiet(
            "4.2#1",
            &format!("[ai.speculative]\ncombat_chain = {ok}\n"),
            &none(),
        );
    }
    for bad in [
        r#"["medusa", "phrase"]"#,
        "[]",
        r#"["none", "medusa"]"#,
        r#"["NONE"]"#,
    ] {
        let r = report(&format!("[ai.speculative]\ndeep_chain = {bad}\n"), &none());
        let f = of(&r, "4.2#1");
        assert_eq!(f.len(), 1, "{bad}: {:?}", ids(&r));
        assert_eq!(f[0].code, Some(CompatCode::SpecChainUnterminated));
        assert_eq!(f[0].paths, vec!["ai.speculative.deep_chain"]);
        assert!(r.aborts());
    }
}

#[test]
fn a_chain_that_is_not_an_array_of_names_is_an_error_not_a_pass() {
    for bad in [r#""none""#, "5", r#"[1, "none"]"#, r#"["none", 2]"#] {
        let r = report(
            &format!("[ai.speculative]\ncombat_chain = {bad}\n"),
            &none(),
        );
        let f = of(&r, "4.2#1");
        assert_eq!((f.len(), f[0].code), (1, Some(CompatCode::Cfg)), "{bad}");
    }
}

#[test]
fn only_keys_ending_in_chain_are_chains() {
    assert_quiet(
        "4.2#1",
        "[ai.speculative]\nmedusa_heads = [\"x\"]\nchain_note = [\"x\"]\n",
        &none(),
    );
    assert_quiet(
        "4.2#1",
        "[ai.speculative]\n[ai.speculative.fallback]\nx_chain = [\"a\"]\n",
        &none(),
    );
}

#[test]
fn a_chain_key_with_a_dot_in_its_name_is_still_checked_and_named_safely() {
    let r = report(
        "[ai.speculative]\n\"a.b_chain\" = [\"x\"]\n\"we\\nird_chain\" = [\"x\"]\n",
        &none(),
    );
    let paths: Vec<&str> = of(&r, "4.2#1")
        .iter()
        .map(|f| f.paths[0].as_str())
        .collect();
    assert_eq!(
        paths,
        vec!["ai.speculative.a.b_chain", "ai.speculative.we?ird_chain"]
    );
}

#[test]
fn combat_full_has_one_chain_and_each_per_profile_key_is_rejected_once() {
    for key in [
        "combat_instruct_chain",
        "combat_thinking_chain",
        "combat_conversation_chain",
        "combat_coding_chain",
    ] {
        let r = report(&format!("[ai.speculative]\n{key} = [\"none\"]\n"), &none());
        assert_eq!(ids(&r), vec!["4.2#9"], "{key}");
        assert_eq!(r.findings[0].paths, vec![format!("ai.speculative.{key}")]);
        // Rejected once, by rule 9: an unterminated one is not rejected again by rule 1.
        let r = report(
            &format!("[ai.speculative]\n{key} = [\"medusa\"]\n"),
            &none(),
        );
        assert_eq!(ids(&r), vec!["4.2#9"], "{key} unterminated");
    }
    assert_quiet(
        "4.2#9",
        "[ai.speculative]\ncombat_chain = [\"none\"]\ndeep_chain = [\"none\"]\n",
        &none(),
    );
}

// ----------------------------------------------------------------------------------------------------------------
// audio and frame generation numbers (rules 4, 7, 8)
// ----------------------------------------------------------------------------------------------------------------

#[test]
fn the_dsp_stability_check_cannot_be_turned_off() {
    assert_fires(
        "4.2#4",
        "[audio.dsp]\nstability_check_on_load = false\n",
        &none(),
    );
    assert_quiet(
        "4.2#4",
        "[audio.dsp]\nstability_check_on_load = true\n",
        &none(),
    );
    assert_quiet("4.2#4", "", &none());
}

#[test]
fn the_base_fps_gate_has_a_floor_of_25() {
    for (gate, rejected) in [
        (24, true),
        (25, false),
        (26, false),
        (30, false),
        (0, true),
        (-5, true),
    ] {
        let r = report(&format!("[frame_gen]\nbase_fps_gate = {gate}\n"), &none());
        assert_eq!(!of(&r, "4.2#7").is_empty(), rejected, "gate {gate}");
    }
    assert_quiet("4.2#7", "", &none());
}

#[test]
fn the_governor_buffer_has_a_ceiling_of_2048_samples() {
    for (n, rejected) in [
        (2047, false),
        (2048, false),
        (2049, true),
        (4096, true),
        (512, false),
    ] {
        let r = report(
            &format!("[audio.governor]\nmax_buffer_samples = {n}\n"),
            &none(),
        );
        assert_eq!(!of(&r, "4.2#8").is_empty(), rejected, "buffer {n}");
    }
}

// ----------------------------------------------------------------------------------------------------------------
// the ring view needs a Tauri capability (rule 5)
// ----------------------------------------------------------------------------------------------------------------

#[test]
fn the_ring_view_needs_the_sul_wire_capability() {
    // On by default.
    assert_fires("4.2#5", "", &caps(&["core:default"]));
    assert_fires("4.2#5", "[wire]\nring_view_enabled = true\n", &caps(&[]));
    assert_quiet("4.2#5", "", &caps(&["core:default", "sul-wire:default"]));
    // Off: no capability is needed, and nothing is skipped either.
    let r = report("[wire]\nring_view_enabled = false\n", &none());
    assert!(of(&r, "4.2#5").is_empty() && !r.skipped.iter().any(|s| s.rule == "4.2#5"));
    // On and not known: skipped, not passed.
    let r = report("", &none());
    assert!(r.skipped.iter().any(|s| s.rule == "4.2#5"));
    // A near-miss capability is not the capability.
    assert_fires("4.2#5", "", &caps(&["sul-wire:read"]));
}

// ----------------------------------------------------------------------------------------------------------------
// frame generation and kernel-level anti-cheat (rule 6, rows 1 and 9)
// ----------------------------------------------------------------------------------------------------------------

#[test]
fn a_kernel_level_game_may_not_ask_for_frame_generation() {
    for engine in ["auto", "lsfg_native", "anything"] {
        let ctx = games(vec![game(true, Some(engine), 0)]);
        for global in ["true", "false"] {
            let r = report(&format!("[frame_gen]\nenabled = {global}\n"), &ctx);
            let f = of(&r, "4.2#6");
            assert_eq!(f.len(), 1, "{engine} global {global}");
            assert_eq!(
                (f[0].outcome, f[0].code),
                (Outcome::Reject, Some(CompatCode::Cfg))
            );
        }
    }
    // "off" is the answer the spec wants; a title without kernel-level anti-cheat may ask for anything.
    assert_quiet(
        "4.2#6",
        "[frame_gen]\nenabled = true\n",
        &games(vec![game(true, Some("off"), 0)]),
    );
    assert_quiet(
        "4.2#6",
        "[frame_gen]\nenabled = true\n",
        &games(vec![game(false, Some("auto"), 0)]),
    );
}

#[test]
fn a_finding_about_games_counts_them_and_never_names_one() {
    let ctx = games(vec![
        game(true, Some("auto"), 0),
        game(true, Some("auto"), 0),
        game(false, Some("auto"), 0),
    ]);
    let r = report("", &ctx);
    let f = of(&r, "4.2#6");
    assert_eq!(f.len(), 1);
    assert!(f[0].message.starts_with("2 game(s)"), "{}", f[0].message);
}

#[test]
fn a_kernel_level_game_that_inherits_the_global_default_is_refused_not_rejected() {
    let r = report("[frame_gen]\nenabled = true\n", &kernel_ac());
    let f = of(&r, "5.1#M9");
    assert_eq!(f.len(), 1);
    assert_eq!(
        (f[0].outcome, f[0].effect.is_none()),
        (Outcome::Refuse, true)
    );
    assert!(!r.aborts(), "nobody asked for it on that title");
    // Off globally: nothing to refuse. An explicit "off" is not an inheritor.
    assert_quiet("5.1#M9", "", &kernel_ac());
    assert_quiet(
        "5.1#M9",
        "[frame_gen]\nenabled = true\n",
        &games(vec![game(true, Some("off"), 0)]),
    );
    assert_quiet(
        "5.1#M9",
        "[frame_gen]\nenabled = true\n",
        &games(vec![game(false, None, 0)]),
    );
}

#[test]
fn without_the_registry_the_frame_generation_rules_are_skipped() {
    let r = report("[frame_gen]\nenabled = true\n", &none());
    let skipped: Vec<&str> = r.skipped.iter().map(|s| s.rule).collect();
    assert!(
        skipped.contains(&"4.2#6") && skipped.contains(&"5.1#M9"),
        "{skipped:?}"
    );
    // With frame generation off, only rule 6 is skipped: row 9 has nothing to check.
    let r = report("", &none());
    let skipped: Vec<&str> = r.skipped.iter().map(|s| s.rule).collect();
    assert!(
        skipped.contains(&"4.2#6") && !skipped.contains(&"5.1#M9"),
        "{skipped:?}"
    );
}

#[test]
fn the_game_hook_feature_is_refused_while_any_game_has_kernel_level_anti_cheat() {
    let text = "[features.broadcast.capture]\ngame_hook = true\n";
    let r = report(text, &kernel_ac());
    let f = of(&r, "5.1#M1");
    assert_eq!(f.len(), 1);
    assert!(f[0].outcome == Outcome::Refuse && f[0].code.is_none());
    let eff = r.effective(&Config::parse(text).unwrap());
    assert_eq!(
        eff.get("features.broadcast.capture.game_hook"),
        Some(&toml::Value::Boolean(false))
    );
    assert!(!r.aborts(), "a refusal is not a startup abort");
    // One such game anywhere in the registry is enough.
    assert_fires(
        "5.1#M1",
        text,
        &games(vec![game(false, None, 0), game(true, None, 0)]),
    );
    // Quiet when there is nothing to refuse, or no such game.
    assert_quiet("5.1#M1", text, &games(vec![game(false, None, 0)]));
    assert_quiet(
        "5.1#M1",
        "[features.broadcast.capture]\ngame_hook = false\n",
        &kernel_ac(),
    );
    assert_quiet("5.1#M1", "", &kernel_ac());
    // Wanted and not knowable: skipped, not passed. Not wanted: no skip.
    assert!(
        report(text, &none())
            .skipped
            .iter()
            .any(|s| s.rule == "5.1#M1")
    );
    assert!(
        !report("", &none())
            .skipped
            .iter()
            .any(|s| s.rule == "5.1#M1")
    );
    // The backend is not this rule's: it has its own.
    assert_quiet(
        "5.1#M1",
        "[broadcast.video]\ncapture_backend = \"game_hook\"\n",
        &kernel_ac(),
    );
}

#[test]
fn the_game_hook_backend_is_rejected_while_any_game_has_kernel_level_anti_cheat() {
    let text = "[broadcast.video]\ncapture_backend = \"game_hook\"\n";
    let r = report(text, &kernel_ac());
    let f = of(&r, "6#B-62");
    assert_eq!(f.len(), 1);
    assert_eq!(
        (f[0].outcome, f[0].code),
        (Outcome::Reject, Some(CompatCode::Cfg))
    );
    assert_eq!(f[0].paths, vec!["broadcast.video.capture_backend"]);
    assert!(r.aborts() && f[0].effect.is_none(), "rejected, not changed");
    assert_fires(
        "6#B-62",
        text,
        &games(vec![game(false, None, 0), game(true, None, 0)]),
    );
    assert_quiet("6#B-62", text, &games(vec![game(false, None, 0)]));
    assert_quiet("6#B-62", text, &games(vec![]));
    for backend in ["wgc", "dxgi"] {
        assert_quiet(
            "6#B-62",
            &format!("[broadcast.video]\ncapture_backend = \"{backend}\"\n"),
            &kernel_ac(),
        );
    }
    assert_quiet("6#B-62", "", &kernel_ac());
    // Skipped, not passed, when the registry was not read; the default backend (WGC) needs no registry.
    assert!(
        report(text, &none())
            .skipped
            .iter()
            .any(|s| s.rule == "6#B-62")
    );
    assert!(
        !report("", &none())
            .skipped
            .iter()
            .any(|s| s.rule == "6#B-62")
    );
    // Both the feature and the backend on: the feature is refused and the backend rejects.
    let both = "[features.broadcast.capture]\ngame_hook = true\n[broadcast.video]\ncapture_backend = \"game_hook\"\n";
    let r = report(both, &kernel_ac());
    assert_eq!(ids(&r), vec!["5.1#M1", "6#B-62"]);
}

// ----------------------------------------------------------------------------------------------------------------
// Combat Full: contexts, budgets, profiles, search (rules 10 to 17, 19, 20, and the 5.2 chains)
// ----------------------------------------------------------------------------------------------------------------

fn contexts(instruct: Option<u32>, thinking: Option<u32>, conversation: Option<u32>) -> String {
    let mut text = String::new();
    for (name, value) in [
        ("instruct", instruct),
        ("thinking", thinking),
        ("conversation", conversation),
    ] {
        if let Some(v) = value {
            text.push_str(&format!("[ai.combat_full.{name}]\ncontext = {v}\n"));
        }
    }
    text
}

#[test]
fn a_larger_profile_needs_a_strictly_larger_context() {
    // thinking vs instruct (rule 10)
    for (instruct, thinking, rejected) in [
        (4096, 8192, false),
        (4096, 4097, false),
        (4096, 4096, true),
        (4096, 4095, true),
        (8192, 4096, true),
    ] {
        let r = report(&contexts(Some(instruct), Some(thinking), None), &none());
        assert_eq!(
            !of(&r, "4.2#10").is_empty(),
            rejected,
            "instruct {instruct} thinking {thinking}"
        );
        assert!(of(&r, "4.2#12").is_empty());
    }
    // conversation vs thinking (rule 12)
    for (thinking, conversation, rejected) in [
        (8192, 16384, false),
        (8192, 8193, false),
        (8192, 8192, true),
        (8192, 8000, true),
    ] {
        let r = report(&contexts(None, Some(thinking), Some(conversation)), &none());
        assert_eq!(
            !of(&r, "4.2#12").is_empty(),
            rejected,
            "thinking {thinking} conversation {conversation}"
        );
        assert!(of(&r, "4.2#10").is_empty());
    }
    let f = of(
        &report(&contexts(Some(8192), Some(4096), None), &none()),
        "4.2#10",
    )
    .remove(0)
    .paths
    .clone();
    assert_eq!(
        f,
        vec![
            "ai.combat_full.thinking.context",
            "ai.combat_full.instruct.context"
        ]
    );
}

#[test]
fn a_context_that_is_not_set_is_not_compared_and_the_chain_rule_says_so() {
    let r = report(&contexts(None, Some(8192), None), &none());
    assert!(of(&r, "4.2#10").is_empty());
    let w = of(&r, "5.2#2");
    assert_eq!((w.len(), w[0].outcome), (1, Outcome::Warn));
    assert!(!r.aborts(), "a missing dependency is a warning");
    // Each of the three chains, and the three together are fine.
    assert_eq!(
        ids(&report(&contexts(None, None, Some(16384)), &none())),
        vec!["5.2#1"]
    );
    assert_eq!(
        ids(&report(
            "[ai.combat_full.coding]\ncontext = 8192\n",
            &none()
        )),
        vec!["5.2#3"]
    );
    assert!(
        report(&contexts(Some(4096), Some(8192), Some(16384)), &none())
            .findings
            .is_empty()
    );
    assert!(report("", &none()).findings.is_empty());
}

#[test]
fn missing_dependency_warnings_can_be_turned_off() {
    let text = format!(
        "[compat]\nwarn_missing_dependencies = false\n{}",
        contexts(None, Some(8192), Some(16384))
    );
    let r = report(&text, &none());
    assert!(r.findings.is_empty(), "{:?}", r.findings);
    // The chain still ran: switching the warning off does not switch the rule off for the contexts it compares.
    let text = format!(
        "[compat]\nwarn_missing_dependencies = false\n{}",
        contexts(Some(8192), Some(8192), None)
    );
    assert_fires("4.2#10", &text, &none());
}

#[test]
fn reasoning_must_be_on_for_thinking_and_conversation() {
    for (budget, rejected) in [
        (0, true),
        (-1, false),
        (1, false),
        (512, false),
        (-2, true),
        (-100, true),
    ] {
        let t = format!("[ai.combat_full.thinking]\nreasoning_budget = {budget}\n");
        assert_eq!(fires("4.2#11", &t, &none()), rejected, "thinking {budget}");
        let c = format!("[ai.combat_full.conversation]\nreasoning_budget = {budget}\n");
        assert_eq!(
            fires("4.2#13", &c, &none()),
            rejected,
            "conversation {budget}"
        );
    }
    // Neither key set: the spec's defaults (-1 and 256) are fine. And Instruct and Coding, which use 0, are not checked.
    assert_quiet("4.2#11", "", &none());
    assert_quiet("4.2#13", "", &none());
    assert!(report("[ai.combat_full.instruct]\nreasoning_budget = 0\n[ai.combat_full.coding]\nreasoning_budget = 0\n", &none()).findings.is_empty());
}

#[test]
fn a_fixed_profile_with_the_destructive_invariant_on_warns_and_is_not_rejected() {
    for profile in ["instruct", "thinking", "conversation", "coding"] {
        let text =
            format!("[ai.combat]\nprofile = \"{profile}\"\n[net.search]\nbackend = \"rustxng\"\n");
        let r = report(&text, &none());
        let f = of(&r, "4.2#14");
        assert_eq!((f.len(), f[0].outcome), (1, Outcome::Warn), "{profile}");
        assert!(!r.aborts());
    }
    for quiet in [
        "[ai.combat]\nprofile = \"auto\"\n[ai.combat_router]\nenabled = true\n",
        "[ai.combat]\nprofile = \"off\"\n",
        "",
    ] {
        assert_quiet("4.2#14", quiet, &none());
    }
    // With the invariant off there is nothing to be overridden (and its own rule speaks instead).
    assert_quiet(
        "4.2#14",
        "[ai.combat]\nprofile = \"instruct\"\ndestructive_action_always_thinking = false\n",
        &none(),
    );
}

#[test]
fn the_destructive_action_invariant_cannot_be_turned_off_without_a_tier_1_approval() {
    let text = "[ai.combat]\ndestructive_action_always_thinking = false\n";
    let r = report(text, &none());
    let f = of(&r, "10.1#destructive");
    assert_eq!(f.len(), 1);
    assert_eq!(f[0].outcome, Outcome::Confirm);
    assert_eq!(
        f[0].tier1,
        Some("invariant:disable_destructive_action_always_thinking")
    );
    assert!(r.needs_confirmation() && !r.aborts());
    assert_quiet(
        "10.1#destructive",
        "[ai.combat]\ndestructive_action_always_thinking = true\n",
        &none(),
    );
    assert_quiet("10.1#destructive", "", &none());
}

#[test]
fn auto_needs_the_router_and_is_reported_once() {
    for router in ["enabled = false", ""] {
        let text = format!("[ai.combat]\nprofile = \"auto\"\n[ai.combat_router]\n{router}\n");
        let r = report(&text, &none());
        assert_eq!(ids(&r), vec!["4.2#15"], "router {router:?}");
    }
    // The router table absent altogether: the key has no default, so "auto" is not backed by an enabled router.
    assert_eq!(
        ids(&report("[ai.combat]\nprofile = \"auto\"\n", &none())),
        vec!["4.2#15"]
    );
    assert!(
        report(
            "[ai.combat]\nprofile = \"auto\"\n[ai.combat_router]\nenabled = true\n",
            &none()
        )
        .findings
        .is_empty()
    );
}

#[test]
fn with_the_router_off_the_profile_must_be_a_fixed_one_and_off_needs_no_router() {
    let router = |on: &str, profile: Option<&str>| {
        let mut t = format!("[ai.combat_router]\nenabled = {on}\n");
        if let Some(p) = profile {
            t.push_str(&format!("[ai.combat]\nprofile = \"{p}\"\n"));
        }
        t
    };
    // Router off.
    assert_fires("4.2#16", &router("false", None), &none());
    for p in ["instruct", "thinking", "conversation", "coding", "off"] {
        assert_quiet("4.2#16", &router("false", Some(p)), &none());
    }
    assert_quiet("4.2#16", &router("false", Some("auto")), &none()); // rule 15's, once
    // Router on.
    assert_fires("4.2#16", &router("true", Some("off")), &none());
    for p in ["auto", "instruct", "coding"] {
        assert_quiet("4.2#16", &router("true", Some(p)), &none());
    }
    assert_quiet("4.2#16", &router("true", None), &none());
    // The router not mentioned: nothing to contradict.
    assert_quiet("4.2#16", "[ai.combat]\nprofile = \"off\"\n", &none());
    assert_quiet("4.2#16", "", &none());
}

#[test]
fn the_conversation_profile_needs_search() {
    let t = |backend: &str| {
        format!("[ai.combat]\nprofile = \"conversation\"\n[net.search]\nbackend = \"{backend}\"\n")
    };
    assert_fires("4.2#17", &t("disabled"), &none());
    for backend in ["rustxng", "direct_fetch"] {
        assert_quiet("4.2#17", &t(backend), &none());
    }
    // The default backend is on.
    assert_quiet(
        "4.2#17",
        "[ai.combat]\nprofile = \"conversation\"\n",
        &none(),
    );
    // Only the Conversation profile depends on it.
    assert_quiet(
        "4.2#17",
        "[ai.combat]\nprofile = \"instruct\"\n[net.search]\nbackend = \"disabled\"\n",
        &none(),
    );
}

#[test]
fn search_needs_its_verification_packet_and_combat_full_its_web_search() {
    for backend in ["rustxng", "direct_fetch"] {
        let t = format!(
            "[net.search]\nbackend = \"{backend}\"\nverification_packet = false\n[ai.combat_full]\ninstruct_web_search_enabled = false\n"
        );
        assert_fires("4.2#19", &t, &none());
        assert_fires("4.2#20", &t, &none());
    }
    // The defaults are on, which is fine; with search disabled neither is demanded.
    for quiet in ["", "[net.search]\nverification_packet = true\n"] {
        assert_quiet("4.2#19", quiet, &none());
        assert_quiet("4.2#20", quiet, &none());
    }
    let off = "[net.search]\nbackend = \"disabled\"\nverification_packet = false\n[ai.combat_full]\ninstruct_web_search_enabled = false\n";
    assert_quiet("4.2#19", off, &none());
    assert_quiet("4.2#20", off, &none());
}

// ----------------------------------------------------------------------------------------------------------------
// Ch. 10 values (rules 24 to 28)
// ----------------------------------------------------------------------------------------------------------------

#[test]
fn sul_quant_without_a_passed_gate_warns_and_does_not_abort() {
    let text = "[ai.optimization]\nquant = \"sul_quant\"\n";
    let r = report(text, &none());
    let f = of(&r, "4.2#24");
    assert_eq!(
        (f.len(), f[0].outcome, f[0].effect.is_none()),
        (1, Outcome::Warn, true)
    );
    assert!(!r.aborts());
    assert_quiet("4.2#24", text, &gates(&["A.96"]));
    // Another gate is not this gate.
    assert_fires("4.2#24", text, &gates(&["A.95", "A.97"]));
    for q in ["auto", "q4_k_m", "q5_k_m"] {
        assert_quiet(
            "4.2#24",
            &format!("[ai.optimization]\nquant = \"{q}\"\n"),
            &none(),
        );
    }
}

#[test]
fn the_kv_method_must_be_recognised() {
    for ok in [
        "auto",
        "star_kv",
        "gaac",
        "palquant",
        "puzzlekv",
        "jolt",
        "turbo3",
        "tcq",
        "uncompressed",
    ] {
        assert_quiet(
            "4.2#25",
            &format!("[ai.kv_tier]\nmethod = \"{ok}\"\n"),
            &none(),
        );
    }
    for bad in ["Auto", "star-kv", "", "q8", "uncompressed "] {
        assert_fires(
            "4.2#25",
            &format!("[ai.kv_tier]\nmethod = \"{bad}\"\n"),
            &none(),
        );
    }
    assert_quiet("4.2#25", "", &none());
}

#[test]
fn the_draft_thresholds_have_their_ranges() {
    for (mb, rejected) in [
        (15, true),
        (16, false),
        (32, false),
        (64, false),
        (65, true),
        (0, true),
    ] {
        let r = report(
            &format!("[ai.speculative]\ndraft_kv_compress_threshold_mb = {mb}\n"),
            &none(),
        );
        assert_eq!(!of(&r, "4.2#26").is_empty(), rejected, "threshold {mb}");
    }
    for (steps, rejected) in [
        (7, true),
        (8, false),
        (32, false),
        (128, false),
        (129, true),
        (-1, true),
    ] {
        let r = report(
            &format!("[ai.speculative]\ndraft_refresh_interval_steps = {steps}\n"),
            &none(),
        );
        assert_eq!(!of(&r, "4.2#27").is_empty(), rejected, "steps {steps}");
    }
}

#[test]
fn the_toolprm_model_is_one_of_two_and_the_second_is_refused_with_kernel_level_anti_cheat() {
    let model = |m: &str| format!("[ai.combat_full]\ntoolprm_model = \"{m}\"\n");
    assert_quiet("4.2#28", &model("sul_toolprm_enc"), &kernel_ac());
    assert_quiet("4.2#28", "", &kernel_ac());
    assert_fires("4.2#28", &model("toolrm_qwen3_4b"), &kernel_ac());
    assert_quiet(
        "4.2#28",
        &model("toolrm_qwen3_4b"),
        &games(vec![game(false, None, 0)]),
    );
    // One kernel-level title anywhere in the registry is enough.
    assert_fires(
        "4.2#28",
        &model("toolrm_qwen3_4b"),
        &games(vec![game(false, None, 0), game(true, None, 0)]),
    );
    // Not a model at all.
    assert_fires("4.2#28", &model("something_else"), &none());
    // The second model and a registry that was not read: skipped, not passed.
    let r = report(&model("toolrm_qwen3_4b"), &none());
    assert!(of(&r, "4.2#28").is_empty() && r.skipped.iter().any(|s| s.rule == "4.2#28"));
    // The default model needs no registry.
    assert!(
        !report("", &none())
            .skipped
            .iter()
            .any(|s| s.rule == "4.2#28")
    );
}

// ----------------------------------------------------------------------------------------------------------------
// the release plan (rules 29 and 32)
// ----------------------------------------------------------------------------------------------------------------

#[test]
fn a_toggle_from_a_later_release_is_refused_and_forced_off() {
    let features = [
        ("features.audio.routing_matrix", ReleaseClass::R1),
        ("features.ai.planner_split", ReleaseClass::R2),
    ];
    let ctx = plan(ReleaseClass::R0, &features);
    let text = "[features]\naudio.routing_matrix = true\nai.planner_split = false\n";
    let r = report(text, &ctx);
    let f = of(&r, "4.2#32");
    assert_eq!(f.len(), 1, "only the toggle that is on");
    assert_eq!(
        (f[0].outcome, f[0].code),
        (Outcome::Refuse, Some(CompatCode::ReleaseFeatureMismatch))
    );
    assert_eq!(f[0].paths, vec!["features.audio.routing_matrix"]);
    assert!(!r.aborts(), "a refusal is not a startup abort");
    let eff = r.effective(&Config::parse(text).unwrap());
    assert_eq!(
        eff.get("features.audio.routing_matrix"),
        Some(&toml::Value::Boolean(false))
    );
    assert_eq!(
        eff.get("features.ai.planner_split"),
        Some(&toml::Value::Boolean(false))
    );
    // The installed release is the boundary: its own toggles are fine, the next release's are not.
    assert_quiet(
        "4.2#32",
        "[features]\naudio.routing_matrix = true\n",
        &plan(ReleaseClass::R1, &features),
    );
    assert_quiet(
        "4.2#32",
        "[features]\naudio.routing_matrix = true\n",
        &plan(ReleaseClass::R2, &features),
    );
    assert_fires(
        "4.2#32",
        "[features]\nai.planner_split = true\n",
        &plan(ReleaseClass::R1, &features),
    );
    assert_quiet(
        "4.2#32",
        "[features]\nai.planner_split = true\n",
        &plan(ReleaseClass::R2, &features),
    );
    assert_fires(
        "4.2#32",
        "[features]\naudio.routing_matrix = true\n",
        &plan(
            ReleaseClass::R0,
            &[("features.audio.routing_matrix", ReleaseClass::R4)],
        ),
    );
}

#[test]
fn a_toggle_the_plan_does_not_assign_is_rejected_whatever_its_value() {
    let ctx = plan(
        ReleaseClass::R4,
        &[("features.audio.routing_matrix", ReleaseClass::R1)],
    );
    for value in ["true", "false"] {
        let r = report(&format!("[features]\nnot.in.the.plan = {value}\n"), &ctx);
        let f = of(&r, "4.2#29");
        assert_eq!(
            (f.len(), f[0].code, f[0].paths.clone()),
            (
                1,
                Some(CompatCode::Cfg),
                vec!["features.not.in.the.plan".to_owned()]
            )
        );
        assert!(r.aborts());
    }
    assert_quiet("4.2#29", "[features]\naudio.routing_matrix = false\n", &ctx);
}

#[test]
fn a_toggle_that_is_not_a_boolean_is_rejected_not_read_as_off() {
    let ctx = plan(
        ReleaseClass::R0,
        &[("features.audio.routing_matrix", ReleaseClass::R4)],
    );
    for value in ["\"true\"", "1", "[true]", "0"] {
        let r = report(
            &format!("[features]\naudio.routing_matrix = {value}\n"),
            &ctx,
        );
        assert!(!of(&r, "4.2#29").is_empty(), "{value}");
        assert!(
            of(&r, "4.2#32").is_empty(),
            "{value}: it is rejected, not also refused"
        );
    }
}

#[test]
fn a_toggle_name_the_file_chose_is_printable_and_cannot_be_in_the_plan() {
    let ctx = plan(ReleaseClass::R0, &[]);
    let r = report("[features]\n\"we\\nird\" = true\n", &ctx);
    let f = of(&r, "4.2#29");
    assert_eq!(
        (f.len(), f[0].paths.clone()),
        (1, vec!["features.we?ird".to_owned()])
    );
    assert!(!f[0].paths[0].contains('\n'));
}

#[test]
fn a_toggle_spelled_with_unprintable_characters_is_unassigned_even_if_a_plan_holds_that_spelling() {
    // The plan is the caller's; if it holds the raw spelling, the finding and its effect would name a path that is not the
    // file's. The toggle is rejected as unassigned instead, and nothing is turned off under a mangled name.
    let ctx = plan(ReleaseClass::R0, &[("features.we\nird", ReleaseClass::R4)]);
    let r = report("[features]\n\"we\\nird\" = true\n", &ctx);
    assert!(of(&r, "4.2#32").is_empty(), "{:?}", r.findings);
    let f = of(&r, "4.2#29");
    assert_eq!(
        (f.len(), f[0].paths.clone()),
        (1, vec!["features.we?ird".to_owned()])
    );
    assert!(f[0].effect.is_none());
}

#[test]
fn a_switch_of_the_wrong_type_is_rejected_and_reads_as_its_default_so_the_report_is_complete() {
    for switch in ["auto_disable_resolvable", "warn_missing_dependencies"] {
        let text = format!(
            "[compat]\n{switch} = \"no\"\n[music.playback]\ncrossfade_ms = 500\n[ai.combat_full.thinking]\ncontext = 8192\n"
        );
        let r = report(&text, &none());
        assert!(!of(&r, "4.1#types").is_empty() && r.aborts(), "{switch}");
        // The defaults (both on): the conflict is resolved and the missing dependency is warned about.
        let m15 = of(&r, "5.1#M15");
        assert_eq!(
            (m15.len(), m15[0].outcome),
            (1, Outcome::Resolved),
            "{switch}"
        );
        assert_eq!(of(&r, "5.2#2").len(), 1, "{switch}");
    }
}

#[test]
fn without_a_release_plan_the_release_rules_are_skipped() {
    let r = report("[features]\nanything = true\n", &none());
    assert!(of(&r, "4.2#29").is_empty() && of(&r, "4.2#32").is_empty());
    let skipped: Vec<&str> = r.skipped.iter().map(|s| s.rule).collect();
    assert!(skipped.contains(&"4.2#29") && skipped.contains(&"4.2#32"));
}

// ----------------------------------------------------------------------------------------------------------------
// matrix conflicts the validator resolves (rows 12 to 16) and `[compat] auto_disable_resolvable`
// ----------------------------------------------------------------------------------------------------------------

/// A resolvable conflict: its configuration, the context that makes it a conflict, the one that does not, the setting it
/// is resolved to, and the code it carries.
struct Resolvable {
    row: &'static str,
    text: &'static str,
    conflict: fn() -> Context,
    harmless: fn() -> Context,
    path: &'static str,
    to: toml::Value,
    code: Option<CompatCode>,
}

fn resolvables() -> Vec<Resolvable> {
    use toml::Value::{Boolean, String as S};
    vec![
        Resolvable {
            row: "5.1#M12",
            text: "[features.audio]\nrouting_matrix = true\n",
            conflict: || devices(Some(false), None),
            harmless: || devices(Some(true), None),
            path: "features.audio.routing_matrix",
            to: Boolean(false),
            code: Some(CompatCode::RoutingVirtualCableMissing),
        },
        Resolvable {
            row: "5.1#M13",
            text: "[audio.voice_fx]\nneural_vc = \"rvc\"\n",
            conflict: || gates(&["A.87"]),
            harmless: || gates(&["A.88"]),
            path: "audio.voice_fx.neural_vc",
            to: S("off".into()),
            code: Some(CompatCode::VoiceFxNeuralVcTooSlow),
        },
        Resolvable {
            row: "5.1#M14",
            text: "[music.playback]\nexclusive_mode = true\n",
            conflict: || devices(None, Some(true)),
            harmless: || devices(None, Some(false)),
            path: "music.playback.exclusive_mode",
            to: Boolean(false),
            code: Some(CompatCode::MusicDeviceConflict),
        },
        Resolvable {
            row: "5.1#M15",
            text: "[music.playback]\ncrossfade_ms = 2000\n",
            conflict: none,
            harmless: none,
            path: "music.playback.gapless",
            to: Boolean(false),
            code: None,
        },
        Resolvable {
            row: "5.1#M16",
            text: "[emu.gb]\ncore = \"sul_gb\"\n",
            conflict: || gates(&["A.89"]),
            harmless: || gates(&["A.90"]),
            path: "emu.gb.core",
            to: S("libretro_gambatte".into()),
            code: Some(CompatCode::GbAccuracyGateFailed),
        },
    ]
}

#[test]
fn a_resolvable_conflict_is_resolved_with_a_warning_and_its_code() {
    for c in resolvables() {
        let r = report(c.text, &(c.conflict)());
        let f = of(&r, c.row);
        assert_eq!(f.len(), 1, "{}", c.row);
        assert_eq!(
            (f[0].outcome, f[0].code),
            (Outcome::Resolved, c.code),
            "{}",
            c.row
        );
        let effect = f[0].effect.as_ref().expect("a resolution changes a value");
        assert_eq!(effect.path, c.path, "{}", c.row);
        assert!(!r.aborts(), "{}: resolved, not rejected", c.row);
        let eff = r.effective(&Config::parse(c.text).unwrap());
        assert_eq!(eff.get(c.path), Some(&c.to), "{}", c.row);
    }
}

#[test]
fn with_auto_disable_off_the_same_conflict_rejects_the_configuration() {
    for c in resolvables() {
        let text = format!("[compat]\nauto_disable_resolvable = false\n{}", c.text);
        let r = report(&text, &(c.conflict)());
        let f = of(&r, c.row);
        assert_eq!(f.len(), 1, "{}", c.row);
        assert_eq!(
            (f[0].outcome, f[0].code),
            (Outcome::Reject, Some(c.code.unwrap_or(CompatCode::Cfg))),
            "{}",
            c.row
        );
        assert!(f[0].effect.is_none() && r.aborts(), "{}", c.row);
        // A rejected configuration is not changed.
        let eff = r.effective(&Config::parse(&text).unwrap());
        assert_ne!(eff.get(c.path), Some(&c.to), "{}", c.row);
    }
}

#[test]
fn a_conflict_that_is_not_one_is_quiet() {
    for c in resolvables() {
        // A crossfade next to gapless is a conflict whatever the devices and gates are: its quiet cases are below.
        if c.row != "5.1#M15" {
            assert_quiet(c.row, c.text, &(c.harmless)());
        }
    }
    // Each rule's own trigger is what counts.
    assert_quiet(
        "5.1#M12",
        "[features.audio]\nrouting_matrix = false\n",
        &devices(Some(false), None),
    );
    assert_quiet(
        "5.1#M13",
        "[audio.voice_fx]\nneural_vc = \"off\"\n",
        &none(),
    );
    assert_quiet("5.1#M13", "", &none());
    assert_quiet(
        "5.1#M14",
        "[music.playback]\nexclusive_mode = false\n",
        &devices(None, Some(true)),
    );
    assert_quiet("5.1#M15", "[music.playback]\ncrossfade_ms = 0\n", &none());
    assert_quiet(
        "5.1#M15",
        "[music.playback]\ncrossfade_ms = 2000\ngapless = false\n",
        &none(),
    );
    assert_quiet("5.1#M15", "[music.playback]\ngapless = true\n", &none());
    assert_quiet(
        "5.1#M16",
        "[emu.gb]\ncore = \"libretro_gambatte\"\n",
        &none(),
    );
    assert_quiet("5.1#M16", "[emu.gb]\ncore = \"auto\"\n", &none());
    // Crossfade of one millisecond is a crossfade.
    assert_fires("5.1#M15", "[music.playback]\ncrossfade_ms = 1\n", &none());
}

#[test]
fn a_conflict_that_needs_a_probe_is_skipped_when_it_was_not_made() {
    for (row, text) in [
        ("5.1#M12", "[features.audio]\nrouting_matrix = true\n"),
        ("5.1#M14", "[music.playback]\nexclusive_mode = true\n"),
    ] {
        let r = report(text, &none());
        assert!(of(&r, row).is_empty(), "{row}");
        assert!(
            r.skipped.iter().any(|s| s.rule == row),
            "{row} should have been skipped"
        );
        // Not wanted: no skip either.
        assert!(
            !report("", &none()).skipped.iter().any(|s| s.rule == row),
            "{row}"
        );
    }
}

// ----------------------------------------------------------------------------------------------------------------
// the other rows (17, 20, 21, 22, 23)
// ----------------------------------------------------------------------------------------------------------------

#[test]
fn run_ahead_of_two_frames_needs_a_ring_of_three_slots() {
    let ring = |n: i64| format!("[emu.savestate]\nring_capacity = {n}\n");
    let run_ahead_two = games(vec![game(false, None, 2)]);
    for (n, rejected) in [
        (0, true),
        (1, true),
        (2, true),
        (3, false),
        (4, false),
        (8, false),
    ] {
        assert_eq!(
            fires("5.1#M17", &ring(n), &run_ahead_two),
            rejected,
            "ring {n}"
        );
    }
    // Only a game that runs ahead by two frames needs it.
    assert_quiet(
        "5.1#M17",
        &ring(2),
        &games(vec![game(false, None, 1), game(true, None, 0)]),
    );
    assert_quiet("5.1#M17", &ring(2), &games(vec![]));
    // The shipped default is four.
    assert_quiet("5.1#M17", "", &run_ahead_two);
    // And it is counted, not named.
    let r = report(
        &ring(2),
        &games(vec![game(false, None, 2), game(false, None, 2)]),
    );
    assert!(of(&r, "5.1#M17")[0].message.contains("2 game(s)"));
    // A ring that is too small and a registry that was not read: skipped. A big enough ring needs no registry.
    let r = report(&ring(2), &none());
    assert!(r.skipped.iter().any(|s| s.rule == "5.1#M17") && of(&r, "5.1#M17").is_empty());
    assert!(
        !report(&ring(4), &none())
            .skipped
            .iter()
            .any(|s| s.rule == "5.1#M17")
    );
}

#[test]
fn the_planner_needs_a_loaded_tier() {
    let t = |mode: &str, split: &str| {
        format!(
            "[ai.optimization]\noffload_mode = \"{mode}\"\n[features.ai]\nplanner_split = {split}\n"
        )
    };
    assert_fires("5.1#M20", &t("none", "true"), &none());
    for (mode, split) in [
        ("none", "false"),
        ("auto", "true"),
        ("nkvo", "true"),
        ("auto", "false"),
    ] {
        assert_quiet("5.1#M20", &t(mode, split), &none());
    }
    assert_quiet(
        "5.1#M20",
        "[ai.optimization]\noffload_mode = \"none\"\n",
        &none(),
    );
    // A planner switch that is not a boolean is the type pass's to report, and this rule does not guess what it meant.
    let wrong = t("none", "\"yes\"");
    assert_quiet("5.1#M20", &wrong, &none());
    assert_fires("4.1#types", &wrong, &none());
}

#[test]
fn the_vault_paths_are_extended_through_the_file_picker_only() {
    for bad in ["[\"C:/Users/x/Pictures\"]", "\"C:/x\"", "5", "[\"\"]"] {
        let r = report(&format!("[vault]\nextra_paths = {bad}\n"), &none());
        let f = of(&r, "5.1#M21");
        assert_eq!(f.len(), 1, "{bad}");
        assert_eq!(
            (f[0].outcome, f[0].code),
            (Outcome::Reject, Some(CompatCode::Cfg))
        );
        assert_eq!(f[0].tier1, Some("vault:add_extra_path_via_config"));
        assert!(r.aborts());
        // The path the file holds never reaches the finding.
        assert!(!f[0].message.contains("Users") && !f[0].message.contains("C:"));
    }
    // The shipped value is an empty array.
    for ok in [
        "[vault]\nextra_paths = []\n",
        "[vault]\nenabled = true\n",
        "",
    ] {
        assert_quiet("5.1#M21", ok, &none());
    }
}

#[test]
fn turning_the_webview_hardening_off_is_a_tier_1_event() {
    let r = report("[webview]\nisolation_pattern = false\n", &none());
    let f = of(&r, "5.1#M22");
    assert_eq!(
        (f.len(), f[0].outcome, f[0].tier1),
        (
            1,
            Outcome::Confirm,
            Some("webview:disable_isolation_pattern")
        )
    );
    assert!(r.needs_confirmation() && !r.aborts());
    assert_quiet("5.1#M22", "[webview]\nisolation_pattern = true\n", &none());
    assert_quiet("5.1#M22", "", &none());

    for mode in ["off", "standard", "", "STRICT"] {
        let r = report(
            &format!("[webview]\nenhanced_security_mode = \"{mode}\"\n"),
            &none(),
        );
        let f = of(&r, "5.1#M23");
        assert_eq!(
            (f.len(), f[0].outcome, f[0].tier1),
            (1, Outcome::Confirm, Some("webview:disable_strict_esm")),
            "{mode:?}"
        );
    }
    assert_quiet(
        "5.1#M23",
        "[webview]\nenhanced_security_mode = \"strict\"\n",
        &none(),
    );
    assert_quiet("5.1#M23", "", &none());
}

// ----------------------------------------------------------------------------------------------------------------
// the layered VRAM ceiling (rule 35)
// ----------------------------------------------------------------------------------------------------------------

const IDLE: RuntimeState = RuntimeState {
    game_running: false,
    combat_ai_on: false,
    deep_loaded: false,
    broadcast_4k: false,
    frame_gen_active: false,
};
const GAME_AI_OFF: RuntimeState = RuntimeState {
    game_running: true,
    ..IDLE
};
const GAME_AI_ON: RuntimeState = RuntimeState {
    game_running: true,
    combat_ai_on: true,
    ..IDLE
};

fn outcome_of_35(text: &str, mb: u32, state: RuntimeState) -> Option<Outcome> {
    let r = report(text, &vram(mb, state));
    of(&r, "4.2#35").first().map(|f| f.outcome)
}

#[test]
fn idle_is_capped_at_500_mb_with_the_tolerance_of_ten_percent() {
    assert_eq!(outcome_of_35("", 0, IDLE), None);
    assert_eq!(outcome_of_35("", 500, IDLE), None);
    assert_eq!(outcome_of_35("", 501, IDLE), Some(Outcome::Warn));
    assert_eq!(
        outcome_of_35("", 550, IDLE),
        Some(Outcome::Warn),
        "10% over is the tolerance"
    );
    assert_eq!(outcome_of_35("", 551, IDLE), Some(Outcome::Reject));
    assert_eq!(outcome_of_35("", 8000, IDLE), Some(Outcome::Reject));
}

#[test]
fn a_game_with_combat_ai_off_is_capped_at_2_gb_and_over_it_only_warns() {
    assert_eq!(outcome_of_35("", 2048, GAME_AI_OFF), None);
    assert_eq!(outcome_of_35("", 2049, GAME_AI_OFF), Some(Outcome::Warn));
    assert_eq!(
        outcome_of_35("", 20000, GAME_AI_OFF),
        Some(Outcome::Warn),
        "never an error at this layer"
    );
    assert!(!report("", &vram(20000, GAME_AI_OFF)).aborts());
}

#[test]
fn a_game_with_combat_ai_on_is_capped_at_3_gb_with_the_tolerance() {
    assert_eq!(outcome_of_35("", 3072, GAME_AI_ON), None);
    assert_eq!(outcome_of_35("", 3073, GAME_AI_ON), Some(Outcome::Warn));
    assert_eq!(outcome_of_35("", 3379, GAME_AI_ON), Some(Outcome::Warn));
    assert_eq!(outcome_of_35("", 3380, GAME_AI_ON), Some(Outcome::Reject));
    // The R0 Combat Full stack from the spec (about 1.77 GB) fits with headroom.
    let r = report("", &vram(1770, GAME_AI_ON));
    assert_eq!(
        r.vram.map(|v| (v.layer, v.headroom_mb)),
        Some(("game, combat AI on", 1302))
    );
}

#[test]
fn the_tolerance_is_the_configured_percentage() {
    let pct = |p: u32| format!("[compat]\nrefuse_over_budget_pct = {p}\n");
    assert_eq!(outcome_of_35(&pct(0), 501, IDLE), Some(Outcome::Reject));
    assert_eq!(outcome_of_35(&pct(0), 500, IDLE), None);
    assert_eq!(outcome_of_35(&pct(20), 600, IDLE), Some(Outcome::Warn));
    assert_eq!(outcome_of_35(&pct(20), 601, IDLE), Some(Outcome::Reject));
    assert_eq!(outcome_of_35(&pct(100), 1000, IDLE), Some(Outcome::Warn));
    assert_eq!(outcome_of_35(&pct(100), 1001, IDLE), Some(Outcome::Reject));
    // A value outside 0..=100 is rejected by its own rule and does not widen the ceiling here.
    let r = report(
        "[compat]\nrefuse_over_budget_pct = 5000\n",
        &vram(560, IDLE),
    );
    assert_eq!(
        of(&r, "4.2#35").first().map(|f| f.outcome),
        Some(Outcome::Reject)
    );
    assert!(!of(&r, "4.1#compat").is_empty());
}

#[test]
fn deep_broadcast_4k_or_frame_generation_with_a_game_needs_the_persons_confirmation() {
    for state in [
        RuntimeState {
            deep_loaded: true,
            ..GAME_AI_ON
        },
        RuntimeState {
            broadcast_4k: true,
            ..GAME_AI_OFF
        },
        RuntimeState {
            frame_gen_active: true,
            ..GAME_AI_ON
        },
    ] {
        let r = report("", &vram(6000, state));
        let f = of(&r, "4.2#35");
        assert_eq!((f.len(), f[0].outcome), (1, Outcome::Confirm), "{state:?}");
        assert!(r.needs_confirmation() && !r.aborts() && r.vram.is_none());
    }
}

#[test]
fn deep_or_broadcast_4k_with_no_game_has_no_ceiling_in_the_spec_and_is_skipped() {
    for state in [
        RuntimeState {
            deep_loaded: true,
            ..IDLE
        },
        RuntimeState {
            broadcast_4k: true,
            ..IDLE
        },
    ] {
        let r = report("", &vram(6000, state));
        assert!(of(&r, "4.2#35").is_empty() && r.skipped.iter().any(|s| s.rule == "4.2#35"));
        assert!(r.vram.is_none());
    }
}

#[test]
fn an_unmeasured_footprint_is_skipped_and_the_headroom_is_reported_not_used() {
    let r = report("", &none());
    assert!(r.skipped.iter().any(|s| s.rule == "4.2#35") && r.vram.is_none());
    let r = report("", &vram(2000, GAME_AI_OFF));
    assert_eq!(
        r.vram.map(|v| (v.ceiling_mb, v.headroom_mb)),
        Some((2048, 48))
    );
    let r = report("", &vram(2100, GAME_AI_OFF));
    assert_eq!(
        r.vram.map(|v| v.headroom_mb),
        Some(-52),
        "over the ceiling the headroom is negative"
    );
}

// ----------------------------------------------------------------------------------------------------------------
// what a report never holds
// ----------------------------------------------------------------------------------------------------------------

#[test]
fn a_report_never_holds_a_value_from_the_file() {
    let text = r#"
[net.search]
backend = "SECRET_BACKEND"
verification_packet = "SECRET_STRING"
[audio.governor]
max_buffer_samples = 987654321
[vault]
extra_paths = ["C:/Users/SECRET_PERSON/Pictures"]
[webview]
enhanced_security_mode = "SECRET_MODE"
[ai.speculative]
SECRET_KEY_chain = ["SECRET_RUNG"]
combat_chain = ["SECRET_RUNG2"]
[features]
SECRET_FEATURE = true
"#;
    let r = report(text, &plan(ReleaseClass::R0, &[]));
    assert!(!r.findings.is_empty());
    let json = serde_json::to_string(&r).unwrap();
    let log = r.log_lines().join("\n");
    for secret in [
        "SECRET_BACKEND",
        "SECRET_STRING",
        "987654321",
        "SECRET_PERSON",
        "SECRET_MODE",
        "SECRET_RUNG",
        "C:/Users",
    ] {
        assert!(
            !json.contains(secret) && !log.contains(secret),
            "{secret} reached the report"
        );
    }
    // The key names the file chose do appear (they are what the person needs to find), and are printable.
    assert!(json.contains("SECRET_KEY_chain") && json.contains("SECRET_FEATURE"));
}

// ----------------------------------------------------------------------------------------------------------------
// the coverage table and the rules agree
// ----------------------------------------------------------------------------------------------------------------

/// One case for each built rule: a configuration and a context that make it fire.
fn cases() -> Vec<(&'static str, &'static str, Context)> {
    let features = [("features.audio.routing_matrix", ReleaseClass::R3)];
    vec![
        ("4.1#types", "[frame_gen]\nenabled = 3\n", none()),
        (
            "4.1#compat",
            "[compat]\nrefuse_over_budget_pct = 500\n",
            none(),
        ),
        (
            "4.2#1",
            "[ai.speculative]\ncombat_chain = [\"medusa\"]\n",
            none(),
        ),
        (
            "4.2#4",
            "[audio.dsp]\nstability_check_on_load = false\n",
            none(),
        ),
        ("4.2#5", "", caps(&[])),
        ("4.2#6", "", games(vec![game(true, Some("auto"), 0)])),
        ("4.2#7", "[frame_gen]\nbase_fps_gate = 10\n", none()),
        (
            "4.2#8",
            "[audio.governor]\nmax_buffer_samples = 4096\n",
            none(),
        ),
        (
            "4.2#9",
            "[ai.speculative]\ncombat_coding_chain = [\"none\"]\n",
            none(),
        ),
        (
            "4.2#10",
            "[ai.combat_full.instruct]\ncontext = 8192\n[ai.combat_full.thinking]\ncontext = 4096\n",
            none(),
        ),
        (
            "4.2#11",
            "[ai.combat_full.thinking]\nreasoning_budget = 0\n",
            none(),
        ),
        (
            "4.2#12",
            "[ai.combat_full.thinking]\ncontext = 8192\n[ai.combat_full.conversation]\ncontext = 4096\n",
            none(),
        ),
        (
            "4.2#13",
            "[ai.combat_full.conversation]\nreasoning_budget = 0\n",
            none(),
        ),
        ("4.2#14", "[ai.combat]\nprofile = \"instruct\"\n", none()),
        ("4.2#15", "[ai.combat]\nprofile = \"auto\"\n", none()),
        (
            "4.2#16",
            "[ai.combat]\nprofile = \"off\"\n[ai.combat_router]\nenabled = true\n",
            none(),
        ),
        (
            "4.2#17",
            "[ai.combat]\nprofile = \"conversation\"\n[net.search]\nbackend = \"disabled\"\n",
            none(),
        ),
        (
            "4.2#19",
            "[net.search]\nverification_packet = false\n",
            none(),
        ),
        (
            "4.2#20",
            "[ai.combat_full]\ninstruct_web_search_enabled = false\n",
            none(),
        ),
        (
            "4.2#24",
            "[ai.optimization]\nquant = \"sul_quant\"\n",
            none(),
        ),
        ("4.2#25", "[ai.kv_tier]\nmethod = \"q8\"\n", none()),
        (
            "4.2#26",
            "[ai.speculative]\ndraft_kv_compress_threshold_mb = 1\n",
            none(),
        ),
        (
            "4.2#27",
            "[ai.speculative]\ndraft_refresh_interval_steps = 1\n",
            none(),
        ),
        (
            "4.2#28",
            "[ai.combat_full]\ntoolprm_model = \"toolrm_qwen3_4b\"\n",
            kernel_ac(),
        ),
        (
            "4.2#29",
            "[features]\nunknown = true\n",
            plan(ReleaseClass::R0, &[]),
        ),
        (
            "4.2#32",
            "[features.audio]\nrouting_matrix = true\n",
            plan(ReleaseClass::R0, &features),
        ),
        ("4.2#35", "", vram(4000, GAME_AI_ON)),
        (
            "5.1#M1",
            "[features.broadcast.capture]\ngame_hook = true\n",
            kernel_ac(),
        ),
        (
            "6#B-62",
            "[broadcast.video]\ncapture_backend = \"game_hook\"\n",
            kernel_ac(),
        ),
        ("5.1#M9", "[frame_gen]\nenabled = true\n", kernel_ac()),
        (
            "5.1#M12",
            "[features.audio]\nrouting_matrix = true\n",
            devices(Some(false), None),
        ),
        ("5.1#M13", "[audio.voice_fx]\nneural_vc = \"rvc\"\n", none()),
        (
            "5.1#M14",
            "[music.playback]\nexclusive_mode = true\n",
            devices(None, Some(true)),
        ),
        ("5.1#M15", "[music.playback]\ncrossfade_ms = 500\n", none()),
        ("5.1#M16", "[emu.gb]\ncore = \"sul_gb\"\n", none()),
        (
            "5.1#M17",
            "[emu.savestate]\nring_capacity = 2\n",
            games(vec![game(false, None, 2)]),
        ),
        (
            "5.1#M20",
            "[ai.optimization]\noffload_mode = \"none\"\n[features.ai]\nplanner_split = true\n",
            none(),
        ),
        ("5.1#M21", "[vault]\nextra_paths = [\"x\"]\n", none()),
        ("5.1#M22", "[webview]\nisolation_pattern = false\n", none()),
        (
            "5.1#M23",
            "[webview]\nenhanced_security_mode = \"off\"\n",
            none(),
        ),
        (
            "10.1#destructive",
            "[ai.combat]\ndestructive_action_always_thinking = false\n",
            none(),
        ),
        (
            "5.2#1",
            "[ai.combat_full.conversation]\ncontext = 16384\n",
            none(),
        ),
        (
            "5.2#2",
            "[ai.combat_full.thinking]\ncontext = 8192\n",
            none(),
        ),
        ("5.2#3", "[ai.combat_full.coding]\ncontext = 8192\n", none()),
    ]
}

#[test]
fn every_built_rule_has_a_case_that_makes_it_fire_and_nothing_else_is_raised() {
    let table = cases();
    let in_table: BTreeSet<&str> = table.iter().map(|(id, _, _)| *id).collect();
    assert_eq!(in_table.len(), table.len(), "a rule has two cases");
    let built: BTreeSet<&str> = coverage::built_ids().collect();
    assert_eq!(in_table, built, "the cases and the coverage table disagree");
    for (id, text, ctx) in &table {
        assert_fires(id, text, ctx);
        // Whatever else this case raises is also a built rule.
        for raised in ids(&report(text, ctx)) {
            assert!(
                built.contains(raised),
                "{raised} is raised but not built in the coverage table"
            );
        }
    }
}

#[test]
fn a_rule_that_is_not_built_raises_nothing() {
    // The matrix names things this validator does not decide. Say them all at once: nothing is raised under their ids.
    let text = r#"
[ai.speculative]
medusa_temperature_scaling = false
kv_cache_k = "q8_0"
[ai.combat_full]
retrace_enabled = false
toolprm_enabled = true
[broadcast.audio]
exclusive_mode = true
[frame_gen]
allow_with_run_ahead = true
"#;
    let r = report(text, &kernel_ac());
    let not_built: BTreeSet<&str> = coverage::ENTRIES
        .iter()
        .filter(|e| matches!(e.status, coverage::Status::NotBuilt(_)))
        .map(|e| e.id)
        .collect();
    for id in ids(&r) {
        assert!(!not_built.contains(id), "{id} is not built but was raised");
    }
}

#[test]
fn the_effective_configuration_changes_only_what_a_finding_says() {
    let text = "[music.playback]\ncrossfade_ms = 500\nexclusive_mode = false\n[other]\nkept = 1\n";
    let config = Config::parse(text).unwrap();
    let r = validate(&config, &none());
    let eff = r.effective(&config);
    assert_eq!(
        eff.get("music.playback.gapless"),
        Some(&toml::Value::Boolean(false))
    );
    assert_eq!(eff.get("other.kept"), Some(&toml::Value::Integer(1)));
    assert_eq!(
        eff.get("music.playback.crossfade_ms"),
        Some(&toml::Value::Integer(500))
    );
    // The input is untouched.
    assert_eq!(config.get("music.playback.gapless"), None);
    // Every effect a finding carries is a boolean or a fixed text, never a value from the file.
    for f in &r.findings {
        if let Some(e) = &f.effect {
            assert!(matches!(e.to, Setting::Bool(_) | Setting::Text(_)));
        }
    }
}

#[test]
fn a_realistic_configuration_with_several_problems_reports_each_once_and_in_the_spec_order() {
    let text = r#"
[frame_gen]
base_fps_gate = 20
[audio.governor]
max_buffer_samples = 4096
[ai.combat]
profile = "auto"
[ai.speculative]
combat_chain = ["medusa", "ngram"]
[webview]
isolation_pattern = false
"#;
    let r = report(text, &none());
    assert_eq!(
        ids(&r),
        vec!["4.2#1", "4.2#7", "4.2#8", "4.2#15", "5.1#M22"]
    );
    assert!(r.aborts() && r.needs_confirmation());
    assert_eq!(
        (r.count(Outcome::Reject), r.count(Outcome::Confirm)),
        (4, 1)
    );
}
