# HANDOFF: the owner and the environment

Written 2026-11-09 for a Claude with no memory of this project; trimmed 2026-11-20 (the owner asked for the stale parts to go and the owner and environment notes to stay). Where this file disagrees with the new spec, the new spec wins. Where it disagrees with the owner's latest message, the message wins. Anything marked "old plan" may be superseded: say so and ask rather than assuming. What has been done, and what comes next, is in `docs/SESSION_STATE.md`, not here. **Section 7 (2026-12-12) is the setup note for a different model taking over mid-project: read it after the log.**

## 0. Read order, and what to skip

1. `docs/SESSION_STATE.md` (the log the owner assigned: check it first on every run).
2. `CLAUDE.md` (engineering rules and the R0 build order).
3. This file.
4. Only the parts of the spec the task needs. `CLAUDE.md` forbids loading `SUL-ARCHITECTURE.md` or `SUL-LEDGER-AND-DECISIONS.md` whole: use the Chapter Index and the Section Index.

Do not read these in full unless the task needs them (they are large and the owner is watching token use): `SUL-ARCHITECTURE.md` (1 MB), `SUL-DECISIONS.md` (125 KB), `docs/capability-matrix/README.md` (29 KB), `docs/references.md` (26 KB). Grep them. `docs/decisions/0001` to `0009` are the digest of why things are as they are.

## 1. The old build, in brief

- The V5.1 build is a Tauri 2 shell (`src-tauri`), seven Rust crates that used to be one (`sul-core`, `sul-trust`, `sul-quarantine`, `sul-launcher`, `sul-builds`, `sul-mod`, `sul-app`; split on 2026-11-21 and 2026-11-23, `docs/decisions/0010-sul-core-split.md` and `0011-trust-split.md`), an empty `crates/sul-net` (the one place network code may live) and a React 19 / TypeScript UI (`ui`, Vite). It covers the old spec's Module 1 (library, builds, folders, launch, catalogue) and items 2.1 to 2.4 (mods, profiles, deploy, purge, undo, recipes, patches, external tools), plus the Steam attach and launch layer, the compatibility matrix, Discord presence, safe file operations, a log redactor, a Security and Trust page, density settings and backgrounds.
- It is being merged into the new design, not discarded: the new design wins where they disagree, and nothing goes into a `legacy/` folder. The decision is in `docs/SESSION_STATE.md`; the module-by-module plan is `docs/decisions/0009-sul-core-merge-map.md`.
- **No adapter exists for any real game**, so Deploy, recipe runs and Play are refused for every real game. Everything was tested with made-up folders and fake launchers. Nothing was ever run in a real Tauri window, with a real game, or against a real disk. Windows CI runs the tests only; it does not open the app.
- The last commit of the old build is `131ca0c`, kept on the branch `archive/legacy-pre-ground-up-2026-11-09` (it still has `PROJECT_SPEC.md`, `PROJECT_STATUS.md`, `ROADMAP.md` and the old `CLAUDE.md`, which is also in `docs/legacy/`). `main` is at `cc29fcb`, one commit later; nothing of the rebuild is on `main`. The point before the Step 1.5 consolidation is `9ece116`.
- Where facts are recorded: `docs/decisions/` (calls and owner answers), `docs/capability-matrix/README.md` (what is labelled how, with evidence), `docs/investigations/` (Steam, audio modding, SteamCMD, Security and Trust), `docs/references.md` (links), `docs/design-references/` (the UI images).

## 2. The owner, and working with them

