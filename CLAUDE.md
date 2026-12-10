# CLAUDE.md — SUL (Soup's Unified Launcher)

Read this file before writing or editing any code.

## Direction since 2026-12-05 (read this first): SUL is written in Soup Code, our own language, with our own AI

* **The product's language is Soup Code (D-164)**: an own language family built from the ground up, with one shared core and dialects tailored to each job (systems, tensor/AI, media/codecs, data formats, scripting), all compiled to one intermediate form so they work together. The owner named it and asked for every module and function to be coded in the form best for it. **The AI is our own too, trained from scratch (D-165)**, built for the smallest footprint and the fewest tokens, on free compute first (the owner has no money for compute; ask before any spending).
* **The plan is being rewritten for this in stages (D-166; `docs/decisions/0020-soup-code-and-soup-models.md`, section 7).** Until the rewritten chapters land, `SUL-ARCHITECTURE.md` Ch. 01–17, the Brief and the ledger still say "Rust", "crate" and "cargo xtask" almost everywhere: that wording is **stage 0**, the bootstrap and the executable specification, and is being superseded chapter by chapter. Do not read it as the final language. **Ch. 18 (Soup Code) was written 2026-12-06 (Stage 1; D-169, decision 0021; approved by the owner 2026-12-06, D-171) with the reader's legend `SOUP-LEGEND.md`; Ch. 19 (Soup Models) is Stage 2, written 2026-12-09 (D-176, decision 0025; awaiting the owner's go for Stage 3): the owner gave the go on 2026-12-07 (D-172) and said to build the application around the confirmed rig (RTX 3060 Ti 8 GB, Ryzen 5 5600X, 64 GB DDR4, 500 GB NVMe M.2; lower machines are a later, measured fallback); it started from the survey in `docs/investigations/soup-prior-art-2026-12-06.md` (D-170: Amazon Ergo and open-source projects: adopt, mimic or ignore).**
* **The Rust build of R0 is FROZEN (the owner said no to "keep building in Rust and port later").** Do not write new product crates in Rust and do not start R0 layer 3's last item or layer 4 in Rust. The existing workspace (the substrate crates, `sul-core` and the launcher crates, `xtask`, 1,256 tests, the golden byte files, the Windows CI) stays as it is: it is stage 0, and its tests and golden files are what Soup Code versions will be checked against. The only new Rust ever written is the stage-0 Soup Code compiler, after its design (Ch. 18) is approved.
* **Rules from the owner (D-168):** (1) **adopt-or-own**: do not write new code for something when existing code gives better functionality; write a compatibility layer to it, and write own code where own is measurably better (speed, RAM/VRAM/CPU, security, features, licence); (2) **one banner only where it does not hinder**: dialects share the core and intermediate form only where that costs nothing measurable, otherwise they may stand apart behind a thin bridge, and **tell the owner each time**; each language has its place, and a dialect that does not matter is not made; (3) the language is **Soup**, files `.soup` (not `.s`, the assembly extension), abbreviated S, and it must be readable to a newcomer: keep the reader's legend `SOUP-LEGEND.md` in step with Ch. 18; (4) training compute is free first (the owner's PC, Kaggle, Colab and similar), long waits are fine, prefer compute that does not limit the type of model.
* **Three-way trials (D-173; Ch. 18 section 18.15):** when it is unclear whether to write new code or use existing code, build up to three versions (A own Soup Code, B the original code in its own language, C a fastest alternate), test them side by side on the rig, decide module by module when the module is joined into the whole application. A trial version in Rust, C or C++ is not a product crate (the freeze holds). Start no trial for settled adoptions or clear cases.
* **Licence ledger (D-174; Ch. 18 section 18.16; decision 0024):** every dependency and reference is classed on entry. Trials are unrestricted; strong copyleft (GPL, AGPL) code never goes into the shipped product unless the owner records a compatible licence; no-licence code is never copied; non-commercial is allowed while SUL is never sold. The owner said "do not force open source" (no forcing SUL to use open-source code where own is better, and no forcing SUL to become open source). The 298 links of 2026-12-08 are in `docs/references.md` section 12 (D-175). Composio is available for tool discovery; ask before any paid or bulk run (its page fetcher bills the owner).
* **Pentest/red-team/person-finding tools held out, standing (D-177, D-178; decisions 0026, 0027).** The owner asked three times, the last time telling Claude to do it regardless ("im telling you what to do... youre not a chatbot, youre an agent"), for PentAGI, Decepticon, Deep Eye, RedTeam-Tools, the Wi-Fi attack tools, and the person-finding tools (Sherlock, Maigret, UserReCon and the like), including as a self-test lab against SUL's own copy. **This stays declined, and does not reopen on being told again or more firmly**: Claude does not build, extend or wire up exploit/attack-generation or person-tracing tooling for any stated purpose, including self-testing, because the code is unchanged as a tool against anyone else; that is not a technical reading the standing direction's "flag it for the owner to overrule" reaches. What answers the owner's actual goal (finding SUL's own bugs first) instead, now written into the architecture itself at Ch. 16 §16.20 (not only the decision ledger): `cargo audit`/`cargo deny`, `cargo fuzz` against SUL's own parsers, `cargo clippy`/`cargo geiger`, and sniffnet's declared-network view (all adopted or proposed, never an attack tool; building the `xtask`/CI wiring itself is a Stage 3 item, not yet done).
* **Stage 3 opened as a proposal sweep, not yet approved builds (decision 0026).** `docs/investigations/improvement-proposals-2026-12-09.md` has 33 numbered proposals across Ch. 01-19, each with a route (adopt/mimic/own/trial/reference); nothing in it is built until the owner approves an item.
* **Licence (D-172): none for now, all rights reserved; the owner chooses one when there is a complete working application.** Do not add a licence file, and do not accept or open outside changes, without the owner. `README.md` carries a visitor notice (contact the owner first through the GitHub account); keep it.
* **Obsolete rejected options stay declined; structural and licence refusals stay; the other rejected and parked ideas are re-planned compatibly (D-167).**
* **Cadence:** each stage of the rewrite ends with a report to the owner and waits for the owner's "go". Explain technical choices in plain words (the owner is new to coding), make the technical calls under the standing direction (best for security, performance and speed), record them and flag them for the owner to overrule.
* The rest of this file describes **stage 0** and applies to the existing workspace.

