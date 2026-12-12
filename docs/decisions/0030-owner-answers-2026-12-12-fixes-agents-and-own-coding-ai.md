# Decision 0030: the owner's answers of 2026-12-12, the dependency fixes, how agents are audited, the text the AI reads, the own coding AI

Date: 2026-12-12. Records D-182 and D-183 (`SUL-DECISIONS.md`). Documents, manifests, the lockfile, `deny.toml`, one CI job and the `xtask` build-flags guard; no product feature code changed except the lint fixes in section 2.

## 1. What the owner said

- 2026-12-11 22:45 to 22:59 (Toronto): the "car versus engine" addendum (Rust, Tauri and React/TypeScript now; custom compiler, operating system and own base AI in a later "Infinite Phase"), J.A.R.V.I.S. is the combat AI and the coding AI is a different AI, and "I still want Soup Code" with the three-version rule (D-173) kept: version A Soup Code, version B the code the feature came from, version C, if one exists, in a language that could run faster or better; benchmarks when the whole application is compiled and tested; a compatibility layer so the other versions can emulate what the own compiler will do and so the trials shape what the compiler needs. This is D-182.
- 2026-12-12 06:21 and 06:38: the answers in D-183. In short: the exact cargo-deny findings first, then "apply all fixes and make sure we don't lose any core functionality"; MPL-2.0 allowed "for only those five"; D-179 stands and the agents know and touch only SUL; no feature is cut (overcome it, whatever the programming); the five D-181 questions answered (section 3); the household-care feature waits until there is something concrete to show the person it involves; Wi-Fi "through walls" sensing only for the owner and consenting people on the owner's own property; the coding AI writes patches and J.A.R.V.I.S. does not; an own coding AI inside SUL, weak at first, trained with the sandbox as judge.

## 2. The dependency fixes: before and after

`cargo deny --workspace check` (0.22.3): before, exit 7 (9 advisories in 6 crates, 4 yanked crates, 5 MPL-2.0 crates, 5 wildcard errors, 16 duplicate warnings). After, exit 0 (0 errors; 17 duplicate warnings; 1 unused-allowance warning for BSD-2-Clause). Tests: 1,256 passed before, 1,261 after (the five new ones are the build-flags guard); 0 failed both times. `clippy -D warnings`, `fmt`, `cargo xtask config-check`, `electron-audit`, `ac-regression`, `release-check --release R0`, `ipc-check` and `pipeline --release R0` all pass in the container. **Not run here:** anything on Windows (the container has no Windows target and cannot download one), the UI checks and `sul-tauri`. The Windows CI run is the test the owner asked for.

| Finding | Fix |
|---|---|
| `time` 0.3.45, RUSTSEC-2026-0009 | `time` 0.3.55 (needs Rust 1.88) |
| `quick-xml` 0.38.4, RUSTSEC-2026-0194 and -0195 (reached only through `plist`, from Tauri) | `plist` 1.10.5 and `quick-xml` 0.42.0 (need Rust 1.88) |
| `url` 2.5.8, RUSTSEC-2026-0592 | `url` 2.5.9 |
| `cookie` 0.18.2, RUSTSEC-2026-0594 | `cookie` 0.18.4 |
| `serde_json` 1.0.154, RUSTSEC-2026-0649, -0650, -0659 | `serde_json` 1.0.157 |
| yanked `serde`, `serde_core`, `serde_derive` 1.0.229, `pin-project-lite` 0.2.17 | `serde*` 1.0.230, `pin-project-lite` 0.2.19 |
| `curve25519-dalek` 4.1.3, RUSTSEC-2026-0620 (AVX-512 backend only) | **Accepted, not ignored silently.** In 4.0.0 to 4.1.3 that code path needs a nightly compiler and a CPU with avx512ifma and avx512vl. SUL builds on stable for x86-64-v3 (AVX2). `deny.toml` carries the reason, and `cargo xtask config-check` now fails if the toolchain is not `stable` or if `.cargo/config.toml` ever sets an AVX-512 feature, `target-cpu=native` or a `curve25519_dalek_backend` flag. No fixed 4.x release exists; moving to 5.x is a larger change that nothing needs yet. |
| 5 wildcard errors (`sul-metrics`, `sul-ring`, `sul-trust`, `sul-wire`, `xtask`) | `publish.workspace = true` (the workspace already says `publish = false`) in those five and in `sul-ipc-types`, for consistency |
| 5 MPL-2.0 crates | Allowed by name in `deny.toml`: `cssparser`, `cssparser-macros`, `selectors`, `dtoa-short`, `option-ext`. Recorded in the licence ledger (Ch. 18 section 18.16). |