- Works on Windows in PowerShell with Rust, Visual Studio Desktop Development tools and Node 22 (`docs/SETUP-WINDOWS.md`). Their clone is a folder named `Claude` in their user folder; ask for the exact path before giving commands. GitHub account `TheQwontonSoup27`.
- Claude runs in a Linux container, not on the owner's machine. It can build and test the Rust and UI code there, but it cannot run the Windows app or see a window. The only Windows check is CI (see section 5). Say plainly when something was only tested in the container.
- The owner watches usage limits. When a limit resets they sometimes send the same long message again. If the work in it is already done, reply with one line saying so and carry on.
- They review documents with another AI (DeepSeek) and want a short plain-words description beside every link or item so it can follow without effort. Reports should be plain too: what exists, what was tested and how, what was not.
- They want a stop-and-report at the points they set ("implement 1 to 2.4 and stop at 3, then report back"). Stop there; do not start the next step. Consult them on conflicts rather than going silent.
- They want the project spec worked through step by step, one small vertical slice at a time, not everything at once.
- A log is assigned: `docs/SESSION_STATE.md`. Read it at the start of every run and update it at the end of each milestone (standing preference since 2026-10-24).
- Merging: nothing goes into `main` without their explicit go-ahead, and tests pass first ("test what hasn't been tested; on success merge with main and test again"). On 2026-11-09 they said "you have full permission for everything, including a merge" in reply to a merge question; it was read as permission for that merge only. If a broad "full permission" could cover something destructive or hard to undo, ask. Pushing the branch `rebuild/r0-bootstrap` is approved; `main` is not.
- Commit and push only when asked; the standing slice instructions and explicit go-aheads counted as asking. Commit with explicit file paths, never `git add -A`. End commits with the attribution lines the harness gives.

## 3. Rules the owner set (old plan; ask if the new spec changes any)

Engineering rules are in `CLAUDE.md`. These came from the owner and are mostly recorded in `docs/decisions/` too:

- **Windows only.** Keep no files dedicated to other operating systems. CI is `windows-latest` only (owner decision 2026-10-22).
- **Steam** (decision 0003): never store or manage raw passwords, tokens or credentials. Use steamworks-rs only to attach to the running client's IPC, and only on request. Public player data (playtime, achievements, owned games) by public HTTP using the SteamID64. If the client is closed, launch falls back to `cmd /C start steam://run/<AppID>`.
- **Discord** (decision 0004): lightweight Rich Presence over local IPC only; no chat overlay, friends list or login. One exception (2026-10-29): a webhook destination for the clipping engine's social/Discord toggle, with the webhook URL held in Windows Credential Manager and masked by the log redactor first.
- **UI** (decision 0004): keep the established Section 1 design language and assets; Compact density by default with a global switch and per-module override; "Details" opens inline inspectors, not new windows; the Playtime Tracker is an explicit placeholder; the search box stays wired up.
- **Clipping engine plan:** a "Minimal" mode and a "Full Feature Mode" with toggles (event log watcher, companion editor handshake, multi-track audio stems, social/Discord webhooks). The RAM figures (under 50 MB Minimal, 90 to 140 MB Full) are goals, not limits. The companion editor handshake is a placeholder: no editor or protocol is chosen.
- **Game files** (decision 0006): an edit that risks a game's integrity and an edit that risks getting flagged by Easy Anti-Cheat are two different cases but must get the same action. Games the owner mods themselves are exempt: it becomes a warning the owner can override. A policy for this exists in `trust::policy` but is not connected to launch.
- **Watchdog priority:** above-normal only if it causes no micro stutters in intensive games; below normal until that is measured.
- **Quarantine:** known-harmful alterations are handled automatically, unknown ones manually.
- **Network code** goes in the separate `sul-net` crate (approved). Since 2026-11-20 the `cargo xtask ac-regression` network guard (`xtask/src/network.rs`, Ch. 16 §16.15.14) fails if a network crate reaches the Windows graph of any shipped package other than `sul-net`, if tokio's `net` or a Windows networking feature is on, or if Rust source outside `sul-net` names a networking API. It replaced the old Node script. It is not proof that nothing in the app touches a network (it does not look inside WebView2, std or Steam).
- **Portable mode:** keep it (`portable.marker`); the owner wants it later for another portable version of the app (2026-11-19).
- **Build manifest:** v1 JSON with forward-only migrations. The legacy app identifier `app.soups.unifiedlauncher` is kept. Capability labels are the five in the capability matrix, layered on the old tick matrix.
- **Owner answers on the old modules:** the audio tool is `RaidingForPants/hd2-audio-modder` (SUL only registers it as an external tool and may rewrite the wrapper); a build with mods deployed stays locked against moving until a purge; the launch warning wording was approved as written; Helldivers 2 version 7.1.1 isolation is a separate adapter track, not a prerequisite for the base launcher.
- **Do not decide the old spec's "Section 7" open items silently.** Ask.
- **V5.1 directions** (the watchdog as file watcher, `sul_pack_governor`, webhooks over reqwest, local speech under a 500 MB VRAM cap, an egui overlay over a shared-memory ring, two-tier verification, two AIs adding to the known-harmful hash list) were checked in `docs/decisions/0006`. The new spec governs them now; none is built except where decisions 0003 to 0008 say so.