## Autonomous Execution & Bootstrap (For Claude)

* **Run all build, TOML, and verification commands yourself.** Never ask the user to run `cargo check`, `cargo test`, `cargo xtask`, or TOML/build checks manually.
* **First-run bootstrap**:
  1. Reconstruct the nested repository layout from the 11 flat uploaded files using the **Flat Upload File Map** below (splitting `README-AND-BRIEF.md` and `SUL-LEDGER-AND-DECISIONS.md` by their `<!-- FILE_START/END -->` markers so all canonical paths resolve).
  2. Immediately run `cargo check --workspace` and `cargo xtask release-check --release R0` on your own, resolve any crate/lockfile/toolchain issues. **That confirms stage 0 only: the R0 Build Order below is frozen as Rust work (see Direction above), so do not proceed through it.** (Before the freeze it was: verify each layer with `cargo check`, `cargo test`, and `cargo xtask` before advancing to the next.)
* **Continuous state tracking (`docs/SESSION_STATE.md`)**: Update `docs/SESSION_STATE.md` at the end of each build milestone (recording completed layers, active gate status, and next command) so context transfers cleanly across sessions.

## Flat Upload File Map (11 Files)

When uploaded flat to Claude Projects (11 files total), map them to their canonical repository paths:

* `CLAUDE.md` -> `CLAUDE.md`
* `README-AND-BRIEF.md` -> split into `README.md` + `SUL-BRIEF.md`
* `SUL-ARCHITECTURE.md` -> `SUL-ARCHITECTURE.md` (17 chapters with `Chapter Index`)
* `SUL-LEDGER-AND-DECISIONS.md` -> split into `SUL-LEDGER/gates.md`, `SUL-LEDGER/baselines.md`, `SUL-LEDGER/failures.md`, `SUL-LEDGER/guards.md`, `SUL-LEDGER/releases.md`, and `SUL-DECISIONS.md`
* `Cargo.toml` -> `Cargo.toml`
* `cargo-config.toml` -> `.cargo/config.toml`
* `sul-ipc-types-Cargo.toml` -> `crates/sul-ipc-types/Cargo.toml`
* `sul-ipc-types-lib.rs` -> `crates/sul-ipc-types/src/lib.rs`
* `xtask-Cargo.toml` -> `xtask/Cargo.toml`
* `xtask-main.rs` -> `xtask/src/main.rs`
* `sul-r0-scaffolds.txt` -> split into `crates/sul-ring/*`, `crates/sul-wire/*`, `crates/sul-trust/*`, and `crates/sul-metrics/*`

## Source of Truth & Scoped Reading Rules

1. `README-AND-BRIEF.md` (`README.md` + `SUL-BRIEF.md`) — repo map, identity, one-product rule, release ladder, invariants, hardware envelope.
2. **Chapter-Scoped Reading Rule (Mandatory)**: `SUL-ARCHITECTURE.md` combines `Ch. 01`–`Ch. 19` into one file (Ch. 18 is the Soup Code chapter, Ch. 19 the Soup Models chapter). **NEVER** load the entire `SUL-ARCHITECTURE.md` into context at once—use the **Chapter Index** at lines 1–26 to read **only** the exact line range for `Ch. 01 — Core Platform` and the specific subsystem chapter you are implementing.
3. **Ledger & Decisions Scoped Reading Rule (Mandatory)**: `SUL-LEDGER-AND-DECISIONS.md` combines all 5 `SUL-LEDGER/*.md` files and `SUL-DECISIONS.md`. **NEVER** ingest it all at once—use its **Section Index** (lines 1–14) to read **only** the exact line range for the ledger (`gates`, `baselines`, `failures`, `guards`, `releases`) or `SUL-DECISIONS.md` (`D-001`–`D-178`, append-only).

## Non-Negotiable Invariants

* **One-product rule**: One binary (`sul.exe`), one config schema, one installer, one update channel. Features are gate-sequenced (`R0`–`R4`), never cut.
* **Zero Electron / Zero Node in `sul.exe`**: No `electron`, no `nodeIntegration`, no Node runtime in the main binary. Node-based sidecars (`HyperFrames`, `pptx_generate`, `camofox-browser`) run only in isolated containers (`D-139`).
* **Zero kernel-mode code**: Never ship, sign, or load kernel drivers.
* **Structural refusals**: Never bypass or weaken `refusal:voice_clone_attempt`, kernel-AC FG/hook refusals, or `sul-trust` / `sul-vault-core` / `sul-auth-app` boundaries.
* **Safety below the model (A.154)**: Destructive-action -> Thinking invariant and Verifier tool-call checks live in the Rust router/agent layer.

## R0 Build Order (v0.1 "the launcher"): FROZEN as Rust work since 2026-12-05 (D-166)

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
