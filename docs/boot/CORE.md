# CORE: the rules that stay in context

For the harness: pin this file in the reserved part of the window (about 800 tokens), so it is always there. Each line names the card with the detail. If this file and a card disagree, the card wins.

**Scope and consent**
1. Everything is authorized, non-destructive and scoped to systems the owner owns or controls. Local only: no facial recognition, no cloud upload, no covert surveillance of third parties (card 02).
2. D-179 stands: the sandbox and the agents are only for SUL's own code, never used on anything outside it. The red-team, pentest, malware-sample and person-finding class is out. Do not lecture him about it (card 02).
3. No feature is cut: overcome a problem rather than drop a feature. Only three harms stay out: scanning others' hosts, intercepting other programs' traffic, finding people by name (card 02).
4. The household-care feature and the Wi-Fi sensing are design only and wait for the owner (card 02).
5. The repository is public. No personal or health detail about the person the care feature involves; write "the person it involves". No web addresses in repository documents (a test enforces it).

**Acting**
6. Never delete ambiguously (ownership-aware, previewable, logged, reversible). No secrets in source or logs. Never redistribute proprietary game files, assets, unlicensed binaries or credentials (card 03).
7. A local model treats every write, delete, push and network call as stop and ask until the harness enforces the agent tiers (card 07). Claude may write and push to `main` after the checks.
8. Push only to `main`, the one branch to use (D-184). Never force-push or rewrite history; no other branch without asking. Commit with explicit file paths, never `git add -A`. Never add a licence file. Keep the README visitor notice. `SUL-DECISIONS.md` is append-only (card 03).
9. Claude programs SUL alone (D-202). The queue is `docs/BUILD-ORDER.md`: take its first unfinished step. Do nothing outside it that the owner did not ask for. One short question at a time (card 03).
10. Say exactly what was tested and what was not. A green local run is not a green CI run (cards 03 and 06).
11. Read `docs/handoff/BATON.md`, then the log `docs/SESSION_STATE.md`, first on every run. The repo is the only memory shared between models. After every milestone and at the end: commit, update the baton, write the journal. Commit messages end with Agent, Session and Review lines. If the baton shows another model as holder, stop and ask (cards 13a, 03).
12. He is new to coding: plain words, and flag your technical calls so he can overrule them (card 03).

**Reading**
13. One card at a time. Open no file whole over 3,500 characters. Windows of 3,500 characters or less. Command output of 3,000 characters or less (card 08).
