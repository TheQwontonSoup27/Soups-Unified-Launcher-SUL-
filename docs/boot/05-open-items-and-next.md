# Card 05: open items, and what to do next

**Nothing is queued.** Do not start work on your own. Ask the owner which option below to take up, one question at a time. The only thing to do without asking is the check at the bottom.

**Open questions for the owner.**
1. How should Soup Code versions be tested before the own compiler exists? Either they are written now and compared only once a compiler exists, or a small first compiler is built early so they can be benchmarked sooner.
2. What should the coding AI be called? (J.A.R.V.I.S. is the combat AI; the coding AI is a separate one.)
3. What should J.A.R.V.I.S. start from: open-source weights, or from scratch?
4. Is the split of the three AI phases between the two AIs right? Phase 1: cloud AI helps write the code. Phase 2: local open-source model for the sandbox and diagnostics. Phase 3: fine-tune on SUL's own code, documents and telemetry.
5. When does the CI dependency audit (`dependency-audit`, report-only now) become blocking?
6. Is the new local Flint also the starting point for the own coding AI, or only the model that continues this project? (The owner said it takes over; he did not say more.)
7. Repository licence: still none (all rights reserved). He decides when there is a complete working application.
8. Older open items are in `docs/session-log/05-known-gaps-p1.md` onward and `06-proposals-p1.md`. Read them only if the owner asks.
9. Do the two local coders work one at a time (my default, D-186) or can both run at once?
10. May the local coders push to `main` themselves (my default: only if the harness allows it; until the tiers are enforced each push asks you), or do they only commit and you push?
11. Which tasks go to Flint 1.1 and which to Inkling 2 Mini? (My default: you choose on each task card.)
12. Which exact builds will you use (file name, quantization, SHA-256)? I recorded the names as you wrote them (card 11b).
13. Clipping (D-188, D-192): all answered; default keys are my proposal. Overlay, voice, Steam, Discord and background tools (D-190 to D-198) need his PC or GitHub account (notes 0032 to 0039, open lists). Next to hash out: other incomplete features.

**Options on the table.**
- (a) The plan rewrite, in the owner's order (D-180): Stage 4 (rewrite Ch. 1 to 17 one at a time), Stage 5 (Brief, README, ledger, `CLAUDE.md`), then the Stage 6 build plan. Each stage ends with a report and waits for his "go". Gates A.150 and A.176 are rewritten around harmless markers at Stage 4.
- (b) The next R0 layer in Rust, now that the freeze is lifted: layer 3's last item, then layer 4 (`sul-auth-app`, `sul-vault-core`, `sul-face-auth`, `sul-voice-auth`). Verify each layer in dependency order before the next (`CLAUDE.md`, "R0 Build Order").
- (c) The defensive designs in `docs/investigations/defensive-design-notes-2026-12-12.md`: password health, network posture, the SUL Guard agent, the sandbox, CI self-testing. All design only, nothing built.
- (d) The sandbox-as-judge loop for the own coding AI (card 11). Design only.
- (e) The harness for Flint as a repository design note: the agent tiers, the scope lock, the audit log with undo, the sealed files and the inert-text rule (card 07). Nothing of it is built, and until it is, every write is a stop-and-ask.

**Do without asking: the first check.**
1. `git status --short` and `git log --oneline -3`. The tree should be clean.
2. The latest Windows CI result for the branch: `gh run list -R TheQwontonSoup27/soups-unified-launcher-sul- --branch main --limit 3` (works without a login because the repository is public). The latest green run is `2345a33`, all five jobs.
3. On the owner's rig, run `cargo xtask config-check`. It should end with "config-check: OK". This proves the harness can run commands there.
4. Report the result to the owner in plain words and ask which option he wants.

Full text: `docs/SESSION_STATE.md` (the update at the top); `docs/decisions/0030-...` section 7 (open points).
Next card: 06.