## 4. How work was done (keep what still fits)

- **Slices.** Each slice was: core service, then Tauri commands, then UI, then tests, then deliberate-bug checks, then Windows CI, then docs (`docs/SESSION_STATE.md`, the capability matrix, a decision record). A final report listed which slices exist and what is unverified, then asked for the merge go-ahead.
- **Honesty.** Never claim a test, build or result that did not happen. Give exact commands and results; say when something was not run. A gate that is still a placeholder must say so in its own output. Every capability carries one of: Supported and tested, Partially supported, Experimental, Unsupported, Not investigated, with a test date, evidence and limitations.
- **Deliberate-bug ("mutation") checks.** Apply one broken production line, run the tests, record CAUGHT or MISSED, and restore the file (`git checkout -- <file>`). A MISSED result means a test is added, then the check is repeated. Run them one at a time (they share files and the build directory), with a timeout, and in the background for anything past 10 minutes.
- **Commands.** `cargo fmt --all --check`; `cargo clippy --workspace --all-targets --locked -- -D warnings` (and `-p sul-launcher --features steam`); `cargo test --workspace --locked`; `cargo xtask config-check`, `electron-audit`, `ac-regression`, `release-check --release R0`, `ipc-check`; in `ui`: `npx tsc --noEmit -p .`, `npm test`, `npm run build`.
- **CI.** `.github/workflows/ci.yml` runs four Windows jobs on every push: `r0-substrate` (the new crates and the xtask gates), `core`, `ui` and `tauri-shell`. Raw run logs cannot be downloaded; the workflow writes the cause of a failure into job annotations (`.github/scripts/surface-failure.ps1`). Useful: `gh run list --branch <b>`, `gh run view <id> --json jobs`.
- **References.** `docs/references.md` lists every link and named source with a short description and a status (all "Not investigated"). The owner said the links "will absolutely help". One entry (a gist about faking Discord quest progress) is kept only because they asked for every link; it is marked not usable because it would bypass a provider's rules. The owner is handling a separate `references` repository themselves.

## 5. Traps in this environment

- After any context break, run `git status --short` and `ls` the path **before every Write**. A Write that says "updated" instead of "created" overwrote an existing file. This happened three times (a source file and two committed test files); the test files were restored with `git checkout`.
- The container's `origin/<branch>` refs go stale because the clone only tracks `main`. A Stop hook that says "N unpushed commits" may be wrong. Check with `git ls-remote origin refs/heads/<b>` against `git rev-parse HEAD`, then refresh with `git fetch origin +refs/heads/<b>:refs/remotes/origin/<b>`.
- `git merge -F -` cannot read a message from stdin; use a message file. Tags cannot be pushed or created through the API from the sandbox; GitHub GraphQL is unavailable (use the REST API). Branch pushes work.
- **The container's Rust is older than CI's.** The container has rustc 1.97 and cannot download another; the Windows runner uses the current `stable`. A lint that only warns here can be a hard error there (2026-11-20: `miette::bail!` as the last expression of a function failed to compile on the runner; use `Err(miette::miette!(...))` there). A green container run is not a green CI run: read the Windows result before calling a step done.
- A single tool call is limited to 10 minutes: run long jobs with `nohup ... &` and poll.
- A workspace test run can hide a missing dev-dependency feature (feature unification turns it on for everyone). Before reporting a change to crates, build each package's tests alone: `cargo test -p <pkg> --no-run` (found 2026-11-21: `sul-app` failed alone while the workspace run passed).
- Never run two test or mutation jobs at once on the same checkout. `cargo fmt` rewrites layouts, so edit anchors must match the formatted text.
- In the UI tests, always `await` clicks (an un-awaited `act` poisons later tests); leaked timers need a tracked mount and cleanup.
- The Tauri capabilities are least-privilege. Adding any plugin or permission (the dialog plugin for folder pickers, the asset protocol for showing local images) is an owner decision.

