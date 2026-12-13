# SESSION LOG ARCHIVE 04: verification, part 5 of 5

Moved word for word from docs/SESSION_STATE.md on 2026-12-13; nothing was cut. This is history: where it disagrees with docs/SESSION_STATE.md or docs/boot/, those win.

Previous: 04-verification-p4.md | Next: 05-known-gaps-p1.md | Index: README.md

---
| Deliberate-bug checks on the layer 2 gates, one break at a time, each restored with `git checkout`: 21 breaks | **20 CAUGHT, 1 first MISSED and explained.** Caught: `electron` added to `ui/package.json`; `nodeIntegration` in a UI source file; `withGlobalTauri` true; csp null; `shell:allow-execute` in a capability file; R1's version range not rising; an R0 prerequisite gate (A.26) losing its heading; MSRV 1.80; edition 2021; `io-uring` in the workspace manifest; `wasapi` added to `sul-net`; `std::net` in `sul-ring`; a network crate (`mio`) added to `sul-wire`; golden file edited by hand; golden file edited **with `SUL_UPDATE_GOLDEN=1` set in the environment** (the gate still failed and did not rewrite the file); a Tier 1 id removed from `releases.md`; a Tier 1 id renamed in `sul-ipc-types` (also caught by `ipc-check`, the golden file); two Tier 1 ids swapped in `releases.md`; the Tier 1 sentence renamed in `releases.md`. The MISSED one: `ReadProcessMemory` in a `sul-net` source comment. That was a bad test (the rule skips comments and no process-memory rule is armed for any crate that exists), but it exposed that the gate's OK line named process-memory access as held; fixed and tested (`coverage_summary`). The process-memory rule itself is covered by a unit test only, not by an end-to-end break, until one of its crates exists. |
| GitHub Windows CI, commit `6a3c0f2` (run 45030591619; layers 1 and 2 were pushed together, so this one run covers both) | **all four jobs success**: `r0-substrate` (fmt, clippy, tests, and the xtask gates including the new `ipc-check` and the Tier 1 comparison, on Windows), `core`, `ui`, `tauri-shell`. The runner uses the current `stable`, so this also clears gap 7 for this commit. |
| **Not run** | Miri (not installed here). The Windows runner's raw logs cannot be downloaded, so what each gate printed there was not read; only each job's success was. |

Re-run 2026-11-21 in a fresh session on the working tree, immediately before the split was committed (the earlier session had finished the split but never made the commit, so `git log` stopped at `ee7bbc4`): every row below reproduced exactly (clippy with `-D warnings` and with `--features steam`, each package's tests built alone, 637 + 56 Rust tests, 601 UI tests, `fmt` clean, all five xtask gates exit 0). A redundancy scan of the tree before committing found nothing new: no junk, no empty files or directories, nothing left in `crates/sul-core` that belongs to another crate, and the same single byte-identical image pair as before.

| Command | Result |
|---|---|
| `cargo check --workspace --locked` | pass |
| `cargo fmt --all --check` | clean |
| `cargo clippy --workspace --all-targets --locked -- -D warnings`, and `-p sul-launcher --features steam` | pass (after the three `Default` fixes) |
| `cargo test -p <pkg> --locked --no-run` for each of `sul-core`, `sul-launcher`, `sul-builds`, `sul-mod`, `sul-app`, `sul-tauri` | each builds its tests alone |
| `cargo test --workspace --exclude sul-tauri --locked` | 637 passed, 0 failed (636 before the split, plus the one new `test-support` guard; per-package table in decision 0010, section 4) |
| `cargo test -p sul-tauri --locked` | 56 passed, 0 failed |
| `cargo xtask config-check`, `electron-audit`, `ac-regression`, `release-check --release R0`, `pipeline --release R0` | all exit 0 (see gap 2) |
| UI: `npm run ui:typecheck`, `npm test --workspace ui`, `npm run ui:build` | pass; 601 of 601 tests (unchanged) |
| *Rows below are earlier commits, kept as history* | |
| GitHub Windows CI, commit `fdbd37c` (run 44696191567) | **`r0-substrate` failed**; `core`, `ui`, `tauri-shell` passed. Cause: `xtask/src/network.rs` did not compile on the runner's newer stable Rust ("trailing semicolon in macro used in expression position", `miette::bail!` as the last expression of a function and of a test closure). The container's rustc 1.97 does not report it (gap 7). |
| GitHub Windows CI, commit `abedb93` (run 44697710404, the fix) | **all four jobs success**: `r0-substrate` (fmt, clippy, tests, and the xtask gates including the network guard on Windows), `core`, `ui`, `tauri-shell`. First run of the guard on Windows. |
| GitHub Windows CI, the split commit `e9936da` (run 44929229960) | **all four jobs success**: `r0-substrate`, `core` (all five split crates lint and test on Windows), `ui`, `tauri-shell` (including the app binary carrying its manifest). The split is done. |

