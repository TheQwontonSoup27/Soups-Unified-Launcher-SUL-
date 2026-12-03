//! The registry: what each toggle is, written down once, in the binary.
//!
//! Ch. 1 §2.4 sorts every feature into one of four kinds and Ch. 14 §14.14.24 says the classification is part of the binary
//! and not something a configuration file can change. A [`Toggle`] is one row of that classification:
//!
//! | Kind | In this table | Off or on without a setting |
//! |---|---|---|
//! | Core | **no row**, and [`CORE`] reserves the names, so none can be added | not togglable: code change, not config change |
//! | Shipped | `default: true`, no gate, no approval | on |
//! | Gated | `default: false`, `gate: Some("A.x")` | off until the gate has passed |
//! | Opt-in | `default: false`, `approval: Some(<Tier 1 event>)` | off until the person approves the event |
//!
//! `[performance]` toggles are the one place the spec lets a gate and an "on" default meet: they default on, and a gated one
//! shows "on" but falls back if its gate has not passed ("the user's intent is 'use it if available'", Ch. 1 §2.5).
//!
//! `SUL-LEDGER/guards.md` has four "Feature toggle guards". Two are checks: "`[performance]` toggles must default on" and "gated
//! features must default off until their gate passes" ([`Registry::new`] refuses a table that breaks either, so a wrong
//! classification is a startup error and a test failure, never a feature that is quietly on). Two hold by construction: "no core
//! feature may be togglable" (there is no row for one, and [`CORE`] reserves the names Ch. 1 §2.4 gives) and "no structural
//! refusal may be togglable" (likewise no row; the spec gives a structural refusal no key name that could be reserved, so a
//! module that registers one is caught in review, not by a test).
//!
//! # What is in the table
//!
//! Only toggles whose whole classification the spec spells out: the three R0 toggles Ch. 3 and Ch. 12 name, the two
//! uncensored-model toggles Ch. 1 §2.4 names, the two gated toggles `sul-compat` also reads (`features.audio.routing_matrix`,
//! `features.ai.planner_split`), and the nine cross-module `[performance]` toggles of Ch. 1 §2.5. The module chapters spell
//! out far more (about 250 booleans under `[features]` and `[performance]`, counting prose mentions); each module's cut adds
//! its own rows with its own reading of its chapter, and a toggle that is not in the table is off ([`crate::Resolution`]).
//! A default-off toggle that names neither a gate nor a Tier 1 event (`features.broadcast.capture.game_hook`, "refused on
//! kernel-AC") is none of the four kinds, so it is not in the table and the registry would refuse it: that is a gap in the
//! spec, listed for the owner in decision 0018.

use std::sync::atomic::{AtomicU32, Ordering};
use sul_ipc_types::ReleaseClass;

/// Which block of `config.toml` a toggle lives in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Group {
    /// `[features.*]`: a feature that is on, gated or opt-in.
    Feature,
    /// `[performance.*]`: an optimization. Defaults on; a gated one falls back instead of failing.
    Performance,
}

impl Group {
    /// The first segment of every path in the group.
    pub const fn prefix(self) -> &'static str {
        match self {
            Self::Feature => "features",
            Self::Performance => "performance",
        }
    }
}

/// The kind a toggle is, as Ch. 1 §2.4 names the kinds. Core features have no row, so there is no `Core` here.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Kind {
    /// On by default; the person may turn it off.
    Shipped,
    /// Off until the named gate has passed.
    Gated,
    /// Off by default and safety-critical: enabling it is a Tier 1 event.
    OptIn,
}

/// One row of the classification.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Toggle {
    /// The dotted path in `config.toml`, in full (`features.launcher.steam_ipc`).
    pub path: &'static str,
    pub group: Group,
    /// What the toggle is when the file does not say.
    pub default: bool,
    /// The gate (`SUL-LEDGER/gates.md`, `A.87`) that must have passed before the toggle can be on.
    pub gate: Option<&'static str>,
    /// The Tier 1 event whose approval enabling the toggle needs (`ai:enable_local_uncensored`). The id is what the
    /// approvals store records; this crate asks whether it is in the set it was given and never reads a file.
    pub approval: Option<&'static str>,
    /// The first release class whose binary has the toggle's feature. A feature enabled in an earlier class is
    /// `E_RELEASE_FEATURE_MISMATCH`. Every `[features]` toggle has one; a `[performance]` toggle may have none.
    pub since: Option<ReleaseClass>,
    /// Where the spec defines the toggle.
    pub spec: &'static str,
}

