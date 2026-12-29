//! The rules of the clip engine that need no capture, no encoder, no file and no network (decision D-188, decision note 0031).
//!
//! In plain words: the owner asked for a clip engine that can start a clip several ways, lets J.A.R.V.I.S. make clips when
//! the owner gives permission, marks everything an AI made, keeps a rolling buffer so a clip can begin before the button was
//! pressed, and survives a crash. The parts that decide *whether* and *which* (as opposed to *how to record*) are plain logic,
//! so they are written and tested first, on their own, and the recording code will call them later.
//!
//! * [`caps`]: how many clips may be made per hour, how close together, and how much drive they may take. Enforced here, in
//!   SUL's own code, never by the AI (A.154, "safety below the model").
//! * [`grant`]: what the owner has allowed J.A.R.V.I.S. to do with clips: a standing task until stopped, an on-the-spot
//!   command that covers exactly his words, or a find-and-show request. Anything the permission does not cover is refused,
//!   and a refusal means "stop and ask the owner" (Tier 2, card 07).
//! * [`madeby`]: the "made by" tag that goes on a clip, screenshot or other output an AI made, and the check that an AI's
//!   output is not accepted without one.
//! * [`window`]: cutting a clip out of the rolling buffer (with the lead-up the owner sets, up to 60 seconds) and finding
//!   what can be saved after a crash.
//! * [`space`]: whether the drive has room before a long recording starts.
//! * [`segname`]: the file names of the buffer's pieces, which say whether each is whole.
//! * [`encoders`]: which codecs to offer for a graphics card.
//! * [`markers`]: labelled markers on a clip's timeline.
//! * [`meter`]: what recording costs right now, against what was predicted.
//! * [`mark`]: the invisible in-picture mark: when it goes in, and how a read-back is judged.
//!
//! # What it is not
//!
//! * **It records nothing and reads no file.** There is no capture, no encoder, no file access and no clock here: every
//!   function is given the times and sizes it needs, so the tests are exact and repeatable.
//! * **It is not the permission screen or the audit log.** It answers "is this allowed?"; showing the permission on screen,
//!   logging it and offering an undo belong to the layers that will call it.
//! * **The numbers are inputs, not decisions.** The caps and the free-space reserve are set by the caller; the defaults the
//!   owner will see are chosen when the engine is built.
//!
//! This crate has no `unsafe` and imports no network crate.
#![forbid(unsafe_code)]

pub mod caps;
pub mod encoders;
pub mod grant;
pub mod madeby;
pub mod mark;
pub mod markers;
pub mod meter;
pub mod segname;
pub mod space;
pub mod window;
