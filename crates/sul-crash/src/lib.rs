//! `sul-crash`: what SUL does when a process panics, and the share-safe diagnostic bundle (Ch. 12 §2.3 and §2.9; D-160).
//!
//! The crate is the **policy and the safe parts**. It has `#![forbid(unsafe_code)]`, no HTTP client (guard: "sul-crash must not
//! import an HTTP client") and nothing that reads another process. The Windows calls are in a separate crate, `sul-crash-win`
//! (not written), behind the one trait here that matters, [`dump::DumpWriter`].
//!
//! | Module | What it does |
//! |---|---|
//! | [`process`] | The nine processes and what each does on a panic (the spec's table, as data), and the count of repeats: the third panic of a subsystem is **degraded** (Mode E). |
//! | [`dump`] | Where a minidump may go: [`dump::CrashDir`] makes the only [`dump::DumpPath`] there is, with a generated name, so no panic message or thread name can steer a dump elsewhere (guard: "minidump path is confined to `%APPDATA%/SUL/crashes`"). A partial file is removed; a file that is not the size reported is a failure. |
//! | [`rotation`] | Keep the last 10 dumps and at most 100 MB, oldest first. Only regular `.dmp` files; a link is never followed. |
//! | [`sanitize`] | The share-safe rules: what is removed from any text before it is recorded or shared (webhook URLs, credentials in URLs, tokens, e-mail addresses, account and machine names, Steam IDs, IP addresses). Counts, never the removed text. |
//! | [`sink`] | Where crash events go: a trait, a memory sink and a JSON-lines file. |
//! | [`handler`] | One panic, in order: record (redacted), dump, rotate, count. It reports and does not act: it returns what the process's panic mode says should happen next. |
//! | [`hook`] | The `std::panic` hook that calls the handler, and [`hook::supervised`], the `catch_unwind` boundary for a supervised thread. |
//! | [`bundle`] | The diagnostic bundle: draft, preview (what was removed, what is left out, a digest), approval tied to that digest. Nothing is shipped that the owner has not seen. |
//! | [`code`] | The two failure codes (`E_CRASH_DUMP_WRITE_FAILED`, `E_DIAG_BUNDLE_WRITE_FAILED`), checked against the ledger. |
//!
//! ## What is not here
//!
//! - **No Windows.** `MiniDumpWriteDump`, the unhandled-exception filter (a stack overflow does not run a panic hook, so
//!   without it that crash leaves nothing), the Windows event log, and the Windows account and machine names are all
//!   `sul-crash-win`'s. Until it exists the handler has only run with stand-in dump writers.
//! - **No bundle container.** The zip with zstd (`%APPDATA%\SUL\diagnostics\{timestamp}.zip`) needs the `zip` crate, which was
//!   not added; the emitter of `E_DIAG_BUNDLE_WRITE_FAILED` goes with it. What exists produces the approved list of files.
//! - **No collector and no upload.** Reading the logs, the telemetry ring and the configuration into a draft is the caller's;
//!   the Sentry upload (opt-in, default off) is not built.
//! - **`panic = "abort"` (the `release-small` profile).** The hook still runs, so the panic is recorded and dumped, but
//!   nothing unwinds: [`hook::supervised`] never returns `Err`, and the parent restarts the process.
//!
//! ## What the rules cannot do
//!
//! The sanitiser works on shape and on the names it is given. It does not know a secret of an unusual shape, a hex string
//! that is a key and has no label before it, a version number that looks like an address (`1.2.3.4`), or a name that is not
//! in the identity it was built from. A minidump holds the memory of the process and no rule can read it, which is why
//! dumps are left out of a bundle unless the owner lets one in. See [`sanitize`] for the full list.

#![forbid(unsafe_code)]

pub mod bundle;
pub mod code;
pub mod dump;
pub mod handler;
pub mod hook;
pub mod process;
pub mod rotation;
pub mod sanitize;
pub mod sink;