impl Toggle {
    /// The kind, from the row: an approval makes it opt-in, else a gate makes it gated, else it is shipped.
    pub const fn kind(&self) -> Kind {
        if self.approval.is_some() {
            Kind::OptIn
        } else if self.gate.is_some() && !self.default {
            Kind::Gated
        } else {
            Kind::Shipped
        }
    }
}

/// The core features of Ch. 1 §2.4, as the names no toggle may take: a path with one of these as a segment cannot be in the
/// registry. `(segment, the feature as the spec words it)`. The spec's own table is the authority; this list only stops a
/// module from registering a toggle for something that is "code change, not config change".
pub const CORE: [(&str, &str); 14] = [
    ("config_loading", "Config loading"),
    (
        "config_validator",
        "Config validator (cargo xtask config-check)",
    ),
    ("ipc_ring_buffers", "IPC ring buffers (sul-ring)"),
    ("signature_verification", "Ed25519 signature verification"),
    (
        "trust_primitives",
        "Trust primitives (sul-trust, sul-quarantine, sul-watchdog)",
    ),
    ("crash_handlers", "Crash handlers (sul-crash)"),
    ("process_watchdog", "Process watchdog"),
    (
        "safety_invariant",
        "Safety invariant (destructive-action routes to Thinking)",
    ),
    ("persona_constraints", "Persona constraints"),
    ("anti_cheat_refusals", "Anti-cheat structural refusals"),
    (
        "destructive_action_detection",
        "Destructive-action detection",
    ),
    ("entity_ledger", "Entity Ledger"),
    (
        "ooda_tool_scaffold",
        "OODA-Tool scaffold in the safety path",
    ),
    (
        "tscg_schema_compilation",
        "TSCG schema compilation in the destructive-action judgment path",
    ),
];

/// Why a table could not be built. Each variant is a guard of `SUL-LEDGER/guards.md` ("Feature toggle guards"), a rule of Ch. 1
/// §2.4, or a row that could not be read.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Violation {
    /// Two rows have the same path.
    DuplicatePath,
    /// The path is not `features.` or `performance.` (to match the group) followed by lowercase letters, digits and `_`,
    /// with no empty segment.
    BadPath,
    /// "No core feature may be togglable": a segment of the path is one of [`CORE`].
    CoreFeature,
    /// "`[performance]` toggles must default on."
    PerformanceOffByDefault,
    /// "Gated features must default off until their gate passes." A shipped feature (on by default) names a gate.
    OnByDefaultButGated,
    /// "Opt-in features" are off by default: an on-by-default feature names a Tier 1 event to enable it.
    OnByDefaultButOptIn,
    /// A default-off feature that is neither gated nor opt-in is none of the four kinds in Ch. 1 §2.4.
    OffByDefaultWithoutKind,
    /// A `[features]` toggle with no release class cannot be checked against the installed release.
    FeatureWithoutRelease,
    /// A gate that is not written `A.<number>`, or an approval id that is empty or has a space in it.
    BadReference,
}

impl Violation {
    /// What is wrong, in a sentence.
    pub const fn describe(self) -> &'static str {
        match self {
            Self::DuplicatePath => "two rows have the same path",
            Self::BadPath => {
                "the path is not features. or performance. (matching the group) and lowercase words with _"
            }
            Self::CoreFeature => "a core feature may not be togglable (Ch. 1 section 2.4)",
            Self::PerformanceOffByDefault => "a [performance] toggle must default on (guards.md)",
            Self::OnByDefaultButGated => {
                "a feature that is on by default cannot be gated: a gated feature defaults off until its gate passes (guards.md)"
            }
            Self::OnByDefaultButOptIn => "an opt-in feature is off by default (Ch. 1 section 2.4)",
            Self::OffByDefaultWithoutKind => {
                "a feature that is off by default must be gated or opt-in: it is none of the four kinds in Ch. 1 section 2.4"
            }
            Self::FeatureWithoutRelease => {
                "a [features] toggle needs the release class that introduced it"
            }
            Self::BadReference => {
                "a gate must read A.<number> and a Tier 1 event id must not be empty or hold a space"
            }
        }
    }
}

