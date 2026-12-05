# 0020 — Soup Code and Soup Models: SUL in its own language, with its own AI, from the ground up

Status: **the owner's direction, recorded 2026-12-05 (D-164 to D-167). The design is not written yet, nothing is built, and the Rust build of R0 is frozen (section 7).** The owner's words are in section 1; what is Claude's reading is marked as such. Written on branch `rebuild/r0-bootstrap`.

In plain words: until today SUL was planned in Rust, on top of other people's AI models and tools. The owner has now said the product is to be written in **its own language, named Soup Code**, built from the ground up and tailored function by function, and its AI is to be **its own, trained from scratch**, made as small and fast as possible, for free if possible. The whole plan has to be rewritten so that anyone reading it later, with no memory of this conversation, sees at once that this is an own-language, own-AI project. This record says what was asked, what the plan said before, whether it can be done (yes, with limits), the shape of it, what happens to the rejected ideas, and the order of the rewrite.

## 1. What the owner asked and answered (2026-12-05)

- **The request (sent 04:58 and again 08:27):** check that the project sticks to "the rule of writing our own coding language from the ground up to make it the most optimal code it can be, as well as coding our own AI"; if it is not in the plan, rewrite the entire plan in that respect; plan "every improvement that can be implemented to increase speed, performance and optimization as well as features and functionality"; "look back on things rejected and come up with ways to implement them in full compatibility with the plan"; "conspire with me when needed"; "I don't care how long it will take to complete." Added: "When it comes to completely obsolete options, keep them in declined."
- **The language (answers to the first question):** it is to be named **Soup Code**. "Modularized if seen fit. Don't make it modularized if you don't think this really matters." The aim is code "extremely optimized … for whatever function it is trying to achieve": for an AI model, for the video clipping software, for every module and function, each "coded perfectly for what it wants to do", for example "the video codec coding is a completely different code in Soup's code than the AI code", yet all "compatible with each other under a whole banner of Soup's code". The owner asked: **"Is this possible? Let me know."** (Section 3 answers.)
- **The AI:** the best quality, performance and optimisation for this plan, compared with the modular combat models the plan has now, either "multi-sub models that work together … but coded under our code, or one model that's completely optimized"; focus on **data compression, "the least amount of tokens but can store the most amount of data"**; use "every possible thing that we've acquired in references"; design as if it must run "on the shittiest computer ever, without sacrificing functionality or quality"; "the least amount of footprint while delivering the highest impact"; and "this goes across the entirety of the app when it comes to the code itself". Time is no limit. **"Training it from scratch would be the game."**
- **Money:** "I don't have any money to do this", so free compute if there is a way; money only if it is unavoidable, and then the owner is asked first.
- **The Rust build of R0:** asked whether to keep building in Rust and port later, the owner said **no**: "rewrite everything in the proper code … maybe we mimic what Rust does, but at the end of the day, I would like this to be Soup's Code … everything that we have put into the plan, I would like it to be converted in respects to Soup's Code … rewrite the entire architecture, everything of it … if you were to look at it in the future without any memory of this conversation, you would be like, oh, we're writing our own code."

## 2. What the plan said before (the audit, 2026-12-05)

