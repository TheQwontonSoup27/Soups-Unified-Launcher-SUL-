# BATON: who holds the repository, and what is next

Overwrite this file at every stop (card 13a). Keep it under 2,000 characters.

- **Holder:** released (session 0005, Claude, 2026-12-28).
- **Last session:** 0005: the shared link list is sorted by function; search it with its `tools/find.py`. 0004: one link list for all the owner's projects (D-199): `docs/references.md` is a pointer; the list is `REFERENCES.md` in the shared handoff repository. Before it, 0003 (with the owner): designs D-188 to D-198 (notes 0031 to 0039), `crates/sul-clip`, cards T-001 to T-036.
- **State:** `main` is the only branch. Code: `sul-clip` only. Last full local run (0003): 1,347 passed, 0 failed (without `sul-tauri`). Windows CI green for D-198 (run 52017236580).
- **Next:** (0) read the Windows CI result of the 2026-12-28 push. (1) Ask the owner which incomplete feature to hash out next (matrix "Not investigated": Helldivers 2 mods, builds, game adapters; open items: notes 0037 to 0039). (2) Needs his PC or GitHub account: overlay, voice, Steam and Discord checks; release key; model speeds, readiness bar, mark trial; the private save repository, the community-list licence check, the lutcore measurement (0038 B-2); his OK for the kimi-k3-in-c tests (0039 K-2). (3) Cards T-001 to T-036 wait under "Next" (T-010 is replaced by T-023); only the owner moves one to Now.
- **Unverified:** the harness does not yet enforce the agent tiers (card 07). Assumed where the owner skipped: editor scope and storage order (note 0031 section 3). Helldivers 2 uses Easy Anti-Cheat (2026-10-20); whether it is kernel-level was not confirmed.
- **Gotchas:** to run the link check, clone the shared repository beside this one. A shallow clone needs `git fetch --unshallow origin` before a push (card 06). If `doc_caps` fails, its message says what to do. Edit `SUL-ARCHITECTURE.md` only in place (the chapter index uses line numbers).
