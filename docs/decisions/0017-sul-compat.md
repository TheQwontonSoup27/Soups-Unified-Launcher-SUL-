# 0017 — `sul-compat`: the compatibility validator (R0 layer 3, cut 5)

Status: **built and verified in the Linux container on 2026-12-01 on branch `rebuild/r0-bootstrap`; Windows CI green for commit `4b52c1c` (run 46791137263, section 5); not merged into `main`.** The owner's "go" (2026-11-28 16:53, 2026-11-29 22:18, 2026-12-01 02:03 and 15:35, Toronto time) started this cut under D-156 question 4 ("continue the R0 order … stop and report after each").

In plain words: this crate reads a SUL `config.toml` and says which settings cannot go together, with a code and a reason for each, and what the configuration would be after the safe automatic fixes (a feature that cannot run next to another is switched off, and the finding says so). It never guesses: a rule that needs a fact the file cannot hold (which games are installed, which gates passed on this machine, how much video memory is in use) is reported as **skipped**, not passed. It never repeats a value from the file, because a configuration holds secrets.

**What it is not:** 44 of the 102 numbered items in Ch. 1 §4.2, §5 and the one rule of §6 and §10.1 that bear on configuration are built as rules, 8 more are covered by one of those, and **50 are not built** (section 6 and `crates/sul-compat/src/coverage.rs`, which gives each its reason). Nothing here reads a real machine: the game registry, the passed gates, the release plan, the Tauri capabilities and the VRAM footprint are inputs a caller must supply, and no caller does yet. Green tests do not mean a real configuration on a real machine was checked.

## 1. What changed

| Where | What |
|---|---|
| `crates/sul-compat` (new, 5,200 lines, 91 tests (26 unit, 64 integration, 1 doc), `#![forbid(unsafe_code)]`) | `config` (parse a `toml::Table`; syntax errors carry line and column and never the text), `keys` (the registry of configuration keys: kind, default, spec citation), `context` (the facts the file cannot hold), `finding` (`Outcome`, `Finding`, `Report`, the effective configuration, the log lines), `code` (the seven `E_*` compatibility codes, checked against the ledger in both directions), `rules/{types,cross,matrix,budget}` (the rules), `coverage` (what is built, what is covered by another rule, what is not and why). |
| `xtask/src/compat.rs` (new), `xtask/src/main.rs` | `config-check` and `pipeline` run the validator on a shipped `config.toml` when there is one, with an empty context. The gate **fails** on a rejection or on a finding that needs a Tier 1 confirmation (a shipped file may not need one to launch); warnings, resolutions and skips are printed. No `config.toml` exists in the repository yet, and the gate says so. |
| `xtask/src/unsafe_code.rs` | `sul-compat` is on the `forbid(unsafe_code)` list (now nine crates). |
| `Cargo.toml`, `Cargo.lock`, `xtask/Cargo.toml` | The crate is a workspace member and an `xtask` dependency. `Cargo.lock` +11 lines: the one new package. **No new third-party crate** (`serde` and `toml` were already in the tree; `serde_json` is a dev-dependency of the crate only). No HTTP client, no I/O in the crate. |
| `.github/workflows/ci.yml` | `sul-compat` is linted and tested in the Windows `r0-substrate` job. |
| `SUL-ARCHITECTURE.md` | Two cross-references corrected, nothing else: Ch. 1 line 137 and line 851 said "§10" for the compatibility matrix; §10 is Benchmarks and the matrix is §5.1. Line numbers and the chapter index are unchanged. |
| `docs/decisions/0017-sul-compat.md`, `SUL-DECISIONS.md` (D-161), `CLAUDE.md` (range), `docs/SESSION_STATE.md` | This record and the log. |

No ledger text was changed: the seven codes the crate emits (`E_CFG`, `E_RELEASE_FEATURE_MISMATCH` and the others) were already in `SUL-LEDGER/failures.md`, and a test reads the ledger and fails if a code, its recovery letter or the crate's list drifts.

