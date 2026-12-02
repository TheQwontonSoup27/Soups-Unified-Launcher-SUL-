//! What the spec asks of the validator, and what this crate does about each item.
//!
//! The spec's Ch. 1 §4.2 (35 cross-cutting rules), §5.1 (28 explicit conflicts), §5.2 (23 dependency chains), §5.3 to §5.6
//! and the module-owned rules the matrix points at are listed here one by one. Each entry is one of:
//!
//! - [`Status::Built`]: a rule in [`crate::rules`] raises a finding under this id, and a test makes it do so;
//! - [`Status::Also`]: another entry's check covers it;
//! - [`Status::NotBuilt`]: not built, with the reason. The reasons are of four kinds: the rule names a key that no chapter
//!   defines (it is not invented); the rule needs a fact only the running system has; the rule needs a document that is not
//!   written (`releases.md`, D-150); or the module that owns the behaviour decides it when it runs.
//!
//! Two tests keep the table honest: one checks that every numbered item of the spec has an entry, and one (in
//! `tests/rules.rs`) checks that every built entry has a case that makes it fire and that no rule raises an id that is not
//! built here.

/// What this crate does about a spec item.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Status {
    Built,
    /// Covered by the check of the entry it names.
    Also(&'static str),
    NotBuilt(&'static str),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Entry {
    /// `4.2#<n>`, `5.1#M<n>`, `5.2#<n>`, `5.5#<n>`, `5.3`, `5.4`, `5.6`, or a module rule (`10.1#destructive`).
    pub id: &'static str,
    pub spec: &'static str,
    pub summary: &'static str,
    pub status: Status,
}

const fn built(id: &'static str, spec: &'static str, summary: &'static str) -> Entry {
    Entry {
        id,
        spec,
        summary,
        status: Status::Built,
    }
}
const fn also(
    id: &'static str,
    spec: &'static str,
    summary: &'static str,
    by: &'static str,
) -> Entry {
    Entry {
        id,
        spec,
        summary,
        status: Status::Also(by),
    }
}
const fn not_built(
    id: &'static str,
    spec: &'static str,
    summary: &'static str,
    why: &'static str,
) -> Entry {
    Entry {
        id,
        spec,
        summary,
        status: Status::NotBuilt(why),
    }
}

const NO_KEY_KV: &str =
    "names `kv_cache_k`, `kv_cache_v` and `fa_*`, which no chapter defines as configuration keys";
const NO_RELEASE_PLAN: &str =
    "needs the release plan, and `SUL-LEDGER/releases.md` is a placeholder (D-150)";
const RUNTIME_DEP: &str = "a check the module makes when it starts (a process, device or piece of hardware being there), not a value in the configuration";
const PER_GAME_LAYER: &str =
    "applied per game when the game launches; the per-game registry layer is not built";
const BROADCAST_OWNED: &str = "a broadcast-module rule (Ch. 6, rules B-*): its keys are that chapter's, and none is registered here";

pub const ENTRIES: &[Entry] = &[
    // --- the validator's own passes ---
    built(
        "4.1#types",
        "Ch. 1 §4.1",
        "every registered key the file sets has the kind the spec gives it; every section a rule reads is a table",
    ),
    built(
        "4.1#compat",
        "Ch. 1 §4.1 ([compat])",
        "`refuse_over_budget_pct` is a percentage (0 to 100): the validator's own bound, the spec gives a default and no range",
    ),
    // --- §4.2 cross-cutting rules ---
    built(
        "4.2#1",
        "Ch. 1 §4.2 rule 1",
        "every speculation chain ends in \"none\" (E_SPEC_CHAIN_UNTERMINATED)",
    ),
    not_built(
        "4.2#2",
        "Ch. 1 §4.2 rule 2",
        "every tier with a draft model has an explicit chain (E_SPEC_TYPE_UNSET)",
        "which tiers load a draft model is a run-time fact of sul-ai-native (Ch. 10), not of the configuration",
    ),
    not_built(
        "4.2#3",
        "Ch. 1 §4.2 rule 3",
        "kv_cache_k == kv_cache_v with FA on (E_KV_ASYMMETRIC_FA)",
        NO_KEY_KV,
    ),
    built(
        "4.2#4",
        "Ch. 1 §4.2 rule 4",
        "audio.dsp.stability_check_on_load is true",
    ),
    built(
        "4.2#5",
        "Ch. 1 §4.2 rule 5",
        "wire.ring_view_enabled needs the sul-wire:default Tauri capability (skipped without the capabilities)",
    ),
    built(
        "4.2#6",
        "Ch. 1 §4.2 rule 6",
        "a kernel-level anti-cheat game may not ask for a frame-generation engine other than \"off\" (skipped without the registry)",
    ),
    built(
        "4.2#7",
        "Ch. 1 §4.2 rule 7",
        "frame_gen.base_fps_gate is at least 25",
    ),
    built(
        "4.2#8",
        "Ch. 1 §4.2 rule 8",
        "audio.governor.max_buffer_samples is at most 2048",
    ),
    built(
        "4.2#9",
        "Ch. 1 §4.2 rule 9",
        "Combat Full has one chain: no per-profile chain keys",
    ),
    built(
        "4.2#10",
        "Ch. 1 §4.2 rule 10",
        "Thinking context is larger than Instruct context (strictly: equal is rejected)",
    ),
    built(
        "4.2#11",
        "Ch. 1 §4.2 rule 11",
        "Thinking reasoning_budget is positive or -1",
    ),
    built(
        "4.2#12",
        "Ch. 1 §4.2 rule 12",
        "Conversation context is larger than Thinking context (strictly)",
    ),
    built(
        "4.2#13",
        "Ch. 1 §4.2 rule 13",
        "Conversation reasoning_budget is positive or -1",
    ),
    built(
        "4.2#14",
        "Ch. 1 §4.2 rule 14",
        "a fixed combat profile with the destructive-action invariant on warns",
    ),
    built(
        "4.2#15",
        "Ch. 1 §4.2 rule 15",
        "profile \"auto\" needs the router enabled (reported once, here, also for auto with the router off)",
    ),
    built(
        "4.2#16",
        "Ch. 1 §4.2 rule 16",
        "router off needs a fixed profile set; profile \"off\" with the router on is rejected",
    ),
    built(
        "4.2#17",
        "Ch. 1 §4.2 rule 17",
        "profile \"conversation\" needs search not disabled",
    ),
    not_built(
        "4.2#18",
        "Ch. 1 §4.2 rule 18",
        "retrace_enabled is true in [vision] and [ai.combat_full]",
        "names `[vision] retrace_enabled` and `[ai.combat_full] retrace_enabled`, which no chapter defines as keys",
    ),
    built(
        "4.2#19",
        "Ch. 1 §4.2 rule 19",
        "net.search.verification_packet is true while search is on",
    ),
    built(
        "4.2#20",
        "Ch. 1 §4.2 rule 20",
        "ai.combat_full.instruct_web_search_enabled is true while search is on",
    ),
    not_built(
        "4.2#21",
        "Ch. 1 §4.2 rule 21",
        "toolprm_enabled without toolprm_disabled_on_kernel_ac on a kernel-level title",
        "names `toolprm_enabled` and `toolprm_disabled_on_kernel_ac`, which no chapter defines (the model half of the ceiling is rule 28)",
    ),
    not_built(
        "4.2#22",
        "Ch. 1 §4.2 rule 22",
        "medusa_temperature_scaling is true (E_MEDUSA_TEMP_SCALING_MISSING)",
        "the key is spelt three ways in the spec, and the code is raised when the head loads",
    ),
    not_built(
        "4.2#23",
        "Ch. 1 §4.2 rule 23",
        "Medusa heads are the shared-LM-head variant (E_MEDUSA_OWN_HEAD_VARIANT)",
        "names a head-variant key that no chapter defines",
    ),
    built(
        "4.2#24",
        "Ch. 1 §4.2 rule 24",
        "quant = \"sul_quant\" needs A.96 (a warning: sul-quant is hidden)",
    ),
    built(
        "4.2#25",
        "Ch. 1 §4.2 rule 25",
        "ai.kv_tier.method is a recognised value",
    ),
    built(
        "4.2#26",
        "Ch. 1 §4.2 rule 26",
        "draft_kv_compress_threshold_mb is in [16, 64]",
    ),
    built(
        "4.2#27",
        "Ch. 1 §4.2 rule 27",
        "draft_refresh_interval_steps is in [8, 128]",
    ),
    built(
        "4.2#28",
        "Ch. 1 §4.2 rule 28",
        "toolprm_model is one of two, and toolrm_qwen3_4b is refused with a kernel-level title (skipped without the registry)",
    ),
    built(
        "4.2#29",
        "Ch. 1 §4.2 rule 29",
        "every [features] toggle belongs to a release class (skipped without a release plan)",
    ),
    not_built(
        "4.2#30",
        "Ch. 1 §4.2 rule 30",
        "every A.2 gate a releases.md component list names is in gates.md",
        NO_RELEASE_PLAN,
    ),
    not_built(
        "4.2#31",
        "Ch. 1 §4.2 rule 31",
        "every release class has a reference-config block",
        NO_RELEASE_PLAN,
    ),
    built(
        "4.2#32",
        "Ch. 1 §4.2 rule 32",
        "no toggle from a later release class than the installed one is on (E_RELEASE_FEATURE_MISMATCH; skipped without a release plan)",
    ),
    not_built(
        "4.2#33",
        "Ch. 1 §4.2 rule 33",
        "every Tier 1 event is classified",
        "the 21 Tier 1-core ids are checked against the Brief by `cargo xtask release-check`; the release-class events need the release plan (D-150)",
    ),
    not_built(
        "4.2#34",
        "Ch. 1 §4.2 rule 34",
        "the matrix coverage metric against the release's reference configuration",
        NO_RELEASE_PLAN,
    ),
    built(
        "4.2#35",
        "Ch. 1 §4.2 rule 35",
        "the layered VRAM ceiling: idle 500 MB, game with combat AI off 2 GB, on 3 GB, Tier 1 confirmation for the exception (skipped without a measured footprint)",
    ),
    // --- §5.1 explicit conflicts ---
    built(
        "5.1#M1",
        "Ch. 1 §5.1 row 1",
        "the game-hook capture feature is refused while any game has kernel-level anti-cheat (skipped without the registry)",
    ),
    also(
        "5.1#M2",
        "Ch. 1 §5.1 row 2",
        "broadcast with a kernel-level title: frame generation stays off",
        "5.1#M9",
    ),
    not_built(
        "5.1#M3",
        "Ch. 1 §5.1 row 3",
        "broadcast, FG at 4K, Combat Full and Deep together exceed 8 GB",
        "the aggregate footprint is checked by rule 35 when the caller supplies it; this row's sizes (900 MB, 1.45 GB, 5.5 GB) are estimates, and its suggestions belong to the UI",
    ),
    not_built(
        "5.1#M4",
        "Ch. 1 §5.1 row 4",
        "only one virtual-device provider is active",
        BROADCAST_OWNED,
    ),
    not_built(
        "5.1#M5",
        "Ch. 1 §5.1 row 5",
        "the broadcast strip and the standalone voice loop share one A.88 chain",
        BROADCAST_OWNED,
    ),
    not_built(
        "5.1#M6",
        "Ch. 1 §5.1 row 6",
        "broadcast monitoring uses shared mode",
        BROADCAST_OWNED,
    ),
    not_built(
        "5.1#M7",
        "Ch. 1 §5.1 row 7",
        "music to the VOD is a rights warning",
        BROADCAST_OWNED,
    ),
    not_built(
        "5.1#M8",
        "Ch. 1 §5.1 row 8",
        "the encoder admission controller downgrades ISOs first",
        "decided by the admission controller at run time",
    ),
    built(
        "5.1#M9",
        "Ch. 1 §5.1 row 9, §5.5",
        "frame generation is refused for a kernel-level title that inherits the global default (reported; skipped without the registry)",
    ),
    not_built(
        "5.1#M10",
        "Ch. 1 §5.1 row 10",
        "frame generation and run-ahead exclude each other per emulator instance",
        "the governor asks at the moment either is enabled on an instance, and `allow_with_run_ahead` is a release-class Tier 1 event; both are run-time and per instance",
    ),
    not_built(
        "5.1#M11",
        "Ch. 1 §5.1 row 11",
        "frame generation needs a base fps of 30 or more",
        "needs the game's live frame rate (FrameGenRejected at run time); rule 7 is the configured floor",
    ),
    built(
        "5.1#M12",
        "Ch. 1 §5.1 row 12",
        "the routing matrix needs a virtual cable (E_ROUTING_VIRTUAL_CABLE_MISSING; skipped without detection)",
    ),
    built(
        "5.1#M13",
        "Ch. 1 §5.1 row 13",
        "neural voice conversion needs the A.88 gate (E_VOICE_FX_NEURAL_VC_TOO_SLOW)",
    ),
    built(
        "5.1#M14",
        "Ch. 1 §5.1 row 14",
        "exclusive music mode versus the loopback capture (E_MUSIC_DEVICE_CONFLICT; skipped without a probe)",
    ),
    built(
        "5.1#M15",
        "Ch. 1 §5.1 row 15",
        "a crossfade and gapless playback exclude each other",
    ),
    built(
        "5.1#M16",
        "Ch. 1 §5.1 row 16",
        "sul_gb needs the A.90 gate (E_GB_ACCURACY_GATE_FAILED)",
    ),
    built(
        "5.1#M17",
        "Ch. 1 §5.1 row 17; Ch. 3 rule ES-1",
        "run-ahead of two frames needs a ring of at least 3 slots (skipped without the registry)",
    ),
    not_built(
        "5.1#M18",
        "Ch. 1 §5.1 row 18",
        "an asymmetric K/V method with FA on (E_KV_ASYMMETRIC_FA)",
        NO_KEY_KV,
    ),
    not_built(
        "5.1#M19",
        "Ch. 1 §5.1 row 19",
        "a non-K2 Deep model (E_UNKNOWN_ARCH)",
        "refused when the model is loaded: the architecture is in the model file, not the configuration",
    ),
    built(
        "5.1#M20",
        "Ch. 1 §5.1 row 20",
        "offload_mode \"none\" with the planner split on",
    ),
    built(
        "5.1#M21",
        "Ch. 1 §5.1 row 21; Ch. 2 rule V-1",
        "vault.extra_paths is never extended by editing the configuration",
    ),
    built(
        "5.1#M22",
        "Ch. 1 §5.1 row 22",
        "webview.isolation_pattern off is a Tier 1 event",
    ),
    built(
        "5.1#M23",
        "Ch. 1 §5.1 row 23",
        "webview.enhanced_security_mode other than \"strict\" is a Tier 1 event",
    ),
    also(
        "5.1#M24",
        "Ch. 1 §5.1 row 24",
        "profile \"conversation\" with search disabled",
        "4.2#17",
    ),
    also(
        "5.1#M25",
        "Ch. 1 §5.1 row 25",
        "profile \"auto\" with the router disabled",
        "4.2#15",
    ),
    not_built(
        "5.1#M26",
        "Ch. 1 §5.1 row 26",
        "Medusa own-LM-head variant (E_MEDUSA_OWN_HEAD_VARIANT)",
        "names a head-variant key that no chapter defines",
    ),
    not_built(
        "5.1#M27",
        "Ch. 1 §5.1 row 27",
        "Medusa temperature scaling off (E_MEDUSA_TEMP_SCALING_MISSING)",
        "the key is spelt three ways in the spec, and the code is raised when the head loads",
    ),
    also(
        "5.1#M28",
        "Ch. 1 §5.1 row 28",
        "per-profile combat chains",
        "4.2#9",
    ),
    // --- module-owned rules built here ---
    built(
        "6#B-62",
        "Ch. 6 rule B-62; Ch. 1 §5.1 row 1, §5.5 row 8",
        "capture_backend \"game_hook\" is rejected (E_CFG) while any game has kernel-level anti-cheat (skipped without the registry)",
    ),
    built(
        "10.1#destructive",
        "Ch. 10 §10.1; Ch. 1 §2.4",
        "destructive_action_always_thinking = false is a Tier 1 event",
    ),
    // --- §5.2 dependency chains ---
    built(
        "5.2#1",
        "Ch. 1 §5.2 row 1",
        "Conversation context is defined after Thinking's (a warning)",
    ),
    built(
        "5.2#2",
        "Ch. 1 §5.2 row 2",
        "Thinking context is defined after Instruct's (a warning)",
    ),
    built(
        "5.2#3",
        "Ch. 1 §5.2 row 3",
        "Coding context is defined after Conversation's (a warning)",
    ),
    not_built(
        "5.2#4",
        "Ch. 1 §5.2 row 4",
        "sul-fg needs VK_LAYER_PATH and VK_INSTANCE_LAYERS at spawn",
        PER_GAME_LAYER,
    ),
    not_built(
        "5.2#5",
        "Ch. 1 §5.2 row 5",
        "sul-broadcast needs the video and audio crates and an encoder backend",
        RUNTIME_DEP,
    ),
    not_built(
        "5.2#6",
        "Ch. 1 §5.2 row 6",
        "sul-music-engine exclusive mode needs the device-coordination check",
        RUNTIME_DEP,
    ),
    not_built(
        "5.2#7",
        "Ch. 1 §5.2 row 7",
        "sul-voice-fx needs the sul-dsp graph and the WASAPI layer",
        RUNTIME_DEP,
    ),
    not_built(
        "5.2#8",
        "Ch. 1 §5.2 row 8",
        "sul-prosody needs sul-audio initialised",
        RUNTIME_DEP,
    ),
    not_built(
        "5.2#9",
        "Ch. 1 §5.2 row 9",
        "sul-stt needs sul-audio initialised",
        RUNTIME_DEP,
    ),
    not_built(
        "5.2#10",
        "Ch. 1 §5.2 row 10",
        "sul-toolprm needs sul-agent and Combat Full loaded",
        RUNTIME_DEP,
    ),
    not_built(
        "5.2#11",
        "Ch. 1 §5.2 row 11",
        "sul-kv-compress needs sul-ai-native",
        RUNTIME_DEP,
    ),
    not_built(
        "5.2#12",
        "Ch. 1 §5.2 row 12",
        "sul-spec-draft needs sul-ai-native",
        RUNTIME_DEP,
    ),
    not_built(
        "5.2#13",
        "Ch. 1 §5.2 row 13",
        "sul-quant is build or load time",
        "the runtime consumes the resulting GGUF; there is nothing to check at run time",
    ),
    not_built(
        "5.2#14",
        "Ch. 1 §5.2 row 14",
        "sul-optimize is off for a kernel-level title",
        PER_GAME_LAYER,
    ),
    not_built(
        "5.2#15",
        "Ch. 1 §5.2 row 15",
        "sul-sandbox refuses kernel-level titles",
        "a hypervisor-detection barrier the sandbox meets when it starts",
    ),
    not_built(
        "5.2#16",
        "Ch. 1 §5.2 row 16",
        "sul-vfs is not mounted on a kernel-level title",
        PER_GAME_LAYER,
    ),
    not_built(
        "5.2#17",
        "Ch. 1 §5.2 row 17",
        "ETW per process is off on a kernel-level title",
        PER_GAME_LAYER,
    ),
    not_built(
        "5.2#18",
        "Ch. 1 §5.2 row 18",
        "sul-csi needs the ESP32 node reachable",
        RUNTIME_DEP,
    ),
    not_built(
        "5.2#19",
        "Ch. 1 §5.2 row 19",
        "sul-bci needs the OpenBCI hardware and a loaded model",
        RUNTIME_DEP,
    ),
    not_built(
        "5.2#20",
        "Ch. 1 §5.2 row 20",
        "sul-gev needs a wgpu-compatible GPU and a reachable feed",
        RUNTIME_DEP,
    ),
    not_built(
        "5.2#21",
        "Ch. 1 §5.2 row 21",
        "sul-security-toolkit needs Docker and a signed consent file per tool",
        RUNTIME_DEP,
    ),
    not_built(
        "5.2#22",
        "Ch. 1 §5.2 row 22",
        "sul-voicestudio needs its model files and licensed character presets",
        RUNTIME_DEP,
    ),
    not_built(
        "5.2#23",
        "Ch. 1 §5.2 row 23",
        "sul-heretic is build-time only",
        "no run-time dependency: nothing to check",
    ),
    // --- §5.3 to §5.6 ---
    also("5.3", "Ch. 1 §5.3", "the layered VRAM budget", "4.2#35"),
    not_built(
        "5.4",
        "Ch. 1 §5.4",
        "DSP budgets (p99 per chain)",
        "measured by the DSP benchmark gates and the governor at run time, not a configured value",
    ),
    also(
        "5.5#1",
        "Ch. 1 §5.5 row 1",
        "frame generation on a kernel-level title",
        "5.1#M9",
    ),
    not_built(
        "5.5#2",
        "Ch. 1 §5.5 row 2",
        "flip-model overlay on a kernel-level title",
        "structural: the overlay is external DComp only, so there is no setting to validate",
    ),
    not_built(
        "5.5#3",
        "Ch. 1 §5.5 row 3",
        "VFS not mounted on a kernel-level title",
        PER_GAME_LAYER,
    ),
    not_built(
        "5.5#4",
        "Ch. 1 §5.5 row 4",
        "ETW per process off on a kernel-level title",
        PER_GAME_LAYER,
    ),
    also(
        "5.5#5",
        "Ch. 1 §5.5 row 5",
        "game-hook capture on a kernel-level title",
        "5.1#M1",
    ),
    not_built(
        "5.5#6",
        "Ch. 1 §5.5 row 6",
        "sul-optimize off on a kernel-level title",
        PER_GAME_LAYER,
    ),
    not_built(
        "5.5#7",
        "Ch. 1 §5.5 row 7",
        "mod loading (mods_allowed_online)",
        PER_GAME_LAYER,
    ),
    also(
        "5.5#8",
        "Ch. 1 §5.5 row 8",
        "broadcast game-hook capture on a kernel-level title",
        "6#B-62",
    ),
    not_built(
        "5.5#9",
        "Ch. 1 §5.5 row 9",
        "sul-sandbox hardware passthrough on a kernel-level title",
        "decided by the sandbox when it starts",
    ),
    not_built(
        "5.6",
        "Ch. 1 §5.6",
        "release-ladder coverage metric",
        NO_RELEASE_PLAN,
    ),
];

/// How many entries of each kind.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Counts {
    pub built: usize,
    pub also: usize,
    pub not_built: usize,
}

