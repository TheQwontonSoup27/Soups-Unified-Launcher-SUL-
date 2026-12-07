# 0021 — Soup Code design (Stage 1) and what Amazon Ergo and open-source projects change

Date: 2026-12-06. Stage 1 of the rewrite programme (decision 0020 section 7). Documents only: no code, no change to the Rust workspace.

## 1. What the owner asked

On 2026-12-05 (09:27) the owner approved the Soup Code and Soup Models direction with rules (decision 0020 section 9, D-168) and on 2026-12-06 added: "look into amazon ergo and see if we could use anything to applying that to our ai we are creating, see if theres any other references of open source code that can be added or applied to the plan whether it be the code itself or the function of the code to learn and mimic with soup code." (The message was sent several times; it is answered once.)

## 2. What was done, and how far it can be trusted

- Five research agents read compiler, language, runtime, training, compression and archive sources, and Amazon Ergo's pages, through a **summarising fetch** (a model-written answer about a stored copy of each page). Findings and verdicts: `docs/investigations/soup-prior-art-2026-12-06.md`. Every page read: `docs/references.md` section 11. What could not be found: investigation section 7. Two earlier agent runs were cut off by the account's usage limit and were redone.
- Written from it: **Ch. 18 (Soup Code)** in `SUL-ARCHITECTURE.md`, the reader's legend `SOUP-LEGEND.md`, D-169 and D-170.
- The Ergo pages were read at second hand (AWS, vLLM, SGLang, the model card, TechCrunch); Amazon's own announcement page failed to load. Ergo's licence text was read as a summary only.

## 3. The design choices (Ch. 18 has the specification)

| Choice | Label | Evidence in one line |
|---|---|---|
| Ownership and borrowing as the safety model, plus linear capability tokens | Claude's call | Only Rust-class ownership is finished; Vale, Hylo and Carbon are not; Austral's tokens suit a vault but are verbose |
| Parameter words `read`, `edit`, `take` instead of `&`, `&mut`, move | Claude's call (sketch) | Readability for a newcomer; unproven until two crates are ported |
| Capabilities in a TOML manifest; `soup gate capabilities` replaces `forbid(unsafe_code)` and the `unsafe-code` gate | Claude's call | Replaces what the 11 crates enforce today |
| Budgets enforced only in a bounded subset (no recursion, no unresolved indirect calls, no allocation), measured elsewhere | Claude's call | The one stack tool read is Cortex-M only; budgets must be designed in |
| SIR with a verifier after every pass; data layout defined in the core | Claude's call | MLIR's rationale lists dialect-defined layout as a cost |
| Stage-0 backend: Cranelift, behind the IR; a measured bake-off (Cranelift, LLVM, own emitter) decides release | Claude's call; Measure first | Cranelift: faster build (about 10 times on one workload), but one of its developers does not expect "LLVM-quality code"; LLVM: best code, heavy; own emitter: one workload 17% slower, 190 times faster to compile; Zig took years |
| Platform linker in stage 0; no own executable writer yet | Claude's call | Odin needs Microsoft's tools; Zig's own Windows linker is unfinished |
| GPU: PTX through NVIDIA's driver first; free-notebook smoke test before training relies on Soup Tensor | Claude's call; Measure first | Driver compiles PTX at load (documented); custom PTX on Kaggle or Colab: not found |
| Compiler trust gates in order: differential tests against the Rust crates, reproducible builds, double compile, random-program generator, verifier, proofs of the two checkers | Claude's call | Order of assurance per effort (inference); CompCert-style proof out of reach |
| Systems and Tensor committed; Media, Data and Script candidates behind the earns-its-keep gate | Claude's call | No source shows a shared IR helping or hurting; the large wins come from dialect knowledge |
| At most 40 reserved words (35 in the sketch); one formatter; plain-word errors; the legend is a gate | Decided in principle (readable, D-168); numbers are Claude's call | |
| Own minimal package handling (hash-pinned, no registry, no build-time network); TOML manifest | Claude's call | Fits the network rule; no reason to invent a manifest format |

## 4. Where one banner may hinder (the owner asked to be told)

