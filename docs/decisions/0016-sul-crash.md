# 0016 — `sul-crash`: panic handling and the share-safe diagnostic bundle (R0 layer 3, cut 4)

Status: **built and verified in the Linux container on 2026-11-28 on branch `rebuild/r0-bootstrap`; Windows CI green for commit `a284271` (run 46191389073, section 5); not merged into `main`.** The owner's "go" (2026-11-27 21:40, 2026-11-28 02:01, 10:29 and 16:10, Toronto time) started this cut under D-156 question 4 ("continue the R0 order … `sul-crash` with the diagnostic-bundle sanitiser; stop and report after each"). The decision number is D-160.

In plain words: when a part of SUL panics, this crate is what writes down what happened, saves a crash dump in the one folder allowed for it, throws away the oldest dumps, and counts how often the same part has crashed so that the third time it is switched off instead of restarted again. Everything it writes down has first been scrubbed of who you are. The second half builds the diagnostic bundle you can send someone when you ask for help: you see what was taken out and what was left out, and nothing can be sent until you have approved exactly that.

**What it is not:** the logic, with stand-in dump writers. Nothing calls `MiniDumpWriteDump`, nothing catches a stack overflow, nothing writes the zip, nothing uploads. Green tests here do not mean a real crash leaves a real dump (section 6).

## 1. What changed

| Where | What |
|---|---|
| `crates/sul-crash` (new, 4,477 lines, 66 tests (61 unit, 3 integration, 2 doc), `#![forbid(unsafe_code)]`) | `code` (the two failure codes, checked against the ledger in both directions), `sanitize` (the share-safe rules), `process` (the nine processes, each one's panic mode, the 3× rule), `dump` (where a dump may go, writing one), `rotation` (last 10, at most 100 MB), `sink` (where events go), `handler` (one panic, in order), `hook` (the `std::panic` hook and the supervised `catch_unwind` boundary), `bundle` (draft, preview, approval). Three integration tests install a real hook in a process of their own and panic real threads. |
| `Cargo.toml`, `Cargo.lock` | The crate is a workspace member; `Cargo.lock` +13 lines (the one new package, no new third-party crate). Dependencies: `sul-core` (the webhook rule reuses its `redact_text`), `sul-ipc-types`, `serde`, `serde_json`, `sha2`, `hex`; `tempfile` for tests. No HTTP client. |
| `xtask/src/unsafe_code.rs` | `sul-crash` is on the `forbid(unsafe_code)` list (now eight crates). |
| `.github/workflows/ci.yml` | `sul-crash` is linted and tested in the Windows `r0-substrate` job. |
| `docs/decisions/0016-sul-crash.md`, `SUL-DECISIONS.md` (D-160), `CLAUDE.md` (range), `docs/SESSION_STATE.md` | This record and the log. |

No ledger or specification text was changed: the two failure rows (`E_CRASH_DUMP_WRITE_FAILED`, `E_DIAG_BUNDLE_WRITE_FAILED`) were already in `SUL-LEDGER/failures.md` and the code reads them.

## 2. The design, and why each part is there

**A dump can only go in the crash directory, and that is in the types.** The one thing that writes a dump is a `DumpWriter`, and the only path it is given is a `DumpPath`, which only a `CrashDir` can make: the crash directory plus a name this crate generates (`sul-<process>-<unix time>-<number>.dmp`). A panic message, a thread name or a configuration value cannot reach the path. The directory itself must be absolute and have no `..` in it; the product uses `%APPDATA%\SUL\crashes`. A doc test (`compile_fail`) proves a `DumpPath` cannot be built by hand, and a real-panic test names a thread `../../evil` and checks every dump went inside the directory. A half-written file is deleted, and a writer that says it wrote N bytes into a file of another size, or nothing, is a failure.

**Rotation never deletes the newest dump and never follows a link.** Keep the last 10 and at most 100 MB, oldest first, ordered by modification time and then by name (the name carries the sequence number, so two dumps in one second keep their order). Only regular `.dmp` files directly in the directory are counted or deleted; a symbolic link is neither counted nor followed, so a link planted in the folder cannot make rotation delete something elsewhere. A delete that fails is counted and skipped.

**Each process has its own panic mode, as data, and the crate reports and does not act.** The nine processes and their modes are the spec's table (Ch. 12 §2.3): `sul.exe` respawns the supervised thread after validating state; `sul-ai` and `sul-ipc` are killed and relaunched clean; `sul-vision` is respawned with `--safe-mode`; `sul-music` and `sul-broadcast` are restarted by `sul.exe` (with the queue and position, with a toast); `sul-csi`, `sul-bci` and `sul-voicestudio` are restarted on demand. The handler returns what the mode says should happen next (`Handled`) and the caller does it: this crate exits nothing and spawns nothing. The count of repeats is per subsystem (the supervised thread's name) and per session; the third panic of the same subsystem is **degraded** (Mode E, Ch. 14 §2.11). A thread cannot grow the table by inventing names: at most 256 are counted separately and a name is cut to 64 characters.

