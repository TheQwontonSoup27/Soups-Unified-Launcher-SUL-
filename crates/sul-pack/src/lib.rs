//! What a `.sulpack` may hold and when it loads (decision D-195, note 0036).
//!
//! * [`rules`]: the pack types, what each may contain, which are personal only, and the load decision.
//!
//! Reading and unpacking a pack file is not here yet.
//!
//! This crate has no `unsafe` and imports no network crate.
#![forbid(unsafe_code)]

pub mod rules;
