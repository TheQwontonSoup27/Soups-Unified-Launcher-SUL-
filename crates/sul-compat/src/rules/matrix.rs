//! The master compatibility matrix (Ch. 1 §5): the explicit conflicts of §5.1 (`5.1#M<n>`, n the row), the dependency chains
//! of §5.2 (`5.2#<n>`) and the module-owned rules the matrix points at.
//!
//! The §5.1 rows that other rules already cover (rows 2, 24, 25 and 28), and the rows and chains this crate cannot decide
//! (no defined key, or a run-time fact), are in [`crate::coverage`] with the reason.

use super::Run;
use crate::code::CompatCode;
use crate::finding::Setting;
use crate::keys::{self as k, Key};
use sul_ipc_types::Tier1Event;
use toml::Value;

pub(super) fn run(run: &mut Run<'_>) {
    game_hook_feature_on_kernel_ac(run);
    game_hook_backend_on_kernel_ac(run);
    routing_needs_a_cable(run);
    neural_vc_needs_a_gate(run);
    music_exclusive_vs_loopback(run);
    crossfade_vs_gapless(run);
    sul_gb_needs_a_gate(run);
    ring_slots_for_run_ahead(run);
    offload_none_vs_planner(run);
    vault_extra_paths(run);
    webview_isolation(run);
    webview_strict_mode(run);
    destructive_invariant(run);
    context_dependency(
        run,
        "5.2#1",
        &k::CONVERSATION_CONTEXT,
        &k::THINKING_CONTEXT,
        "Conversation extends Thinking's shared context",
    );
    context_dependency(
        run,
        "5.2#2",
        &k::THINKING_CONTEXT,
        &k::INSTRUCT_CONTEXT,
        "Thinking is sized against Instruct",
    );
    context_dependency(
        run,
        "5.2#3",
        &k::CODING_CONTEXT,
        &k::CONVERSATION_CONTEXT,
        "Coding sits under Conversation's context",
    );
}

/// §5.1 row 1 (and §5.5 rows 5 and 8): game-hook capture injects into the game process, so the feature is refused while any
/// game has kernel-level anti-cheat (E_REFUSAL_POLICY: the layer is not loaded). A global switch cannot be per game, so one
/// such game is enough. Choosing it as the capture backend is rule B-62 below, which the broadcast chapter words differently.
fn game_hook_feature_on_kernel_ac(run: &mut Run<'_>) {
    if run.cfg.flag(&k::FEATURE_GAME_HOOK) != Some(true) {
        run.ran();
        return;
    }
    if run.ctx.registry().is_none() {
        run.skip("5.1#M1", "the game registry was not read (Context::games)");
        return;
    }
    run.ran();
    if run.ctx.kernel_level_games() > 0 {
        run.refuse(
            "5.1#M1",
            None,
            k::FEATURE_GAME_HOOK.path,
            Some(Setting::Bool(false)),
            "game-hook capture injects into the game process and is refused while any game has kernel-level anti-cheat (E_REFUSAL_POLICY)",
        );
    }
}

/// Ch. 6 rule B-62: `capture_backend = "game_hook"` needs `anti_cheat.kernel_level = false` for all games, and is E_CFG
/// otherwise ("structural refusal"). The configuration is rejected, not changed: nobody can mean to capture a kernel-level
/// anti-cheat title by injection, and the person is told which key to change. Rule M1 above is the feature switch of the same
/// layer, which the matrix refuses instead.
fn game_hook_backend_on_kernel_ac(run: &mut Run<'_>) {
    if run.cfg.text(&k::CAPTURE_BACKEND) != Some("game_hook") {
        run.ran();
        return;
    }
    if run.ctx.registry().is_none() {
        run.skip("6#B-62", "the game registry was not read (Context::games)");
        return;
    }
    run.ran();
    if run.ctx.kernel_level_games() > 0 {
        run.cfg_error(
            "6#B-62",
            &[k::CAPTURE_BACKEND.path],
            "`broadcast.video.capture_backend = \"game_hook\"` needs every game to be free of kernel-level anti-cheat; use \"wgc\" or \"dxgi\"",
        );
    }
}