**The one structural change, MSRV 1.85 to 1.88 (Claude's call, open to overrule).** The fixed `time`, `plist` and `quick-xml` need Rust 1.88, and the workspace's `rust-version` made the resolver refuse them. The toolchain is `stable` (now 1.97), so the way the app is built does not change. It does switch on two lints that were off at 1.85 (`manual_is_multiple_of`, and `collapsible_if` for let-chains), which `cargo clippy --fix` repaired mechanically in about fifteen files (same behaviour; the sul-ring, sul-wire and sul-ipc-types alignment assertions, and nested `if let` blocks in the launcher, mod, app, crash, watchdog, compat and toggle code). If the owner prefers MSRV 1.85, the alternative is to keep `time` and `quick-xml` on the vulnerable versions with a written exception; Claude judged that worse.

CI: a new job `dependency-audit` runs `cargo deny --workspace check` on Windows. It is report-only (`continue-on-error`) so that a new advisory in the public RustSec database, which can appear any day, cannot turn the whole run red. Make it blocking after a few green runs.

## 3. The five D-181 questions, as answered

1. The replacement map is the meant scope, with one change: **no feature is cut.** Where something is hard it is overcome. The three harms the owner named at the start stay out (scanning other people's hosts, intercepting other programs' traffic, finding people by name). "Recovering a forgotten password from a hash" is therefore re-aimed rather than dropped: an **own-vault recovery assistant** that works only against SUL's own vault, through the normal unlock path, from candidates and hints the owner supplies; it cannot read a hash file from anywhere else. Design only.
2. A.150 triage: the **built-in static triage** (Claude's call, best for the application and its performance: nothing extra to ship or to keep up to date). A Ghidra-based read-only triage stays parked as an optional later add-on, not dropped.
3. Yes: A.150 and A.176 are rewritten around harmless markers of SUL's own invention (at Stage 4).
4. Agents run on instruction without asking at each step, and the owner can audit what they did quickly and set limits (section 4).
5. "Keyword security" is the text the AI reads (section 5).

## 4. Agents: act on instruction, audit fast, limits by tier (design; nothing built)

- **Tier 0, read and diagnose** (look at SUL's own files, logs and tests): runs without asking, logged.
- **Tier 1, what the owner instructed**: runs without further prompts, inside that instruction's scope, logged with the instruction that caused it.
- **Tier 2, anything not instructed or beyond a limit** (a file outside the instruction's scope, a network call, a delete, a change to a security setting or to a trusted crate, applying a patch to the trust, vault or watchdog crates, or more than the per-agent budget of actions or files in a run): **stops and asks.**
- **Audit view:** one screen, newest first: what was done, why (the instruction), the diff, and an undo for each change; filter by agent and tier. The log is append-only and sealed with the same integrity code as the other local records.
- **Limits the owner sets:** a per-agent allow-list of folders and tools, a per-run budget, a global pause, and a "ask me before X" rule that can be added in one click from the audit view.
- **Scope lock (D-179):** every agent's tools can act only on SUL's own files and processes; none can reach another host; anything outside SUL is refused. Training and fine-tuning data is SUL's own code, documents and logs only. What can be promised is the limit on **actions and on what the agent is given**. A model that starts from open-source weights already knows general programming and security from its original training, so "knows nothing else" holds only for a model trained from scratch on SUL's material (see section 6).
- The Code Doctor rule of D-181 (a patch proposal is applied only after acceptance) becomes the Tier 2 rule for the trust crates; for ordinary files the Tier 1 rule applies when the owner asked for the change.

## 5. Protecting the text the AI reads (design; nothing built)

The owner's idea: an own notation for the AI's text, on top of the encrypted local files, so that the code stays local and nothing is injected. The plan already has that notation (SDN, D-156, measured-only). What makes it protect against injection is not secrecy but separation:

1. Text from outside (web pages, mod files, logs) is turned into the notation by a trusted converter as **inert data**, never as instructions, and carries a provenance label (own, trusted source, outside).
2. The model is prompted, and later trained, to treat anything labelled outside as data only.
3. Local files the AI reads are sealed (authenticated encryption plus the signed manifest, already in the plan), so a changed file is refused rather than read.
4. Tool actions go through the tiers in section 4 whatever the text says, so an injected instruction cannot make an agent do something it is not allowed to do.
5. The plain-text "ignore your instructions" test pages stay (D-181 question 4: yes), as harmless tests.

## 6. The AI plan, as the owner now states it

- **Coding AI** (writes patches, helps write the code): an own AI inside SUL and its code, **weak at the start**, trained with the **sandbox as the judge**. Until it is useful, a cloud AI helps write the code (phase 1 of the addendum). The loop: the coding AI proposes a change; SUL's own tests, the sandbox and the fuzzers run it and say pass or fail; what passes is kept as training data; repeat. The owner's "monkeys at typewriters" image fits only with this judge: random typing never reaches working code in any real time, but a weak generator with a reliable checker does improve. What limits it is the amount of training data (SUL's own code and its 1,256+ tests are small) and free compute, so the first versions fine-tune a small open model and a from-scratch model is the long-term goal (D-165, deferred to the Infinite Phase by D-182). A patch is applied by the tier rules in section 4.
- **J.A.R.V.I.S.** (the former combat AI): uses OCR; multi-module, each module switchable on or off to save resources (the `sul-toggle` crate already holds the switches); built as performant as possible with compression, Medusa-style drafting and quantization (already planned: `sul-quant`, `sul-kv-compress`, `sul-spec-draft`, the OCR crates). It does not write patches.
- Which starting weights J.A.R.V.I.S. uses (open-source first, own later) is open.

## 7. Open points

- How Soup Code versions are tested before an own compiler exists (write them now and compare later, or a small first compiler in Rust early).
- The coding AI's name.
- The household-care feature: nothing is built; the consent step waits for a concrete design.
- Whether the report-only CI job becomes blocking, and when.
