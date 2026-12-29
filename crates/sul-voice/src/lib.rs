//! Voice rules in plain logic (decision D-191, note 0033).
//!
//! * [`tiers`]: what the owner, a guest and the three tiers above a guest may ask for, and which actions need the owner's
//!   own voice.
//! * [`emergency`]: what anyone at the PC may ask for in an emergency.
//!
//! No audio is recorded or played here, and no speech is recognised: the callers say who spoke and what was asked.
//!
//! This crate has no `unsafe` and imports no network crate.
#![forbid(unsafe_code)]

pub mod emergency;
pub mod tiers;