/// §5.1 row 12: the routing matrix is virtual-cable-dependent.
fn routing_needs_a_cable(run: &mut Run<'_>) {
    if run.cfg.flag(&k::FEATURE_ROUTING_MATRIX) != Some(true) {
        run.ran();
        return;
    }
    match run.ctx.devices.virtual_cable_detected {
        None => run.skip(
            "5.1#M12",
            "virtual-cable detection was not run (Context::devices)",
        ),
        Some(true) => run.ran(),
        Some(false) => {
            run.ran();
            run.resolve(
                "5.1#M12",
                Some(CompatCode::RoutingVirtualCableMissing),
                k::FEATURE_ROUTING_MATRIX.path,
                Setting::Bool(false),
                "no virtual audio cable was detected: the routing matrix is off and the base DSP pipeline continues",
            );
        }
    }
}

/// §5.1 row 13: neural voice conversion needs the A.88 CPU gate.
fn neural_vc_needs_a_gate(run: &mut Run<'_>) {
    run.ran();
    let on = run
        .cfg
        .text(&k::VOICE_FX_NEURAL_VC)
        .is_some_and(|mode| mode != "off");
    if on && !run.ctx.gate_passed("A.88") {
        run.resolve(
            "5.1#M13",
            Some(CompatCode::VoiceFxNeuralVcTooSlow),
            k::VOICE_FX_NEURAL_VC.path,
            Setting::Text("off"),
            "the A.88 gate (30 ms CPU budget) has not passed on this hardware: neural voice conversion is forced off",
        );
    }
}

/// §5.1 row 14: exclusive music mode blocks the shared loopback capture.
fn music_exclusive_vs_loopback(run: &mut Run<'_>) {
    if run.cfg.flag(&k::MUSIC_EXCLUSIVE) != Some(true) {
        run.ran();
        return;
    }
    match run.ctx.devices.loopback_on_music_device {
        None => run.skip(
            "5.1#M14",
            "the loopback device was not probed (Context::devices)",
        ),
        Some(false) => run.ran(),
        Some(true) => {
            run.ran();
            run.resolve(
                "5.1#M14",
                Some(CompatCode::MusicDeviceConflict),
                k::MUSIC_EXCLUSIVE.path,
                Setting::Bool(false),
                "the loopback capture holds the music player's device: exclusive mode is refused and shared mode is used",
            );
        }
    }
}

/// §5.1 row 15: a crossfade overlaps the ends of two tracks, gapless plays them end to end.
fn crossfade_vs_gapless(run: &mut Run<'_>) {
    run.ran();
    let crossfade = run
        .cfg
        .number(&k::MUSIC_CROSSFADE_MS)
        .is_some_and(|ms| ms > 0);
    if crossfade && run.cfg.flag(&k::MUSIC_GAPLESS) == Some(true) {
        run.resolve(
            "5.1#M15",
            None,
            k::MUSIC_GAPLESS.path,
            Setting::Bool(false),
            "a crossfade and gapless playback exclude each other: gapless is turned off",
        );
    }
}

/// §5.1 row 16: `sul_gb` is a from-scratch core, gated on A.90.
fn sul_gb_needs_a_gate(run: &mut Run<'_>) {
    run.ran();
    if run.cfg.text(&k::GB_CORE) == Some("sul_gb") && !run.ctx.gate_passed("A.90") {
        run.resolve(
            "5.1#M16",
            Some(CompatCode::GbAccuracyGateFailed),
            k::GB_CORE.path,
            Setting::Text("libretro_gambatte"),
            "the A.90 accuracy gate has not passed on this hardware: the Game Boy core is forced to libretro_gambatte",
        );
    }
}

/// §5.1 row 17, which is rule ES-1 of Ch. 3 §3.6: run-ahead of two frames needs a ring of at least three slots (current, two
/// historical frames, one write slot). The row's own text says "< 3" in one column and "4 slots minimum" in another; the
/// module chapter owns the rule and says three, and the shipped default is four.
fn ring_slots_for_run_ahead(run: &mut Run<'_>) {
    let Some(capacity) = run.cfg.number(&k::RING_CAPACITY) else {
        run.ran();
        return;
    };
    if capacity >= 3 {
        run.ran();
        return;
    }
    let Some(games) = run.ctx.registry() else {
        run.skip("5.1#M17", "the game registry was not read (Context::games)");
        return;
    };
    run.ran();
    let affected = games.iter().filter(|g| g.run_ahead_frames >= 2).count();
    if affected > 0 {
        run.cfg_error(
            "5.1#M17",
            &[k::RING_CAPACITY.path],
            format!("`emu.savestate.ring_capacity` is below 3 and {affected} game(s) use run_ahead_frames = 2, which needs at least 3 slots"),
        );
    }
}

