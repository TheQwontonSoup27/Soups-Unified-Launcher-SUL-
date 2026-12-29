# BATON: who holds the repository, and what is next

Overwrite this file at every stop (card 13a). Keep it under 2,000 characters.

- **Holder:** Claude, session 0009 (research: speed and new features), which has commits waiting to be pushed.
- **Last session:** 0010: SUL's first run on the owner's PC, and the fixes for what it showed (D-204). Step 1 of the build order is done.
- **State:** `main` is the only branch. Last full local run, on the owner's PC: 1,777 passed, 0 failed (app shell included); UI 602. Windows CI: all five jobs green for d828bd7 (run 52491024540).
- **Next:** `docs/BUILD-ORDER.md`, step 2, the owner's hours: read Steam's own files (`localconfig.vdf`) with `sul-stats`, keep a daily count, build the Playtime page with covers from Steam's own picture folder. First read one real file: ask for read-only access to Steam's `userdata` folder on the owner's PC (a session can run there).
- **Waits for the owner:** the six choices in note 0042, one at a time; the Helldivers 2 design talk (step 4); release key; the private save repository.
- **Unverified on the owner's PC:** mods, managed builds, and Play right after Steam has closed (tested with stand-ins). Helldivers 2 uses Easy Anti-Cheat; whether it is kernel-level was not confirmed.
- **Gotchas:** on the owner's PC start SUL from the Claude app's Terminal panel (journal 0010). To see the window in the cloud, install the packages named in `tools/cloud-window.sh`. For the link check, clone the shared repository beside this one. Windows-only code compiles only on Windows. A newer push stops an older run. Edit `SUL-ARCHITECTURE.md` only in place. Fetch before numbering a decision.
