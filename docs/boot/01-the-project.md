# Card 01: the project in one page

**What SUL is.** Soup's Unified Launcher: one Windows program (`sul.exe`) that launches and manages games, mods and builds, with its own security, sandbox and AI parts. Built with Rust, Tauri 2 and React/TypeScript. The owner is GitHub user TheQwontonSoup27; the repository is public.

**Branch.** `main` is the one branch to use (D-184, D-185, 2026-12-13): it was moved up to the rebuild work. The 14 older branches were deleted by the owner on 2026-12-14 (D-187); every commit they held is in `main`'s history. Work and pushes go to `main`. Where a record names an old branch, read it as the commit listed in D-184; the old build's last commit is `131ca0c`.

**Direction now (D-182, D-183; decision note 0030).**
- Rust (core), Tauri and React/TypeScript are the live build. The Rust freeze of 2026-12-05 (D-166) is lifted.
- **Soup Code stays.** It is the owner's own language family. It comes in through the three-version rule (D-173): for each module, version A in Soup Code, B in the code the feature came from, C (if one exists) in a language that could run faster or better. When the whole app is compiled and tested, the versions are benchmarked and the best one wins, module by module. A compatibility layer lets B and C imitate what the own compiler will do, so the trials also show what the compiler needs.
- The custom compiler, the operating system and the own base AI model wait in a separate "Infinite Phase", after SUL works. No compiler code is written. The owner's order (D-180): finish the plan rewrite (Stages 4 and 5), then the Stage 6 build plan, before any compiler code.

**Two AIs.** J.A.R.V.I.S. is the combat AI (the former combat AI: OCR, many modules each with its own on/off switch, built from the ground up for performance). The coding AI is a separate AI with no name yet. It writes the patches. The owner wants it to be SUL's own, weak at first, trained with the sandbox as its judge (card 11).

**The code.** A Rust workspace: `sul-core`, `sul-trust`, `sul-watchdog`, `sul-quarantine`, `sul-ipc`, `sul-crash`, `sul-toggle`, `sul-compat`, `sul-ring`, `sul-wire`, `sul-metrics`, `sul-ipc-types`, `sul-clip` (clip rules only, no recording), eight more rule crates (D-202: `sul-clip-fs`, `sul-overlay`, `sul-voice`, `sul-post`, `sul-stats`, `sul-govern`, `sul-pack`, `sul-save`), `sul-launcher`, `sul-builds`, `sul-mod`, `sul-app`, `sul-net` (empty on purpose: the only place network code may live), `src-tauri` (the Tauri shell, crate `sul-tauri`), `xtask` (the check commands), and `ui/` (React 19, Vite). Releases go R0 to R4; R0 is "the launcher". R0 layers 1 to 3 exist (down to `sul-ipc`). Layer 3's last item and layer 4 (auth and vault) are not started.

**Rules that never change (CLAUDE.md, "Non-Negotiable Invariants").**
- One product: one binary, one config schema, one installer, one update channel. Features are gate-sequenced, never cut.
- No Electron and no Node in `sul.exe`. No kernel-mode code, ever.
- Structural refusals (voice-clone refusal, anti-cheat refusals, the `sul-trust`, `sul-vault-core` and `sul-auth-app` boundaries) are never bypassed or weakened.
- Safety lives below the model (A.154): the checks that stop destructive actions are in the code around the model, not in the model.
- Windows only. CI runs on `windows-latest` only.

**Licence.** None for now: all rights reserved (D-172). Do not add a licence file. Do not accept or open outside changes without the owner. Keep the visitor notice in `README.md`. SUL is never sold.

Full text: `CLAUDE.md` (short form of the direction) and `docs/session-log/08-claude-md-direction-p1.md` (the 2026-12-05 text, word for word); `SUL-BRIEF.md`; decision notes 0020 and 0030.
Next card: 02.
