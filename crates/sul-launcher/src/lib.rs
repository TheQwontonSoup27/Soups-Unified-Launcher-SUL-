//! `sul-launcher`: finding the owner's games and attaching to the platforms they come from.
//!
//! The launcher layer of the first release (R0): Steam library parsing and the Steam attach layer have counterparts in the
//! architecture spec (Ch. 3 §2.1 Game library and §2.14 Steam IPC and Tauri bridge). The tick-and-compatibility matrix, the
//! capability labels, the persisted library index and Discord presence have none there (`docs/decisions/0009`, row A3 and
//! row E); they are kept. The spec keeps the library index in SQLite (Ch. 12 §2.1); this crate still uses JSON files until
//! that move is made (decision 0009, point 4.3).
//!
//! | What it gives                                                                                         | Module         |
//! |-------------------------------------------------------------------------------------------------------|----------------|
//! | Registry scanner: installed games on every drive (Steam library folders, GOG, uninstall keys, "Games" folders) | [`registry`] |
//! | A read-only filesystem view, so discovery can be tested against in-memory fixtures                    | [`fsys`]       |
//! | Steam attach layer (never sees or stores a credential)                                                | [`steam`]      |
//! | Per-game tick-and-compatibility matrix                                                                | [`matrix`]     |
//! | Five-status capability labels with an evidence rule                                                   | [`capability`] |
//! | The persisted library: scan results plus each game's ticks                                            | [`library`]    |
//! | The library as the UI uses it (scan, list, matrix, tick)                                              | [`service`]    |
//! | Warming a game up: its files are read ahead of time, one game at a time                               | [`warm`]       |
//! | Playing the games that no store starts, and knowing which of them run                                 | [`play`]       |
//! | Which games are worth the fast drive                                                                  | [`fast_drive`] |
//! | How long the games were played: Steam's totals, written down day by day                                | [`hours`]      |
//! | Which achievements are unlocked, of all games together                                                | [`achievements`] |
//! | Why a game crashed, from what Windows wrote down                                                      | [`crashes`]    |
//! | Which versions of a game were on this PC, and since when                                              | [`versions`]   |
//! | Discord Rich Presence over local IPC (opt-in)                                                         | [`discord`]    |
//!
//! Depends on `sul-core`, and on `sul-stats` for the rules of the hours. The optional `steam` feature turns on the real Steamworks bindings.
//!
//! Not to be confused with the spec's `sul-compat`, which resolves configuration conflicts (Ch. 1 §5); [`matrix`] is a
//! per-game table of ticks and is a different thing.

pub mod achievements;
pub mod capability;
#[cfg(windows)]
mod clocks;
pub mod crashes;
pub mod discord;
#[cfg(windows)]
mod event_log;
pub mod fast_drive;
pub mod folders;
pub mod fsys;
pub mod hours;
pub mod kept;
pub mod library;
pub mod matrix;
pub mod own_pictures;
pub mod pictures;
pub mod play;
#[cfg(windows)]
mod processes;
pub mod registry;
mod runs;
pub mod service;
pub mod steam;
pub mod versions;
pub mod warm;
