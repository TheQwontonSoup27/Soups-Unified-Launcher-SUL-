# Session log archive: index

The history that `docs/SESSION_STATE.md` and `CLAUDE.md` used to hold, moved word for word on 2026-12-13 so that no file a small-context model must read is large. Nothing was cut. Every file is about 7,500 characters or less. The front page is `docs/SESSION_STATE.md`; where an archive disagrees with it, with `CLAUDE.md` or with `docs/boot/`, those win.

How to use it: find the topic below, open that one file, read it, take notes, drop it. Read them in order only if the owner asks for the full history.

## What each series holds

- Series 01: Direction change of 2026-12-05 and the stage-by-stage history after it (owner answers D-168 to D-181), ending with the long "Last updated" chain (from `docs/SESSION_STATE.md`).
- Series 02: Owner decisions in force from 2026-11 on: merge, split, network rule, portable mode, push permission (from `docs/SESSION_STATE.md`).
- Series 03: Done: every milestone from the 2026-11-18 bootstrap to the R0 layer-3 cuts (from `docs/SESSION_STATE.md`).
- Series 04: Verification: commands and results run in the Linux container, milestone by milestone (from `docs/SESSION_STATE.md`).
- Series 05: Known gaps: what must not be claimed, numbered (from `docs/SESSION_STATE.md`).
- Series 06: Proposals waiting for the owner, older list (from `docs/SESSION_STATE.md`).
- Series 07: Older "Next" lists, superseded by the front page and `docs/boot/05-open-items-and-next.md` (from `docs/SESSION_STATE.md`).
- Series 08: The 2026-12-05 to 2026-12-12 direction section of `CLAUDE.md`, replaced there by a short form.
- Series 09: `HANDOFF.md` section 7 as written on 2026-12-12 (the setup note for a new model), replaced there by a pointer to `docs/boot/00-START-HERE.md`.

## Files (in reading order)

