# Session log archive: index

The history that `docs/SESSION_STATE.md` and `CLAUDE.md` used to hold, moved word for word on 2026-12-13 so that no file a small-context model must read is large. Nothing was cut. Every file is about 7,500 characters or less, and is read in windows of 3,500 characters or less, never whole (`docs/boot/08-how-to-read-big-files.md`). The front page is `docs/SESSION_STATE.md`; where an archive disagrees with it, with `CLAUDE.md` or with `docs/boot/`, those win.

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
- Series 10: the front page's "UPDATE 2026-12-11/12" block, moved here when the front page was cut to 5,000 characters.
- Series 11: front-page blocks (D-183 to D-188), moved 2026-12-16.
- Series 12: front-page blocks (D-189, D-190), moved 2026-12-17.
- Series 13: front-page blocks (D-191, D-192), moved 2026-12-19.
- Series 14: a front-page block (D-193), moved 2026-12-21.
- Series 15: a front-page block (D-194) and the end of the D-195 sentence, moved 2026-12-23.
- Series 16: the D-196 front-page sentence and the D-195 block, moved 2026-12-24.

## Files (in reading order)

| File | Chars | Starts with | Ends with |
|---|---:|---|---|
| `01-direction-change-p1.md` | 6845 | DIRECTION CHANGE 2026-12-05 (partly reversed... | The owner's answers of 2026-12-07 04:09 (D-1... |
| `01-direction-change-p2.md` | 3380 | The owner's message of 2026-12-08 17:17 (sen... | The owner's message of 2026-12-10 21:49 (D-1... |
| `01-direction-change-p3.md` | 6995 | Last updated: 2026-12-12 (late). Latest work... | Last updated: 2026-12-12 (late). Latest work... |
| `01-direction-change-p4.md` | 1914 | If the owner sends the 11 flat files again (... | In plain words: this is the hand-over log na... |
| `02-owner-decisions-p1.md` | 6538 | Owner decisions in force | License is not settled in the repository. Th... |
| `03-done-p1.md` | 6496 | Done | R0 layer 2 (2026-11-22): the xtask gates are... |
| `03-done-p2.md` | 6797 | workspace (edition 2024, MSRV 1.85, no io-ur... | R0 layer 3, cut 2 (2026-11-25, decision 0012... |
| `03-done-p3.md` | 7072 | sul-quarantine gained seal (XChaCha20-Poly13... | Redundancy scan before committing (290 track... |
| `03-done-p4.md` | 7034 | R0 layer 3, cut 3b (2026-11-27, decision 001... | R0 layer 3, cut 5 (2026-12-01, decision 0017... |
| `03-done-p5.md` | 7084 | What it does: reads a configuration as a tom... | State found at the start of this run (2026-1... |
| `03-done-p6.md` | 5834 | Redundancy scan before committing (new files... | Redundancy scan before committing (new files... |
| `04-verification-p1.md` | 4914 | Verification (run in the Linux container, ru... | Direction change, 2026-12-05 (documents only... |
| `04-verification-p2.md` | 6942 | R0 layer 3 cut 7, sul-ipc, 2026-12-04, in th... | R0 layer 3 cut 5, sul-compat, 2026-12-01, on... |
| `04-verification-p3.md` | 6461 | R0 layer 3 cut 4, sul-crash, 2026-11-28, on... | Decision 0013 and the references update, 202... |
| `04-verification-p4.md` | 6343 | R0 layer 3 cut 2, 2026-11-25, on the working... | / UI: npm run ui:typecheck, npm test --works... |
| `04-verification-p5.md` | 4768 | / Deliberate-bug checks on the layer 2 gates... | / GitHub Windows CI, the split commit e9936d... |
| `05-known-gaps-p1.md` | 6997 | Known gaps (do not claim past these) | Closed 2026-11-22 (D-153): xtask/src/unsafe_... |
| `05-known-gaps-p2.md` | 7058 | Closed 2026-11-25 (D-155, decision 0012): th... | sul-compat has 50 items not built (D-161, de... |
| `05-known-gaps-p3.md` | 7087 | No caller supplies a Context (D-161). Until... | Soup Code has a design (Ch. 18, D-169) but n... |
| `05-known-gaps-p4.md` | 2221 | The whole plan still says "Rust", "crate" an... | Nothing in Ch. 18 has been compiled, run or... |
| `06-proposals-p1.md` | 2130 | Proposals waiting for the owner | Answered 2026-11-25 (D-156, decision 0013 se... |
| `07-next-p1.md` | 6410 | Next | Owner answers: all three given 2026-11-22 an... |
| `07-next-p2.md` | 2027 | R0 layer 3, continued (the substrate crates,... | Next command (superseded 2026-12-05: the Rus... |
| `08-claude-md-direction-p1.md` | 6429 | Direction since 2026-12-05 (read this first)... | * Licence ledger (D-174; Ch. 18 section 18.1... |
| `08-claude-md-direction-p2.md` | 4079 | * Red-team, pentest and person-finding tools... | * The rest of this file describes stage 0 an... |
| `09-handoff-section-7-p1.md` | 6076 | ## 7. Setting up a new model (written 2026-1... | ...not guess a fact about the owner or the plan |
| `09-handoff-section-7-p2.md` | 3426 | **Working with the owner.** He is new to cod... | ...visitor notice, docs carry no web addresses |
| `10-update-2026-12-11-12.md` | 5848 | ## UPDATE 2026-12-11/12 (D-182, D-183, decis... | ...-START-HERE.md` first, one card at a time.** |
| `11-front-page-2026-12-13-14.md` | 952 | # Front page entries moved on 2026-12-16 (word... | ...the dependency fixes of D-183. |
| `12-front-page-2026-12-15-16.md` | 720 | # Front page entries moved on 2026-12-17 (word... | ...no recording yet). |
| `13-front-page-2026-12-16-17.md` | 577 | # Front page entries moved on 2026-12-19 (word... | ...(D-191, decision note 0033; design only). |
| `14-front-page-2026-12-17.md` | 422 | # Front page entries moved on 2026-12-21 (word... | ...T-013 to T-019 wait on the board). |
| `15-front-page-2026-12-19.md` | 1068 | # Front page entries moved on 2026-12-23 (word... | ...he source-code list, the invisible mark. |
| `16-front-page-2026-12-23.md` | 949 | # Front page entries moved on 2026-12-24 (wo... | ...cards T-026 to T-030 wait on the board). |

## Where a known gap is

Code comments and CI notes cite "known gap N" in the old log. Gap numbers by file: `05-known-gaps-p1` holds gaps 1 to 11; `05-known-gaps-p2` holds gaps 12 to 26; `05-known-gaps-p3` holds gaps 27 to 40; `05-known-gaps-p4` holds gaps 41 to 44.

## Adding to the log

New entries go on the front page (`docs/SESSION_STATE.md`), newest first and short. When the front page passes 5,000 characters, move its oldest block word for word into a new archive file here (keep each file under 7,500 characters), add a row to the table above, and leave a one-line pointer on the front page.
