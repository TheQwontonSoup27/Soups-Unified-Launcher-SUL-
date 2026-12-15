# BATON: who holds the repository, and what is next

Overwrite this file at every stop (card 13a). Keep it under 2,000 characters.

- **Holder:** Claude (cloud), session 0003, working with the owner now. Release at the end.
- **Last session:** 0002 (size-guard test, D-187). This session: everything checked and on `main` (CI green on `786b299`); clipping designed (D-188, note 0031); round-4 answers recorded (D-189); first clip rules written and tested (`crates/sul-clip`); four task cards written. Journal: `docs/handoff/sessions/0003-claude-2026-12-14.md`.
- **State:** `main` is the only branch. Code: `sul-clip` (caps, permissions, tag, buffer cut, free space; no recording). Local checks: 1,347 passed, 0 failed (without `sul-tauri`); Windows CI of the new code is read in the next session or noted in the capability matrix.
- **Next:** (1) hash out the in-game overlay with the owner, then the other incomplete features (about 23 matrix rows "Not investigated"). (2) The five open clipping questions (note 0031 section 5). (3) Cards T-001 to T-004 wait under "Next" on the board; only the owner moves one to Now. No local-model session has happened.
- **Unverified:** the harness does not yet enforce the agent tiers (card 07). Two clipping choices were assumed because the owner skipped them (editor scope, storage order): note 0031 section 3. `sul-clip` has a local test run only; the capability matrix gets its row after Windows CI.
- **Gotchas:** a shallow clone needs `git fetch --unshallow origin` before a push (card 06). If `doc_caps` fails, its message says what to do (card 13a). Edit `SUL-ARCHITECTURE.md` only in place: keep its line count, because the chapter index uses line numbers.