/// A table that could not be built: the first row that breaks a rule, and the rule.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RegistryError {
    pub path: &'static str,
    pub violation: Violation,
}

impl std::fmt::Display for RegistryError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "toggle {}: {}", self.path, self.violation.describe())
    }
}

impl std::error::Error for RegistryError {}

/// A checked table of toggles, sorted by path so a lookup is a binary search.
#[derive(Debug, Clone)]
pub struct Registry {
    rows: Box<[Toggle]>,
    /// Which table this is, so a [`ToggleId`] from another table is recognised (a clone keeps it: same rows).
    serial: u32,
}

static NEXT_SERIAL: AtomicU32 = AtomicU32::new(1);

/// A toggle's place in one registry, for hot paths that look it up once and ask many times. An id from another registry is
/// recognised and answers "off" ([`crate::Snapshot::on`]), so a mix-up turns a toggle off and never panics or reads another
/// toggle's state.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ToggleId {
    pub(crate) index: u32,
    pub(crate) registry: u32,
}

fn plain_path(path: &str, group: Group) -> bool {
    let Some(rest) = path
        .strip_prefix(group.prefix())
        .and_then(|rest| rest.strip_prefix('.'))
    else {
        return false;
    };
    // `"".split('.')` is one empty segment, so a path that ends at the prefix fails the segment test.
    rest.split('.').all(|segment| {
        !segment.is_empty()
            && segment
                .bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_')
    })
}

fn gate_reads_a_number(gate: &str) -> bool {
    gate.strip_prefix("A.")
        .is_some_and(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()))
}

fn check(row: &Toggle) -> Result<(), Violation> {
    if !plain_path(row.path, row.group) {
        return Err(Violation::BadPath);
    }
    if row
        .path
        .split('.')
        .any(|segment| CORE.iter().any(|(name, _)| *name == segment))
    {
        return Err(Violation::CoreFeature);
    }
    if row.gate.is_some_and(|g| !gate_reads_a_number(g))
        || row
            .approval
            .is_some_and(|a| a.is_empty() || a.bytes().any(|b| b.is_ascii_whitespace()))
    {
        return Err(Violation::BadReference);
    }
    match row.group {
        Group::Performance => {
            if !row.default {
                return Err(Violation::PerformanceOffByDefault);
            }
        }
        Group::Feature => {
            if row.since.is_none() {
                return Err(Violation::FeatureWithoutRelease);
            }
            if row.default && row.gate.is_some() {
                return Err(Violation::OnByDefaultButGated);
            }
            if row.default && row.approval.is_some() {
                return Err(Violation::OnByDefaultButOptIn);
            }
            if !row.default && row.gate.is_none() && row.approval.is_none() {
                return Err(Violation::OffByDefaultWithoutKind);
            }
        }
    }
    Ok(())
}

impl Registry {
    /// Checks every row and sorts them. The error names the first row, in path order, that breaks a rule.
    pub fn new(mut rows: Vec<Toggle>) -> Result<Self, RegistryError> {
        rows.sort_by(|a, b| a.path.cmp(b.path));
        for pair in rows.windows(2) {
            if pair[0].path == pair[1].path {
                return Err(RegistryError {
                    path: pair[1].path,
                    violation: Violation::DuplicatePath,
                });
            }
        }
        for row in &rows {
            check(row).map_err(|violation| RegistryError {
                path: row.path,
                violation,
            })?;
        }
        Ok(Self {
            rows: rows.into_boxed_slice(),
            serial: NEXT_SERIAL.fetch_add(1, Ordering::Relaxed),
        })
    }

    /// The table this binary ships (see the module documentation for what it holds).
    pub fn builtin() -> Result<Self, RegistryError> {
        Self::new(BUILTIN.to_vec())
    }

