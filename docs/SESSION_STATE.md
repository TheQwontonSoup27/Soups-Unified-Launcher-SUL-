# SESSION STATE: check this first on every run

> The front page, kept short on purpose (5,000 characters at most): the model that reads it may have only about 15,000 tokens for the conversation. The history it used to hold is in `docs/session-log/`, word for word (index: `docs/session-log/README.md`). Start at `docs/boot/00-START-HERE.md`; the rules to keep pinned are in `docs/boot/CORE.md`.

Last updated: 2026-12-29 (session 0011). **Claude programs SUL alone; the queue is `docs/BUILD-ORDER.md` (D-202).** Latest work: folders of the owner's own (D-207): SUL searches them, the library has a button for each kind of games, and games marked 18+ stay hidden until their button is pressed. Before it: the warm-up, the owner's pick from the new features (D-206): a game on a hard disk has a "Warm up" button that reads it into free memory before it is played. Before it: deep research and measuring (D-205, note 0043): the games show a second sooner at the start, a sleeping drive no longer holds up the window, builds copy several files at a time between solid drives, and 25 new features wait in order. Before it: step 1 is done: SUL ran on the owner's own PC, the owner played a Steam game from it, and what that run showed is fixed (D-204). **Next: step 2 (the owner's hours).** Older entries (D-203 to D-198, word for word): `docs/session-log/18-front-page-2026-12-29.md`; (D-197 and D-196, word for word): `docs/session-log/17-front-page-2026-12-24.md`; (D-196 in full and D-195): `docs/session-log/16-front-page-2026-12-23.md`; (D-194): `docs/session-log/15-front-page-2026-12-19.md`; (D-193), word for word: `docs/session-log/14-front-page-2026-12-17.md`; (D-191, D-192): `docs/session-log/13-front-page-2026-12-16-17.md`; (D-189, D-190): `docs/session-log/12-front-page-2026-12-15-16.md`; older still (D-183 to D-188): `docs/session-log/11-front-page-2026-12-13-14.md`. The long chain of earlier "Last updated" entries is in `docs/session-log/01-direction-change-p3.md`.

Also 2026-12-28 (Claude Sonnet 5.6): added `LINKS.md` (read it first). The shared list is private, so CI skips the link check: run it on the PC.

## Where things stand (the full 2026-12-11/12 block is in `docs/session-log/10-update-2026-12-11-12.md`)

- **Branch:** `main` is the one branch to use (D-184, D-185, 2026-12-13): it was moved up to the rebuild work, and pushes go straight to `main`, never forced. The 14 older branches (names in D-184) were deleted by the owner on 2026-12-14 (D-187); every commit they held is in `main`. Local tests last run (2026-12-29, on the owner's PC): 1,857 passed, 0 failed (all of the workspace, the app shell included); UI 641. Windows CI results: the baton.
- **Direction (D-182, D-183, decision 0030):** Rust, Tauri and React/TypeScript are the live build. **Soup Code stays**, under the three-version rule (D-173). The own compiler, operating system and base AI wait in a separate "Infinite Phase". The Rust freeze is lifted; no compiler code is written; work follows the build order.
- **Owner's answers of 2026-12-12 (D-183):** D-179 stands (agents and the sandbox are for SUL only); no feature cut; the household-care feature and the Wi-Fi sensing wait for him; agents act on instruction, with tiers, an audit view and limits (design only); the coding AI is separate from J.A.R.V.I.S. Details: cards 02 and 07.
- **Privacy rule (public repository):** the household-care feature is recorded without any personal or health detail about the person it involves.
- **Open:** how Soup Code versions are tested before an own compiler exists; the coding AI's name; J.A.R.V.I.S.'s starting weights; when the CI audit becomes blocking; the jurisdiction of the legal note (unanswered); older items in `docs/session-log/05-known-gaps-p*` and `06-proposals-p1`.
- **Next:** `docs/BUILD-ORDER.md`. A new session: read `docs/handoff/BATON.md`, then the build order. (The older options (a) to (d) are in card 05.)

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
