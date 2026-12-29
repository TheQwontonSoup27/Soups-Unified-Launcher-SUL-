# CLAUDE.md — SUL (Soup's Unified Launcher)

Read this file before writing or editing any code.

## Who builds, and what is next (D-202, 2026-12-29)

Claude programs SUL alone, to the finished app. **The queue is `docs/BUILD-ORDER.md`: work on its first unfinished step without asking whether to go on.** When a step starts, read its row in `docs/decisions/0042-reference-review-and-improvements.md` section 3. Flint, Inkling and Helium are paused. Where a line below or a card says "nothing is queued", "do nothing unasked", "each stage waits for the owner's go" or gives the coding to a local model, this section wins. Asking first still holds for money, accounts, keys, cutting or changing a feature he asked for, deleting his things, and everything in `docs/boot/02-owner-constraints.md`. Look at the window (`tools/cloud-window.sh`) before saying a screen works.

## Direction (short form; the 2026-12-05 text is in `docs/session-log/08-claude-md-direction-p1.md` and `p2`, word for word)

* **Now (D-182, D-183, decision 0030):** SUL is built in Rust (core), Tauri and React/TypeScript. The custom compiler, operating system and own base AI model wait in a separate "Infinite Phase". **Soup Code stays**, brought in by the three-version rule (D-173): per module A in Soup Code, B in the code the feature came from, C (if one exists) in a faster or better language; benchmark when the whole app is compiled and tested; the best wins (Rust, Soup Code or the alternate); a compatibility layer lets the others emulate the own compiler and shapes what it needs. The Rust freeze (D-166) is lifted. No compiler code is written (D-180: finish the plan rewrite, Stages 4 and 5, then the Stage 6 build plan, first). MSRV is 1.90 (Tauri 2.12 needs it). `cargo deny --workspace check` passes and runs in CI report-only. Nothing the owner did not ask for is built (the care and sensing features wait for him). The Windows CI of the fixes passed (run 49028245808).
* **Two AIs:** J.A.R.V.I.S. is the combat AI. The coding AI is separate (name not chosen; it writes the patches; the owner wants it to be our own, weak at first, trained with the sandbox as the judge). On 2026-12-12 the owner said a harnessed, abliterated local Flint takes over the work from Claude.
* **Rules from the owner:** adopt-or-own (D-168: no new code where existing code is better, write a compatibility layer, own code only where measurably better); one banner only where it does not hinder, and tell the owner each time; the language is Soup, files `.soup`, with a reader's legend (`SOUP-LEGEND.md`); free compute first, ask before spending; three-way trials (D-173, Ch. 18 section 18.15); the licence ledger (D-174, Ch. 18 section 18.16: class every dependency on entry; GPL and AGPL never in the shipped product without the owner's recorded licence; no-licence code never copied; "do not force open source"); ask before any paid or bulk Composio run.
* **Out of the plan, by the owner (D-179, decision 0028):** red-team, pentest, malware-sample and person-finding tools. Terms-of-service rule: if a link, source or feature would break a provider's terms, flag it, document it and do nothing with it. The sandbox and the agents are for SUL's own code only. D-181's defence-only replacement map is a proposal; gates A.150 and A.176 are rewritten around harmless markers at Stage 4. The plan inherited from the supplied spec holds an offensive module, `sul-security-toolkit` (release R3), with no code; it is declined and Stage 4 removes it from the chapters.
* **Stage 0 and the rewrite:** `SUL-ARCHITECTURE.md` Ch. 01 to 17, the Brief and the ledger still say "Rust", "crate" and "cargo xtask": that wording is stage 0, the executable specification, superseded chapter by chapter. Ch. 18 (Soup Code, with `SOUP-LEGEND.md`) and Ch. 19 (Soup Models) are written. The plan-rewrite stages are in `docs/decisions/0020-soup-code-and-soup-models.md` section 7. The Stage 3 proposals (`docs/investigations/improvement-proposals-2026-12-09.md`, 33 numbered, and `docs/investigations/stage3-part2-replans-and-defence-hive-2026-12-10.md`) wait for the owner's go; none is built except the `deny.toml` check. Obsolete rejected options stay declined; structural and licence refusals stay; the other rejected and parked ideas are re-planned compatibly (D-167). The rest of this file describes stage 0 and applies to the existing workspace.
* **Licence (D-172):** none for now, all rights reserved; the owner chooses one when there is a complete working application. Do not add a licence file, do not accept or open outside changes without the owner, and keep the `README.md` visitor notice.
* **Cadence:** each stage of the rewrite ends with a report and waits for the owner's "go". Explain technical choices in plain words (the owner is new to coding), make the technical calls under the standing direction (best for security, performance and speed), record them and flag them for the owner to overrule.
* **Small context (about 32,000 tokens, of which about 15,000 for the conversation):** start at `docs/boot/00-START-HERE.md` and read one card at a time; `docs/boot/CORE.md` is the short rule list to keep pinned. Read no file whole over 3,500 characters. Models hand work to each other through the repository: `docs/boot/13a-handoff-between-models.md` and `docs/handoff/BATON.md`. The log is `docs/SESSION_STATE.md` (front page) with history in `docs/session-log/`.

## Autonomous Execution & Bootstrap (For Claude)

