//! The cross-cutting validator rules of Ch. 1 §4.2, numbered as the spec numbers them (the rule id is `4.2#<n>`).
//!
//! Rules 2, 3, 18, 21, 22, 23, 30, 31, 33 and 34 are not here: each names a key no chapter defines, a fact only the running
//! system has, or a document that is not written. [`crate::coverage`] gives the reason for each.

use super::Run;
use crate::code::CompatCode;
use crate::finding::{Setting, tidy};
use crate::keys::{self as k, Key};
use toml::Value;

pub(super) fn run(run: &mut Run<'_>) {
    chains_end_in_none(run);
    stability_check(run);
    ring_view_capability(run);
    frame_gen_on_kernel_ac(run);
    base_fps_floor(run);
    buffer_ceiling(run);
    single_combat_chain(run);
    larger_context(
        run,
        "4.2#10",
        &k::THINKING_CONTEXT,
        &k::INSTRUCT_CONTEXT,
        "Thinking",
    );
    reasoning_enabled(run, "4.2#11", &k::THINKING_BUDGET);
    larger_context(
        run,
        "4.2#12",
        &k::CONVERSATION_CONTEXT,
        &k::THINKING_CONTEXT,
        "Conversation",
    );
    reasoning_enabled(run, "4.2#13", &k::CONVERSATION_BUDGET);
    fixed_profile_overridden(run);
    auto_needs_router(run);
    router_matches_profile(run);
    conversation_needs_search(run);
    search_verification(run);
    search_in_combat_full(run);
    quant_needs_gate(run);
    kv_method_recognised(run);
    draft_threshold(run);
    draft_refresh(run);
    toolprm_model(run);
    release_plan(run);
}

/// The per-profile chain keys the spec forbids (Combat Full has one chain, `combat_chain`).
pub(super) const PER_PROFILE_CHAINS: [&str; 4] = [
    "combat_instruct_chain",
    "combat_thinking_chain",
    "combat_conversation_chain",
    "combat_coding_chain",
];

/// Rule 1: every speculation chain, the `<tier>_chain` arrays under `[ai.speculative]`, ends in `"none"`.
fn chains_end_in_none(run: &mut Run<'_>) {
    run.ran();
    let cfg = run.cfg;
    for (name, value) in cfg.entries("ai.speculative") {
        // The four per-profile keys are rejected by rule 9, once, and not again here.
        if !name.ends_with("_chain") || PER_PROFILE_CHAINS.contains(&name) {
            continue;
        }
        let path = format!("ai.speculative.{}", tidy(name));
        let Value::Array(rungs) = value else {
            run.cfg_error(
                "4.2#1",
                &[&path],
                "a speculation chain is an array of rung names",
            );
            continue;
        };
        if !rungs.iter().all(Value::is_str) {
            run.cfg_error(
                "4.2#1",
                &[&path],
                "a speculation chain is an array of rung names (strings)",
            );
        } else if rungs.last().and_then(Value::as_str) != Some("none") {
            run.reject(
                "4.2#1",
                CompatCode::SpecChainUnterminated,
                &[&path],
                "a speculation chain must end in \"none\"",
            );
        }
    }
}

/// Rule 4.
fn stability_check(run: &mut Run<'_>) {
    run.ran();
    if run.cfg.flag(&k::DSP_STABILITY) == Some(false) {
        run.cfg_error(
            "4.2#4",
            &[k::DSP_STABILITY.path],
            "`audio.dsp.stability_check_on_load` must be true",
        );
    }
}

/// Rule 5: the ring view needs the `sul-wire:default` Tauri capability.
fn ring_view_capability(run: &mut Run<'_>) {
    if run.cfg.flag(&k::WIRE_RING_VIEW) != Some(true) {
        run.ran();
        return;
    }
    let Some(capabilities) = &run.ctx.capabilities else {
        run.skip(
            "4.2#5",
            "the Tauri capabilities were not read (Context::capabilities)",
        );
        return;
    };
    run.ran();
    if !capabilities.contains("sul-wire:default") {
        run.cfg_error("4.2#5", &[k::WIRE_RING_VIEW.path], "`wire.ring_view_enabled` needs the `sul-wire:default` Tauri capability, which the shell does not declare");
    }
}

