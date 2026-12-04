//! The shared-memory ring host for Soups Unified Launcher (Ch. 7 §2.3, "Ring topology and the `sul-ipc.exe` process";
//! Ch. 1 §2.6, process architecture).
//!
//! `sul-ring` is the in-process model of a ring: one owner, one thread, the rules written down and tested. This crate is the
//! same ring **between processes**: the rules over a block of memory that two processes map, written once, in safe Rust,
//! against a [`Region`] trait. What it holds:
//!
//! * [`layout`]: the bytes of a ring section, and [`Spec`], the checked size.
//! * [`region`]: the [`Region`] trait (the only place the operating system comes in) and [`HeapRegion`], the same thing in
//!   plain heap memory, which is how the protocol is tested under real threads with real atomics.
//! * [`ring`]: [`create`] / [`recreate`] / [`attach_info`], the two ends [`Producer`] and [`Consumer`] (wait-free, one of
//!   each per ring, `try_push` / `try_pop_with`, batch publish, retry-then-drop with a counter, claims, generation check),
//!   and [`peek`], the non-consuming reader.
//! * [`topology`]: the standard rings ([`STANDARD`]: telemetry, tokens, capture and the two directions of control), their
//!   sizes and what each producer does when its ring is full.
//! * [`supervise`]: [`health`] and its [`Verdict`], and [`recover`] with its [`Ledger`] (Ch. 12 Mode C: re-create, three
//!   deaths in a row degrade).
//! * [`dump`]: `sul-ipc dump` as a function, content hidden unless asked for.
//! * [`code`] and [`error`]: `E_IPC_CHANNEL_DEAD` and what can go wrong with a ring.
//!
//! ## What is not here, in plain words
//!
//! * **No real shared memory.** Mapping a section (`CreateFileMappingW` / `MapViewOfFile`), the `unsafe` that gives atomics
//!   over the mapped view, the system-wide clock (`QueryPerformanceCounter`) and the security attributes on the section are
//!   the Windows adapter (`sul-ipc-win`, not built: it is the one place in this part of the design that needs `unsafe`, and
//!   D-141 keeps it out of the logic). Everything in this crate has been run against [`HeapRegion`] only. **A pass here
//!   means the protocol is right over a region that keeps the [`Region`] contract; it says nothing about the adapter.**
//! * **No `sul-ipc.exe`.** The process, its supervision loop, the command line that calls [`dump`], and the decision to
//!   kill and restart a holder are not built. [`supervise`] holds the parts that need no process.
//! * **`sul-wire` does not use this ring yet.** It pushes and pops through `sul-ring`'s in-process ring; making it generic
//!   over the two is a change to `sul-wire`, and `sul-wire` depending on this crate would be the direction the spec draws
//!   ("`sul-wire` does not bypass `sul-ipc::try_push`"). A test here runs the frame path end to end (encode with
//!   `sul-wire`, push through [`Producer::try_push`], read in place, validate) so the two are known to fit.
//! * **Miri, loom and Kani are not available here**, so the ordering argument in [`ring`] has been run on real threads only.
//!   On x86-64 that is a strong memory model that hides many reorderings, so it is weaker evidence than it sounds.
//! * **Slot sizes are starting values, not measured** ([`topology`]).
//!
//! `#![forbid(unsafe_code)]`: the compiler refuses an `unsafe` block anywhere in this crate (listed in `xtask`'s unsafe-code
//! gate with the other substrate crates).

#![forbid(unsafe_code)]

pub mod clock;
pub mod code;
pub mod dump;
pub mod error;
pub mod layout;
pub mod region;
pub mod ring;
pub mod supervise;
pub mod topology;

pub use clock::{Clock, ManualClock, ProcessClock};
pub use code::IpcCode;
pub use dump::{Content, dump, json_string};
pub use error::{IpcError, Role};
pub use layout::Spec;
pub use region::{HeapRegion, Region};
pub use ring::{
    Attached, Consumer, Peeked, PeekedSlot, Producer, Pushed, attach_info, create, peek, recreate,
};
pub use sul_ipc_types::StreamName;
pub use supervise::{DEGRADED_AFTER, Health, Ledger, Recovery, Verdict, health, recover};
pub use topology::{ChannelPlan, OnFull, STANDARD};
