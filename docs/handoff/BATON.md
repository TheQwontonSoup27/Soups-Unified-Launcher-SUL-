# BATON: who holds the repository, and what is next

Overwrite this file at every stop (card 13a). Keep it under 2,000 characters.

- **Holder:** released (session 0006, Claude, 2026-12-29).
- **Last session:** 0006: Helium joins, with its skills and handoff in the shared repository (D-200); repository rechecked (D-201). 0005 and 0004: one shared link list (D-199); search it with its `tools/find.py`. 0003: designs D-188 to D-198, `crates/sul-clip`, cards T-001 to T-036.
- **State:** `main` is the only branch. Code: `sul-clip` only. Last full local run (0006): 1,348 passed, 0 failed (without `sul-tauri`). Windows CI: green for 0561952 (run 52438660269); read the result of the 2026-12-29 push.
- **Next:** (1) Look in the shared repository's `helium/returned/` for a packet. (2) Ask the owner which incomplete feature to hash out next (matrix "Not investigated": Helldivers 2 mods, builds, game adapters; open items: notes 0037 to 0041). (3) Needs his PC or GitHub account: overlay, voice, Steam and Discord checks; release key; model speeds; the private save repository; the lutcore measurement (0038 B-2); his OK for the kimi-k3-in-c tests (0039 K-2). (4) Cards T-001 to T-036 wait under "Next" (T-010 is replaced by T-023); only the owner moves one to Now.
- **Unverified:** the harness does not yet enforce the agent tiers (card 07). Assumed where the owner skipped: editor scope and storage order (note 0031 section 3). Helldivers 2 uses Easy Anti-Cheat; whether it is kernel-level was not confirmed.
- **Gotchas:** to run the link check, clone the shared repository beside this one. A shallow clone needs `git fetch --unshallow origin` before a push (card 06). If `doc_caps` fails, its message says what to do. Edit `SUL-ARCHITECTURE.md` only in place (the chapter index uses line numbers). Fetch before numbering a decision: another session may have used the number.
