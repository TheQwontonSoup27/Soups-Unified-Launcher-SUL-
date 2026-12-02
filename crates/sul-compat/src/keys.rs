//! The configuration keys the rules read, each with the kind of value it takes, its default and where the spec defines it.
//!
//! Every rule reads a key through one of these constants, never through a bare string, for three reasons:
//!
//! 1. **A wrong type is one finding, not a silent pass.** Before any rule runs, [`crate::rules::types`] checks every key in
//!    [`ALL`]: a value of the wrong kind is `E_CFG`, once, naming the key. A rule that then sees "no value" is not hiding
//!    an error.
//! 2. **Defaults are written once.** A key with a default reads as that default when the file does not set it; a key with
//!    none reads as nothing, and a rule that needs it says it was skipped (see [`crate::Report::skipped`]) rather than guess.
//! 3. **The spec is cited at the key.** The `spec` field names the section that defines it.
//!
//! A key appears here only when a chapter defines it. Keys that a validator rule names and no chapter defines (`kv_cache_k`,
//! `fa_*`, `toolprm_enabled`, `toolprm_disabled_on_kernel_ac`, `[vision] retrace_enabled`, and three spellings of the Medusa
//! temperature key) are not invented: their rules are listed in [`crate::coverage`] as not built, with the reason.

/// What a key's value must be.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Bool,
    Int,
    Text,
    /// A string that must be one of these values (the spec lists them in the key's own comment).
    OneOf(&'static [&'static str]),
}

/// What a key reads as when the file does not set it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Fallback {
    /// The spec gives no default: the key reads as nothing.
    None,
    Bool(bool),
    Int(i64),
    Text(&'static str),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Key {
    pub path: &'static str,
    pub kind: Kind,
    pub default: Fallback,
    /// Where the spec defines the key.
    pub spec: &'static str,
}

impl Key {
    pub const fn new(
        path: &'static str,
        kind: Kind,
        default: Fallback,
        spec: &'static str,
    ) -> Self {
        Self {
            path,
            kind,
            default,
            spec,
        }
    }
}

