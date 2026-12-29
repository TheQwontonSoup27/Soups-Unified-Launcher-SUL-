//! The rules of the in-game overlay that need no window (decisions D-190 and D-192, notes 0032 and 0034).
//!
//! * [`layout`]: panels as shares of the screen, kept on it, never on top of a safety light.
//! * [`ocr_template`]: one file per game that names the boxes on the screen where text is read.
//! * [`ocr_grant`]: who allowed screen reading, for which windows and until when, and when the reading light is on.
//! * [`match_profile`]: which text on the screen starts and ends a match of a game.
//! * [`tracker`]: turns what was read into "a match started" and "a match ended".
//!
//! Nothing here opens a window, reads a screen or knows the time: every function is given what it needs.
//!
//! This crate has no `unsafe` and imports no network crate.
#![forbid(unsafe_code)]

pub mod layout;
pub mod match_profile;
pub mod ocr_grant;
pub mod ocr_template;
pub mod tracker;
