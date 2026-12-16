# SESSION STATE: check this first on every run

> The front page, kept short on purpose (5,000 characters at most): the model that reads it may have only about 15,000 tokens for the conversation. The history it used to hold is in `docs/session-log/`, word for word (index: `docs/session-log/README.md`). Start at `docs/boot/00-START-HERE.md`; the rules to keep pinned are in `docs/boot/CORE.md`.

Last updated: 2026-12-16 (session 0003). Latest work: the last open clipping questions were answered (D-192, note 0031 section 7) and task cards T-008 to T-012 were written for the voice and match rules. Before it: voice was designed with the owner after research on wake words, translation models and Discord's speaking signal (D-191, decision note 0033; design only). Before it: the in-game overlay and J.A.R.V.I.S.'s OCR control were designed with the owner after research on fullscreen limits (D-190, decision note 0032; design only; task cards T-001 to T-012 wait on the board). Before it: the owner's round-4 answers are recorded (D-189, note 0031 section 6) and the first clip rules are written and tested in the new crate `sul-clip` (caps, J.A.R.V.I.S. permissions, the "made by" tag, the buffer cut, free space; no recording yet). Older entries (D-183 to D-188), word for word: `docs/session-log/11-front-page-2026-12-13-14.md`. The long chain of earlier "Last updated" entries is in `docs/session-log/01-direction-change-p3.md`.

## Where things stand (the full 2026-12-11/12 block is in `docs/session-log/10-update-2026-12-11-12.md`)

- **Branch:** `main` is the one branch to use (D-184, D-185, 2026-12-13): it was moved up to the rebuild work, and pushes go straight to `main`, never forced. The 14 older branches (names in D-184) were deleted by the owner on 2026-12-14 (D-187); every commit they held is in `main`. The last code commit is `1879c04`: Windows CI run 49028245808 passed all five jobs. The documents-only commits after it also passed CI. Local tests last run: 1,261 passed, 0 failed (without `sul-tauri`). Nothing was run on Windows except through CI.
- **Direction (D-182, D-183, decision 0030):** Rust, Tauri and React/TypeScript are the live build. **Soup Code stays**, under the three-version rule (D-173). The own compiler, operating system and base AI wait in a separate "Infinite Phase". The Rust freeze is lifted; no compiler code is written; nothing new starts without the owner's go.
- **Owner's answers of 2026-12-12 (D-183):** D-179 stands (agents and the sandbox are for SUL only); no feature cut; the household-care feature and the Wi-Fi sensing wait for him; agents act on instruction, with tiers, an audit view and limits (design only); the coding AI is separate from J.A.R.V.I.S. Details: cards 02 and 07.
- **Privacy rule (public repository):** the household-care feature is recorded without any personal or health detail about the person it involves.
- **Open:** how Soup Code versions are tested before an own compiler exists; the coding AI's name; J.A.R.V.I.S.'s starting weights; when the CI audit becomes blocking; the jurisdiction of the legal note (unanswered); older items in `docs/session-log/05-known-gaps-p*` and `06-proposals-p1`.
- **Next:** nothing is queued. Ask which to take up, never choose: (a) Stages 4 and 5 and the Stage 6 build plan of the rewrite; (b) the next R0 layer in Rust; (c) the defensive designs in `docs/investigations/defensive-design-notes-2026-12-12.md`; (d) the sandbox-as-judge loop for the own coding AI. The owner said (2026-12-12 23:56) that a harnessed, abliterated local Flint takes over from the Claude that wrote this entry. **A new model: read `docs/handoff/BATON.md` (who holds the repo, what is next), then `docs/boot/00-START-HERE.md`, one card at a time.**

## Where the rest of the old log went (word for word; nothing was cut)

| Old section | Now in |
|---|---|
| Direction change of 2026-12-05 and the stage history | `docs/session-log/01-direction-change-p1` to `p4` |
| Owner decisions in force (old rules) | `02-owner-decisions-p1` (current rules: `docs/boot/02-owner-constraints.md`) |
| Done | `03-done-p1` to `p6` |
| Verification | `04-verification-p1` to `p5` |
| Known gaps | `05-known-gaps-p1` to `p4` (the index says which file holds gap N) |
| Proposals waiting for the owner | `06-proposals-p1` |
| Older Next lists | `07-next-p1`, `p2` (current Next: above and card 05) |
| `CLAUDE.md` direction section of 2026-12-05 | `08-claude-md-direction-p1`, `p2` |
| `HANDOFF.md` section 7 as first written | `09-handoff-section-7-p1`, `p2` |
| The "UPDATE 2026-12-11/12" block of this page | `10-update-2026-12-11-12` |

How to add to this log: see the last section of `docs/session-log/README.md`.