macro_rules! keys {
    ($( $(#[$doc:meta])* $name:ident = ($path:literal, $kind:expr, $default:expr, $spec:literal); )*) => {
        $( $(#[$doc])* pub const $name: Key = Key::new($path, $kind, $default, $spec); )*
        /// Every key the rules read.
        pub const ALL: &[&Key] = &[ $( &$name ),* ];
    };
}

const COMBAT_PROFILES: &[&str] = &[
    "auto",
    "off",
    "instruct",
    "thinking",
    "conversation",
    "coding",
];
const SEARCH_BACKENDS: &[&str] = &["rustxng", "direct_fetch", "disabled"];
const QUANTS: &[&str] = &["auto", "q4_k_m", "q5_k_m", "sul_quant"];
const OFFLOAD_MODES: &[&str] = &["auto", "nkvo", "none"];
const GB_CORES: &[&str] = &["auto", "sul_gb", "libretro_gambatte"];
const CAPTURE_BACKENDS: &[&str] = &["wgc", "dxgi", "game_hook"];

keys! {
    // --- [compat] (Ch. 1 §4.1) ---
    COMPAT_AUTO_DISABLE = ("compat.auto_disable_resolvable", Kind::Bool, Fallback::Bool(true), "Ch. 1 §4.1");
    COMPAT_WARN_MISSING = ("compat.warn_missing_dependencies", Kind::Bool, Fallback::Bool(true), "Ch. 1 §4.1");
    COMPAT_REFUSE_PCT = ("compat.refuse_over_budget_pct", Kind::Int, Fallback::Int(10), "Ch. 1 §4.1");

    // --- [wire], [webview] (Ch. 1 §4.1) ---
    WIRE_RING_VIEW = ("wire.ring_view_enabled", Kind::Bool, Fallback::Bool(true), "Ch. 1 §4.1");
    WEBVIEW_ISOLATION = ("webview.isolation_pattern", Kind::Bool, Fallback::Bool(true), "Ch. 1 §4.1");
    WEBVIEW_ENHANCED = ("webview.enhanced_security_mode", Kind::Text, Fallback::Text("strict"), "Ch. 1 §4.1");

    // --- [audio.*], [features] audio (Ch. 4) ---
    DSP_STABILITY = ("audio.dsp.stability_check_on_load", Kind::Bool, Fallback::Bool(true), "Ch. 4 [audio.dsp]");
    GOVERNOR_MAX_BUFFER = ("audio.governor.max_buffer_samples", Kind::Int, Fallback::Int(1024), "Ch. 4 [audio.governor]");
    VOICE_FX_NEURAL_VC = ("audio.voice_fx.neural_vc", Kind::Text, Fallback::Text("off"), "Ch. 4 [audio.voice_fx]");
    /// `[features] audio.routing_matrix`, gated on A.87.
    FEATURE_ROUTING_MATRIX = ("features.audio.routing_matrix", Kind::Bool, Fallback::Bool(false), "Ch. 4 [features]");

    // --- [frame_gen] (Ch. 9 §2.4) ---
    FG_ENABLED = ("frame_gen.enabled", Kind::Bool, Fallback::Bool(false), "Ch. 9 (2.4 Config)");
    FG_BASE_FPS_GATE = ("frame_gen.base_fps_gate", Kind::Int, Fallback::Int(30), "Ch. 9 (2.4 Config)");

    // --- [music.playback] (Ch. 5 §5.5) ---
    MUSIC_EXCLUSIVE = ("music.playback.exclusive_mode", Kind::Bool, Fallback::Bool(false), "Ch. 5 §5.5");
    MUSIC_GAPLESS = ("music.playback.gapless", Kind::Bool, Fallback::Bool(true), "Ch. 5 §5.5");
    MUSIC_CROSSFADE_MS = ("music.playback.crossfade_ms", Kind::Int, Fallback::Int(0), "Ch. 5 §5.5");

    // --- [emu.*] (Ch. 3) ---
    GB_CORE = ("emu.gb.core", Kind::OneOf(GB_CORES), Fallback::Text("auto"), "Ch. 3 §3.5.1");
    RING_CAPACITY = ("emu.savestate.ring_capacity", Kind::Int, Fallback::Int(4), "Ch. 3 §3.6");

    // --- [broadcast.*] (Ch. 6) ---
    CAPTURE_BACKEND = ("broadcast.video.capture_backend", Kind::OneOf(CAPTURE_BACKENDS), Fallback::Text("wgc"), "Ch. 6 [broadcast.video]");
    /// `[features] broadcast.capture.game_hook`, refused on kernel-level anti-cheat titles.
    FEATURE_GAME_HOOK = ("features.broadcast.capture.game_hook", Kind::Bool, Fallback::Bool(false), "Ch. 6 [features]");

    // --- [net.search] (Ch. 8) ---
    SEARCH_BACKEND = ("net.search.backend", Kind::OneOf(SEARCH_BACKENDS), Fallback::Text("rustxng"), "Ch. 8 [net.search]");
    SEARCH_VERIFICATION = ("net.search.verification_packet", Kind::Bool, Fallback::Bool(true), "Ch. 8 [net.search]");

    // --- [ai.*] (Ch. 10) ---
    COMBAT_PROFILE = ("ai.combat.profile", Kind::OneOf(COMBAT_PROFILES), Fallback::None, "Ch. 10 §10.1; Ch. 1 §4.2 rules 14-17");
    COMBAT_DESTRUCTIVE = ("ai.combat.destructive_action_always_thinking", Kind::Bool, Fallback::Bool(true), "Ch. 10 §10.1 (default true)");
    ROUTER_ENABLED = ("ai.combat_router.enabled", Kind::Bool, Fallback::None, "Ch. 1 §4.2 rules 15-16");
    INSTRUCT_CONTEXT = ("ai.combat_full.instruct.context", Kind::Int, Fallback::None, "Ch. 1 §4.2 rule 10");
    THINKING_CONTEXT = ("ai.combat_full.thinking.context", Kind::Int, Fallback::None, "Ch. 1 §4.2 rules 10, 12");
    CONVERSATION_CONTEXT = ("ai.combat_full.conversation.context", Kind::Int, Fallback::None, "Ch. 1 §4.2 rule 12");
    CODING_CONTEXT = ("ai.combat_full.coding.context", Kind::Int, Fallback::None, "Ch. 1 §5.2");
    /// Thinking: a positive budget, or -1 for unbounded (Ch. 10 gives -1 as the default until A.63 measures one).
    THINKING_BUDGET = ("ai.combat_full.thinking.reasoning_budget", Kind::Int, Fallback::Int(-1), "Ch. 1 §4.2 rule 11; Ch. 10 (the --reasoning-budget paragraph)");
    /// Conversation: 256 is the default.
    CONVERSATION_BUDGET = ("ai.combat_full.conversation.reasoning_budget", Kind::Int, Fallback::Int(256), "Ch. 1 §4.2 rule 13");
    INSTRUCT_WEB_SEARCH = ("ai.combat_full.instruct_web_search_enabled", Kind::Bool, Fallback::Bool(true), "Ch. 1 §4.2 rule 20; Ch. 10 §10.1");
    TOOLPRM_MODEL = ("ai.combat_full.toolprm_model", Kind::Text, Fallback::Text("sul_toolprm_enc"), "Ch. 1 §4.2 rule 28; Ch. 10");
    OPT_QUANT = ("ai.optimization.quant", Kind::OneOf(QUANTS), Fallback::Text("auto"), "Ch. 10 [ai.optimization]");
    OPT_OFFLOAD = ("ai.optimization.offload_mode", Kind::OneOf(OFFLOAD_MODES), Fallback::Text("auto"), "Ch. 10 [ai.optimization]");
    /// `[features] ai.planner_split`, gated on A.47. (The matrix row writes `[ai.deep] planner_split`, which no chapter defines.)
    FEATURE_PLANNER_SPLIT = ("features.ai.planner_split", Kind::Bool, Fallback::Bool(false), "Ch. 10 [features]");
    KV_METHOD = ("ai.kv_tier.method", Kind::Text, Fallback::Text("auto"), "Ch. 10 [ai.kv_tier]; Ch. 1 §4.2 rule 25");
    DRAFT_THRESHOLD_MB = ("ai.speculative.draft_kv_compress_threshold_mb", Kind::Int, Fallback::Int(32), "Ch. 10 [ai.speculative]");
    DRAFT_REFRESH_STEPS = ("ai.speculative.draft_refresh_interval_steps", Kind::Int, Fallback::Int(32), "Ch. 10 [ai.speculative]");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn paths_are_unique_and_plain() {
        let mut seen = std::collections::BTreeSet::new();
        for key in ALL {
            assert!(seen.insert(key.path), "{} is registered twice", key.path);
            assert!(
                key.path.bytes().all(|b| b.is_ascii_lowercase()
                    || b.is_ascii_digit()
                    || b == b'_'
                    || b == b'.'),
                "{}",
                key.path
            );
            assert!(
                !key.path.starts_with('.') && !key.path.ends_with('.') && !key.path.contains(".."),
                "{}",
                key.path
            );
            assert!(!key.spec.is_empty(), "{} cites nothing", key.path);
        }
    }

    #[test]
    fn a_default_is_of_the_kind_the_key_takes() {
        for key in ALL {
            let fits = match (key.kind, key.default) {
                (_, Fallback::None) => true,
                (Kind::Bool, Fallback::Bool(_))
                | (Kind::Int, Fallback::Int(_))
                | (Kind::Text, Fallback::Text(_)) => true,
                (Kind::OneOf(values), Fallback::Text(s)) => values.contains(&s),
                _ => false,
            };
            assert!(fits, "{} has a default of the wrong kind", key.path);
        }
    }

    /// The defaults the spec writes down, checked one by one so that a change is a decision.
    #[test]
    fn the_defaults_are_the_specs() {
        assert_eq!(COMPAT_REFUSE_PCT.default, Fallback::Int(10));
        assert_eq!(FG_BASE_FPS_GATE.default, Fallback::Int(30));
        assert_eq!(GOVERNOR_MAX_BUFFER.default, Fallback::Int(1024));
        assert_eq!(RING_CAPACITY.default, Fallback::Int(4));
        assert_eq!(THINKING_BUDGET.default, Fallback::Int(-1));
        assert_eq!(CONVERSATION_BUDGET.default, Fallback::Int(256));
        assert_eq!(DRAFT_THRESHOLD_MB.default, Fallback::Int(32));
        assert_eq!(DRAFT_REFRESH_STEPS.default, Fallback::Int(32));
        assert_eq!(COMBAT_DESTRUCTIVE.default, Fallback::Bool(true));
        assert_eq!(WEBVIEW_ISOLATION.default, Fallback::Bool(true));
        assert_eq!(WEBVIEW_ENHANCED.default, Fallback::Text("strict"));
        assert_eq!(SEARCH_BACKEND.default, Fallback::Text("rustxng"));
        // No default in the spec: the key reads as nothing and a rule that needs it says it was skipped.
        for key in [
            &COMBAT_PROFILE,
            &ROUTER_ENABLED,
            &INSTRUCT_CONTEXT,
            &THINKING_CONTEXT,
            &CONVERSATION_CONTEXT,
            &CODING_CONTEXT,
        ] {
            assert_eq!(key.default, Fallback::None, "{}", key.path);
        }
    }
}