    pub fn len(&self) -> usize {
        self.rows.len()
    }

    pub fn is_empty(&self) -> bool {
        self.rows.is_empty()
    }

    /// The rows in path order.
    pub fn iter(&self) -> impl Iterator<Item = &Toggle> {
        self.rows.iter()
    }

    pub fn id(&self, path: &str) -> Option<ToggleId> {
        self.rows
            .binary_search_by(|row| row.path.cmp(path))
            .ok()
            .and_then(|index| u32::try_from(index).ok())
            .map(|index| ToggleId {
                index,
                registry: self.serial,
            })
    }

    /// The row an id names, or `None` if the id is from another registry.
    pub fn get(&self, id: ToggleId) -> Option<&Toggle> {
        if id.registry != self.serial {
            return None;
        }
        self.rows.get(id.index as usize)
    }

    pub fn by_path(&self, path: &str) -> Option<&Toggle> {
        self.id(path).and_then(|id| self.get(id))
    }
}

const fn feature(
    path: &'static str,
    default: bool,
    gate: Option<&'static str>,
    approval: Option<&'static str>,
    since: ReleaseClass,
    spec: &'static str,
) -> Toggle {
    Toggle {
        path,
        group: Group::Feature,
        default,
        gate,
        approval,
        since: Some(since),
        spec,
    }
}

const fn performance(path: &'static str) -> Toggle {
    Toggle {
        path,
        group: Group::Performance,
        default: true,
        gate: None,
        approval: None,
        since: None,
        spec: "Ch. 1 section 2.5 and 4.1 [performance]",
    }
}

/// The rows of this binary. Each says where the spec states it. The release class of a gated toggle is its gate's `Release`
/// in `SUL-LEDGER/gates.md` (a test reads the ledger and fails if they differ); the release class of a shipped toggle is the
/// one its own sentence in the chapter gives.
const BUILTIN: [Toggle; 16] = [
    // The R0 toggles: on by default, in the R0 substrate.
    feature(
        "features.launcher.steam_ipc",
        true,
        None,
        None,
        ReleaseClass::R0,
        "Ch. 3, Steam IPC and Tauri bridge: [features] launcher.steam_ipc = true (default on, R0)",
    ),
    feature(
        "features.launcher.steam_library_parsing",
        true,
        None,
        None,
        ReleaseClass::R0,
        "Ch. 3, Steam IPC and Tauri bridge: [features] launcher.steam_library_parsing = true (default on, R0)",
    ),
    feature(
        "features.telemetry.save_shadowing",
        true,
        None,
        None,
        ReleaseClass::R0,
        "Ch. 12 section 12.6.1: [features] telemetry.save_shadowing = true (default on, R0)",
    ),
    // Gated: off until the gate passes. These two are also keys `sul-compat` reads.
    feature(
        "features.audio.routing_matrix",
        false,
        Some("A.87"),
        None,
        ReleaseClass::R1,
        "Ch. 4 [features] block: audio.routing_matrix = false (gated A.87)",
    ),
    feature(
        "features.ai.planner_split",
        false,
        Some("A.47"),
        None,
        ReleaseClass::R2,
        "Ch. 10 [features] block: ai.planner_split = false (gated A.47)",
    ),
    // Opt-in and gated: safety-critical, so enabling is a Tier 1 event as well (Ch. 1 section 2.4).
    feature(
        "features.ai.uncensored",
        false,
        Some("A.144"),
        Some("ai:enable_uncensored"),
        ReleaseClass::R3,
        "Ch. 10 [features] block: ai.uncensored = false (gated A.144; Tier 1 to enable); Ch. 16 lists the event",
    ),
    feature(
        "features.ai.local_uncensored",
        false,
        Some("A.145"),
        Some("ai:enable_local_uncensored"),
        ReleaseClass::R3,
        "Ch. 10 [features] block: ai.local_uncensored = false (gated A.145; Tier 1 to enable); Ch. 16 lists the event",
    ),
    // The cross-module optimizations of Ch. 1 section 2.5: all default on.
    performance("performance.enable_audio_optimizations"),
    performance("performance.enable_broadcast_optimizations"),
    performance("performance.enable_emulator_optimizations"),
    performance("performance.enable_kv_compression"),
    performance("performance.enable_music_optimizations"),
    performance("performance.enable_quantization"),
    performance("performance.enable_runtime_optimizations"),
    performance("performance.enable_speculation"),
    performance("performance.enable_vision_compression"),
];

