# Card 04: where things stand (written 2026-12-13)

**The branch.** `main`, the one branch to use since 2026-12-13 (D-184, D-185). The last code commit is `1879c04` (the dependency fixes and decisions D-182 and D-183). Its Windows CI run, 49028245808, passed all five jobs: `r0-substrate`, `core`, `ui`, `tauri-shell` and `dependency-audit` (report-only). Three documents-only commits followed (`a2ae570`, `807fdf6`, `ad74909`: the handoff, the Flint note, the design notes); their CI runs also passed. Later documents-only commits (the cards, the 15,000-token limits, the cleanup of D-184) follow; check the latest CI result (card 05).

**What the dependency fixes did.** `cargo deny --workspace check` went from exit 7 to exit 0. 14 packages were updated, which cleared 8 of the 9 security advisories and the 4 yanked crates. The ninth (curve25519-dalek, RUSTSEC-2026-0620) is accepted with a written reason: it needs nightly Rust plus AVX-512, and SUL builds on stable for x86-64-v3. A check in `cargo xtask config-check` fails the build if AVX-512, `target-cpu=native` or the dalek backend flag ever appears. The licence MPL-2.0 is allowed for five named crates only (`cssparser`, `cssparser-macros`, `selectors`, `dtoa-short`, `option-ext`). The minimum Rust version went from 1.85 to 1.88 because the fixed `time` and `plist` versions need it. Six crates got `publish.workspace = true`. A report-only CI job `dependency-audit` runs `cargo deny`.

**Tests.** In the cloud container at `1879c04`, with `sul-tauri` excluded: 54 suites, 1,261 passed, 0 failed (1,256 before, plus 5 new tests for the build-flags guard). Format and clippy (`-D warnings`) were clean. The `xtask` gates `config-check`, `electron-audit`, `ac-regression`, `release-check --release R0`, `ipc-check` and `pipeline --release R0` passed.

**Built (stage 0, in Rust).** R0 layers 1 to 3: `sul-ipc-types`, the `xtask` gates, and the substrate crates down to `sul-ipc`; the launcher crates (`sul-launcher`, `sul-builds`, `sul-mod`, `sul-app`); `sul-core`; the `deny.toml` check. The UI and the Tauri shell run: SUL was opened on the owner's PC on 2026-12-29 and a Steam game was played from it (D-204). What was built since then: `docs/capability-matrix/README.md`.

**Design only (nothing built).** The SUL Guard agent, the sandbox, network posture checks, password health, CI self-testing beyond `cargo deny`, the agent tiers and audit view, the protection of text the AI reads, the household-care feature, the own coding AI loop, Soup Code's compiler (no compiler code is written), Soup Models.

**Not verified.** Anything on the owner's rig with a local model. The rest of this list is in the baton, under "Unverified".

**Documents added or changed on 2026-12-12 and 2026-12-13.** D-182 and D-183 in `SUL-DECISIONS.md`; decision note 0030; the public edition of the design notes (`docs/investigations/defensive-design-notes-2026-12-12.md`; the household-care design and the legal note are held privately by the owner); `HANDOFF.md` section 7; the log split into `docs/session-log/`; these cards; `CLAUDE.md` in short form with the 2026-12-05 text kept word for word in the archive.

**Older state.** Everything before 2026-12-11 (the Soup Code direction change, Stages 1 to 3, the cuts of R0 layer 3 with their CI run numbers) is in `docs/session-log/`: series 01 for direction, series 03 for what was done.

Full text: `docs/SESSION_STATE.md`; `docs/decisions/0030-...` section 2 (before and after table).
Next card: 05.
