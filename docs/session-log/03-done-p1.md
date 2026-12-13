# SESSION LOG ARCHIVE 03: done, part 1 of 6

Moved word for word from docs/SESSION_STATE.md on 2026-12-13; nothing was cut. This is history: where it disagrees with docs/SESSION_STATE.md or docs/boot/, those win.

Previous: 02-owner-decisions-p1.md | Next: 03-done-p2.md | Index: README.md

---
## Done

**Bootstrap milestone (2026-11-18, commits `371fda2`, `6b4a9a0`):**

- Removed the superseded `PROJECT_SPEC.md`, `PROJECT_STATUS.md`, `ROADMAP.md` (still on the archive branch `archive/legacy-pre-ground-up-2026-11-09`, commit `131ca0c`); old `CLAUDE.md` kept as `docs/legacy/CLAUDE-v5.1.md`; pointers explained in `docs/legacy/README.md`.
- Placed the 11 uploaded files at their canonical paths: new `CLAUDE.md`, `README.md`, `SUL-BRIEF.md`, `SUL-ARCHITECTURE.md`, `SUL-LEDGER/{gates,baselines,failures,guards,releases}.md`, `SUL-DECISIONS.md`, `.cargo/config.toml`, and the crates `sul-ipc-types`, `sul-ring`, `sul-wire`, `sul-trust`, `sul-metrics`, `xtask`.
- Merged the workspace `Cargo.toml` (new members, dependencies and profiles; old members `sul-core`, `sul-net`, `src-tauri` kept; resolver 3 kept).
- Fixes to the supplied files: added the `cargo xtask` alias; ran rustfmt on the new crates; filled the empty Chapter Index of `SUL-ARCHITECTURE.md` (17 rows, Chapter 1 at line 26).
- Updated the places that named the removed docs and added the `r0-substrate` job to the Windows CI.

**Merge map and network rule (2026-11-19 to 2026-11-20):**

- `docs/decisions/0009-sul-core-merge-map.md`: every old `sul-core` module classified against the new spec, with eight conflicts or open points and the owner's answers recorded at the end.
- **Network rule swapped.** `xtask/src/network.rs` (14 unit tests) runs inside `cargo xtask ac-regression` and `pipeline`: for the Windows target it checks the normal dependency graph of every shipped package. A network crate (42 on the deny list, unchanged), tokio's `net` feature or a Windows networking feature fails the gate unless it enters through the declared package `sul-net`; Rust source outside `sul-net` may not name a networking API. Same results as the old script on today's graph (`sul-core` 31 crates, `sul-tauri` 218, 221 with all features). Two deliberate breaks (a `std::net` use in `sul-ring`, a `mio` dependency in `sul-trust`) were both caught, then restored.
- Removed: `.github/scripts/check-network-crates.mjs`, its `.d.mts` stub, `ui/tests/network-crates.test.ts` (14 tests, replaced one for one), and the CI step that ran them. `surface-failure.ps1` now also picks up the guards' `PROBLEM` lines.
- Made the placeholder gates say so in their own output: `release-check`, `pipeline`, `bench-telemetry`, `simulate-config` and `plan` no longer print text that claims work they do not do.
- Updated the pointers in `sul-net`, the capability matrix, `references.md` and the Security & Trust investigation (dated note, text kept).
- Trimmed `HANDOFF.md` (stale read order, the old "where things stand", and the first-message template went, the V5.1 directions list was condensed to one bullet pointing at decision 0006; owner and environment notes stayed; `main`'s commit was corrected to `cc29fcb`).
- **Redundancy scan of the repository (248 tracked files):** no junk, no empty files, one byte-identical pair (`src-tauri/icons/128x128@2x.png` and `ui/public/logo.png`: different consumers, kept). All 12 feature branches on GitHub have zero commits that `main` lacks (checked through the GitHub compare API); none was deleted.

**The `sul-core` split (2026-11-21, decision `0010`):**

- The old `sul-core` is now five layered crates: `sul-core` <- `sul-launcher` <- `sul-builds` <- `sul-mod` <- `sul-app`. `manifest` and `trust/*` stayed in `sul-core` until the owner decided where they go (they moved on 2026-11-23, see R0 layer 3 below). Every moved file went with `git mv`; tests moved with their modules.
- Coverage kept: `write_sites.rs` scans all five crates; CI job `core` lints and tests all five; the `steam` compile check targets `sul-launcher`; the UI no-network test looks at all five manifests (its assertion about `discord.rs` followed the file).
- New: a `test-support` feature on `sul-builds` for the shared test fixtures, a guard test that only dev-dependencies may switch it on (deliberate break: CAUGHT), `Default` for three public fixtures, and a UI check widened to every crate manifest (deliberate break with a network crate in `sul-mod`: CAUGHT).
- Found and fixed before committing, both invisible to a workspace test run: `sul-app` could not build its own tests alone (a missing dev-dependency feature), and `clippy -D warnings` failed on three fixtures that became public.
- Old-spec references in the moved crates and the shell were rewritten to new chapters, or flagged where the new spec has no counterpart (decision 0010, section 5). One user-visible sentence and the window's "Module N" labels were left on purpose (section 6).
- Docs: decision 0010 written; pointers updated in 0009, 0003, 0008, `HANDOFF.md`, `SETUP-WINDOWS.md`, the capability matrix, the audio-modding note and `references.md` (which still cited the removed `PROJECT_SPEC.md`). Decisions 0001 to 0007 are history and were left as written.

**Network list (2026-11-21, commit `45cb4a3`):** the Steam Web API and a Discord webhook are on the declared network-surface list in `SUL-LEDGER/releases.md` and in the guard's wording (D-149).

**R0 layer 1 (2026-11-21, commit `28596a3`): `sul-ipc-types`, `sul-ring`, `sul-wire` hardened.** Closes known gap 3: `rkyv` reads archived data in place, so a frame must sit on an aligned address. The ring now lays slots out as the spec says (Ch. 7 §2.3: 64-byte header, 64-byte-aligned payload) and `sul-wire` validates the frame where the ring put it; misaligned input is `WireError::Misaligned` and is never read. A full ring is `WouldBlock` and drops nothing; a corrupt slot is released and reported so one bad slot cannot wedge the ring. Golden bytes (`crates/sul-ipc-types/tests/golden.rs`, `tests/golden/ipc-v1.txt`) freeze every message variant, the enum discriminants, the 21 Tier 1-core ids and the ring constants. `#![forbid(unsafe_code)]` in all five substrate crates.

**R0 layer 2 (2026-11-22): the xtask gates are real, each one says what it does not check.** The scaffold's `main.rs` (about 140 lines, two checks) is now a thin dispatcher over eight modules in `xtask/src/` (about 3,600 lines, 79 unit tests, every guard a pure function over text tested with made-up input):