| File | Chars | Starts with | Ends with |
|---|---:|---|---|
| `01-direction-change-p1.md` | 6845 | DIRECTION CHANGE 2026-12-05 (partly reversed 2026-12-11, see above): read t... | The owner's answers of 2026-12-07 04:09 (D-172, decision 0023): the rig is ... |
| `01-direction-change-p2.md` | 3380 | The owner's message of 2026-12-08 17:17 (sent again 2026-12-09 01:14; D-173... | The owner's message of 2026-12-10 21:49 (D-179, decision 0028): red-team, p... |
| `01-direction-change-p3.md` | 6995 | Last updated: 2026-12-12 (late). Latest work: the new-model handoff (HANDOF... | Last updated: 2026-12-12 (late). Latest work: the new-model handoff (HANDOF... |
| `01-direction-change-p4.md` | 1914 | If the owner sends the 11 flat files again (CLAUDE.md, README-AND-BRIEF.md,... | In plain words: this is the hand-over log named in CLAUDE.md. The owner's s... |
| `02-owner-decisions-p1.md` | 6538 | Owner decisions in force | License is not settled in the repository. The new Cargo.toml declares MIT O... |
| `03-done-p1.md` | 6496 | Done | R0 layer 2 (2026-11-22): the xtask gates are real, each one says what it do... |
| `03-done-p2.md` | 6797 | workspace (edition 2024, MSRV 1.85, no io-uring; reports every problem, not... | R0 layer 3, cut 2 (2026-11-25, decision 0012, D-155): the quarantine seals ... |
| `03-done-p3.md` | 7072 | sul-quarantine gained seal (XChaCha20-Poly1305, aead::stream STREAM-BE32, 6... | Redundancy scan before committing (290 tracked and new files): no empty fil... |
| `03-done-p4.md` | 7034 | R0 layer 3, cut 3b (2026-11-27, decision 0015, D-158, D-159): live-code att... | R0 layer 3, cut 5 (2026-12-01, decision 0017, D-161): sul-compat, the compa... |
| `03-done-p5.md` | 7084 | What it does: reads a configuration as a toml::Table against a registry of ... | State found at the start of this run (2026-12-02): HEAD and the remote were... |
| `03-done-p6.md` | 5834 | Redundancy scan before committing (new files only): the crate (4 source fil... | Redundancy scan before committing (new files only): the crate (10 source fi... |
| `04-verification-p1.md` | 4914 | Verification (run in the Linux container, rustc 1.97) | Direction change, 2026-12-05 (documents only: decision 0020, D-164 to D-167... |
| `04-verification-p2.md` | 6942 | R0 layer 3 cut 7, sul-ipc, 2026-12-04, in the container before committing: ... | R0 layer 3 cut 5, sul-compat, 2026-12-01, on the working tree before commit... |
| `04-verification-p3.md` | 6461 | R0 layer 3 cut 4, sul-crash, 2026-11-28, on the working tree before committ... | Decision 0013 and the references update, 2026-11-25 evening, on the working... |
| `04-verification-p4.md` | 6343 | R0 layer 3 cut 2, 2026-11-25, on the working tree before committing: cargo ... | / UI: npm run ui:typecheck, npm test --workspace ui, npm run ui:build / pas... |
| `04-verification-p5.md` | 4768 | / Deliberate-bug checks on the layer 2 gates, one break at a time, each res... | / GitHub Windows CI, the split commit e9936da (run 44929229960) / all four ... |
| `05-known-gaps-p1.md` | 6997 | Known gaps (do not claim past these) | Closed 2026-11-22 (D-153): xtask/src/unsafe_code.rs checks it. Still open: ... |
| `05-known-gaps-p2.md` | 7058 | Closed 2026-11-25 (D-155, decision 0012): the quarantine seals each copy. W... | sul-compat has 50 items not built (D-161, decision 0017 section 6). Ch. 1 §... |
| `05-known-gaps-p3.md` | 7087 | No caller supplies a Context (D-161). Until the launcher, the game registry... | Soup Code has a design (Ch. 18, D-169) but no compiler, and its syntax is a... |
| `05-known-gaps-p4.md` | 2221 | The whole plan still says "Rust", "crate" and "cargo xtask" (284, 146 and 1... | Nothing in Ch. 18 has been compiled, run or benchmarked. The syntax sketch,... |
| `06-proposals-p1.md` | 2130 | Proposals waiting for the owner | Answered 2026-11-25 (D-156, decision 0013 section 9): Q1 three layers (P5 p... |
| `07-next-p1.md` | 6410 | Next | Owner answers: all three given 2026-11-22 and applied (D-150 to D-153), see... |
| `07-next-p2.md` | 2027 | R0 layer 3, continued (the substrate crates, in the order of CLAUDE.md). Cu... | Next command (superseded 2026-12-05: the Rust build is frozen, see item 0 a... |
| `08-claude-md-direction-p1.md` | 6429 | Direction since 2026-12-05 (read this first): SUL is written in Soup Code, ... | * Licence ledger (D-174; Ch. 18 section 18.16; decision 0024): every depend... |
| `08-claude-md-direction-p2.md` | 4079 | * Red-team, pentest and person-finding tools are out of the plan, by the ow... | * The rest of this file describes stage 0 and applies to the existing works... |
| `09-handoff-section-7-p1.md` | 6076 | ## 7. Setting up a new model (written 2026-12-12)  For a different... | ...t. If unsure, ask; do not guess a fact about the owner or the plan. |
| `09-handoff-section-7-p2.md` | 3426 | **Working with the owner.** He is new to coding: explain in plain w... | ... file, keep the README visitor notice, docs carry no web addresses. |

## Where a known gap is

Code comments and CI notes cite "known gap N" in the old log. Gap numbers by file: `05-known-gaps-p1` holds gaps 1 to 11; `05-known-gaps-p2` holds gaps 12 to 26; `05-known-gaps-p3` holds gaps 27 to 40; `05-known-gaps-p4` holds gaps 41 to 44.

## Adding to the log

New entries go on the front page (`docs/SESSION_STATE.md`), newest first and short. When the front page passes 8,000 characters, move its oldest block word for word into a new archive file here (keep each file under 7,500 characters), add a row to the table above, and leave a one-line pointer on the front page.
