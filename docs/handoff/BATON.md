# BATON: who holds the repository, and what is next

Overwrite this file at every stop (card 13a). Keep it under 2,000 characters.

- **Holder:** Claude, sessions 0012 (in the cloud) and 0013 (on the owner's PC), taking turns. The project's main chat says who may push.
- **Done since:** warm-up list (D-208), Tauri 2.12 (D-209), the owner's hours (D-210), names (D-211), pictures (D-212), no white start (D-214), achievements (D-215, D-218), Play for games not from Steam (D-216), the year in games (D-217), games first in the library (D-219), the fast drive (D-220), new versions (D-221), why a game crashed (D-222), SUL's own hours (D-223), what Steam's store says about a game (D-224), kinds and categories (D-225).
- **State:** `main` is the only branch. Last full run, 2026-12-30 on the owner's PC: 2,093 passed, 0 failed; UI 839. Windows CI: look up the newest.
- **Next:** `docs/BUILD-ORDER.md`, step 2 is built except what needs Steam's web service. Now: names of other launchers, NSFW for a single game (session 0013); step 3, safe saves (session 0012).
- **Waits for the owner:** choices H and I of note 0043 and the six of note 0042, one at a time; the Helldivers 2 design talk (step 4); release key; the private save repository.
- **Unverified on the owner's PC:** the warm-up with a real game; the windows of Steam that SUL asks for (D-220, D-221); mods; managed builds; Play right after Steam has closed; SUL's hours of a real evening. Whether Helldivers 2's Easy Anti-Cheat is kernel-level was not confirmed.
- **Gotchas:** the owner tests with `tools/try-sul.py`; read its logs in `logs/` on the PC. On the owner's PC start SUL from the Claude app's Terminal panel (journal 0010); press its buttons from a script: journal 0011; look at SUL with made-up games: journal 0012. For the cloud window install the packages named in `tools/cloud-window.sh`. For the link check, clone the shared repository beside this one. A newer push stops an older run. Fetch before numbering a decision.