* **Run all build, TOML, and verification commands yourself.** Never ask the user to run `cargo check`, `cargo test`, `cargo xtask`, or TOML/build checks manually.
* **Check the build**: run `cargo check --workspace` and `cargo xtask release-check --release R0` yourself and resolve any crate, lockfile or toolchain issue. **That confirms stage 0 only: the R0 Build Order below is frozen as Rust work (see Direction above), so do not proceed through it.**
* **Continuous state tracking (`docs/SESSION_STATE.md`)**: Update `docs/SESSION_STATE.md` at the end of each build milestone (recording completed layers, active gate status, and next command) so context transfers cleanly across sessions.

## Source of Truth & Scoped Reading Rules

1. `README.md` and `SUL-BRIEF.md` — repo map, identity, one-product rule, release ladder, invariants, hardware envelope.
2. **Chapter-Scoped Reading Rule (Mandatory)**: `SUL-ARCHITECTURE.md` combines `Ch. 01`–`Ch. 19` into one file (Ch. 18 is the Soup Code chapter, Ch. 19 the Soup Models chapter). **NEVER** load the entire `SUL-ARCHITECTURE.md` into context at once—use the **Chapter Index** at lines 1–26 to read **only** the exact line range for `Ch. 01 — Core Platform` and the specific subsystem chapter you are implementing.
3. **Ledger & Decisions Scoped Reading Rule (Mandatory)**: the ledger is `SUL-LEDGER/gates.md`, `baselines.md`, `failures.md`, `guards.md` and `releases.md`; the decisions are in `SUL-DECISIONS.md` (`D-001`–`D-215`, append-only). **NEVER** ingest any of them whole: find the entry with `grep -n` and read only that line range (commands in `docs/boot/08-how-to-read-big-files.md`).
4. **Links and licences:** read `LINKS.md` first (the links in use here). The full list is the shared one (`docs/references.md` says where): search it only for a new tool, library or licence check, never read it whole, and keep no copy of it here. A dependency you add or remove goes into or out of `LINKS.md`. Read a thing's current documentation before writing code with it.

## Non-Negotiable Invariants

* **One-product rule**: One binary (`sul.exe`), one config schema, one installer, one update channel. Features are gate-sequenced (`R0`–`R4`), never cut.
* **Zero Electron / Zero Node in `sul.exe`**: No `electron`, no `nodeIntegration`, no Node runtime in the main binary. Node-based sidecars (`HyperFrames`, `pptx_generate`, `camofox-browser`) run only in isolated containers (`D-139`).
* **Zero kernel-mode code**: Never ship, sign, or load kernel drivers.
* **Structural refusals**: Never bypass or weaken `refusal:voice_clone_attempt`, kernel-AC FG/hook refusals, or `sul-trust` / `sul-vault-core` / `sul-auth-app` boundaries.
* **Safety below the model (A.154)**: Destructive-action -> Thinking invariant and Verifier tool-call checks live in the Rust router/agent layer.
* **Standing rules carried from the old build's rule file** (commit `131ca0c`): preserve original game installations (managed build variants isolated, verified, recoverable); never delete ambiguously (ownership-aware, previewable, logged, reversible where practical); no secrets in source or plaintext logs, telemetry and uploads opt-in and minimal; never redistribute proprietary game files, copyrighted assets, unlicensed binaries or credentials; never bypass anti-cheat, access controls or provider restrictions; the host of a remote session can revoke input at once and remote input never becomes general desktop control; every capability is labelled Supported and tested, Partially supported, Experimental, Unsupported or Not investigated; never claim a test, build or result that did not happen.

## R0 Build Order (v0.1 "the launcher"): frozen as Rust work 2026-12-05 to 2026-12-11 (D-166); the freeze is lifted (D-182), nothing further is started without the owner's go

This is the dependency order the Soup Code build will follow; layers 1 to 3 (to `sul-ipc`) exist in Rust as stage 0, and nothing further is started in Rust. When building, verify each layer in strict dependency order before moving to the next:

1. `crates/sul-ipc-types` — single source of truth for `rkyv` IPC schemas, `sul-wire` ring layout, `Tier1Event`, `FailureMode`, and `ReleaseClass`.
2. `xtask` — `cargo xtask config-check`, `ac-regression`, `electron-audit`, `bench-telemetry`, `release-check`.
3. Substrate crates: `sul-ring`, `sul-wire`, `sul-metrics`, `sul-trust`, `sul-quarantine`, `sul-watchdog`, `sul-crash`, `sul-compat`, `sul-toggle`, `sul-core`, `sul-ipc`.
4. Auth & Vault: `sul-auth-app` (Win32 modal before WebView, A.114), `sul-vault-core`, `sul-face-auth`, `sul-voice-auth` (A.92).
5. Launcher & Overlay: `sul-unpack`, `steam-library-parsing`, `sul-overlay` (external DComp only).
6. AI & OCR (R0): `sul-ai-native` (Combat Full Instruct only, A.26 / A.63-Common / A.63-Instruct), `sul-ocr` (PP-OCRv5 INT8).

## Verification Commands (Run Autonomously)

* `cargo check --workspace`
* `cargo xtask config-check`
* `cargo xtask electron-audit`
* `cargo xtask ac-regression`
* `cargo xtask release-check --release R0`
* `cargo test -p sul-vault-core --features=failure-injection`
* `cargo deny --workspace check` (needs `cargo-deny`; exit 0 since D-183; the CI job `dependency-audit` runs it, report-only)
