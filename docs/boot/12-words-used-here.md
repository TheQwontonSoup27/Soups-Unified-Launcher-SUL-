# Card 12: words used in this project

One line each. Look a word up when you meet it; do not read this card whole unless you are lost.

- **SUL**: Soup's Unified Launcher. **`sul.exe`**: its one program. **The owner**: the user who owns the project.
- **Soup Code** (`.soup` files, "S"): the owner's own language family. **SOUP-LEGEND.md** is the reader's legend for it. **Ch. 18** of `SUL-ARCHITECTURE.md` designs it.
- **Soup Models** (Ch. 19): the plan for SUL's own AI models.
- **Stage 0**: the existing Rust workspace, kept as the bootstrap and the executable specification. **Stages 1 to 6**: the plan rewrite (1 Ch. 18, 2 Ch. 19, 3 proposals, 4 rewrite Ch. 1 to 17, 5 Brief/README/ledger/`CLAUDE.md`, 6 build plan).
- **Infinite Phase**: the later, separate research project: own compiler, own operating system, own base AI model.
- **Three-version rule / three-way trial (D-173)**: build up to three versions of a module (A in Soup Code, B in the original code, C in a possibly faster language) and benchmark them when the whole app is compiled.
- **R0 to R4**: release steps; R0 is "the launcher" (v0.1). **Layer 1 to 6** of R0: the build order in `CLAUDE.md`.
- **Crate**: a Rust package. **Workspace**: all crates together. **`xtask`**: the crate of check commands (`cargo xtask ...`). **MSRV**: minimum supported Rust version (1.90).
- **Gate (A.150, A.176 ...)**: a numbered check in `SUL-LEDGER/gates.md`. **Baseline, failure mode, guard**: other ledger kinds.
- **D-NNN**: a numbered decision in `SUL-DECISIONS.md` (append-only). **Decision note 00NN**: a longer write-up in `docs/decisions/`.
- **CI**: the automatic checks GitHub runs on Windows for each push. **Green**: all jobs passed.
- **cargo deny / advisory / yanked crate**: a dependency check; a known security problem in a library; a library version withdrawn by its author.
- **J.A.R.V.I.S.**: the combat AI. **Coding AI**: the separate AI that writes patches (no name yet).
- **Harness**: the program that runs a model, gives it tools and keeps its memory. **Tier 0, 1, 2**: how much an agent may do on its own (card 07).
- **Scope lock**: agents can act only on SUL's own files. **Audit view**: the screen showing what agents did, with undo.
- **SDN**: SUL's own notation for text the AI reads (inert data, with labels for where it came from).
- **Sandbox**: an isolated place where SUL runs code that did not come from the owner. **Canary test**: a harmless test that tries a forbidden action and must fail. **Harmless marker**: a made-up test pattern that stands in for malware.
- **SUL Guard**: the planned small defensive agent that watches SUL's own files and processes. **Defence Ledger**: the planned log of problems found and fixed.
- **Declared-surface gate (Ch. 16 §16.15.14)**: a check that fails the build if network code appears anywhere but `sul-net`.
- **IGDB**: a free list of games on the internet that belongs to Twitch (D-227). **SteamGridDB**: a website with pictures that fans make for games (D-231). SUL asks each with a key of the owner's.
- **Licence ledger (D-174)**: the rule for classing every dependency by licence. **Adopt-or-own (D-168)**: use existing code unless own code is measurably better.
- **Abliterated**: a model whose refusal behaviour was removed by editing its weights. **Mixture of experts (MoE)**: a model that uses only a few of its many expert parts per token. **GGUF**: a file format for local models. **KV cache**: the memory a model uses for the conversation so far. **Quantization**: storing weights in fewer bits to save memory.
- **Household-care feature**: a paused, consent-first monitoring design for a person who has agreed (card 02).
- **Baton**: the one file (`docs/handoff/BATON.md`) that says who holds the repo and what is next. **Journal**: one note per session in `docs/handoff/sessions/`. **Task card**: a small, step-by-step job description in `docs/handoff/tasks/`. **Holder**: the model working now.

Next card: 13a.
