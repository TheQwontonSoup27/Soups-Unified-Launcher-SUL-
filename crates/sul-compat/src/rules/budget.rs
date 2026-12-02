//! The layered VRAM ceiling (Ch. 1 §4.2 rule 35, §5.3; Brief §7.5).
//!
//! | State                                   | Ceiling | Over it                                       |
//! |-----------------------------------------|---------|-----------------------------------------------|
//! | idle (no game)                          | 500 MB  | E_CFG                                         |
//! | game running, combat AI off             | 2 GB    | a warning                                     |
//! | game running, combat AI on              | 3 GB    | E_CFG                                         |
//! | Deep, broadcast 4K or FG with a game    | none    | the person's Tier 1 confirmation              |
//!
//! `[compat] refuse_over_budget_pct` (default 10) is the tolerance within a layer ("the 10% tolerance applies within each
//! layer"): a footprint over a ceiling by no more than that is a warning, and only a footprint beyond it is refused.
//! The ceiling is a cap, not a target: the headroom is reported and never used.

use super::Run;
use crate::finding::VramLine;
use crate::keys as k;

pub(crate) const IDLE_MB: u32 = 500;
pub(crate) const GAME_AI_OFF_MB: u32 = 2048;
pub(crate) const GAME_AI_ON_MB: u32 = 3072;

pub(super) fn run(run: &mut Run<'_>) {
    let Some(footprint) = run.ctx.vram_mb else {
        run.skip(
            "4.2#35",
            "the VRAM footprint was not measured (Context::vram_mb)",
        );
        return;
    };
    let state = run.ctx.state;
    if state.game_running && (state.deep_loaded || state.broadcast_4k || state.frame_gen_active) {
        run.ran();
        run.confirm(
            "4.2#35",
            &[],
            None,
            "Deep, broadcast 4K or frame generation with a game running is an explicit exception: it needs the person's Tier 1 confirmation",
        );
        return;
    }
    if !state.game_running && (state.deep_loaded || state.broadcast_4k) {
        run.skip("4.2#35", "Deep or broadcast 4K is loaded with no game running: the spec sets no ceiling for that state");
        return;
    }
    run.ran();
    let (layer, ceiling, refuse_over_tolerance) = match (state.game_running, state.combat_ai_on) {
        (false, _) => ("idle", IDLE_MB, true),
        (true, false) => ("game, combat AI off", GAME_AI_OFF_MB, false),
        (true, true) => ("game, combat AI on", GAME_AI_ON_MB, true),
    };
    run.report.vram = Some(VramLine {
        layer,
        footprint_mb: footprint,
        ceiling_mb: ceiling,
        headroom_mb: i64::from(ceiling) - i64::from(footprint),
    });
    if footprint <= ceiling {
        return;
    }
    // The key is a percentage (the type pass has bounded it to 0..=100; a wrong value reads as the default here).
    let pct = run
        .cfg
        .number(&k::COMPAT_REFUSE_PCT)
        .filter(|p| (0..=100).contains(p))
        .unwrap_or(10);
    let limit = u64::from(ceiling) * (100 + pct.unsigned_abs()) / 100;
    if refuse_over_tolerance && u64::from(footprint) > limit {
        run.cfg_error("4.2#35", &[], format!("the VRAM footprint is over the {layer} ceiling of {ceiling} MB by more than the {pct}% tolerance"));
    } else {
        run.warn(
            "4.2#35",
            &[],
            format!("the VRAM footprint is over the {layer} ceiling of {ceiling} MB"),
        );
    }
}
