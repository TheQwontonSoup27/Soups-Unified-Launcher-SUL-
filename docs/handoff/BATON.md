# BATON: who holds the repository, and what is next

Overwrite this file at every stop (card 13a). Keep it under 2,000 characters.

- **Holder:** none (released by Claude at the end of session 0002, 2026-12-14).
- **Last session:** 0002, Claude (cloud): the size-guard test `crates/sul-core/tests/doc_caps.rs` and the branch notes brought up to date (D-187). Journal: `docs/handoff/sessions/0002-claude-2026-12-14.md`. Session 0001 built the cards and this protocol (D-184 to D-186).
- **State:** `main` is the only branch (the owner deleted the old ones). Last test run: 1,276 passed, 0 failed (without `sul-tauri`). Read the newest Windows CI result before you rely on it (card 05).
- **Next:** nothing is queued. The owner picks the first task (card 05). Claude then writes it as a task card (card 13b) and the owner moves it to Now on `TASKS.md`. The owner answers questions 9 to 12 in card 05 first (defaults are in D-186).
- **Unverified:** no local-model session has happened yet. The harness does not yet enforce the agent tiers (card 07). Token sizes in the cards are guesses (the test counts characters). Flint 1.1 and Inkling 2 Mini are unmeasured on the rig (card 11b). The test commit is Claude's own and marked `Review: needed`; a later reviewer should read it.
- **Gotchas:** a shallow clone needs `git fetch --unshallow origin` before a push (card 06). If `doc_caps` fails, its message names the file and what to do (card 13a).
