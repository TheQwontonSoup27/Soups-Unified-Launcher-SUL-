# Build order: from today to the finished app

Since 2026-12-29 Claude programs SUL alone (D-202). This is the queue. Work on the first step that is not done, in small pieces that each leave SUL working. The order is Claude's proposal; the owner can move, add or stop anything. The full plan stays in `SUL-ARCHITECTURE.md`; the designs he agreed to are in the notes named below. **What to adopt at each step: note 0042, section 3, and note 0043, sections 3 and 4 (new features by rank, and what they change in the plan).**

**Three things that keep it honest**
- A step is done only when the owner can use it in the window, not when its rules pass tests.
- Every push starts SUL on a Windows machine and checks that the window opens (CI, "open the window"). `tools/cloud-window.sh` shows the window in the cloud.
- What needs his PC, an account, money or a choice is marked **Owner**. Never wait silently: do the next step meanwhile and say so.

| # | Step | What he can do afterwards | Already there | Still to build |
|---|---|---|---|---|
| 1 | **SUL opens on his PC** (done 2026-12-29, D-204) | Open SUL, scan, press Play on a Steam game | Window, scan, Steam start, `tools/run-sul.ps1` | Nothing |
| 2 | **Your time** (note 0034) | See hours per game, per month and a yearly recap | Steam's own files are read, the totals written down every day, shown on a page, on the cards and in the details (D-210), with names for games that are not installed (D-211). Pictures on the cards (D-212), as squares (D-230). Achievements (D-215). The yearly recap, and pictures beside the hours (D-217). Games that are not from Steam, counted by SUL itself (D-223). Extras the owner asked for: the "Warm up" button and list (D-206, D-208); folders of games to search (D-207), and new games found without a press (D-233); kinds, categories and favorites (D-225), NSFW for a single game (D-226), the other launchers by name (D-229). Beside them: Play for games that are not from Steam (D-216), which games are worth the fast drive (D-220), a mark on games that got a new version (D-221), a version history with the notes that its makers wrote on Steam (D-234), why a game crashed (D-222), in the details of a game what Steam's store says about it (D-224), how many can play it, looked up on the internet (D-227), and a picture that the owner picks (D-228), also from fan art (D-231) | Everything owned, and achievements of games never played on this PC: they need Steam's web service. **Owner:** looks at the page on the PC; makes the free key for SteamGridDB, and later the one for Steam |
| 3 | **Safe saves** (note 0037) | Get a save back after a bad patch | Rules: `sul-save` | The copier, the encrypted copy, the page. **Owner:** confirms each save folder |
| 4 | **Helldivers 2: mods and separate builds** | Switch mods on and off without touching the original | Deploy and undo work on made-up games | The game's adapter. **Owner:** design talk first (anti-cheat limits) |
| 5 | **Clips** (note 0031) | Press a key, keep the last minutes, trim, share | Rules: `sul-clip`, `sul-clip-fs`, `sul-post` | Screen and sound capture, the encoder, library, editor, Discord sending |
| 6 | **Overlay and screen reading** (note 0032) | See SUL over a game; clips start by themselves | Rules: `sul-overlay` | The overlay window, the text reader, templates for his games |
| 7 | **Security and updates** (notes 0035, 0036) | Trust that SUL is unchanged; updates arrive signed | `sul-watchdog`, `sul-quarantine`, rules in `sul-trust` | The vault, app lock, live watching, signed updates. **Owner:** makes the release key |
| 8 | **Game first** (note 0035) | Play without SUL costing frames | Rules: `sul-govern` | Measuring frame times and slowing SUL's own jobs |
| 9 | **Voice** (note 0033) | Talk to SUL | Rules: `sul-voice` | Wake word, speech to text, a voice, the voice lock |
| 10 | **J.A.R.V.I.S. and the coding AI** (notes 0030, 0036) | Ask, and it acts within his limits | Rules: `fit`, `model_file` | Running a model, the audit view, training. **Owner:** free compute accounts |
| 11 | **Version 0.1: an installer** | Install SUL like any program | Release gates R0 | The installer and the R0 gates in `SUL-LEDGER/gates.md` |

After 11: releases R1 to R4 as the release ladder says, then the Infinite Phase (Soup Code compiler, own operating system, own base model).

**Later, waiting for him:** the household-care feature and Wi-Fi sensing (paused by him); the ideas from lutcore and kimi-k3-in-c (notes 0038 and 0039); the plan rewrite, Stages 4 and 5 (D-180): each chapter is brought up to date when its step is built, so the plan follows the code.

**When a step is finished:** move what is left out of "Still to build", write one line in the log (`docs/SESSION_STATE.md`), and tell him in plain words what he can now do, with a picture.
