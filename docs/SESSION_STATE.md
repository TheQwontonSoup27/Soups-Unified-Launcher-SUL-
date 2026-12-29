# SESSION STATE: check this first on every run

> The front page, kept short on purpose (5,000 characters at most): the model that reads it may have only about 15,000 tokens for the conversation. The history it used to hold is in `docs/session-log/`, word for word (index: `docs/session-log/README.md`). Start at `docs/boot/00-START-HERE.md`; the rules to keep pinned are in `docs/boot/CORE.md`.

Last updated: 2026-12-29 (session 0010). **Claude programs SUL alone; the queue is `docs/BUILD-ORDER.md` (D-202).** Step 1 is done: SUL ran on the owner's own PC, the owner played a Steam game from it, and what that run showed is fixed (D-204). Before it the whole reference list was read for SUL (D-203, note 0042): file checks run several at once, play time ends when the game closes, a second SUL shows the first one's window, SUL rests while minimised; the other finds wait at their build step. Next: step 2 (his hours). Before it: the task cards built as rules and the first open window (D-202). Before it: Helium's set and the recheck (D-200, D-201, notes 0040 and 0041), one shared link list (D-199), the kimi-k3-in-c ideas (D-198). Older entries (D-197 and D-196, word for word): `docs/session-log/17-front-page-2026-12-24.md`; (D-196 in full and D-195): `docs/session-log/16-front-page-2026-12-23.md`; (D-194): `docs/session-log/15-front-page-2026-12-19.md`; (D-193), word for word: `docs/session-log/14-front-page-2026-12-17.md`; (D-191, D-192): `docs/session-log/13-front-page-2026-12-16-17.md`; (D-189, D-190): `docs/session-log/12-front-page-2026-12-15-16.md`; older still (D-183 to D-188): `docs/session-log/11-front-page-2026-12-13-14.md`. The long chain of earlier "Last updated" entries is in `docs/session-log/01-direction-change-p3.md`.

Also 2026-12-28 (Claude Sonnet 5.6): added `LINKS.md` (read it first). The shared list is private, so CI skips the link check: run it on the PC.

## Where things stand (the full 2026-12-11/12 block is in `docs/session-log/10-update-2026-12-11-12.md`)

- **Branch:** `main` is the one branch to use (D-184, D-185, 2026-12-13): it was moved up to the rebuild work, and pushes go straight to `main`, never forced. The 14 older branches (names in D-184) were deleted by the owner on 2026-12-14 (D-187); every commit they held is in `main`. Local tests last run, on the owner's PC: 1,776 passed, 0 failed (all of the workspace, the app shell included); UI 602. Windows CI results: the baton.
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
