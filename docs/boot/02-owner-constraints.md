# Card 02: the owner's standing constraints

These come from the owner himself. Do not argue them again and do not weaken them. If something seems to conflict with one, stop and ask.

**Scope and consent.**
- All work is authorized, non-destructive and scoped strictly to systems the owner owns or controls.
- Everything stays local: no facial recognition, no cloud upload, no covert surveillance of third parties.
- The sandbox and the agents are only for SUL's own code, never used on anything outside it (D-179 stands, restated 2026-12-12). The owner is completely against the attack philosophy and does not want to be warned about it again.
- Out of the plan, by his own choice (D-179): red-team, pentest, malware-sample and person-finding tools. Only three harms are named: scanning other people's hosts, intercepting other programs' traffic, finding people by name. Everything else with no attack code stays.
- Terms-of-service rule: if a link, source or feature would break a provider's terms, flag it, document the link, and do nothing with it.

**No feature is cut.** The owner would rather overcome a problem than drop a feature, however much programming it takes. Where a feature looked risky, it was re-aimed (for example, password recovery from a hash became an own-vault recovery assistant that works only on SUL's own vault, with hints the owner supplies).

**Waiting for the owner.** The household-care feature (design only, paused until there is a concrete design to show the person it involves; specific consent is asked then) and the Wi-Fi "through walls" sensing (limited to the owner and consenting people, on his own property, as property security). Nothing of either is built. **The repository is public: put no personal or health detail about that person, or anyone else, in it.**

**Technical calls left to you.** Choose what is best for security and performance, explain it in plain words, record it, and flag it so the owner can overrule it. Calls already made and flagged on 2026-12-12: minimum Rust version 1.88; built-in static triage for code review (Ghidra parked, not dropped); the CI dependency audit report-only.

**Code and dependencies.**
- Adopt-or-own (D-168): do not write new code where existing code is better; write a compatibility layer; write own code only where it is measurably better (speed, memory, security, features, licence).
- One banner only where it does not hinder: dialects of Soup Code share a core only where that costs nothing measurable; tell the owner each time they do not.
- Licence ledger (D-174): class every dependency and reference when it enters. Strong copyleft (GPL, AGPL) never goes into the shipped product unless the owner records a compatible licence. Never copy code that has no licence. Non-commercial is allowed because SUL is never sold. "Do not force open source" in either direction.
- Free compute first for training. Ask before spending any money. Ask before any paid or bulk Composio run (its page fetcher bills the owner).

**Repository rules.**
- `SUL-DECISIONS.md` is append-only: never edit or delete an entry; a new entry supersedes an old one.
- Documents carry no web addresses (a test enforces it: `cargo test -p sul-core --test references --locked`).
- Run all build and check commands yourself; never ask the owner to run them.
- Check for redundant files before committing. Commit with explicit file paths, never `git add -A`.

Full text: `docs/decisions/0028-owner-drops-red-team-scope.md`, `0030-owner-answers-2026-12-12-fixes-agents-and-own-coding-ai.md`; `SUL-DECISIONS.md` D-168, D-172, D-173, D-174, D-179, D-181 to D-183 (card 10a has the line numbers).
Next card: 03.
