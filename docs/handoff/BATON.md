# BATON: who holds the repository, and what is next

Overwrite this file at every stop (card 13a). Keep it under 2,000 characters.

- **Holder:** Claude (cloud), session 0003, working with the owner now. Release at the end.
- **Last session:** 0002 (size-guard test, D-187). This session so far: the owner asked for a full check that everything is planned and on `main` (it is; CI green on `af8e443`), for improvement ideas, and for incomplete features to be hashed out. Clipping was designed in three rounds of questions: D-188 and `docs/decisions/0031-clipping-engine-and-in-house-editor.md`. Journal: `docs/handoff/sessions/0003-claude-2026-12-14.md`.
- **State:** `main` is the only branch. Design only; no feature code written. Last test run: 1,276 passed, 0 failed (without `sul-tauri`).
- **Next:** (1) the owner answers the five open clipping questions (note 0031 section 5). (2) The other incomplete features are hashed out one at a time (about 17 rows "Not investigated" in `docs/capability-matrix/README.md`). (3) Claude's improvement ideas are put to the owner; only approved ones are applied. Nothing is queued for the local coders yet.
- **Unverified:** no local-model session has happened. The harness does not yet enforce the agent tiers (card 07). Two clipping choices were assumed because the owner skipped them (editor scope, storage order): see note 0031 section 3.
- **Gotchas:** a shallow clone needs `git fetch --unshallow origin` before a push (card 06). If `doc_caps` fails, its message says what to do (card 13a). Edit `SUL-ARCHITECTURE.md` only in place: keep its line count, because the chapter index uses line numbers.