/// Rule 6 (and §5.1 row 9, §5.5): frame generation is structurally refused on a kernel-level anti-cheat title.
///
/// A game that sets its own `frame_gen.engine` to anything but `"off"` is asking for something that cannot happen: the
/// configuration is rejected (E_CFG, as rule 6 says). A game that sets nothing inherits the global default; if that
/// default is on, the title is refused (reported, FG stays off for it) and the configuration is not rejected, because
/// nobody asked for it on that title.
fn frame_gen_on_kernel_ac(run: &mut Run<'_>) {
    let Some(games) = run.ctx.registry() else {
        run.skip("4.2#6", "the game registry was not read (Context::games)");
        if run.cfg.flag(&k::FG_ENABLED) == Some(true) {
            run.skip("5.1#M9", "the game registry was not read (Context::games)");
        } else {
            run.ran();
        }
        return;
    };
    run.ran();
    let explicit = games
        .iter()
        .filter(|g| {
            g.kernel_level
                && g.frame_gen_engine
                    .as_deref()
                    .is_some_and(|engine| engine != "off")
        })
        .count();
    if explicit > 0 {
        run.cfg_error(
            "4.2#6",
            &["frame_gen.enabled"],
            format!("{explicit} game(s) with kernel-level anti-cheat set a frame-generation engine other than \"off\"; frame generation is structurally refused on them"),
        );
    }
    run.ran();
    if run.cfg.flag(&k::FG_ENABLED) == Some(true) {
        let inherit = games
            .iter()
            .filter(|g| g.kernel_level && g.frame_gen_engine.is_none())
            .count();
        if inherit > 0 {
            run.refuse(
                "5.1#M9",
                None,
                k::FG_ENABLED.path,
                None,
                format!("frame generation is refused for {inherit} game(s) with kernel-level anti-cheat and stays off for them (E_REFUSAL_POLICY)"),
            );
        }
    }
}

/// Rule 7: the base-fps gate has a floor of 25.
fn base_fps_floor(run: &mut Run<'_>) {
    run.ran();
    if run.cfg.number(&k::FG_BASE_FPS_GATE).is_some_and(|n| n < 25) {
        run.cfg_error(
            "4.2#7",
            &[k::FG_BASE_FPS_GATE.path],
            "`frame_gen.base_fps_gate` is below the safety floor of 25",
        );
    }
}

/// Rule 8: a governor buffer above 2048 samples is a latency bug, not a feature.
fn buffer_ceiling(run: &mut Run<'_>) {
    run.ran();
    if run
        .cfg
        .number(&k::GOVERNOR_MAX_BUFFER)
        .is_some_and(|n| n > 2048)
    {
        run.cfg_error(
            "4.2#8",
            &[k::GOVERNOR_MAX_BUFFER.path],
            "`audio.governor.max_buffer_samples` is above 2048",
        );
    }
}

/// Rule 9 (and §5.1 row 28): Combat Full has one chain.
fn single_combat_chain(run: &mut Run<'_>) {
    run.ran();
    let cfg = run.cfg;
    for name in PER_PROFILE_CHAINS {
        let path = format!("ai.speculative.{name}");
        if cfg
            .entries("ai.speculative")
            .iter()
            .any(|(key, _)| *key == name)
        {
            run.cfg_error("4.2#9", &[&path], "Combat Full has one chain (`combat_chain`) for all four profiles; a per-profile chain is rejected");
        }
    }
}

/// Rules 10 and 12: one profile's context must be strictly larger than another's when both are set. The spec's formula says
/// "<", its sentence says "larger", and Gate A says ">": equal is rejected.
fn larger_context(run: &mut Run<'_>, rule: &'static str, bigger: &Key, smaller: &Key, name: &str) {
    run.ran();
    if let (Some(big), Some(small)) = (run.cfg.number(bigger), run.cfg.number(smaller)) {
        if big <= small {
            run.cfg_error(
                rule,
                &[bigger.path, smaller.path],
                format!("the {name} context must be larger than the one it extends"),
            );
        }
    }
}

/// Rules 11 and 13: reasoning must be on: a positive budget, or -1 for unbounded. Zero is off, and below -1 is not a budget.
fn reasoning_enabled(run: &mut Run<'_>, rule: &'static str, key: &Key) {
    run.ran();
    if run.cfg.number(key).is_some_and(|n| n == 0 || n < -1) {
        run.cfg_error(
            rule,
            &[key.path],
            format!(
                "`{}` must enable reasoning: a positive budget, or -1 for unbounded",
                key.path
            ),
        );
    }
}

