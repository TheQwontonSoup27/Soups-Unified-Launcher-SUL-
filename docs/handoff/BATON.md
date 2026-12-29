# BATON: who holds the repository, and what is next

Overwrite this file at every stop (card 13a). Keep it under 2,000 characters.

- **Holder:** Claude, session 0009 (deep research: speed and new features; measuring tools first).
- **Last session:** 0008: the shared link list read for SUL; first improvements built (D-203, note 0042).
- **State:** `main` is the only branch. Last full local run: 1,760 passed, 0 failed (app shell included); UI 602. Windows CI: all five jobs green for b503126 (run 52477012550, 3.5 minutes): the window opened, a second SUL showed the first one's window, 283 MB held while minimised.
- **Next:** `docs/BUILD-ORDER.md`. (1) Ask the owner how `tools/run-sul.ps1` went on his PC and fix what he found. (2) Step 2, his hours: read Steam's own files (`localconfig.vdf`) with `sul-stats`, keep a daily count, build the Playtime page with covers from Steam's own picture folder. First read one real file: ask for read-only access to Steam's `userdata` folder through the linked computer.
- **Waits for the owner:** the Claude Project (`docs/CLAUDE-PROJECT.md`; he is signed in and must click it himself); the six choices in note 0042, one at a time; the Helldivers 2 design talk (step 4); release key; the private save repository.
- **Unverified:** everything on his PC. Helldivers 2 uses Easy Anti-Cheat; whether it is kernel-level was not confirmed.
- **Gotchas:** to see the window in the cloud, install the packages named in `tools/cloud-window.sh`. For the link check, clone the shared repository beside this one. Windows-only code compiles only in the CI. A newer push stops an older run. Edit `SUL-ARCHITECTURE.md` only in place. Fetch before numbering a decision.