- **No own language.** Searched: the Brief, the README, the 14,378-line architecture, the 1,789-line decision log and the five ledger files. The stack is "Tauri 2 with a Rust core and a React/TypeScript UI" (Brief, Stack; decision 0001). There is no programming language, compiler, or scripting language of SUL's own anywhere. The architecture says "Rust" 284 times, "cargo" 126, "crate" 146, "unsafe" 45, "xtask" 106 and "rkyv" 21 times; the decision log says "crate" 71 times; so the wording to rewrite is large but countable.
- **The nearest thing was a notation, and it was demoted.** On 2026-11-25 the owner asked for "a language/notation created specifically for the AI to read, with everything (including the AI) written from the ground up". Decision 0013 turned that into **SDN**, a dense data notation, and the owner's answer to its question 3 (D-156) made it **measured-only**: built last, and kept only if it beats JSON in SUL's own eval. The "from the ground up" half was not applied.
- **Parts that already are from scratch:** `sul-gb` (the only emulator core written from scratch), the own HTTP client planned for `sul-net` (D-156 question 2), and the clean-room broadcast compositor (D-014, D-015, D-027).
- **The AI is not SUL's own.** Combat Full is InternVL3-2B (someone else's weights, Q4_K_S) fine-tuned with LoRA; Deep is a K2-Horizon-7B class model; both run in one vendored llama.cpp tree (Ch. 10 §2.2, pinned b12207 or newer); the training pipeline is Python and PyTorch (Ch. 10 §2.14, §2.23). What is SUL's: the router, the tool-call verifier, `sul_toolprm_enc` (a small cross-encoder distilled from someone else's ToolRM-4B), the KV-cache compressors, the notation.
- **The hardware floor is the reference rig.** Everything is sized for an 8 GB GPU (RTX 3060 Ti) with 64 GB RAM (Brief §7). There is no statement of how little hardware SUL should run on. "The worst PC ever" is new.
- **The existing Rust code** is the workspace: 11 substrate crates under `forbid(unsafe_code)`, `sul-core` and the launcher crates, and `xtask`, with 1,256 tests, golden byte files for the wire formats and a green Windows CI (decision 0019). It is real, checked work. Section 7 says what becomes of it.

## 3. Is it possible? (Claude's answer to the owner's question)

**Yes. The design the owner described is a known shape, and it is possible as follows.**

