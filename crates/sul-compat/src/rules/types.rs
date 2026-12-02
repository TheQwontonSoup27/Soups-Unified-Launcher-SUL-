//! The type pass: before any rule reads a key, every registered key that the file sets is checked to be of the kind the
//! spec gives it, and every section a rule reads is checked to be a table. A wrong type is one `E_CFG`, naming the key.

use super::Run;
use crate::keys::{self as k, Kind};
use std::collections::BTreeSet;

/// Sections a rule reads as tables although no registered key sits directly under them.
const EXTRA_SECTIONS: [&str; 3] = ["features", "ai.speculative", "vault"];

pub(super) fn run(run: &mut Run<'_>) {
    sections_are_tables(run);
    keys_have_their_kind(run);
    compat_bound(run);
}

fn sections_are_tables(run: &mut Run<'_>) {
    run.ran();
    let cfg = run.cfg;
    let mut sections: BTreeSet<&str> = EXTRA_SECTIONS.into_iter().collect();
    for key in k::ALL {
        let mut end = 0;
        while let Some(dot) = key.path[end..].find('.') {
            end += dot;
            sections.insert(&key.path[..end]);
            end += 1;
        }
    }
    for section in sections {
        if cfg.get(section).is_some_and(|v| !v.is_table()) {
            run.cfg_error(
                "4.1#types",
                &[section],
                format!("`{section}` must be a table (a [section]), not a plain value"),
            );
        }
    }
}

fn keys_have_their_kind(run: &mut Run<'_>) {
    run.ran();
    let cfg = run.cfg;
    for key in k::ALL {
        let Some(problem) = cfg.kind_problem(key) else {
            continue;
        };
        let wanted = match key.kind {
            Kind::OneOf(values) => format!("one of: {}", values.join(", ")),
            _ => problem.to_owned(),
        };
        run.cfg_error(
            "4.1#types",
            &[key.path],
            format!("`{}` must be {wanted} ({})", key.path, key.spec),
        );
    }
}

/// `compat.refuse_over_budget_pct` is a percentage of a ceiling. The spec gives it a default (10) and no range; a value
/// outside 0..=100 is not a percentage, and a large one would turn the VRAM ceiling into no ceiling, so it is rejected. This
/// bound is the validator's own, not the spec's (see `coverage`).
fn compat_bound(run: &mut Run<'_>) {
    run.ran();
    if run
        .cfg
        .number(&k::COMPAT_REFUSE_PCT)
        .is_some_and(|n| !(0..=100).contains(&n))
    {
        run.cfg_error(
            "4.1#compat",
            &[k::COMPAT_REFUSE_PCT.path],
            "`compat.refuse_over_budget_pct` is a percentage and must be between 0 and 100",
        );
    }
}
