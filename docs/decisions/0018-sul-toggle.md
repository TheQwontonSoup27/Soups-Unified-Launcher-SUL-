# 0018 — `sul-toggle`: the toggle registry and its enforcement layer (R0 layer 3, cut 6)

Status: **built and verified in the Linux container on 2026-12-02 on branch `rebuild/r0-bootstrap`; Windows CI result in section 5; not merged into `main`.** The owner's "go" (2026-12-01 21:24, 2026-12-02 10:16 and 18:11, Toronto time) started this cut under D-156 question 4 ("continue the R0 order … stop and report after each").

In plain words: every optional feature has a switch in `config.toml`, and this crate decides what each switch really means. A switch the person turns on is still **off** if the feature belongs to a later release than this binary, if its gate (the measurement that proves it works) has not passed, if it is a safety-critical opt-in the person has not approved, or if the compatibility validator (`sul-compat`, decision 0017) says it cannot run next to something else. A switch this binary has no classification for is off. Nothing is on until a configuration has been loaded, and a configuration that is rejected changes nothing that is running.

**What it is not:** the table of toggles is a **slice**: 16 rows (7 `[features]` toggles and the 9 cross-module `[performance]` toggles). The module chapters spell out about 250 booleans under `[features]` and `[performance]` (my count by script, which includes prose mentions and is only approximate); each module's cut adds its rows with its own reading of its chapter. Until then a toggle the table lacks is off and a configuration that sets one to `true` gets a warning with a count. **Gates A.115 and A.116 are not met**: their criteria need the table to cover every feature of Ch. 3 to Ch. 9 and every optimization, and nothing here claims it does. Nothing reads a file, the gate ledger or an approvals store: those are inputs, and no caller supplies them yet.

## 1. What changed

| Where | What |
|---|---|
| `crates/sul-toggle` (new: about 1,400 lines of source, 13 unit tests among them, and 1,100 lines of integration tests; 45 tests in all (13 unit, 31 integration, 1 doc); `#![forbid(unsafe_code)]`) | `registry` (the table: kind, default, gate, Tier 1 event, release class; checked on construction; core names reserved), `resolve` (a configuration, the facts and the approvals in; one state per toggle, the validator's report with this crate's findings added, and the effective configuration out), `live` (`Toggles`: a snapshot read without a lock, replaced in one atomic step on reload). |
| `xtask/src/compat.rs`, `xtask/src/main.rs` | `config-check` and `pipeline` run the toggle registry as well as the validator on a shipped `config.toml` (the A.115 harness is this gate). New: `config-check --release <R0..R4>` (default `R0`; `pipeline` passes its own). A shipped file fails the gate if it turns on a gated toggle (no gate has passed in CI), a toggle from a later release than the one checked, or an opt-in, or sets a toggle to a non-boolean. Toggles the registry lacks are printed and counted, not failed. |
| `xtask/src/unsafe_code.rs` | `sul-toggle` is on the `forbid(unsafe_code)` list (now **ten** crates). |
| `Cargo.toml`, `Cargo.lock`, `xtask/Cargo.toml` | Workspace member and `xtask` dependency. `Cargo.lock` +21 lines: the crate itself and **one new package, `arc-swap` 1.9.5**, which the owner added to the workspace dependencies in D-148 and Ch. 13 names for this crate. `parking_lot` and `toml` were already in the tree. |
| `.github/workflows/ci.yml` | `sul-toggle` is linted and tested in the Windows `r0-substrate` job. |
| `docs/decisions/0018-sul-toggle.md`, `SUL-DECISIONS.md` (D-162), `CLAUDE.md` (range), `docs/SESSION_STATE.md` | This record and the log. |

No spec text and no ledger text changed.

## 2. The design, and why each part is there

**The registry is data in the binary, and a table that breaks a rule cannot be built.** Ch. 1 §2.4 sorts every feature into four kinds and Ch. 14 §14.14.24 says the classification is part of the binary. A `Toggle` is a path, a group (`[features]` or `[performance]`), a default, an optional gate (`A.87`), an optional Tier 1 event, and the release class that introduced it. The four kinds fall out of the row: shipped (on by default, nothing to wait for), gated (off until its gate has passed), opt-in (off until the event is approved; also gated if it names a gate), and core (no row). `Registry::new` refuses a table where a performance toggle defaults off, a gated or opt-in feature defaults on, a default-off feature is neither gated nor opt-in, a feature has no release class, a path is not plain, a path repeats, a gate is not `A.<number>`, or a path uses a reserved core name. `SUL-LEDGER/guards.md` has four "Feature toggle guards": two are checks (performance defaults on; gated defaults off), and two hold by construction (no row for a core feature or a structural refusal; the spec gives a structural refusal no key name this crate could reserve, so a module that registers one is caught in review).