const FIXED_PROFILES: [&str; 4] = ["instruct", "thinking", "conversation", "coding"];

/// Rule 14: a fixed profile with the destructive-action invariant on is allowed, and warns.
fn fixed_profile_overridden(run: &mut Run<'_>) {
    run.ran();
    let fixed = run
        .cfg
        .text(&k::COMBAT_PROFILE)
        .is_some_and(|p| FIXED_PROFILES.contains(&p));
    if fixed && run.cfg.flag(&k::COMBAT_DESTRUCTIVE) == Some(true) {
        run.warn(
            "4.2#14",
            &[k::COMBAT_PROFILE.path],
            "the fixed profile is overridden for destructive actions (they always run in Thinking)",
        );
    }
}

/// Rule 15: `auto` needs the router on. It reports an `auto` profile with the router off, or not set, once; rule 16 does not.
fn auto_needs_router(run: &mut Run<'_>) {
    run.ran();
    if run.cfg.text(&k::COMBAT_PROFILE) == Some("auto")
        && run.cfg.flag(&k::ROUTER_ENABLED) != Some(true)
    {
        run.cfg_error(
            "4.2#15",
            &[k::COMBAT_PROFILE.path, k::ROUTER_ENABLED.path],
            "`ai.combat.profile = \"auto\"` needs `ai.combat_router.enabled = true`",
        );
    }
}

/// Rule 16: with the router off the profile must be set to a fixed one (or `off`); `off` with the router on has no router to
/// run. (An `auto` profile with the router off is rule 15's, and a value that is not a profile at all is the type pass's.)
fn router_matches_profile(run: &mut Run<'_>) {
    run.ran();
    let profile = run.cfg.text(&k::COMBAT_PROFILE);
    match run.cfg.flag(&k::ROUTER_ENABLED) {
        Some(false) if profile.is_none() => {
            run.cfg_error("4.2#16", &[k::ROUTER_ENABLED.path, k::COMBAT_PROFILE.path], "with `ai.combat_router.enabled = false`, `ai.combat.profile` must be set to a fixed profile or \"off\"");
        }
        Some(true) if profile == Some("off") => {
            run.cfg_error(
                "4.2#16",
                &[k::ROUTER_ENABLED.path, k::COMBAT_PROFILE.path],
                "`ai.combat.profile = \"off\"` with the router enabled: there is no router to run",
            );
        }
        _ => {}
    }
}

fn search_on(run: &Run<'_>) -> bool {
    run.cfg
        .text(&k::SEARCH_BACKEND)
        .is_some_and(|backend| backend != "disabled")
}

/// Rule 17 (and §5.1 row 24): the Conversation profile depends on search.
fn conversation_needs_search(run: &mut Run<'_>) {
    run.ran();
    if run.cfg.text(&k::COMBAT_PROFILE) == Some("conversation")
        && run.cfg.text(&k::SEARCH_BACKEND) == Some("disabled")
    {
        run.cfg_error(
            "4.2#17",
            &[k::COMBAT_PROFILE.path, k::SEARCH_BACKEND.path],
            "`ai.combat.profile = \"conversation\"` needs `net.search.backend` not \"disabled\"",
        );
    }
}

/// Rule 19.
fn search_verification(run: &mut Run<'_>) {
    run.ran();
    if search_on(run) && run.cfg.flag(&k::SEARCH_VERIFICATION) == Some(false) {
        run.cfg_error(
            "4.2#19",
            &[k::SEARCH_VERIFICATION.path],
            "`net.search.verification_packet` must be true while search is on",
        );
    }
}

/// Rule 20.
fn search_in_combat_full(run: &mut Run<'_>) {
    run.ran();
    if search_on(run) && run.cfg.flag(&k::INSTRUCT_WEB_SEARCH) == Some(false) {
        run.cfg_error(
            "4.2#20",
            &[k::INSTRUCT_WEB_SEARCH.path],
            "`ai.combat_full.instruct_web_search_enabled` must be true while search is on",
        );
    }
}

/// Rule 24: `sul_quant` needs A.96. A warning, not an error: the runtime hides sul-quant and uses llama.cpp Q4_K_S.
fn quant_needs_gate(run: &mut Run<'_>) {
    run.ran();
    if run.cfg.text(&k::OPT_QUANT) == Some("sul_quant") && !run.ctx.gate_passed("A.96") {
        run.warn("4.2#24", &[k::OPT_QUANT.path], "A.96 has not passed on this hardware: sul-quant is hidden and llama.cpp Q4_K_S is used");
    }
}

