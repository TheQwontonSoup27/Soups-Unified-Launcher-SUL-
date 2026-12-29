//! Steam numbers about the owner's own account (decision D-193, note 0034).
//!
//! * [`steam`]: reads the text of Steam's owned-games and achievements answers.
//! * [`merge`]: joins those with what Steam's own files on this PC say.
//! * [`recap`]: days, and minutes played per game in a span and per month of a year.
//! * [`book`]: what SUL writes down each day, so that months can be told apart at all.
//!
//! Pure rules: no network, no files, no clock.
//!
//! This crate has no `unsafe` and imports no network crate.
#![forbid(unsafe_code)]

pub mod book;
pub mod merge;
pub mod recap;
pub mod steam;

pub use book::{Book, Total};
pub use merge::{LocalGame, Numbers, Source, merge};
pub use recap::{Snapshot, by_month, civil, days_from_civil, played_in};
pub use steam::{AchError, Owned, ParseError, Progress, Unlocked, parse_achievements, parse_owned};