pub fn counts() -> Counts {
    let mut counts = Counts {
        built: 0,
        also: 0,
        not_built: 0,
    };
    for entry in ENTRIES {
        match entry.status {
            Status::Built => counts.built += 1,
            Status::Also(_) => counts.also += 1,
            Status::NotBuilt(_) => counts.not_built += 1,
        }
    }
    counts
}

pub fn entry(id: &str) -> Option<&'static Entry> {
    ENTRIES.iter().find(|e| e.id == id)
}

/// The ids of the rules that raise findings.
pub fn built_ids() -> impl Iterator<Item = &'static str> {
    ENTRIES
        .iter()
        .filter(|e| e.status == Status::Built)
        .map(|e| e.id)
}

/// One line per item that is not built, for the compatibility log and the diagnostics bundle: `[compat] not built <id>: <why>`.
pub fn not_built_lines() -> Vec<String> {
    ENTRIES
        .iter()
        .filter_map(|e| match e.status {
            Status::NotBuilt(why) => Some(format!("[compat] not built {}: {why}", e.id)),
            _ => None,
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;

    #[test]
    fn ids_are_unique() {
        let mut seen = BTreeSet::new();
        for e in ENTRIES {
            assert!(seen.insert(e.id), "{} appears twice", e.id);
            assert!(
                !e.summary.is_empty() && !e.spec.is_empty(),
                "{} has no summary or spec",
                e.id
            );
        }
    }

    /// Every numbered item of the spec has an entry, so an item cannot be forgotten.
    #[test]
    fn every_numbered_item_of_the_spec_has_an_entry() {
        let mut wanted: Vec<String> = Vec::new();
        wanted.extend((1..=35).map(|n| format!("4.2#{n}")));
        wanted.extend((1..=28).map(|n| format!("5.1#M{n}")));
        wanted.extend((1..=23).map(|n| format!("5.2#{n}")));
        wanted.extend((1..=9).map(|n| format!("5.5#{n}")));
        wanted.extend(["5.3", "5.4", "5.6"].map(String::from));
        for id in &wanted {
            assert!(entry(id).is_some(), "{id} has no entry");
        }
        // And nothing else of the numbered kinds is there.
        let numbered = ENTRIES
            .iter()
            .filter(|e| {
                e.id.starts_with("4.2#")
                    || e.id.starts_with("5.1#M")
                    || e.id.starts_with("5.2#")
                    || e.id.starts_with("5.5#")
            })
            .count();
        assert_eq!(numbered, 35 + 28 + 23 + 9);
    }

    #[test]
    fn an_also_entry_points_at_a_built_entry() {
        for e in ENTRIES {
            if let Status::Also(by) = e.status {
                let target = entry(by)
                    .unwrap_or_else(|| panic!("{} points at {by}, which has no entry", e.id));
                assert_eq!(
                    target.status,
                    Status::Built,
                    "{} points at {by}, which is not built",
                    e.id
                );
            }
        }
    }

    #[test]
    fn every_reason_says_something() {
        for e in ENTRIES {
            if let Status::NotBuilt(why) = e.status {
                assert!(why.len() > 20, "{} gives no real reason", e.id);
            }
        }
    }

    #[test]
    fn the_counts_add_up_and_the_log_lists_each_unbuilt_item_once() {
        let c = counts();
        assert_eq!(c.built + c.also + c.not_built, ENTRIES.len());
        assert_eq!(not_built_lines().len(), c.not_built);
        assert_eq!(built_ids().count(), c.built);
        assert!(
            not_built_lines()
                .iter()
                .all(|l| l.starts_with("[compat] not built "))
        );
    }
}