## 2. The design, and why each part is there

**The validator is schema-free, over a table, with a registry of keys.** It does not deserialize into one big struct (a struct with `deny_unknown_fields` would turn every future key into a parse error, and one without it would drop what the validator needs to see). It parses to a `toml::Table`, and each rule asks `Config` for a flag, a number or a text by registered key path. The registry (`keys!`) says each key's kind and default and cites the spec; a key of the wrong kind is `E_CFG` naming the key and the kind it should be, never the value.

**What the file cannot hold is a `Context`, and a missing fact is a skip.** `Context` carries the release plan, the gates that passed, the installed games (`Option`, so "not read" differs from "none"), the Tauri capabilities, the runtime state, the VRAM footprint and the devices. A rule that needs a fact the caller did not supply records a `Skipped` with what was missing. The report always says how many rules ran and how many were skipped, so a green result states what it looked at. `cargo xtask config-check` supplies nothing, so in CI the rules that need a game, a gate, a plan, a capability list or a VRAM reading are skipped and said so.

**Five outcomes, and what each does.** `Reject` (`E_CFG` or `E_RELEASE_FEATURE_MISMATCH`: the file may not launch), `Refuse` (the effective configuration switches the feature off; used for the kernel-level anti-cheat refusals), `Resolved` (a conflict the spec says is resolved automatically; the loser is switched off in the effective configuration), `Warn` and `Confirm` (a Tier 1 confirmation is needed before the launch proceeds). `Report::effective(config)` applies the Refuse and Resolved effects to a copy and never edits the file.

**A finding never holds a value from the file.** Messages are fixed text, registered key paths, counts and key names passed through `tidy` (printable ASCII, length-capped). Tests set every key to a distinctive marker and check no marker appears in any message, path or log line.

**`[compat]` has two switches.** `auto_disable_resolvable` (default true): when false, a conflict the spec resolves automatically becomes a `Reject` with its own code (`E_CFG` where the ledger names none) instead of a switch-off. `warn_missing_dependencies` (default true): the 5.2 dependency-chain rules warn or stay quiet. Both are the validator's own keys; the spec names the section and the behaviour, not these keys (section 4, item (m)).

**The coverage table is part of the crate, and tests keep it honest.** Every numbered item of §4.2 (35), §5.1 (28 matrix rows), §5.2 (23 rules) and §5.5 (9 rows), and §5.3, §5.4, §5.6, is an entry with a status: Built, Also (covered by a named built rule) or NotBuilt (with a reason). Tests fail if an item has no entry, an id repeats, an Also points at an unbuilt rule, a reason is empty or trivial, or the integration test's case table (one fire/quiet case per built rule) differs from the set of built ids. A rule cannot be built without a test, and an item cannot be silently left out.

## 3. Spec mapping

