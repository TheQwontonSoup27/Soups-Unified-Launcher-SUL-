# Card 11: the local model (Flint) and the own coding AI

**What the owner decided (2026-12-12, 23:53 and 23:56).** From now on SUL work uses an abliterated (refusals removed), harnessed version of the Flint local model, and he wants it to take this project over from Claude. He did not say whether it is also the starting point for the own coding AI (card 05, question 6).

**What was found that evening. From third-party pages; untested on the rig; confirm before relying on it.**
- Flint is a 40-billion-parameter coding model by RecursiveSI. It is a mixture of experts: 256 routed experts, top 6 per token plus one shared expert, so about 2.5 billion parameters work per token. Claimed context about 262,000 tokens. Licence Apache 2.0 per a third-party page: confirm on the model card, then class it in the licence ledger.
- Abliterated GGUF builds by OrcaRouter (published 4 November 2026): `Mix-12G` (about 12 GB, 2.27 bits per expert weight on average, 88% top-1 match to the original, +20% perplexity) and `Mix-24G` (about 24 GB, 4.65 bits, 96.5% match, +1.1% perplexity). Refusals on harmful prompts fell from 86% to 10% with general knowledge scores barely moving, by their numbers. A different abliterated version by another publisher also exists: the owner must say which he means.
- They need a very recent llama.cpp (the page says master with a named pull request); older Ollama and LM Studio builds will not load them.
- The memory for the context window (the KV cache) is about 1.9 GB at 64,000 tokens, so a 32,000-token context is small, and only about 15,000 of it is for the conversation (the owner, 2026-12-13).

**Fit on the rig (card 06).** The 8 GB card cannot hold either file. With 64 GB RAM the expert weights can sit in system RAM while the attention part and the cache use the card; llama.cpp has options for keeping expert weights on the CPU side (check its current help for the exact flags). Speed is not measured. Prefer `Mix-24G` unless speed forces the smaller one. Fine-tuning a model this size is not realistic on that card.

**Pin the file.** A model file from a third party is a supply-chain risk. Record the exact file name and its SHA-256 hash from the publisher's page in the harness settings, check it after download, and never swap the file without the owner.

**Measure first.** (1) Tokens per second on the rig at a 32,000-token context. (2) The pass rate on a small fixed set of SUL tasks judged by SUL's own checks (`cargo test`, the `xtask` gates), not by how the answer looks. (3) How often it needs a card re-read. The three-version trial rule (D-173) is the owner's own way to compare options: judge by results on the rig.

**The harness, not the model, enforces the limits.** Card 07. Until the harness has the tiers, the scope lock and the audit log, every write is a stop-and-ask.

**The own coding AI (the owner's wish).** It lives inside SUL's code, is weak at first, and is trained with the sandbox as the judge. His "infinite monkeys" image fits only with a reliable checker: random typing never reaches working code in any useful time, but a weak generator with a checker that says pass or fail does improve. The loop: the coding AI proposes a change; SUL's tests, the sandbox and the fuzzers run it and say pass or fail; what passes is kept as training data; repeat. What limits it is the amount of data (SUL's own code and tests are a small set) and free compute. So the first versions fine-tune a small open model, and a model trained from scratch is the long-term goal for the Infinite Phase (D-165, deferred by D-182). A patch is applied by the tier rules in card 07. One workable path: Flint is the generator, SUL's checks are the judge, and what passes becomes training data for a smaller own model. Design only.

Full text: `docs/decisions/0030-...` section 6; `HANDOFF.md` section 7.
Next card: 11b.
