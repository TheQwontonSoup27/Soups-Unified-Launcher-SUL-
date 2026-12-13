# Session log 09: HANDOFF.md section 7 as written on 2026-12-12 (part 1 of 2)

Moved word for word from `HANDOFF.md` section 7; nothing was cut. The live, split version is in `docs/boot/` (start at `docs/boot/00-START-HERE.md`). If this text and a card disagree, the card wins.

Previous: `08-claude-md-direction-p2.md`. Next: `09-handoff-section-7-p2.md`. Index: `docs/session-log/README.md`.

---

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
