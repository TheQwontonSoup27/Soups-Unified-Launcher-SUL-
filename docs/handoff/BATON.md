# BATON: who holds the repository, and what is next

Overwrite this file at every stop (card 13a). Keep it under 2,000 characters.

- **Holder:** none (released by Claude at the end of session 0001, 2026-12-13).
- **Last session:** 0001, Claude (cloud), documents only: the start-up cards for small-context models, the split log, `main` made the one branch (D-184, D-185), and this handoff protocol (D-186). Journal: `docs/handoff/sessions/0001-claude-2026-12-13.md`.
- **State:** branch `main`. The last test run: 1,261 passed, 0 failed (without `sul-tauri`). Read the newest Windows CI result before you rely on it (card 05).
- **Next:** nothing is queued. The owner picks the first task (card 05). Claude then writes it as a task card (card 13b) and the owner moves it to Now on `TASKS.md`. The owner answers questions 9 to 12 in card 05 first (defaults are in D-186).
- **Unverified:** no local-model session has happened yet. The harness does not yet enforce the agent tiers (card 07). Token sizes in the cards are guesses. Flint 1.1 and Inkling 2 Mini are unmeasured on the rig (card 11b).
- **Gotchas:** the 14 old remote branches still exist until the owner deletes them (D-185): ignore them, use `main` only. A shallow clone needs `git fetch --unshallow origin` before a push (card 06).