| Spec | Where |
|---|---|
| Ch. 1 §4.1 (types) and the `[compat]` section | `rules/types` (`4.1#types`, `4.1#compat`) |
| Ch. 1 §4.2, 25 of 35 items | `rules/cross` (and `rules/budget` for #35): #1, 4 to 17, 19, 20, 24 to 29, 32, 35. The other ten are not built (section 6). |
| Ch. 1 §5.1, 12 of 28 matrix rows built, 4 more covered | `rules/matrix`: M1, M9, M12 to M17, M20 to M23; M2, M24, M25 and M28 are covered by built rules (`Also`) |
| Ch. 1 §5.2, dependency chains 1 to 3 | `rules/matrix` (`context_dependency`); 4 to 23 not built |
| Ch. 1 §5.3 layered VRAM budget | `rules/budget` (via #35) |
| Ch. 1 §5.5, rows 1, 5 and 8 | covered by M9 and others (`Also`); rows 2, 3, 4, 6, 7 and 9 not built |
| Ch. 1 §6, B-62 (kernel-level anti-cheat game with the `game_hook` capture backend) | `rules/matrix` (`6#B-62`, section 4 item (d)) |
| Ch. 1 §10.1 destructive-action → Thinking invariant | `rules/matrix` (`10.1#destructive`) |
| The seven compatibility codes and their recovery letters | `code` (checked against `SUL-LEDGER/failures.md` and `FailureMode`) |
| Tier 1 events of the validator's own confirmations | `Finding.tier1` carries the `Tier1Event` id from `sul-ipc-types` |
| `cargo xtask config-check` runs the validator | `xtask/src/compat.rs` |

## 4. What the owner decided and what was left to Claude

Decided: D-156 question 4 and the four "go"s. Left to Claude under the standing direction of 2026-11-22 ("do whatever is best for security, performance and speed"), and **the owner may want to overrule any of these** (items (a) to (o) in order of how much they change what is accepted):

- **(a) Thresholds are strict.** The spec's gates say "above" and "over", so a value equal to the limit passes (for example a ring of exactly the minimum size).
- **(b) The effect-switch ring minimum for ES-1 is 3 slots**, the figure in the rule's text; the matrix row also says 4. The larger would reject a legal configuration, so the smaller is used until the owner picks.
- **(c) Per-game frame generation on a kernel-level anti-cheat title.** A game whose own frame-generation engine is not "off" is **rejected** whatever the global switch says; a game that merely inherits the global switch is **refused** by the effective configuration and reported, not rejected (the refusal policy is not a compatibility code).
- **(d) B-62 and M1 are two rules with two outcomes.** `capture_backend = "game_hook"` with any kernel-level game installed is a Reject (`E_CFG`, the ledger's wording); the matching feature switch is a Refuse (effective value false). The ledger and the matrix disagree about which of the two applies; both fire.
- **(e) The VRAM ceilings are read with the tolerance the configuration already carries.** Idle (500 MB) and game with combat AI on (3,072 MB) are rejected only beyond the ceiling plus `refuse_over_budget_pct` percent (warn within it); game with combat AI off (2,048 MB) is a warning only. An exception state with a game running (Deep, broadcast 4K, frame generation) is a Tier 1 confirmation. Deep or broadcast 4K with **no** game running is skipped: the spec sets no ceiling for it. `refuse_over_budget_pct` is bounded 0 to 100 by the validator.
- **(f) A non-boolean `[features]` toggle is rejected**, not coerced.
- **(g) The auto, router and profile rules are split once:** one rule reports "auto with the router off" a single time; another handles "router off and profile unset" and "profile off with the router on". The spec states them together.
- **(h) A reasoning budget is valid if it is -1 or greater than 0.**
- **(i) `vault.extra_paths`:** a non-empty value or a non-array is `E_CFG` with the Tier 1 event `vault:add_extra_path_via_config`.
- **(j) The hardened WebView settings.** Isolation off, or enhanced mode other than "strict", and `destructive_action_always_thinking = false`, are Tier 1 confirmations (not rejections). The shipped-file gate fails on them, so the shipped file cannot carry them.
- **(k) `sul_quant` without A.96 is a warning**, not a rejection (the spec says only "requires").
- **(l) The ledger has two rows for `E_RELEASE_FEATURE_MISMATCH`.** The crate uses the code once; the duplicate row is for the owner to merge.
- **(m) The `[compat]` switch names** (`auto_disable_resolvable`, `warn_missing_dependencies`) are the validator's own.
- **(n) A Tier 1 confirmation's persistence is unknown here.** The validator reports that one is needed; whether the owner already approved it (`tier1-approvals.json`) is the caller's check.
- **(o) Release-plan paths are full dotted names** (`features.…`), and a plain or unprintable spelling is treated as unassigned. There is no per-game registry layer in the validator.

Also not decided, but recorded: the validator renders log lines (`Report::log_lines`) and **does not write `[compat]` log** (the spec says it does); the writer belongs with the logging layer.

## 5. Verification (Linux container, rustc 1.97, 2026-12-01)

- `cargo fmt --all --check` clean; `cargo check --workspace --exclude sul-tauri --locked` pass; `cargo clippy --workspace --exclude sul-tauri --locked --all-targets -- -D warnings` pass; `cargo test --workspace --exclude sul-tauri --locked` **1,092 passed, 0 failed** (993 before, plus 99: 91 in `sul-compat` and 8 in `xtask`).
- `config-check`, `electron-audit`, `ac-regression` (`unsafe-code: 9 substrate crates`), `release-check --release R0`, `ipc-check` and `pipeline --release R0` all exit 0. `config-check` on a minimal sample file in the scratchpad: the validator ran 40 rule checks and skipped 5 for lack of facts; 50 spec items not built.
- **Deliberate-bug checks: 111 of 111 caught on the crate**, 8 of 9 on the `xtask` gate. 111 changes to the rules (each threshold, comparison, outcome, code, effect, skip condition and table entry) were applied one at a time; the first pass caught 105. Two mutants were badly aimed after `rustfmt` and were re-aimed; four were real gaps in the tests (an effect left unchecked, an unchecked key, two boundary values) and were closed with new tests. The ninth `xtask` change is in the loop that prints the notes, which a unit test cannot see; it was checked by running the gate by hand.
- A specification check at the end found one inconsistency of mine (B-62 versus M1, item (d)); it was fixed and tested before this record was written.
- **Not run:** Miri and Kani (not installed); anything on Windows before CI; `sul-tauri` and the UI checks (not touched); `cargo test -p sul-vault-core --features=failure-injection` from `CLAUDE.md` (layer 4; the crate does not exist yet).
- **GitHub Windows CI:** **success, run 46791137263** (commit `4b52c1c`; all four jobs: `core`, `ui`, `r0-substrate`, `tauri-shell`). Read from the `r0-substrate` job's log (fetched through the API): `sul-compat` ran **all 91 of its tests** on Windows (26 unit, 64 integration, 1 doc; none of them is `cfg(unix)`), `xtask` ran all 102, `unsafe-code` listed the nine crates, and the `config-toml` gate printed that the repository has no `config.toml`. Nothing in this crate touches the file system, so the Windows run adds little beyond line endings and the `toml` parser on that platform.

## 6. What this does not do, and the open points for the owner

1. **50 spec items are not built**, each with its reason in `coverage.rs`: §4.2 items 2, 3, 18, 21, 22, 23, 30, 31, 33 and 34; §5.1 rows M3 to M8, M10, M11, M18, M19, M26 and M27; §5.2 rules 4 to 23; §5.4 (DSP budgets); §5.5 rows 2, 3, 4, 6, 7 and 9; §5.6 (the release-ladder coverage metric). The reasons are of four kinds: the spec defines no configuration key for it, it depends on a run-time fact no caller can supply yet, it is module-owned, or it depends on the real release plan (`SUL-LEDGER/releases.md` is the short placeholder from D-150).
2. **No caller supplies a `Context`.** Until the launcher, the game registry, the gate ledger reader and the release plan exist, the rules that need them are skipped in every real run. The validator is correct for the inputs it is given; nothing yet gives it real ones.
3. **The coverage metric of Ch. 1 §5.6 is not built** (it needs the release plan's reference configurations). `config-check` prints how many items are not built instead.
4. **`[compat]` log is not written** (section 4); the lines exist (`Report::log_lines`), the file and its rotation do not.
5. **Tier 1 confirmations are only reported.** The modal, its persistence and the check against `tier1-approvals.json` are the caller's and do not exist.
6. **Deliberate-bug checks prove the tests, not the spec.** Where the spec is ambiguous (items (a) to (o)) the tests pin down the reading taken here, so a different reading from the owner is a change to code and tests, not a surprise.
7. **Not measured:** the cost of a validation run (it is a few dozen table lookups and string comparisons, with no I/O); Miri and Kani have not run on the crate.