const KV_METHODS: [&str; 9] = [
    "auto",
    "star_kv",
    "gaac",
    "palquant",
    "puzzlekv",
    "jolt",
    "turbo3",
    "tcq",
    "uncompressed",
];

/// Rule 25.
fn kv_method_recognised(run: &mut Run<'_>) {
    run.ran();
    if run
        .cfg
        .text(&k::KV_METHOD)
        .is_some_and(|m| !KV_METHODS.contains(&m))
    {
        run.cfg_error(
            "4.2#25",
            &[k::KV_METHOD.path],
            format!(
                "`ai.kv_tier.method` must be one of: {}",
                KV_METHODS.join(", ")
            ),
        );
    }
}

/// Rule 26.
fn draft_threshold(run: &mut Run<'_>) {
    run.ran();
    if run
        .cfg
        .number(&k::DRAFT_THRESHOLD_MB)
        .is_some_and(|n| !(16..=64).contains(&n))
    {
        run.cfg_error(
            "4.2#26",
            &[k::DRAFT_THRESHOLD_MB.path],
            "`ai.speculative.draft_kv_compress_threshold_mb` must be between 16 and 64",
        );
    }
}

/// Rule 27.
fn draft_refresh(run: &mut Run<'_>) {
    run.ran();
    if run
        .cfg
        .number(&k::DRAFT_REFRESH_STEPS)
        .is_some_and(|n| !(8..=128).contains(&n))
    {
        run.cfg_error(
            "4.2#27",
            &[k::DRAFT_REFRESH_STEPS.path],
            "`ai.speculative.draft_refresh_interval_steps` must be between 8 and 128",
        );
    }
}

/// Rule 28: the ToolPRM model is one of two, and the second is refused when any game has kernel-level anti-cheat.
fn toolprm_model(run: &mut Run<'_>) {
    let Some(model) = run.cfg.text(&k::TOOLPRM_MODEL) else {
        run.ran();
        return;
    };
    match model {
        "sul_toolprm_enc" => run.ran(),
        "toolrm_qwen3_4b" => {
            if run.ctx.registry().is_none() {
                run.skip("4.2#28", "the game registry was not read (Context::games)");
                return;
            }
            run.ran();
            if run.ctx.kernel_level_games() > 0 {
                run.cfg_error(
                    "4.2#28",
                    &[k::TOOLPRM_MODEL.path],
                    "`toolrm_qwen3_4b` is refused while any game has kernel-level anti-cheat",
                );
            }
        }
        _ => {
            run.ran();
            run.cfg_error(
                "4.2#28",
                &[k::TOOLPRM_MODEL.path],
                "`ai.combat_full.toolprm_model` must be \"sul_toolprm_enc\" or \"toolrm_qwen3_4b\"",
            );
        }
    }
}

/// Rules 29 and 32: every `[features]` toggle belongs to a release class, and none from a later class than the installed
/// binary may be on.
fn release_plan(run: &mut Run<'_>) {
    let Some(plan) = &run.ctx.release else {
        run.skip("4.2#29", "no release plan was supplied (Context::release)");
        run.skip("4.2#32", "no release plan was supplied (Context::release)");
        return;
    };
    run.ran();
    run.ran();
    let cfg = run.cfg;
    for (path, value) in cfg.leaves("features") {
        let shown = tidy(&path);
        let Value::Boolean(on) = value else {
            // A toggle that is not a boolean could not be read as "off" by rule 32, so it is not let through.
            run.cfg_error("4.2#29", &[&shown], "a `[features]` toggle is a boolean");
            continue;
        };
        // The plan's paths are plain, so a key the file spelled with anything else cannot be in it: it is unassigned.
        let assigned = if shown == path {
            plan.feature_release.get(&path)
        } else {
            None
        };
        match assigned {
            None => run.cfg_error(
                "4.2#29",
                &[&shown],
                "this `[features]` toggle is not assigned to a release class",
            ),
            Some(class) if *on && *class > plan.installed => run.refuse(
                "4.2#32",
                Some(CompatCode::ReleaseFeatureMismatch),
                &shown,
                Some(Setting::Bool(false)),
                "this toggle belongs to a later release than the installed one and stays off",
            ),
            Some(_) => {}
        }
    }
}