**Resolution only ever turns a toggle off, in a fixed order.** (1) The file: a boolean is the setting, no value is the default, any other type is off and rejects the configuration. (2) The compatibility validator: `sul_compat::validate` runs on the same configuration and a toggle its effective configuration switched off is off. (3) The release class: a later class than the installed binary is off with `E_RELEASE_FEATURE_MISMATCH`. (4) The gate. (5) The approval. Only the first of 3 to 5 that applies is reported, so a toggle that is later and gated is one finding. A missing fact is a false fact: no gates and no approvals mean nothing gated or opt-in is on.

**The state keeps what was asked for.** A `State` has `intent` (the file's value or the default), `on` (what the program must do) and a `Reason`. A gated `[performance]` toggle reads `intent: true, on: false` and a warning ("falls back"), as Ch. 1 §2.5 wants; a gated `[features]` toggle is refused and its effective value is false.

**The live handle is wait-free to read and atomic to change.** `Toggles` holds an `ArcSwap<Snapshot>` (Ch. 13, D-148). `snapshot()` and `is_on()` take no lock; `reload()` resolves under the one lock in the crate (which only serialises reloads, so generations are in call order) and swaps the new snapshot in. A reader sees the old answer or the new one, never a mixture, and a snapshot already held does not change. A toggle id is tagged with the registry it came from, so an id from another table answers "off" and never another toggle's state.

**Fail closed, everywhere.** Before the first load every toggle is off, even the shipped ones. An unknown path is off. A rejected configuration changes nothing: on the first load that means nothing is on and startup aborts; on a later reload (the file changed while the program runs) it means a typo cannot switch features off or on, and the caller gets the report to show.

**A finding never holds a value from the file.** Findings hold a registry path (written in this crate), a gate id, a release class or a count. The only names the file chooses are those of unregistered toggles, which are made printable (`tidy`), capped at 64 in the list (the count is exact) and 5 in the finding, so a hostile file cannot grow either. A test sets every registered toggle to a marker string and checks no marker appears in any message, path or log line.

## 3. Spec mapping

| Spec | Where |
|---|---|
| Ch. 1 §2.4 Feature classification (four kinds; opt-in features are Tier 1 events to enable) | `registry` (`Kind`, `Toggle::kind`, `CORE`), `resolve` steps 4 and 5 |
| Ch. 1 §2.5 and §4.1 `[performance]` (nine cross-module toggles, default on; gated ones fall back) | nine rows; `resolve` step 4 (`Group::Performance`) |
| `SUL-LEDGER/guards.md`, Feature toggle guards | `registry` (two checks, two by construction; section 2) |
| A.115 Feature toggle system, A.116 Performance toggle system | partially: mechanism built, coverage not (section 6) |
| Ch. 13 (`arc-swap` for hot-reload, `parking_lot` for non-async locks), D-148 | `live` |
| Ch. 14 §14.14.24 (classification is part of the binary) | `registry` |
| `E_RELEASE_FEATURE_MISMATCH`, recovery C ("the feature is disabled and a warning is emitted") | `resolve` step 3 |
| Compatibility validator rules #29 and #32, and the validator's effective configuration | `resolve` step 2 (`sul-compat`) |

## 4. What the owner decided and what was left to Claude

Decided: D-156 question 4, D-148 (`arc-swap`) and the three "go"s. Left to Claude under the standing direction of 2026-11-22 ("do whatever is best for security, performance and speed"), and **the owner may want to overrule any of these**:

- **(a) The table is a slice, not the full enumeration.** I registered only toggles whose whole classification the spec spells out. The alternative is to enumerate all the booleans in one cut: that needs reading every module chapter, and several give a default with no gate and no release class (`audio.hrtf = false` with no comment; `# gated` with no gate id), so each would be my guess. I chose to leave those to the module cuts.
- **(b) `features.broadcast.capture.game_hook` is not registered.** The spec gives it `false # refused on kernel-AC` with no gate and no Tier 1 event, which is none of the four kinds. The registry refuses such a row, so it stays out until the owner says what it is. `sul-compat` still reads the key.
- **(c) The two uncensored toggles name the Tier 1 events Ch. 16 gives (`ai:enable_uncensored`, `ai:enable_local_uncensored`).** The core list in `SUL-BRIEF.md` and `sul-ipc-types` has `invariant:enable_uncensored_model`, which looks like the same action under another id. I did not merge them. The owner may want one id.
- **(d) Ch. 10 has `ai.ooda_tool = true` and `ai.tscg = true` toggles, and Ch. 1 §2.4 lists "OODA-Tool scaffold in the safety path" and "TSCG schema compilation in the destructive-action judgment path" as core (never togglable).** Presumably the toggles control the non-safety use; I did not register them, and the reserved names are `ooda_tool_scaffold` and `tscg_schema_compilation`. The AI module's cut needs the owner to say what each toggle controls.
- **(e) Release classes.** A gated row's class is its gate's `Release` in `gates.md` (a test reads the ledger and fails if they differ); a shipped R0 row's class is the one its chapter sentence gives; a `[performance]` toggle has none (no release check, as the spec's "use it if available"). `SUL-LEDGER/releases.md` is still the placeholder from D-150, so this is not the release plan; a later cross-check against it is open (section 6).
- **(f) A gate that passes permits; it does not enable.** A gated feature the file does not set stays off even when its gate has passed. The spec says the feature "flips" when the gate's criterion is measured; I read that as a release-time change of the default (and of the row), not a run-time automatic enable.
- **(g) Order and outcomes.** Validator, then release, gate, approval. A gated opt-in whose gate has not passed is a gate finding only (nobody is asked to approve something that cannot run). A release mismatch and an unpassed gate on a `[features]` toggle are `Refuse` (the launch goes on); a `Confirm` is an unapproved opt-in; a non-boolean toggle is `Reject` (`E_CFG`), reported once even when the validator's own key registry has already rejected it.
- **(h) Approvals are event-id strings.** The approvals store does not exist; this crate is handed the set of ids that stand. A pending `Confirm` leaves the toggle off and changes nothing in the file; the caller shows the modal and reloads with the approval.
- **(i) A rejected configuration is not applied** (section 2). On a reload this keeps the last accepted state instead of falling back to defaults.
- **(j) The shipped-file gate.** `config-check` now defaults to checking as R0, so a shipped file for a later release must be checked with `--release`. A shipped file that enables a gated or opt-in toggle is a problem whatever machine reads it.
- **(k) The table's lookups are a sorted array and a binary search**, not the `FxHashMap` Ch. 13 suggests for internal IDs: with a few hundred rows a binary search is as fast and has no hasher, and a caller that needs more asks once for a `ToggleId`.

