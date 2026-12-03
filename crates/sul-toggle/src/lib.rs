//! The feature and performance toggle registry (Ch. 1 §2.4, §2.5 and §4; gates A.115 and A.116; Ch. 13, Ch. 14 §14.14.24).
//!
//! In plain words: every optional feature has a switch in `config.toml`, and this crate decides what each switch really
//! means. A switch the person turns on is still off if the feature belongs to a later release than this binary, if its gate
//! (the measurement that proves it works) has not passed, if it is a safety-critical opt-in the person has not approved, or if
//! the compatibility validator ([`sul_compat`]) says it cannot run next to something else. A switch this binary has no
//! classification for is off. Nothing is on until a configuration has been loaded, and a configuration that is rejected
//! changes nothing that is running.
//!
//! * [`registry`]: the table of toggles, in the binary and checked on construction: kind (shipped, gated, opt-in), default,
//!   gate, Tier 1 event, release class. The core features of §2.4 have no row and their names are reserved.
//! * [`resolve`](mod@resolve): a configuration, the facts and the approvals in, a [`Resolution`] out: one [`State`] per
//!   toggle, the validator's report with this crate's findings added, and the effective configuration.
//! * [`live`]: [`Toggles`], whose snapshot is read without a lock and replaced in one atomic step on [`Toggles::reload`].
//!
//! # What it is not
//!
//! * **The table is a slice of what the spec spells out** (see [`registry`] for what is in it): 7 `[features]` toggles and
//!   the 9 cross-module `[performance]` toggles. The module chapters declare many more; each module's cut adds its rows.
//!   Until then a toggle is off, and a configuration that sets one to `true` gets a warning that says how many.
//! * **It reads nothing.** The file, its signature, the gate ledger, the approvals store and the installed release class are
//!   inputs; no caller supplies them yet.
//! * **It shows nothing.** The confirmation modal of A.116 ("enabling an incompatible toggle triggers a confirmation modal")
//!   is the UI's; here it is a `Confirm` finding and a toggle that stays off.
//! * **A.115 and A.116 are not met.** Their criteria need the table to cover every feature of Ch. 3 to Ch. 9 and every
//!   optimization; this one does not, and nothing here claims it does.
//!
//! This crate has no `unsafe` of its own and imports no network crate. `arc-swap` (named for this crate in Ch. 13) contains
//! `unsafe` internally; `cargo xtask ac-regression` does not check dependencies (it says so).

//! # An example
//!
//! ```
//! use sul_compat::{Config, Context};
//! use sul_ipc_types::ReleaseClass;
//! use sul_toggle::{Approvals, Toggles};
//!
//! let toggles = Toggles::builtin(ReleaseClass::R0).unwrap();
//! assert!(!toggles.is_on("features.launcher.steam_ipc"), "nothing is on before a load");
//!
//! // The person turned the routing matrix on; this binary is R0 and the matrix first ships in R1.
//! let config = Config::parse("[features.audio]\nrouting_matrix = true\n").unwrap();
//! let applied = toggles.reload(&config, &Context::default(), &Approvals::default()).unwrap();
//! assert!(toggles.is_on("features.launcher.steam_ipc"), "a shipped feature is on by default");
//! assert!(!toggles.is_on("features.audio.routing_matrix"), "a later release's feature is off");
//! assert_eq!(applied.resolution.report.from_rule("toggle#release").count(), 1);
//! ```

#![forbid(unsafe_code)]

pub mod live;
pub mod registry;
pub mod resolve;

pub use live::{Applied, Rejected, Snapshot, Toggles};
pub use registry::{CORE, Group, Kind, Registry, RegistryError, Toggle, ToggleId, Violation};
pub use resolve::{Approvals, Reason, Resolution, State, UNREGISTERED_LISTED};
