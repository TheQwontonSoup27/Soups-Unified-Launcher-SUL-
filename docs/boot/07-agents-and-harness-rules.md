# Card 07: how agents act, and what the harness must enforce

Design only. Nothing here is built. It is the owner's answer of 2026-12-12: agents run on instruction without asking him at each step, he can audit them quickly and set limits, and they must not do a pile of things without his approval.

**Why it matters more now.** The repository's rule is "safety below the model" (A.154): the limits live in the code around a model. A model with its refusals removed (card 11) has no refusals of its own, so this code is the only barrier. The harness must enforce everything below. Prompts asking the model to behave are not enough.

**The three tiers.**
- Tier 0, read and diagnose: look at SUL's own files, logs and tests. Runs without asking. Logged.
- Tier 1, what the owner instructed: runs without further prompts, inside that instruction's scope. Logged with the instruction that caused it.
- Tier 2, anything not instructed or beyond a limit: a file outside the instruction's scope, a network call, a delete, a change to a security setting or to a trusted crate, a patch to the trust, vault or watchdog crates, or more than the per-agent budget of actions or files in a run. **Stops and asks.**

**Until the harness enforces these, treat every write, delete, push and network call as Tier 2.**

**What the owner can set.** A per-agent allow-list of folders and tools; a per-run budget; a global pause; an "ask me before X" rule that can be added in one click from the audit view.

**Audit view.** One screen, newest first: what was done, why (the instruction), the diff, and an undo for each change. Filter by agent and tier. The log is append-only and sealed with the same integrity code as the other local records.

**Scope lock (D-179).** Every agent's tools can act only on SUL's own files and processes. None can reach another host. Anything outside SUL is refused. Training data is SUL's own code, documents and logs only. Be honest about the limit: this restricts actions and what the agent is given. A model that starts from open-source weights already knows general programming and security from its original training, so "knows nothing else" holds only for a model trained from scratch on SUL's material.

**The text the AI reads (the owner's "keyword security" answer).**
1. Text from outside (web pages, mod files, logs) is turned into SUL's own notation (SDN) by a trusted converter as inert data, never as instructions, with a label for where it came from (own, trusted source, outside).
2. The model is told, and later trained, to treat anything labelled outside as data only.
3. Local files the AI reads are sealed (authenticated encryption plus the signed manifest, already in the plan), so a changed file is refused rather than read.
4. Tool actions go through the tiers above whatever the text says, so an injected instruction cannot make an agent do what it may not.
5. Plain-text "ignore your instructions" test pages stay as harmless tests.
The own notation adds separation on top of the encryption. It does not replace it. Secrecy is not the protection; separation is.

**Patches.** A patch proposal is applied only after acceptance for the trust, vault and watchdog crates (Tier 2). For ordinary files, Tier 1 applies when the owner asked for the change.

Full text: `docs/decisions/0030-owner-answers-2026-12-12-fixes-agents-and-own-coding-ai.md` sections 4 and 5; design notes section 1.4 in `docs/investigations/defensive-design-notes-2026-12-12.md`.
Next card: 08.