## 5. Verification (Linux container, rustc 1.97, 2026-12-02)

- `cargo fmt --all --check` clean; `cargo check --workspace --exclude sul-tauri --locked` pass; `cargo clippy --workspace --exclude sul-tauri --locked --all-targets -- -D warnings` pass (it found one real problem on the first run: a rejection result 176 bytes large, now boxed); `cargo test --workspace --exclude sul-tauri --locked` all pass; `config-check`, `electron-audit`, `ac-regression` (`unsafe-code: 10 substrate crates`), `release-check --release R0`, `ipc-check` and `pipeline --release R0` all exit 0. The exact totals are in `docs/SESSION_STATE.md`.
- **Tests that tie the table to the rest of the repository:** every gate a row names exists in `SUL-LEDGER/gates.md` and its `Release` equals the row's; the two Tier 1 event ids are written in the spec; every row's default is the value the spec writes; the validator's own key registry and this table agree on the two keys they share. An exhaustive test checks every built-in row against a one-line oracle over every combination of setting, gate, approval and installed release (960 resolutions).
- **Deliberate-bug checks: 123 changes, one at a time, each to a threshold, comparison, outcome, code, effect, reason, table row or lookup.** The first pass caught 117. Three misses were real gaps in the tests (a release finding's effect, an approval finding's lack of one, a single unregistered toggle) and were closed. One was a redundant check (`!rest.is_empty()`: the next test already refuses the empty segment) and was removed. Two are equivalent in the conditions they run in and were left: the `xtask` filter that keeps only `toggle#` refusals as problems (no validator rule can refuse with the empty context a CI run supplies) and the approvals the gate hands the registry (no gate passes in CI, so an approval is never reached).
- **Not run:** Miri and Kani (not installed); anything on Windows before CI; a change that removes the reload lock (the concurrent tests cover its role, but a race is probabilistic, so a passing run proves little); `cargo test -p sul-vault-core --features=failure-injection` from `CLAUDE.md` (layer 4; the crate does not exist yet).
- **GitHub Windows CI:** recorded in `docs/SESSION_STATE.md` once the run has finished.

## 6. What this does not do, and the open points for the owner

1. **The table is 16 rows of about 250 booleans.** A.115 and A.116 stay open. Each module cut adds its rows and its tests; nothing but review makes a module register its toggles, so the log lists this as a standing task.
2. **No caller supplies the inputs.** The configuration file and its signature (Ch. 14 §14.14.24), the gate ledger reader, the approvals store, the installed release class and the file watcher that calls `reload` are the caller's (`sul-core`, still to come).
3. **No confirmation modal.** A.116's "enabling an incompatible toggle triggers a confirmation modal" is the UI's; here it is a `Confirm` finding and a toggle that stays off.
4. **The registry and `releases.md` are two sources for one fact** (a feature's release class) until `releases.md` has data (D-150); the validator's rule #32 compares a plan, this crate compares its own rows, and they are not yet compared with each other.
5. **Items (b), (c) and (d) of section 4 are gaps in the spec** that the owner needs to close before the modules that depend on them are built.
