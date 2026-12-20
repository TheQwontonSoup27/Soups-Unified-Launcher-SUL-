# BATON: who holds the repository, and what is next

Overwrite this file at every stop (card 13a). Keep it under 2,000 characters.

- **Holder:** Claude (cloud), session 0003, working with the owner now. Release at the end.
- **Last session:** 0002 (size-guard test, D-187). This session: everything checked and on `main`; designed with the owner: clipping (D-188, D-192, note 0031), overlay and OCR (D-190, 0032), voice (D-191, 0033), Steam stats and Discord posts (D-193, 0034), background tools (D-194, 0035); clip rules in `crates/sul-clip` (D-189). Journal: `docs/handoff/sessions/0003-claude-2026-12-14.md`.
- **State:** `main` is the only branch. Code: `sul-clip` only (no recording, voice, Steam stats, posting, updates or labels). Local checks: 1,347 passed, 0 failed (without `sul-tauri`). Windows CI of `2345a33` (D-194) green, all five jobs (run 50560044828; the first try hung in `tauri-shell` and was cancelled and re-run).
- **Next:** (1) ask the owner which incomplete feature to hash out next (matrix "Not investigated": Helldivers 2 mods and builds, game adapters, save transfer, historical builds; note 0035 section 5 lists what D-194 left). (2) Needs his PC or GitHub account: overlay, voice, Steam and Discord checks; the release signing key and tag protection (notes 0031 to 0035). (3) Cards T-001 to T-025 wait under "Next" (T-010 is replaced by T-023); only the owner moves one to Now. No local-model session has happened.
- **Unverified:** the harness does not yet enforce the agent tiers (card 07). Assumed where the owner skipped: editor scope and storage order (note 0031 section 3). Helldivers 2 now uses Easy Anti-Cheat (2026-10-20); whether it is kernel-level was not confirmed.
- **Gotchas:** a shallow clone needs `git fetch --unshallow origin` before a push (card 06). If `doc_caps` fails, its message says what to do (card 13a). Edit `SUL-ARCHITECTURE.md` only in place: keep its line count, because the chapter index uses line numbers.
