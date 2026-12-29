# BATON: who holds the repository, and what is next

Overwrite this file at every stop (card 13a). Keep it under 2,000 characters.

- **Holder:** released (session 0007, Claude, 2026-12-29).
- **Last session:** 0007: Claude programs SUL alone (D-202). Build order written; cards T-001 to T-036 built as tested rules (eight new crates); SUL's window opened for the first time; a Windows check opens it on every push.
- **State:** `main` is the only branch. Last full local run: 1,743 passed, 0 failed (app shell included); UI 601. Windows CI: all five jobs green for e63f6bb (run 52466311605); there SUL opened its window, loaded its interface and closed cleanly.
- **Next:** `docs/BUILD-ORDER.md`. (1) Ask the owner how `tools/run-sul.ps1` went on his PC and fix what he found. (2) Step 2, his hours: read Steam's own files (`localconfig.vdf`) with `sul-stats`, keep a daily count, build the Playtime page. Ask him for one real file first, or read it through the linked computer with his yes: its shape was never checked against a real one.
- **Waits for the owner:** the Claude Project (`docs/CLAUDE-PROJECT.md`); the Helldivers 2 design talk (step 4); release key; the private save repository.
- **Unverified:** everything on his PC. Helldivers 2 uses Easy Anti-Cheat; whether it is kernel-level was not confirmed.
- **Gotchas:** to see the window in the cloud, install the packages named in `tools/cloud-window.sh`. For the link check, clone the shared repository beside this one. If `doc_caps` fails, its message says what to do. Edit `SUL-ARCHITECTURE.md` only in place. Fetch before numbering a decision.