#[cfg(test)]
mod tests {
    use super::*;

    fn row(path: &'static str) -> Toggle {
        Toggle {
            path,
            group: Group::Feature,
            default: true,
            gate: None,
            approval: None,
            since: Some(ReleaseClass::R0),
            spec: "test",
        }
    }

    fn gated(path: &'static str) -> Toggle {
        Toggle {
            default: false,
            gate: Some("A.1"),
            ..row(path)
        }
    }

    fn perf(path: &'static str) -> Toggle {
        Toggle {
            group: Group::Performance,
            since: None,
            ..row(path)
        }
    }

    fn refused(rows: Vec<Toggle>) -> (&'static str, Violation) {
        let e = Registry::new(rows).expect_err("the table breaks a rule");
        (e.path, e.violation)
    }

    #[test]
    fn the_built_in_table_is_valid_sorted_and_the_size_the_code_says() {
        let registry = Registry::builtin().expect("the built-in table is valid");
        assert_eq!(registry.len(), BUILTIN.len());
        assert_eq!(registry.len(), 16);
        assert!(!registry.is_empty());
        let paths: Vec<_> = registry.iter().map(|r| r.path).collect();
        let mut sorted = paths.clone();
        sorted.sort_unstable();
        sorted.dedup();
        assert_eq!(paths, sorted, "rows are in path order, without repeats");
        assert_eq!(
            registry
                .iter()
                .filter(|r| r.group == Group::Feature)
                .count(),
            7
        );
        assert_eq!(
            registry
                .iter()
                .filter(|r| r.group == Group::Performance)
                .count(),
            9
        );
    }

    #[test]
    fn the_built_in_rows_follow_the_four_kinds_of_the_spec() {
        let registry = Registry::builtin().unwrap();
        let mut kinds = std::collections::BTreeMap::new();
        for r in registry.iter() {
            *kinds.entry(format!("{:?}", r.kind())).or_insert(0) += 1;
            match r.group {
                // "[performance] toggles must default on."
                Group::Performance => assert!(r.default, "{}", r.path),
                Group::Feature => {
                    assert!(r.since.is_some(), "{}", r.path);
                    // On by default: nothing to wait for. Off by default: a gate or a Tier 1 event.
                    assert_eq!(
                        r.default,
                        r.gate.is_none() && r.approval.is_none(),
                        "{}",
                        r.path
                    );
                }
            }
            assert!(r.path.starts_with(r.group.prefix()), "{}", r.path);
            assert!(!r.spec.is_empty(), "{}", r.path);
        }
        // Shipped: the three R0 features and the nine optimizations. Gated: two. Opt-in: the two uncensored toggles.
        assert_eq!(kinds["Shipped"], 12);
        assert_eq!(kinds["Gated"], 2);
        assert_eq!(kinds["OptIn"], 2);
    }

    #[test]
    fn the_kind_of_a_row_comes_from_its_gate_and_approval() {
        assert_eq!(row("features.a.b").kind(), Kind::Shipped);
        assert_eq!(gated("features.a.b").kind(), Kind::Gated);
        let opt_in = Toggle {
            default: false,
            approval: Some("ai:enable_x"),
            ..row("features.a.b")
        };
        assert_eq!(opt_in.kind(), Kind::OptIn);
        // An opt-in that is also gated is opt-in: the stricter of the two.
        assert_eq!(
            Toggle {
                gate: Some("A.2"),
                ..opt_in
            }
            .kind(),
            Kind::OptIn
        );
        // A performance toggle with a gate defaults on: it is not a gated feature.
        assert_eq!(
            Toggle {
                gate: Some("A.2"),
                ..perf("performance.a")
            }
            .kind(),
            Kind::Shipped
        );
    }