**A failed dump never stops the recovery.** The ledger's recovery for `E_CRASH_DUMP_WRITE_FAILED` is "process continues / terminates per its panic mode". The event carries the code, the stage that failed (`create_dir`, `write`, `verify`) and the kind of I/O error, and nothing from the operating system's message, because that message often quotes a path and a path has the account name in it.

**Everything recorded is scrubbed first.** The thread name, the panic location and the message (cut to 1,024 characters) go through the share-safe rules before an event exists, so the crash log is already fit to share and the bundle can include it. The rules (module `sanitize`): Discord webhook URLs, credentials inside URLs, tokens (by shape, and by the word before them: `password`, `secret`, `token`, `apikey`, `authorization`, `bearer`, `cookie` and a few more), e-mail addresses, the account name in a `Users\` path and the account and machine names it is given (wherever they appear, whole words, any case), Steam IDs in all three forms, and IPv4 and IPv6 addresses (loopback and `0.0.0.0` stay). They are hand-written scanners, not regular expressions, run in one pass, idempotent, and tested on hostile input. They return a count per rule and never the removed text. The webhook rule delegates to `sul-core`'s `redact_text`, so there is one definition of a webhook URL.

**The hook is process-wide, installed once, and does not call the previous hook by default.** The standard hook prints the raw message to standard error, with whatever name it holds; the crash log has the redacted one. `chain_previous(true)` turns it back on for a developer's console. There is no re-entrancy guard on purpose: the standard library already aborts a panic inside a panic hook, so a guard could not catch one; the protection is that nothing the handler calls may panic (the sanitiser is tested on hostile input, locks are taken through `PoisonError::into_inner`, the thread-local is touched only through its fallible accessors). A `CrashSink` or `on_handled` callback that panics is a bug in that implementation, and the documentation says so. `supervised(f)` is the `catch_unwind` boundary: the hook has already recorded and dumped by the time it returns `Err`, and `Caught::handled` carries the verdict.

**The bundle: draft, preview, approval, and nothing ships before approval.**
- Text added to a draft is cleaned on the way in, with a count of what was removed per file and per rule. A file that is not valid UTF-8, or is over 16 MiB, or is declared a minidump or binary, is **opaque**: it cannot be cleaned.
- Opaque files are left out unless the owner lets them in, one by one. This differs from the spec's list (section 4, item c): a minidump holds the process's memory, no rule can read it, and "no PII" cannot be promised for it. Included, a file is marked unredacted in the preview and the manifest.
- The preview lists what would ship, what was removed from each file, what is left out and why, and a SHA-256 digest of the exact bytes (a domain tag, then each file's name length, name, content length and content, in name order, the manifest among them). `approve(digest)` returns an `ApprovedBundle` only if the draft still has that digest; add a file, include a dump or change anything and the old approval is stale. `ApprovedBundle` has private fields (a `compile_fail` doc test) so nothing but `approve` makes one, and whatever writes or sends a bundle takes only that type.
- Names are restricted (`A-Z a-z 0-9 . _ - /`, no empty, `.` or `..` part, 128 bytes at most, unique ignoring case, and nothing the rules would remove: a file named after the account is refused) so a name cannot climb out of an archive, collide on Windows or carry who you are. At most 512 entries and 256 MiB.

## 3. Spec mapping

| Spec | Where |
|---|---|
| Ch. 12 §2.3, `std::panic` hooks | `hook` |
| Ch. 12 §2.3, minidump with `MiniDumpWriteDump`, dumps at `%APPDATA%\SUL\crashes` | `dump` (`CrashDir::under_appdata`, the `DumpWriter` trait); the Win32 call is **not built** |
| Ch. 12 §2.3, rotation: last 10, 100 MB cap, oldest first | `rotation` (newest never deleted: section 4, item a) |
| Ch. 12 §2.3, panic mode per process | `process` |
| `E_CRASH_DUMP_WRITE_FAILED` ("process continues / terminates per its panic mode") | `code`, `handler`, `tests/panic_hook_dump_failure.rs` |
| Ch. 14 §2.11, Mode E "3× repeat → degraded" | `process::Supervisor`, `handler` (a `Degraded` event) |
| Ch. 12 §2.9, bundle: no PII, paths redacted, user-shareable | `sanitize`, `bundle` |
| Ch. 12 §2.9, `%APPDATA%\SUL\diagnostics\{timestamp}.zip` with zstd | **not built** (section 6) |
| Ch. 12 §2.9, Sentry upload opt-in, default off | **not built**; nothing uploads |
| `E_DIAG_BUNDLE_WRITE_FAILED` | `code` only; nothing emits it until the container is written |
| Guard "sul-crash must not import an HTTP client" | armed in `xtask` (`crate-boundaries`, now 4 of 29 rules armed); passes |
| Guard "sul-crash minidump path is confined to %APPDATA%/SUL/crashes (AST check)" | **met by the types and tests, not by an AST check**: `xtask` has no syntax analysis, so nothing scans the source for a path that bypasses `DumpPath`. A reviewer reading the crate sees there is none; a future caller of the Windows writer is bound by the trait. |
| Decision 0013, P6 | `sanitize`, `bundle` |

## 4. What the owner decided and what was left to Claude

Decided: D-156 question 4 and the three "go"s. P6 (share-safe bundles, the rule table, preview before sharing, nothing shipped until approved) is the owner's accepted proposal. Left to Claude under the standing direction of 2026-11-22, and **the owner may want to overrule any of these**:

- **(a) The newest dump is kept even if it alone is over the 100 MB cap.** The spec's wording would delete it; it is the dump just written, the one the owner is about to need. The result reports it (`newest_over_cap`).
- **(b) "3× repeat → degraded" means three panics of the same subsystem in one session, with no time window.** The spec does not say.
- **(c) Minidumps are not in the shareable bundle unless the owner lets one in.** The spec's base contents say "crash dumps (last 5)"; a dump cannot be cleaned. The bundle carries the redacted crash log instead.
- **(d) The sanitiser lives in `sul-crash`** and delegates only the webhook rule to `sul-core`, rather than extending `redact_text`. The rules are about diagnostics, and `sul-core` is not the place for them; if the owner wants one table, `redact_text` would call this one.
- **(e) The hook does not chain to the previous hook by default** (the standard one prints the unscrubbed message).
- **(f) The Windows adapter is a separate crate, `sul-crash-win`,** for the same reason as `sul-watchdog-win` (D-157, D-158): `MiniDumpWriteDump`, the unhandled-exception filter and the Windows event log need `unsafe`, and this crate keeps `forbid(unsafe_code)`.

## 5. Verification (Linux container, rustc 1.97, 2026-11-28)

- `cargo fmt --all --check` clean; `cargo check --workspace --locked` pass; `cargo clippy --workspace --exclude sul-tauri --locked --all-targets -- -D warnings` pass; `cargo test --workspace --exclude sul-tauri --locked` **993 passed, 0 failed** (927 before, plus 66 in `sul-crash`: 61 unit, 3 integration, 2 doc).
- `config-check`, `electron-audit` (285 files), `ac-regression`, `release-check --release R0`, `ipc-check` and `pipeline --release R0` all exit 0. In `ac-regression`: `unsafe-code` now lists eight crates and `sul-crash` is one; `crate-boundaries` ("sul-crash must not import an HTTP client") holds; `network-surfaces` finds no network crate in the 38 `sul-crash` pulls in.
- **Deliberate-bug checks: 82 of 82 caught.** 56 changes to the crash code (dump path, size and partial-file checks, rotation limits and order, the nine panic modes, the 3× rule, the scrubbing of each recorded field, the failure code, hook chaining and single install, the sink, and the bundle's approval, digest, name rules and limits) and 26 to the sanitiser (each rule switched off, each exception removed, each secret word removed). The first pass caught 73 of the 82. Seven of the nine misses were gaps in the tests: an empty dump accepted; the bundle digest leaving out the names, the name lengths or the content lengths; IPv6 group length; the `authorization` key; a placeholder being redacted again. They were closed with tests. Two were badly aimed changes (the pattern matched five and three places) and were re-aimed. One mutant of the sanitiser, taking `<` alone out of the URL scanner's stop set, changes nothing, because `>` also stops the scan; it was aimed at both and caught. The 82 are hand-picked, not exhaustive.
- The working tree was compared with a copy taken before the runs: the mutation scripts left no change behind.
- **Not run:** Miri and Kani (not installed); anything on Windows before CI (the symlink test is `cfg(unix)`; file times and sharing rules differ); `sul-tauri` and the UI checks (nothing they cover was touched); `cargo test -p sul-vault-core --features=failure-injection` from `CLAUDE.md` (the crate is R0 layer 4 and does not exist yet).
- **GitHub Windows CI:** **success, run 46191389073** (commit `a284271`; all four jobs: `core`, `ui`, `r0-substrate`, `tauri-shell`). Read from the `r0-substrate` job's log (fetched through the API, because `gh run view --log` refuses until the whole run is done): `sul-crash` ran **60 of its 61 unit tests** on Windows (the one not run is the `cfg(unix)` symlink test, so "a link is never followed" has still never run on Windows, gap 14), all **3 integration tests** (a real hook, real panics, real dump files) and both doc tests; clippy `-D warnings` and the xtask gates passed there, and `unsafe-code` printed eight crates including `sul-crash`. CI printed one more "unused workspace dependency" warning (`sul-crash`'s entry in `Cargo.toml`, kept for the crates that will use it; gap 7) and no error.

## 6. What this does not do, and the open points for the owner

1. **No real dump has ever been written.** The `DumpWriter` that calls `MiniDumpWriteDump` is `sul-crash-win`'s; it must create the file exclusively (`CREATE_NEW`), because the verify step does not defend against a link planted at a guessed name. Until it exists the handler has only run with stand-in writers.
2. **A stack overflow leaves nothing.** Rust does not run a panic hook for it; the unhandled-exception filter (also `sul-crash-win`) is what would. It is the most likely crash in a deeply recursive parser and it is not covered.
3. **`panic = "abort"` (the `release-small` profile).** The hook runs, so the panic is recorded and dumped, but nothing unwinds: `supervised` never returns `Err` and the parent restarts the process. Respawning a thread inside `sul.exe` needs `panic = "unwind"` in the profile that ships `sul.exe`; the owner's choice, not made here.
4. **The bundle has no container and no collector.** The zip with zstd needs the `zip` crate (not added), and the emitter of `E_DIAG_BUNDLE_WRITE_FAILED` goes with it; reading logs, the telemetry ring and the config into a draft is the caller's. Sentry upload is not built.
5. **What the rules cannot see.** A secret of an unusual shape with no word before it; a hex key with no label; a version number that looks like an address (`1.2.3.4` is removed as an IP, and a version quad with parts over 255 is not); a name that is not in the identity it was built from; anything inside a minidump. The crate documentation lists them.
6. **The ledger guard is not an AST check** (section 3). If the owner wants it as one, it needs syntax analysis in `xtask`, which does not exist yet (`ac-regression` says so).
7. **Not measured:** the cost of the sanitiser on a large log (it is linear, one pass, and a 16 MiB entry is the cap); Miri and Kani have not run on the crate.
