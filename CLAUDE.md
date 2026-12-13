# CLAUDE.md — SUL (Soup's Unified Launcher)

Read this file before writing or editing any code.

## Direction since 2026-12-05 (read this first): SUL is written in Soup Code, our own language, with our own AI

* **UPDATE 2026-12-11/12 (D-182, D-183, decision 0030): read this before the bullets below, which are the record of 2026-12-05 and are changed in part.** The owner's "car versus engine" addendum: **SUL is built now in Rust (core), Tauri and React/TypeScript; a custom compiler, operating system and own base AI model wait in a separate "Infinite Phase"** after SUL is operational. **Soup Code stays**: the three-version rule (D-173) is the way it comes in, per module: A in Soup Code, B in the code the feature came from, C (if one exists) in a language that could run faster or better; benchmarks run when the whole application is compiled and tested; the winner can be Rust, Soup Code or the alternate; a compatibility layer lets the other versions emulate what the own compiler will do and shapes what the compiler needs. **The Rust freeze (D-166) is lifted** (the bullet on it below is history); no compiler code is written yet (D-180's order holds). **J.A.R.V.I.S. is the combat AI; the coding AI is a separate AI** (name not chosen; it writes the patches; the owner wants it to be our own, weak at first, trained with the sandbox as the judge). **MSRV is 1.88** (was 1.85; D-183). `cargo deny --workspace check` now passes (D-183); `cargo xtask config-check` also guards the build flags that keep its one accepted advisory true. Nothing the owner did not ask for is built: the care and sensing features wait for the owner (D-183). **The Windows CI of the fixes passed (run 49028245808). A new model taking over: read `HANDOFF.md` section 7 after the log.**
* **The product's language is Soup Code (D-164)**: an own language family built from the ground up, with one shared core and dialects tailored to each job (systems, tensor/AI, media/codecs, data formats, scripting), all compiled to one intermediate form so they work together. The owner named it and asked for every module and function to be coded in the form best for it. **The AI is our own too, trained from scratch (D-165)**, built for the smallest footprint and the fewest tokens, on free compute first (the owner has no money for compute; ask before any spending).
* **The plan is being rewritten for this in stages (D-166; `docs/decisions/0020-soup-code-and-soup-models.md`, section 7).** Until the rewritten chapters land, `SUL-ARCHITECTURE.md` Ch. 01–17, the Brief and the ledger still say "Rust", "crate" and "cargo xtask" almost everywhere: that wording is **stage 0**, the bootstrap and the executable specification, and is being superseded chapter by chapter. Do not read it as the final language. **Ch. 18 (Soup Code) was written 2026-12-06 (Stage 1; D-169, decision 0021; approved by the owner 2026-12-06, D-171) with the reader's legend `SOUP-LEGEND.md`; Ch. 19 (Soup Models) is Stage 2, written 2026-12-09 (D-176, decision 0025; awaiting the owner's go for Stage 3): the owner gave the go on 2026-12-07 (D-172) and said to build the application around the confirmed rig (RTX 3060 Ti 8 GB, Ryzen 5 5600X, 64 GB DDR4, 500 GB NVMe M.2; lower machines are a later, measured fallback); it started from the survey in `docs/investigations/soup-prior-art-2026-12-06.md` (D-170: Amazon Ergo and open-source projects: adopt, mimic or ignore).**
* **[LIFTED 2026-12-11 by D-182; kept as the record] The Rust build of R0 is FROZEN (the owner said no to "keep building in Rust and port later").** Do not write new product crates in Rust and do not start R0 layer 3's last item or layer 4 in Rust. The existing workspace (the substrate crates, `sul-core` and the launcher crates, `xtask`, 1,256 tests, the golden byte files, the Windows CI) stays as it is: it is stage 0, and its tests and golden files are what Soup Code versions will be checked against. The only new Rust ever written is the stage-0 Soup Code compiler, after its design (Ch. 18) is approved.
* **Rules from the owner (D-168):** (1) **adopt-or-own**: do not write new code for something when existing code gives better functionality; write a compatibility layer to it, and write own code where own is measurably better (speed, RAM/VRAM/CPU, security, features, licence); (2) **one banner only where it does not hinder**: dialects share the core and intermediate form only where that costs nothing measurable, otherwise they may stand apart behind a thin bridge, and **tell the owner each time**; each language has its place, and a dialect that does not matter is not made; (3) the language is **Soup**, files `.soup` (not `.s`, the assembly extension), abbreviated S, and it must be readable to a newcomer: keep the reader's legend `SOUP-LEGEND.md` in step with Ch. 18; (4) training compute is free first (the owner's PC, Kaggle, Colab and similar), long waits are fine, prefer compute that does not limit the type of model.
* **Three-way trials (D-173; Ch. 18 section 18.15):** when it is unclear whether to write new code or use existing code, build up to three versions (A own Soup Code, B the original code in its own language, C a fastest alternate), test them side by side on the rig, decide module by module when the module is joined into the whole application. A trial version in Rust, C or C++ is not a product crate (the freeze holds). Start no trial for settled adoptions or clear cases.
* **Licence ledger (D-174; Ch. 18 section 18.16; decision 0024):** every dependency and reference is classed on entry. Trials are unrestricted; strong copyleft (GPL, AGPL) code never goes into the shipped product unless the owner records a compatible licence; no-licence code is never copied; non-commercial is allowed while SUL is never sold. The owner said "do not force open source" (no forcing SUL to use open-source code where own is better, and no forcing SUL to become open source). The 298 links of 2026-12-08 are in `docs/references.md` section 12 (D-175). Composio is available for tool discovery; ask before any paid or bulk run (its page fetcher bills the owner).
* **Red-team, pentest and person-finding tools are out of the plan, by the owner's own choice (D-179, decision 0028, 2026-12-10; it supersedes D-177 and D-178).** The owner dropped that whole class entirely (exploit code, malware samples, anything built to test against malicious programs, and the earlier-requested tools: PentAGI, Decepticon, Deep Eye, RedTeam-Tools, the Wi-Fi attack tools, Sherlock, Maigret, UserReCon and the like). Nothing is built, wired or adapted from them; their links stay in `docs/references.md` section 12 as declined. **Terms-of-service rule (standing, from the owner):** if a link, source or feature would break a provider's terms, or turns out to need that kind of content, Claude flags it, documents the link and does nothing with it. What stays, as a proposal only: Ch. 16 §16.20 (`cargo audit`/`cargo deny`, `cargo fuzz` on SUL's own parsers, `cargo clippy`/`cargo geiger`, sniffnet's declared-network view). It checks SUL's own code and has no attack code in it; the owner chose to keep it, and everything with no attack code (D-180), and made it his first Stage 3 pick. `deny.toml` is in the repository root; its first real run on SUL's own tree failed (9 advisories, 4 yanked crates, 5 MPL-2.0 crates, 5 wildcard errors: decision 0029 section 4); **since 2026-12-12 it passes (D-183, decision 0030 section 2) and runs in CI as a report-only job**; the fuzz and network-view parts are not built. **Flag (D-180 item 5): the plan inherited from the supplied spec holds an offensive module, `sul-security-toolkit` (release R3: Shannon pentester, hashcat, nuclei, mitmproxy, WiFi audit, the `pentest_app` tool). No code exists. It is declined under D-179; nothing is built from it, and Stage 4 removes it from the chapters.** The owner also asked for a defensive hive log of breach types, programs and responses (proposal 34, the Defence Ledger). **D-181 (2026-12-11): he accepts dropping features if effectiveness is kept and security improves; the defence-only replacement map is `docs/investigations/security-without-offence-replacement-map-2026-12-11.md` (a proposal, five questions open). Gates A.150 and A.176 use malware samples as test data and need rewriting around harmless markers at Stage 4.**
* **Stage 3 is written and waits for the owner's report-and-go (decisions 0026, 0029).** `docs/investigations/improvement-proposals-2026-12-09.md` has 33 numbered proposals; `docs/investigations/stage3-part2-replans-and-defence-hive-2026-12-10.md` re-plans the parked D-035, D-031, D-033 and D-024, designs proposal 34, and lists the open points. **Order set by the owner (D-180): finish the plan rewrite (Stages 4 and 5, then the Stage 6 build plan) before any compiler code.** Nothing in the proposals is built except the `deny.toml` check above.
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
3. **Ledger & Decisions Scoped Reading Rule (Mandatory)**: `SUL-LEDGER-AND-DECISIONS.md` combines all 5 `SUL-LEDGER/*.md` files and `SUL-DECISIONS.md`. **NEVER** ingest it all at once—use its **Section Index** (lines 1–14) to read **only** the exact line range for the ledger (`gates`, `baselines`, `failures`, `guards`, `releases`) or `SUL-DECISIONS.md` (`D-001`–`D-183`, append-only).

## Non-Negotiable Invariants

* **One-product rule**: One binary (`sul.exe`), one config schema, one installer, one update channel. Features are gate-sequenced (`R0`–`R4`), never cut.
* **Zero Electron / Zero Node in `sul.exe`**: No `electron`, no `nodeIntegration`, no Node runtime in the main binary. Node-based sidecars (`HyperFrames`, `pptx_generate`, `camofox-browser`) run only in isolated containers (`D-139`).
* **Zero kernel-mode code**: Never ship, sign, or load kernel drivers.
* **Structural refusals**: Never bypass or weaken `refusal:voice_clone_attempt`, kernel-AC FG/hook refusals, or `sul-trust` / `sul-vault-core` / `sul-auth-app` boundaries.
* **Safety below the model (A.154)**: Destructive-action -> Thinking invariant and Verifier tool-call checks live in the Rust router/agent layer.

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