1. **One banner, several languages: yes.** One shared core (the type rules, the safety rules, one intermediate form that every program is turned into, one way to call across languages, one linker) and several *dialects* on top, each shaped for its job, all turned into that same intermediate form, so a video-codec function can call an AI function with no translation cost and no glue code. Existing compiler projects work this way (research languages for image pipelines, for GPU kernels, for audio signal code, and a compiler framework built on "dialects"). **These were named from memory and have not been read for this plan; Stage 1 reads and cites them before the design relies on any of them.**
2. **Tailoring pays only where the job has structure a general compiler cannot see.** A tensor language knows that two steps can be fused so the data never leaves the chip; a codec language knows a transform is bit-exact; a data-format language knows a layout is read in place. A general language gets none of that for free. That is where "coded perfectly for what it wants to do" is real. It is not true of ordinary program logic (menus, settings, file handling), where a dialect would add cost and no speed. So the rule below (the **earns-its-keep gate**) is: a dialect exists only if it shows a measured win over writing the same thing in the general systems dialect. That is the answer to "don't make it modular if it doesn't matter".
3. **It cannot start without Rust.** The first Soup Code compiler has to be written in something that already exists, and that is Rust (stage 0). Once it works, Soup Code compiles itself (the standard "self-hosting" step) and Rust leaves the product. This is not a contradiction of "from the ground up": it is how every language has begun.
4. **Matching a mature compiler on ordinary code takes years.** The big compilers have had decades of tuning. Soup Code can beat them on what it is tailored to and can be as good as them on the rest; it will not be better on everything at the start. Time is the owner's to give, and it is not a limit here, but it is why the order in section 7 matters.
5. **The compiler becomes the thing everything trusts.** If the compiler has a bug, every program it builds has it, including the vault and the watchdog. So the plan must carry its own safety work: a checked intermediate form, comparing the new compiler's output with stage 0's on every test, reproducible builds, and building the compiler with two different compilers and comparing. This is in the design from the first page, not added after.
6. **"Magic" has limits, and the plan will say so.** Compression has a floor set by how much information is really there: the savings come from structure (repeated field names, predictable text, a tokenizer built for SUL's own text) and from learned models of the data, not from beating that floor. The plan keeps its own rule: **no number is promised before it is measured.**

## 4. The shape of Soup Code (direction only; Stage 1 writes the specification)

*Everything in this section is Claude's reading of the owner's direction, under the standing instruction "do whatever is best for security, performance and speed". It is for the owner to overrule.*

- **Soup Core** (the shared part): a type system that mimics what Rust enforces (every value has one owner, borrowing is checked, no use after free, no data races) so that the safety the 11 crates have today is not lost; explicit memory layout; capabilities (a module can touch the clock, a file or a network surface only if its manifest says so, replacing today's AST guards and `forbid(unsafe_code)` list); one intermediate form (working name **SIR**) with a verifier; one object and link format; one build and gate tool.
- **Dialects (working names; each must pass the earns-its-keep gate):**
  - **Soup Systems**: the general language for the platform, rings, vault, watchdog, installer, launcher logic. The default for anything that does not need a dialect.
  - **Soup Tensor**: model graphs and kernels (quantisation-aware types, fused steps, sparse and low-bit layouts, cache layouts), compiled to CPU vector instructions and to GPUs.
  - **Soup Media**: video and audio (bit-exact block transforms, motion search, entropy coding, frame-graph scheduling) for the broadcast engine, clipping, frame generation and the music player.
  - **Soup Data**: formats and wire schemas (zero-copy layouts, the packs, the archive, SDN), replacing `rkyv` and hand-written parsers; generates the readers and writers so a format and its code cannot disagree.
  - **Soup Script**: a small, sandboxed, deterministic language for mods, automation and the programs the AI writes as tool calls.
  - **Open (decided in Stage 1):** shaders (probably inside Tensor and Media's GPU backend); the UI (today a web UI in WebView2 written in TypeScript; "everything in Soup Code" has to say what happens to it); a verification dialect (probably a feature of Systems).
- **Stays as it is:** "zero Electron, zero Node in `sul.exe`", "zero kernel-mode code" (Soup Code gets **no kernel target**, so a kernel driver cannot be built by accident), the structural refusals, and "safety below the model". The rejections for kernel drivers and kernel anti-cheat (section 6) become compile-time facts.
- **What replaces the Rust-specific parts of the plan** (to be specified in Stage 1; the list is for the rewrite to be complete, not a design):

| Today (stage 0, Rust) | In Soup Code |
|---|---|
| `#![forbid(unsafe_code)]` on 11 crates, the xtask `unsafe-code` gate | modules are safe by default; raw-memory access is a capability granted in a module's manifest and listed by a gate |
| `cargo xtask <gate>` | `soup gate <name>` |
| `rkyv` IPC schemas, golden byte files | Soup Data layouts; **the golden files stay byte-exact**, so old and new can be compared |
| AST guards (Ch. 16 §16.15) | compiler lints on the checked form |
| Miri, Kani, clippy | the ownership checker, a bounded model checker, `soup lint`, and differential tests against stage 0 |
| Cargo workspace and crates | Soup packages and modules |
| Windows CI running cargo | the same CI running the `soup` tool |

## 5. The shape of Soup Models, the own AI (direction only; Stage 2 writes the specification)

*Again Claude's reading, for the owner to overrule.*

- **Why from scratch can beat an adapted model at this job.** A model trained from the start for SUL's tasks, in the low precision it will run in, with a tokenizer built from SUL's own text (game text, tool calls, SDN) and a memory design chosen for a small machine, does not have to carry what it will never use. That is the one real advantage of from-scratch, and it is the reason the plan can aim at "the least footprint, the highest impact".
- **Levers the plan will consider, each to be measured before it is relied on:** weights trained natively at very low precision; a memory that does not grow with the conversation (recurrent or hybrid layers, or compressed keys and values, or retrieval from the archive) instead of a cache that does; a tokenizer and notation designed together so a fact costs few tokens; small experts loaded from disk when needed; early exit when an answer is already certain; a tiny draft model for faster output; one trunk with several small heads in place of several full models ("routing, not ensembling", D-033). **Whether the result is one model or a team of small specialists is a Stage 2 decision made on measured memory and quality, not now.**
- **Compression in two places.** *In the model's reading* (fewer tokens per fact: tokenizer, SDN, retrieval instead of long context). *At rest* (the archive `.sularc`, the packs, the daily digest, with a learned model of the data as the entropy coder where it pays). Both stay lossless where the plan says lossless.
- **The footprint target is a new floor.** The plan needs a stated worst machine that SUL must still run on, with a list of what runs on it and how slowly. **Proposed, for the owner to name or change:** Windows 10, 4 GB of RAM, two older CPU cores, no discrete GPU, a hard drive. The existing 8 GB rig stays the reference for the full product. (Open point 2.)
- **A safety net, and it is Claude's call:** until an own model passes the same gates the plan already has for the open-weight ones (A.63 and the profile gates), the current fine-tuned models stay as the fallback. An own model replaces them when it passes, not before; nothing the owner has said rules this out, and it can be overruled.
- **The training stack is itself Soup Code (Soup Tensor).** Stage 0 for training uses existing tools only to get started, nothing from them ships, and each is replaced as the own stack can do its job.
- **Free compute: what exists (all figures are from two comparison articles and one programme page read on 2026-12-05; references section 10; confirm on each provider's own page before relying on any):**
  - **The owner's own PC** (RTX 3060 Ti 8 GB, 64 GB RAM): free and always available; slow; enough for small models over weeks, which fits "wait as long as it takes".
  - **Kaggle:** about 30 GPU-hours a week on two 16 GB T4 GPUs, 12-hour sessions, 20 GB of saved files, phone verification. Checkpoint and resume across sessions is required.
  - **Google Colab (free):** GPU not guaranteed, sessions up to 12 hours; checkpoints must go to Drive.
  - **Google TPU Research Cloud:** free TPU use for accepted researchers who publish what they do with it; the page does not say whether an individual qualifies. Worth an application; the work would have to be shared publicly.
  - **Lightning AI, Modal, AMD Developer Cloud:** one-time or monthly credits (Lightning's amount is reported two different ways; Modal's $30 a month needs a payment method; AMD's is by approval). Not free in the sense the owner needs: noted, not planned on.
  - **Hugging Face ZeroGPU:** inference only, five GPU minutes a day: not for training.
  - **What this means, plainly:** free compute supports training **small** models from scratch (the specialists) within months of waiting. It does not support training a general model of InternVL3-2B's strength from scratch in any reasonable time. The owner's route to a stronger own model with no money is a smaller model that is better because it is trained for the job, trained with data that is chosen and compressed well, and waiting. If a stage ever truly needs paid compute, it is costed and the owner is asked first (as stated).
- **Data for training** has to be openly licensed or the owner's own (the plan's licence discipline in decision 0013 section 5 applies). Using another model's outputs as training data depends on that model's licence and is checked per model before use.

## 6. The rejected and parked ideas, sorted (the owner's instruction: obsolete ones stay declined; the rest are re-planned compatibly)

Source: SUL-DECISIONS.md, every entry with status rejected (18) or parked (6), read on 2026-12-05. Not yet read: the archived entries and the "explicit rejections" sections inside the chapters (Ch. 6 §2.18 and similar); Stage 3 reads them and adds to this table.

| Entry | Why it was declined | Now |
|---|---|---|
| D-008, D-034 Qwen3-0.6B as Combat-Exec | action score 0.700 too low | **Stays declined** (obsolete). The role, a tiny fast executor, belongs to Soup Models and is judged by the same gate. |
| D-003, D-036 Hammer2.1-3B | replaced by the Combat Full fine-tune; live trigger A.63 below 65 | **Stays declined**; the trigger stays as written. |
| D-038 DFlash | obsolete once Butler was cut | **Stays declined.** |
| D-039 OScaR INT2 | superseded by STAR-KV | **Stays declined.** |
| D-032 symmetric q4_0 KV | needs 12 GB or more; no value on 8 GB | **Stays declined** as a path; the own engine chooses cache precision by measurement. |
| D-025, D-026, D-030 kernel audio and camera drivers | no kernel code (Ch. 16 §2.5) | **Stays declined, permanently.** USB/IP stays the route; Soup Code has no kernel target. |
| D-028, D-037 hooks and frame generation on kernel anti-cheat | structural refusal | **Stays declined, permanently.** |
| D-014, D-015, D-027 libobs-rs, Smelter, Isocast | licence | **Stay declined as dependencies.** Clean-room was already the plan; with an own language it is the only plan. |
| D-140 FinceptTerminal, Flutter, Twenty, OpenToonz as dependencies | licence, second UI stack, size | **Stay declined as dependencies;** the architectural patterns stay adopted. |
| D-029 encoder presets without admission control | a rule, not an option | **Stays.** |
| **D-035 64K context for combat** | about 6 to 7 GiB of cache at FP16 on 8 GB | **Re-plan.** A memory that does not grow with the conversation, compressed cache or retrieval from the archive could give long context inside the ceiling. Gate: accuracy at long context on SUL's tasks, with the footprint inside the 3 GB combat ceiling. Compatible: the profiles and the router stay. |
| **D-031 MoE / FreeToken** | tier-budget mismatch on 8 GB (not a flaw of the technique) | **Re-plan** as research: small own experts streamed from disk, built for the 8 GB budget. Compatible with one checkpoint if the experts belong to it. |
| **D-033 ensembling for combat** | two or more models break the 3 GB ceiling | **Re-plan** as one trunk with several small heads: routing, not ensembling, so D-002 and the ceiling hold. |
| **D-021 Linux, macOS, ARM** | all validation is Windows CUDA first | **Stays parked** (its trigger stays). Soup Code's backends make a port a backend plus an OS adapter instead of a rewrite; the plan keeps the seam (the `Region` split of D-147 already does). |
| **D-022 mobile companion** | scope | **Stays parked**; cheaper once the UI question (section 4) is settled. |
| **D-023 first-party game suite** | no first-party game exists | **Stays parked**, trigger stays. A showcase game written in Soup Code could be that trigger; the owner's call. |
| **D-024 desktop-overlay streaming** | deferred | **Re-plan** for R4 on the own video and transport code (Soup Media); the emulation share-play stays R1. |
| **D-136 cloud sync of the vault and packs** | no cloud dependency for the core; costs money | **Stays parked.** Revisit only as opt-in end-to-end encryption (the Ente pattern in the entry) and only if money exists. |

## 7. The rewrite programme (what happens, in order)

The owner asked for the entire architecture to be rewritten, and for every improvement for speed, performance, features and function to be planned. Each stage ends with a report to the owner and waits for the owner's "go".

0. **Record the direction** (this record; D-164 to D-167; `CLAUDE.md`, `docs/SESSION_STATE.md`, the references list). **Done 2026-12-05.**
1. **Design Soup Code:** new **Ch. 18**: the core, the intermediate form and its verifier, the backends, each dialect and its earns-its-keep test, the build and gate tool, the trust of the compiler (section 3.5), the capability model, interop and the byte-exact golden files, and the replacement of every Rust-specific rule (the table in section 4). Reads and cites the prior art before relying on it. Output: Ch. 18 and a decision record.
2. **Design Soup Models:** new **Ch. 19**: model family, tokenizer, memory design, low-precision training, the compression stack, the training stack in Soup Tensor, data and its licences, the free-compute schedule, the floor machine, the gates, and the fallback. Output: Ch. 19 and a decision record.
3. **Re-plan the rejected and parked ideas and sweep for improvements:** finish section 6 (archived entries and chapter-level rejections); then, for every module in Ch. 1 to 17, list the improvements for speed, performance, optimisation, features and function, with the dialect each belongs to.
4. **Rewrite Ch. 1 to 17 one chapter at a time**, each read with the chapter-scoped rule, each converted to Soup Code (modules named, dialect assigned, Rust-specific wording replaced, improvements and revived ideas inserted), every number kept unless an own design replaces it with a stated reason. Each chapter is reviewed against its old text before it is accepted.
5. **Rewrite the Brief, the README, the ledger** (gates, baselines, failures, guards, releases) and `CLAUDE.md` so the front door says "SUL is written in Soup Code" first, and rebuild the chapter index.
6. **The build plan in Soup Code:** the new R0 order, starting with the stage-0 compiler (in Rust, the only new Rust), then a conformance suite made from the existing crates' tests and golden files, then each crate re-expressed in dependency order, then self-hosting.

**What becomes of the existing Rust code.** It stays in the repository as **stage 0 and as the executable specification**: its tests and golden files are what the Soup Code versions are checked against. **No new product crate is written in Rust, and R0 layer 3's remaining item and layer 4 (Auth and Vault) are not started in Rust.** This is the owner's "no" of 2026-12-05. The CI and the gates keep running on what exists.

## 8. Open points for the owner (none blocks Stage 1 except where marked)

1. **Names.** `soup` (the tool), `soupc` (the compiler), the file extension `.soup`, SIR (the intermediate form), and the dialect names in section 4 are working names.
2. **The worst machine.** Is the proposed floor (Windows 10, 4 GB RAM, two older cores, no GPU, a hard drive) right, or is there a real machine in mind? It decides what "runs on it" means. Needed before Stage 2.
3. **The UI.** Today it is a web UI (WebView2, TypeScript). Does "everything in Soup Code" include it? Stage 1 will propose: keep the web UI as stage 0 until a Soup UI exists, then replace it. Needed before Ch. 18 is final.
4. **Own backend from day one (Claude's recommendation) or a borrowed one for stage 0.** Recommended: own backends for the dialects where tailoring wins, checked against stage 0's output on every test; a borrowed one would be faster to start and would contradict "from the ground up".
5. **The open-weight fallback** (section 5): keep until an own model passes the gates, or none.
6. **Free-compute accounts** need the owner (phone verification and so on) and the TPU programme asks for public sharing of the work. Not needed yet.
7. **Licence.** The repository's licence is still unset (SESSION_STATE); it now also covers a compiler.

## 9. The owner's answers to section 8 (2026-12-05, 09:27; recorded as D-168)

The owner approved the plan and gave these rules; Stage 1 treats them as the go.

| Section 8 point | Answer | Effect |
|---|---|---|
| 1. Names | The language is Soup, files `.soup`, "or even just S" as the abbreviation, "whichever's more optimal for writing the code" | `.soup` files, `soup` tool, S in prose; `.s` is not used because it is the assembly extension (Claude's call, D-168) |
| 2. The worst machine | not answered; the owner's aim is "minimal VRAM and RAM usage as well as CPU usage" | the proposed floor stays a proposal for Stage 2 |
| 3. The UI | settled by the adopt-or-own rule below | keep the current UI unless an own one measurably wins; write compatibility |
| 4. Own backends | settled by the same rule | own where it measurably wins, an existing backend where it does, decided by benchmark in Ch. 18 |
| 5. The open-weight fallback | not answered | stays as recommended |
| 6, 7 | not answered | not needed yet |

New rules from the owner: **(a) adopt-or-own**: "don't write new code for things if current code can achieve better functionality, because then we can just write compatibility with our code to that functionality"; **(b) one banner only where it does not hinder**: "I'm okay with the code being written … not shared under one banner … You just need to let me know about that"; "each language has its place; don't modularize if it doesn't matter"; **(c) readable**: "I want that to be palatable … an index or a legend showing what does what" (so `SOUP-LEGEND.md`); **(d) priorities**: fastest, most performant, most optimal code, minimal VRAM, RAM and CPU, the most optimal AI; **(e) free compute that does not limit the model**: the own PC, Kaggle, Colab and similar are fine if their limits are not a limitation; a long time is fine; prefer the option that does not limit the type of model. The first compiler written in Rust is accepted.

What this changes in the plan: the earns-its-keep gate for dialects (section 3.2) gets a twin, the **adopt-or-own gate** for every component; the shared intermediate form is a means, not a goal (any place it hinders is reported to the owner); the compiler may take an existing backend where that measures better; and Stage 1 delivers the legend with the design.