**No evidence of hindrance was found, and none of benefit**, so none is claimed. Five watch items, each with its deciding test in Ch. 18 section 18.3: (1) **GPU code**, which gets separate backends rather than a separate language; (2) **Soup Script**, which is probably its own small interpreter; (3) **the web UI**, which stays outside the banner behind the IPC types; (4) **foreign code** (zstd, llama.cpp, the stage-0 backend library) called through a capability-gated C-compatible interface; (5) **bit-exact codec arithmetic**, which the core's integer rules must be able to express.

## 5. Amazon Ergo and the open-source survey: what it changes

- **Ergo cannot be run, taught from, or used as the fallback by SUL:** 1.1 trillion parameters (55 billion active), smallest published form 626 GB, no small variant, paid cloud route only, licence silent on training from its outputs. It is a **design reference**.
- **What carries over to Soup Models (inputs to Ch. 19):** the local-plus-global attention mix with position-free global layers; the non-gated squared-ReLU feed-forward; query-key normalisation; block-scaled low-bit weights (with BitNet's evidence that training natively low-bit works at 2 billion parameters); selective KV-cache quantisation (later); a **prefix cache** for SUL's repeated agent prompts (now); speculative decoding (deferred, multi-token-prediction heads as the cheaper form); mixture of experts only as a measured experiment (D-031 stays "a team of small specialists" until measured). **What does not:** the 262,144-word vocabulary (SUL's own small vocabulary instead; Gemma 3 270M is 63% embeddings), the 64-layer stability tricks, the expert count.
- **Open-source adopt, mimic or ignore (investigation sections 3 and 4):** adopt by compatibility GGUF and llama.cpp (as reference and stage-0 runtime), zstd with dictionaries, WARC with zstd, datatrove, the SmolLM-corpus and FineWeb-Edu data, nanochat as the stage-0 training reference (MIT), Cranelift in stage 0; mimic BitNet's ternary kernels, T-MAC's lookup tables (after measuring on old x86), modded-nanogpt's Muon optimiser and tricks, SmolLM's staged data mix and over-training, OpenZL's field splitting for structured data, ZipNN's byte grouping, LLMLingua-style token dropping, page extractors, the columnar archive index, neural entropy coding for the cold archive (measured gate: no CPU speed exists in any source); ignore cmix, mistral.rs, burn, ExecuTorch and llamafile as dependencies, Gemma as a teacher, and non-commercial code (MobileLLM-R1, BLT).
- **Open-weight fallback candidates for the floor machine** (decision 0020 section 8 point 5), **none tested**: BitNet b1.58 2B4T with bitnet.cpp (MIT), Qwen3-0.6B (Apache-2.0), SmolLM3-3B (Apache-2.0).

## 6. What this changes in decision 0020's open points

| 0020 §8 point | Status after this decision |
|---|---|
| 1 Names | Settled (D-168): Soup, `.soup`, S |
| 3 The UI | Settled by adopt-or-own (keep the web UI behind the IPC types unless an own one wins) |
| 4 Own backend from day one | **Changed by the owner's adopt-or-own rule and the evidence:** adopt a backend in stage 0, decide the release backend by bake-off; an own emitter only where it wins |
| 5 The open-weight fallback | Candidates named, untested |
| 2 The floor machine, 6 free-compute accounts, 7 licence | Still open |

## 7. Open points for the owner

1. **Approve or change Ch. 18 and the syntax sketch** (especially `read`, `edit`, `take`, and 35 reserved words). Approval releases the stage-0 compiler work, which Stage 6 plans.
2. **The floor machine** (decision 0020 §8 point 2) is needed before Stage 2 can fix Soup Models' budgets.
3. **Kaggle's real limits:** Kaggle's own pages could not be read; the owner can read them while signed in (weekly GPU hours, session length, whether a notebook may run a custom binary). Colab's own FAQ says free sessions run at most 12 hours and are not guaranteed.
4. **Licence of the repository** (unset); it now also covers a compiler.
5. **Ergo's licence file** only matters if the owner ever wants Ergo as a teacher; the recommendation is not to.
6. **"go" for Stage 2** (Ch. 19, Soup Models).

## 8. Verification

Documents only. Checked: the references test (every address in the documents is in `docs/references.md`), the document gates in `cargo xtask`, and the Chapter Index regenerated from the real chapter lines (it had drifted by up to 4 lines for Ch. 13 to 17). Not checked: any claim in the investigation beyond what the summarised pages said; the syntax sketch (nothing compiles it).
