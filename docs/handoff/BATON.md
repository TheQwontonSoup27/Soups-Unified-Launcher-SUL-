# BATON: who holds the repository, and what is next

Overwrite this file at every stop (card 13a). Keep it under 2,000 characters.

- **Holder:** Claude (cloud), session 0003, working with the owner now. Release at the end.
- **Last session:** 0002 (size-guard test, D-187). This session: everything checked and on `main`; designed with the owner: clipping (D-188, D-192, note 0031), overlay and OCR (D-190, 0032), voice (D-191, 0033), Steam and Discord (D-193, 0034), background tools (D-194, 0035) and leftovers (D-195, 0036), save data (D-196, 0037), the lutcore backlog (D-197, 0038); clip rules in `crates/sul-clip` (D-189). Journal: `docs/handoff/sessions/0003-claude-2026-12-14.md`.
- **State:** `main` is the only branch. Code: `sul-clip` only. Local checks: 1,347 passed, 0 failed (without `sul-tauri`). Windows CI of `e5f0a74` (D-196) green, all five jobs (run 51570050517).
- **Next:** (1) ask the owner which incomplete feature to hash out next (matrix "Not investigated": Helldivers 2 mods and builds, game adapters, historical builds; open items: notes 0037 and 0038). (2) Needs his PC or GitHub account: overlay, voice, Steam and Discord checks; release key; model speeds, readiness bar, mark trial; the private save repository, the community-list licence check, the lutcore measurement (0038 B-2). (3) Cards T-001 to T-036 wait under "Next" (T-010 is replaced by T-023); only the owner moves one to Now. No local-model session has happened.
- **Unverified:** the harness does not yet enforce the agent tiers (card 07). Assumed where the owner skipped: editor scope and storage order (note 0031 section 3). Helldivers 2 uses Easy Anti-Cheat (2026-10-20); whether it is kernel-level was not confirmed.
- **Gotchas:** a shallow clone needs `git fetch --unshallow origin` before a push (card 06). If `doc_caps` fails, its message says what to do (card 13a). Edit `SUL-ARCHITECTURE.md` only in place: keep its line count (the chapter index uses line numbers).
