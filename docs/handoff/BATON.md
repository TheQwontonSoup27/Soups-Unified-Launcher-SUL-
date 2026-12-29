# BATON: who holds the repository, and what is next

Overwrite this file at every stop (card 13a). Keep it under 2,000 characters.

- **Holder:** nobody. Claude, session 0009, has released it.
- **Last session:** 0009: deep research and measuring (D-205, note 0043), then the warm-up, the owner's pick from the new features (D-206).
- **State:** `main` is the only branch. Last full local run, in the cloud, 2026-12-29: 1,799 passed, 0 failed (app shell included); UI 613. Windows CI: all five jobs green for 8c5eeb8 (run 52497328930).
- **Next:** `docs/BUILD-ORDER.md`, step 2, the owner's hours: read Steam's own files (`localconfig.vdf`) with `sul-stats`, keep a daily count, build the Playtime page with covers from Steam's own picture folder. First read one real file: ask for read-only access to Steam's `userdata` folder on the owner's PC (a session can run there).
- **Waits for the owner:** choices H and I of note 0043 and the six of note 0042, one at a time; the Helldivers 2 design talk (step 4); release key; the private save repository.
- **Unverified on the owner's PC:** the warm-up with a real game, mods, managed builds, and Play right after Steam has closed (tested with stand-ins). Helldivers 2 uses Easy Anti-Cheat; whether it is kernel-level was not confirmed.
- **Gotchas:** on the owner's PC start SUL from the Claude app's Terminal panel (journal 0010). To see the window in the cloud, install the packages named in `tools/cloud-window.sh`. For the link check, clone the shared repository beside this one. Windows-only code of two crates can be checked from Linux (card 06). A newer push stops an older run. Edit `SUL-ARCHITECTURE.md` only in place. Fetch before numbering a decision.
