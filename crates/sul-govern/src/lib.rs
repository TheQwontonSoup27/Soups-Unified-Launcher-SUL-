//! The game always comes first (decisions D-194 and D-195, notes 0035 and 0036).
//!
//! * [`ladder`]: the order in which background jobs give way as a game's frame time rises, and come back.
//! * [`update_gate`]: when an update may install.
//! * [`fit`]: where the parts of a model may sit while a game runs. Speed gives first, accuracy never silently.
//!
//! These are decisions only. Measuring frame times, stopping a job and moving a model belong to the callers.
//!
//! This crate has no `unsafe` and imports no network crate.
#![forbid(unsafe_code)]

pub mod fit;
pub mod ladder;
pub mod update_gate;