/// §5.1 row 20: the planner needs a loaded tier, and `offload_mode = "none"` loads none.
fn offload_none_vs_planner(run: &mut Run<'_>) {
    run.ran();
    if run.cfg.text(&k::OPT_OFFLOAD) == Some("none")
        && run.cfg.flag(&k::FEATURE_PLANNER_SPLIT) == Some(true)
    {
        run.cfg_error("5.1#M20", &[k::OPT_OFFLOAD.path, k::FEATURE_PLANNER_SPLIT.path], "`ai.optimization.offload_mode = \"none\"` with the planner split on: the planner needs a loaded tier");
    }
}

/// §5.1 row 21 (vault rule V-1): `vault.extra_paths` is extended through the OS file picker only, never by editing the
/// configuration. The shipped value is an empty array; anything else in the file is a configuration edit and is rejected.
fn vault_extra_paths(run: &mut Run<'_>) {
    run.ran();
    let edited = match run.cfg.get("vault.extra_paths") {
        None => false,
        Some(Value::Array(paths)) => !paths.is_empty(),
        Some(_) => true,
    };
    if edited {
        run.cfg_error_tier1(
            "5.1#M21",
            &["vault.extra_paths"],
            Tier1Event::VaultAddExtraPathViaConfig,
            "`vault.extra_paths` cannot be extended by editing the configuration; use the OS file picker",
        );
    }
}

/// §5.1 row 22: turning off the isolation pattern is a hardening disable, a Tier 1-core event.
fn webview_isolation(run: &mut Run<'_>) {
    run.ran();
    if run.cfg.flag(&k::WEBVIEW_ISOLATION) == Some(false) {
        run.confirm(
            "5.1#M22",
            &[k::WEBVIEW_ISOLATION.path],
            Some(Tier1Event::WebviewDisableIsolationPattern),
            "the WebView isolation pattern is off: this is a Tier 1 event and needs the OS-level approval",
        );
    }
}

/// §5.1 row 23: any enhanced-security mode but `"strict"` weakens the hardening (the spec writes `"off"`; the key's only
/// documented values are `"strict"` and `"off"`, so a value that is not `"strict"` is not the hardened mode).
fn webview_strict_mode(run: &mut Run<'_>) {
    run.ran();
    if run
        .cfg
        .text(&k::WEBVIEW_ENHANCED)
        .is_some_and(|mode| mode != "strict")
    {
        run.confirm(
            "5.1#M23",
            &[k::WEBVIEW_ENHANCED.path],
            Some(Tier1Event::WebviewDisableStrictEsm),
            "the WebView enhanced-security mode is not \"strict\": this is a Tier 1 event and needs the OS-level approval",
        );
    }
}

/// Ch. 10 §10.1 and §10.12: `destructive_action_always_thinking = false` switches the router's safety invariant off. That is a
/// Tier 1 event, and the router logs E_DESTRUCTIVE_PROTECTION_DISABLED. The invariant itself is enforced in the router.
fn destructive_invariant(run: &mut Run<'_>) {
    run.ran();
    if run.cfg.flag(&k::COMBAT_DESTRUCTIVE) == Some(false) {
        run.confirm(
            "10.1#destructive",
            &[k::COMBAT_DESTRUCTIVE.path],
            Some(Tier1Event::InvariantDisableDestructiveActionAlwaysThinking),
            "the destructive-action safety invariant is off: this is a Tier 1 event and needs the OS-level approval",
        );
    }
}

/// §5.2 rows 1 to 3: a profile's context is defined after the one it is sized against. A missing one is a missing
/// dependency: a warning, and only when `[compat] warn_missing_dependencies` is on.
fn context_dependency(
    run: &mut Run<'_>,
    rule: &'static str,
    dependent: &Key,
    needs: &Key,
    why: &str,
) {
    run.ran();
    if run.cfg.is_set(dependent) && !run.cfg.is_set(needs) {
        run.dependency(
            rule,
            &[dependent.path, needs.path],
            format!(
                "`{}` is set and `{}` is not: {why}",
                dependent.path, needs.path
            ),
        );
    }
}