    #[test]
    fn a_duplicate_path_is_refused() {
        assert_eq!(
            refused(vec![
                row("features.a.b"),
                row("features.c.d"),
                row("features.a.b")
            ]),
            ("features.a.b", Violation::DuplicatePath)
        );
    }

    #[test]
    fn a_path_that_is_not_plain_is_refused() {
        for bad in [
            "launcher.steam_ipc", // no features. prefix
            "features",           // nothing after the prefix
            "features.",          // empty segment
            "features..a",        // empty segment
            "features.a.",        // trailing dot
            "features.A.b",       // upper case
            "features.a-b.c",     // a character outside a-z 0-9 _
            "features.a b",       // a space
            "features.a.b\n",     // a control character
            "featuresx.a",        // the prefix is a whole segment
            "performance.a",      // the other group's prefix on a feature
        ] {
            assert_eq!(
                refused(vec![row(bad)]),
                (bad, Violation::BadPath),
                "{bad:?}"
            );
        }
        assert_eq!(
            refused(vec![perf("features.a")]),
            ("features.a", Violation::BadPath),
            "a performance toggle under features."
        );
        // And the plain ones are fine, including digits and underscores.
        assert!(Registry::new(vec![row("features.a_1.b2"), perf("performance.x_y")]).is_ok());
    }

    #[test]
    fn a_core_feature_cannot_be_given_a_toggle() {
        assert_eq!(CORE.len(), 14);
        let mut names: Vec<_> = CORE.iter().map(|(n, _)| *n).collect();
        names.sort_unstable();
        names.dedup();
        assert_eq!(names.len(), 14, "the reserved names are distinct");
        for (name, what) in CORE {
            assert!(!what.is_empty());
            assert!(
                plain_path(&format!("features.{name}"), Group::Feature),
                "{name} is itself a plain segment"
            );
            // As the last segment, in the middle, and under the other group.
            for path in [format!("features.{name}"), format!("features.x.{name}.y")] {
                let leaked: &'static str = Box::leak(path.into_boxed_str());
                assert_eq!(
                    refused(vec![row(leaked)]),
                    (leaked, Violation::CoreFeature),
                    "{leaked}"
                );
            }
            let leaked: &'static str = Box::leak(format!("performance.{name}").into_boxed_str());
            assert_eq!(
                refused(vec![perf(leaked)]),
                (leaked, Violation::CoreFeature)
            );
        }
        // A name that only contains a reserved one is not reserved.
        assert!(Registry::new(vec![row("features.config_loading_hint.on")]).is_ok());
    }

    #[test]
    fn the_four_toggle_guards_refuse_a_table_that_breaks_them() {
        // Performance toggles default on.
        assert_eq!(
            refused(vec![Toggle {
                default: false,
                ..perf("performance.a")
            }]),
            ("performance.a", Violation::PerformanceOffByDefault)
        );
        // Gated features default off until their gate passes.
        assert_eq!(
            refused(vec![Toggle {
                gate: Some("A.1"),
                ..row("features.a.b")
            }]),
            ("features.a.b", Violation::OnByDefaultButGated)
        );
        // Opt-in features are off by default.
        assert_eq!(
            refused(vec![Toggle {
                approval: Some("ai:enable_x"),
                ..row("features.a.b")
            }]),
            ("features.a.b", Violation::OnByDefaultButOptIn)
        );
        // Off by default with no gate and no Tier 1 event is none of the kinds.
        assert_eq!(
            refused(vec![Toggle {
                default: false,
                ..row("features.a.b")
            }]),
            ("features.a.b", Violation::OffByDefaultWithoutKind)
        );
        // A feature needs the release that introduced it.
        assert_eq!(
            refused(vec![Toggle {
                since: None,
                ..row("features.a.b")
            }]),
            ("features.a.b", Violation::FeatureWithoutRelease)
        );
    }

