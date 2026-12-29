//! The rules for copies of a game's saves (decision D-196, note 0037).
//!
//! * [`when`]: the moments a copy is made. Never during a game, never on a timer.
//! * [`retention`]: which copies are kept: the newest ten and one a day for two weeks.
//! * [`manifest`]: what a copy records about itself, so it can be checked before it is used.
//! * [`restore`]: who may put a copy back, and which copy "undo my last session" means.
//! * [`health`]: when a save looks damaged.
//! * [`learn`]: proposing a game's save folder from the files it wrote. The owner confirms each one.
//!
//! Nothing here copies, deletes or reads a file.
//!
//! This crate has no `unsafe` and imports no network crate.
#![forbid(unsafe_code)]

pub mod health;
pub mod learn;
pub mod manifest;
pub mod restore;
pub mod retention;
pub mod when;