## 6. Open owner decisions carried over from the old plan

(a) The first real game adapter and its risk-kind decision, and connecting `trust::policy` to launch. (b) The SteamCMD/depot acquisition investigation (`docs/investigations/steamcmd-acquisition-2026-11-03.md`) and the old spec's items from 2.5 onward, not started. (c) Whether to add the dialog plugin so folders can be picked rather than typed. (d) Whether to grant the asset protocol so artwork can be shown. (Whether the new build reuses the old code is decided: merge, new design wins.)

## 7. Setting up a new model (written 2026-12-12)

For a different model taking over from the one that wrote the rest of this project's records. Nothing here replaces the log (`docs/SESSION_STATE.md`) or `CLAUDE.md`; it adds what a fresh model would otherwise have to rediscover.

**Where things stand.**
- Branch `rebuild/r0-bootstrap`. The last code commit is `1879c04` (the dependency fixes, D-182 and D-183, decision note 0030); its Windows CI run 49028245808 passed on all five jobs. `main` stays at `cc29fcb` by design.
- Direction (D-182, D-183): Rust, Tauri and React/TypeScript are the live build. Soup Code stays, as version A of the three-version rule (D-173). The own compiler, operating system and own base AI wait in a separate "Infinite Phase". The Rust freeze (D-166) is lifted, but nothing new is started without the owner's go.
- Two AIs, not one. J.A.R.V.I.S. is the former combat AI (OCR, many modules each with its own on/off switch, built from the ground up for performance). The coding AI is separate, its name is not chosen, it writes the patches, and the owner wants it to be SUL's own: weak at first, trained with the sandbox as the judge.
- Quality gates now include `cargo deny --workspace check` (exit 0) and a build-flags guard in `cargo xtask config-check`. MSRV is 1.88.
- **The next model (the owner, 2026-12-12): an abliterated (refusals removed), harnessed, local Flint takes over this project from the Claude that wrote these notes.** At 23:53 he said SUL work would use it from now on; at 23:56 he said "i want it to take over". Whether it also becomes the starting point for the own coding AI was not said. What was found that evening, from the model pages and not yet tested on the rig: Flint is a 40B-parameter coding model by RecursiveSI, a mixture of experts with about 2.5B active per token and roughly 262K context, Apache 2.0 (read on a third party's page; confirm on the model card, then class it in the licence ledger). Abliterated GGUF builds exist in two sizes (about 12 GB and 24 GB); the 24 GB one is close to the original in quality, the 12 GB one noticeably lossier. They need a very recent llama.cpp; older Ollama and LM Studio builds will not load them. On the owner's rig (8 GB card, 64 GB RAM) the weights would have to sit mostly in system RAM; speed is unmeasured. Fine-tuning a model this size is not realistic on that card.
- **What the harness must do, because the model no longer refuses.** The repo's rule is safety below the model (A.154): the limits live in the code around it. With refusals removed that becomes the only barrier, so the harness has to enforce the agent tiers, the scope lock to SUL's own files, the per-agent allow-lists and budgets, the audit log with undo, and the rule that text the model reads is inert data (decision 0030, sections 4 and 5). Judge the model by SUL's own tests under the three-way trial rule (D-173), not by its reputation. Nothing of this is built.

**The owner's standing constraints. Do not relitigate them.**
- Everything is authorized, non-destructive and scoped to systems the owner owns. Local only: no facial recognition, no cloud upload, no covert surveillance of other people.
- D-179 stands. The sandbox and the agents are for SUL's own code only. The red-team, pentest, malware-sample and person-finding class is out, by the owner's own choice. He is completely against the attack philosophy and does not want to be flagged about it again. Flag a link or feature only under his terms-of-service rule.
- No feature is cut. He would rather overcome a problem than drop a feature, however much programming it takes. Only three harms stay out: scanning other people's hosts, intercepting other programs' traffic, and finding people by name.
- The household-care feature and the Wi-Fi sensing are design only and wait for the owner. Care waits until there is a concrete design to show the person it involves, and specific consent is asked then. Sensing is for the owner and consenting people, on his own property. **This repository is public: record no personal or health detail about that person.**
- Technical choices left to Claude: pick what is best for security and performance, record the call, and flag it so the owner can overrule it. Calls of this kind made on 2026-12-12: MSRV 1.88, the built-in static triage over Ghidra (Ghidra parked, not dropped), and the CI audit job report-only.

**First run for the new model.**
1. Read `docs/SESSION_STATE.md` (the top block), the top bullet of `CLAUDE.md` and this section. Read no large file whole: section 0 lists them, and the lines of the log and the decisions are very long, so use `grep` and the indexes.
2. Check the state: `git status --short`, `git log --oneline -3`, and the Windows CI result of the latest commit on the branch (`gh run list --branch rebuild/r0-bootstrap`).
3. You now work on the owner's Windows rig, not in the cloud container the traps below describe. Set it up from `docs/SETUP-WINDOWS.md`, then run the verification commands in `CLAUDE.md` there, including `sul-tauri`, the UI checks and the Windows-only code the container could never build. CI stays the final check. The card is shared with games, so long builds and model runs wait for the owner.
4. Until the harness enforces the tiers (decision 0030 section 4), treat every write, delete, push and network call as Tier 2: stop and ask. Never push `main`. Commit with explicit file paths.
5. Do not start anything. Ask the owner which of the options in the log's "Next" line to take up, one question at a time.
6. Say plainly what was tested and what was not. If unsure, ask; do not guess a fact about the owner or the plan.

**Working with the owner.** He is new to coding: explain in plain words, say what was and was not tested, and never claim a result that did not happen. He often sends the same long message twice after a pause; if the work is done, say so in a line and carry on. He answers numbered questions by number, so number yours. Ask before anything that cannot be undone. Commit and push only when asked; with the standing permission to push `rebuild/r0-bootstrap`, never `main`.

**Where the other records are.**
- The design notes are in `docs/investigations/defensive-design-notes-2026-12-12.md`: password health, network posture, the SUL Guard agent, the sandbox, CI self-testing, a preserved-versus-removed table, the roadmap and AI plan, then "Answered on 12 December" and "Still open". It is a public edition: the household-care design (section 1.3) and the legal note on home monitoring (Part 2) are in the owner's private copy and appear here only as the rules that bind every version. The owner also keeps the original as a Claude Doc, which a local model cannot open; ask him if a detail seems to be missing.
- The owner's Claude memory (a file of facts he has stated) is not reachable from a local model. The decisions that matter are in the log and the decision records above; the memory only adds his own phrasing.
- Decisions: `SUL-DECISIONS.md` (append-only, D-001 to D-183) and `docs/decisions/`, newest `0030-owner-answers-2026-12-12-fixes-agents-and-own-coding-ai.md`.

**Environment traps found 2026-12-11/12.**
- The container cannot download the Windows Rust target, so `cfg(windows)` code cannot be compiled or linted here, nor can `sul-tauri`. Run everything else locally (`cargo fmt --all --check`, `cargo clippy --workspace --exclude sul-tauri --locked --all-targets -- -D warnings`, `cargo test --workspace --exclude sul-tauri --locked`, the `cargo xtask` gates), then read the Windows CI result.
- `gh run list` and `gh run view` with `-R TheQwontonSoup27/soups-unified-launcher-sul-` work without a login because the repository is public, even when `gh auth status` reports a bad token. Fetching the repository's web pages through the web tools is rate-limited; the repository was cloned through the session's add-repo tool instead.
- `cargo-deny` is not installed in the container; a prebuilt binary was downloaded for the audit. CI installs version 0.22.3 itself.
- Raising the MSRV switches on new clippy lints (`manual_is_multiple_of`, `collapsible_if` as let-chains). `cargo clippy --fix` repairs them; run `cargo fmt --all` afterwards.
- Claude Doc edits: whole-block replaces and deletes need both the block's hash and the revision; inserts and find-replaces do not. The doc takes suggestions, so reword the owner's own text as a suggestion; Claude's own paragraphs may be edited directly.
- Standing from the earlier sections: `git status --short` and `ls` before every Write, commit with explicit paths, never `git add -A`, no licence file, keep the README visitor notice, docs carry no web addresses.