    #[test]
    fn the_rows_that_are_allowed_are_allowed() {
        assert!(
            Registry::new(vec![
                row("features.shipped.x"),
                gated("features.gated.x"),
                Toggle {
                    default: false,
                    approval: Some("ai:enable_x"),
                    gate: None,
                    ..row("features.opt_in.x")
                },
                Toggle {
                    default: false,
                    approval: Some("ai:enable_y"),
                    gate: Some("A.9"),
                    ..row("features.both.x")
                },
                // The one place "on" and a gate meet.
                Toggle {
                    gate: Some("A.3"),
                    ..perf("performance.gated")
                },
                // A performance toggle may carry a release class.
                Toggle {
                    since: Some(ReleaseClass::R2),
                    ..perf("performance.later")
                },
            ])
            .is_ok()
        );
        assert!(Registry::new(Vec::new()).unwrap().is_empty());
    }

    #[test]
    fn a_gate_or_event_that_is_not_a_reference_is_refused() {
        for gate in ["87", "A.", "A.x", "a.87", "A.8 7", "A.-1", " A.87", "A.87 "] {
            assert_eq!(
                refused(vec![Toggle {
                    gate: Some(gate),
                    ..gated("features.a.b")
                }]),
                ("features.a.b", Violation::BadReference),
                "{gate:?}"
            );
        }
        for event in ["", "ai enable", "ai:enable\t", "x\n"] {
            assert_eq!(
                refused(vec![Toggle {
                    default: false,
                    approval: Some(event),
                    ..row("features.a.b")
                }]),
                ("features.a.b", Violation::BadReference),
                "{event:?}"
            );
        }
        assert!(
            Registry::new(vec![Toggle {
                gate: Some("A.145"),
                ..gated("features.a.b")
            }])
            .is_ok()
        );
    }

    #[test]
    fn the_first_broken_row_in_path_order_is_named() {
        let bad = Toggle {
            default: false,
            ..row("features.z.last")
        };
        let also_bad = Toggle {
            default: false,
            ..row("features.a.first")
        };
        assert_eq!(
            refused(vec![bad, row("features.m.fine"), also_bad]),
            ("features.a.first", Violation::OffByDefaultWithoutKind)
        );
    }

    #[test]
    fn lookups_by_path_and_by_id_agree_and_ids_do_not_cross_tables() {
        let a = Registry::new(vec![row("features.a.b"), row("features.c.d")]).unwrap();
        let b = Registry::new(vec![row("features.a.b"), row("features.c.d")]).unwrap();
        let id = a.id("features.c.d").unwrap();
        assert_eq!(a.get(id).map(|r| r.path), Some("features.c.d"));
        assert_eq!(
            a.by_path("features.c.d").map(|r| r.path),
            Some("features.c.d")
        );
        // The same rows in another table are another table.
        assert!(b.get(id).is_none());
        // A clone is the same table.
        assert!(a.clone().get(id).is_some());
        assert!(a.id("features.a").is_none());
        assert!(a.id("").is_none());
        assert!(a.by_path("features.zzz").is_none());
        assert_ne!(a.id("features.a.b"), a.id("features.c.d"));
    }

    #[test]
    fn every_violation_and_error_reads_as_a_sentence() {
        let all = [
            Violation::DuplicatePath,
            Violation::BadPath,
            Violation::CoreFeature,
            Violation::PerformanceOffByDefault,
            Violation::OnByDefaultButGated,
            Violation::OnByDefaultButOptIn,
            Violation::OffByDefaultWithoutKind,
            Violation::FeatureWithoutRelease,
            Violation::BadReference,
        ];
        let mut seen = std::collections::BTreeSet::new();
        for v in all {
            assert!(v.describe().len() > 20, "{v:?}");
            assert!(seen.insert(v.describe()), "{v:?} repeats another's text");
        }
        let e = RegistryError {
            path: "features.a.b",
            violation: Violation::CoreFeature,
        };
        assert_eq!(
            e.to_string(),
            "toggle features.a.b: a core feature may not be togglable (Ch. 1 section 2.4)"
        );
        let _: &dyn std::error::Error = &e;
    }

    #[test]
    fn the_groups_name_their_blocks() {
        assert_eq!(Group::Feature.prefix(), "features");
        assert_eq!(Group::Performance.prefix(), "performance");
    }
}
