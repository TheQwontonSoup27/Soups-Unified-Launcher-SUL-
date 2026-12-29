//! What SUL may post to Discord, and the exact message that is sent (decision D-193, note 0034).
//!
//! * [`post`]: one message for one job (a clip, a recap, an alert, an emergency), with the file and text limits.
//! * [`gate`]: when a channel may be tried: Discord's own waits are obeyed, and a deleted address is never tried again.
//!
//! Nothing here talks to the network: sending is the job of `sul-net`.
//!
//! This crate has no `unsafe` and imports no network crate.
#![forbid(unsafe_code)]

pub mod gate;
pub mod post;

pub use gate::{Gate, Reply, Wait};
pub use post::{File, Job, Limits, Post, PostError, build};
