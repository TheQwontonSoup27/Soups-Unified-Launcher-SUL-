# BATON: who holds the repository, and what is next

Overwrite this file at every stop (card 13a). Keep it under 2,000 characters.

- **Holder:** Claude (cloud), session 0003, working with the owner now. Release at the end.
- **Last session:** 0002 (size-guard test, D-187). This session: everything checked and on `main`; clipping (D-188, note 0031), clip rules in `crates/sul-clip` (D-189), the in-game overlay and OCR control (D-190, note 0032) and voice (D-191, note 0033) designed with the owner. Journal: `docs/handoff/sessions/0003-claude-2026-12-14.md`.
- **State:** `main` is the only branch. Code: `sul-clip` only (no recording, no voice code). Local checks: 1,347 passed, 0 failed (without `sul-tauri`). Windows CI of `a9891b1` green on all five jobs (run 49711607802). Later commits are checked in the next CI run.
- **Next:** (1) ask the owner the five open clipping questions (note 0031 section 5). (2) Hash out the other incomplete features (about 23 matrix rows "Not investigated"). (3) Needs his PC: overlay and voice measurements (note 0032 and 0033, section 5). (4) Cards T-001 to T-007 wait under "Next" on the board; only the owner moves one to Now. No local-model session has happened.
- **Unverified:** the harness does not yet enforce the agent tiers (card 07). Assumed where the owner skipped: editor scope and storage order (note 0031 section 3). Helldivers 2 now uses Easy Anti-Cheat (2026-10-20); whether it is kernel-level was not confirmed.
- **Gotchas:** a shallow clone needs `git fetch --unshallow origin` before a push (card 06). If `doc_caps` fails, its message says what to do (card 13a). Edit `SUL-ARCHITECTURE.md` only in place: keep its line count, because the chapter index uses line numbers.
