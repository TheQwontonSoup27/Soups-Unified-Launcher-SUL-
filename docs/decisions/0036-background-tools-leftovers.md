# Decision 0036: Background tools leftovers (the owner's answers of 2026-12-19 to -21)

Date: 2026-12-21 (Toronto), three rounds of questions. Records D-195 (`SUL-DECISIONS.md`). Design only: no app code was written. This finishes what note 0035 left open: model hosting and choice, what a `.sulpack` holds, a source-code provenance list and an invisible in-picture mark. Earlier rules that bind this note: D-173 (three-way trials), D-174 (the licence ledger), D-179 (the sandbox and agents are for SUL's own code only), D-188 (the AI never signs; the "made by" tag), D-191 (deleting anything needs the voice lock), D-194 (the game-first ladder, packs and backup, the release key). The consent anchor stays: local only, no facial recognition, no cloud upload, no covert surveillance of third parties.

## 1. What the owner said

- **Round 1 (2026-12-19).** J.A.R.V.I.S.: "Train our own from scratch first". The coding AI: "Fine-tune an open coding model". In a game: "Find ways to offload onto ram and compress the resource usage without making the speed of jarvis slow and accuracy low, we want to make the most state of the art optimized model". Model files: "Both ways" (SUL downloads with his approval, and he may put files in himself).
- **Round 2 (2026-12-20).** "From scratch" also allows shrinking an open model: pruning or distilling an open model counts as SUL's own (this settles Ch. 19 open point 4). The brain comes first; the eyes (the screen-text reader PP-OCRv5 and the picture model InternVL3-2B) stay open models until measurement says an own one is as good. Until the first own model is trained, an open stand-in is for developers only: it is never shipped, and features that need the brain show as "not available" to him. In a game: speed gives way first, accuracy never silently (move to RAM and CPU first; heavier compression only inside a measured limit, and he is told; if the speed floor cannot be met, that job waits).
- **Round 3 (2026-12-20).** Pack types in the first version: all four offered (screen-reading templates, overlay layouts, game profiles and editor presets, the user packet). The source-code provenance list: signed at release and shown in SUL (also kept as a file in the project). The invisible in-picture mark: on everything he exports or shares; invisible first, and it should survive normal squeezing (re-encoding).

## 2. The design that follows

**2.1 Four labels for a model (T-030).** Every model file carries one origin, shown in SUL in plain words: "SUL's own" (trained by us), "SUL's own, made from an open model" (shrunk, distilled or fine-tuned from an open one; counts as ours by his answer), "adopted open model" (used as it is, with its licence recorded first, D-174) and "developer stand-in" (an open model that only developers run).

**2.2 Hosting.** `sul-ai.exe` is the separate program that runs models. It keeps llama.cpp as a library inside itself (the plan's static link). SUL does not start a web server and opens no port: that would be a new network surface, and llama.cpp's server "router" mode would add one. The pinned llama.cpp build moves only on purpose, with a fixed accuracy test before and after.

**2.3 The brain rule (T-030).** In a release build, J.A.R.V.I.S.'s brain can only be an "own" or "own, made from an open model" model that has passed his readiness bar. An adopted model is never the brain. A developer build may use the stand-in when nothing better has passed. Until then every feature that needs the brain (voice answers, clip scoring, anything that asks J.A.R.V.I.S.) shows "waiting for SUL's own model" to him. The honest consequence: J.A.R.V.I.S. may not answer for weeks or months, because Ch. 19 says an own model cannot match a 2B or 7B open model on general knowledge or vision; the first own model is the small tool router (100 to 250 million parameters). The eyes and the coding AI are not blocked: the eyes are adopted; the coding AI is "own, made from an open model" (a fine-tune of an open coding model, with its licence recorded first).

**2.4 Checking a model file (T-030).** Before llama.cpp sees a file: the first 24 bytes must read as a GGUF header (the letters GGUF, version 3, at most 100,000 tensors and 100,000 keys); the licence must be recorded (own models excepted); the file's hash must be in the signed model list or approved once by him by name and hash; in a game a new file waits for the game to end. The model list also has to be checked at each session start (Ch. 16 section 16.4.2). A new declared network surface is added when code is written: "model download, read-only, only after he approves, from the address in the signed model list".

**2.5 Where a model sits while a game runs (T-026).** One pure planner, `plan()`, takes the model's file sizes (up to eight shrunk variants), the free card memory and RAM the game leaves, the context length, the speed of the card and the CPU and his floor in tokens per second and his accuracy-loss limit. It tries every split: which variant, how the answer memory (the "KV cache") is stored (full, or squeezed to 8 or 4 bits), whether that cache sits on the card or in RAM, and how many layers sit on the card. It picks the least accuracy loss first, then the fastest, then the least card memory, then the least RAM. Moving to RAM costs no accuracy, so it is tried before any squeezing. If nothing fits it says why: no room, too lossy, or too slow. How it fits the ladder: T-023 decides which job gives way; T-026 decides how the model that still answers is placed. Any plan with a loss above zero must be shown to him ("needs notice").

**2.6 What a `.sulpack` may hold (T-027, new crate `sul-pack`).** Twelve pack types: the eight in Ch. 11 (persona, user_profile, coding_context, feature, knowledge_pack, translation_pack, game_db, task_context) and four new ones: `ocr_pack` (screen-reading templates), `overlay_layout`, `game_profile` (game profiles and editor presets) and `mark_record` (see 2.8). The user packet is the existing `user_profile`. Personal-only types (persona, user_profile, coding_context, feature, task_context, mark_record) are never shared or taken from the hive mind. A shared pack holds only JSON or text, nothing taken from his captures, at most 256 named parts, and a size limit per type (256 KiB for overlay layouts up to 16 MiB for mark records). Loading: a missing or bad signature is refused; his own signed packs load now (even in a game); a pack he approved before loads; anything else waits for the game to end or asks.

**2.7 The source-code list (T-028, in `sul-trust`).** At release a text list is built: one line per file with its SHA-256 and who made it, read from the `Agent:` line in the commit messages (Claude, Coder, Flint, Inkling, Jarvis, Owner, or "Unrecorded"). It is signed with the release key, shown on the Security page, and checked file by file. The agents write their own commit line, so SUL says "as recorded in the commit message", not "proved". A plain unsigned copy of the list is also kept in the project (Claude's call, flagged in section 4).

**2.8 The invisible mark (T-029, in `sul-clip`).** A random 256-bit number is hidden in each picture or clip he exports or shares. It names nobody: the number means something only through his own sealed record (new personal pack type `mark_record`, part of the encrypted personal backup). Reading it back gives Found (192 or more of 256 bits agree), Weak (176 to 191) or NotFound, and NotFound is never proof that a clip is not his. The mark is never applied during a game (an export waits for the game to end; posting his own unmarked clip asks him), never to anyone else's footage, and not to raw recordings. Which hiding method to use is not chosen: a three-way trial (D-173) of Meta's open Video Seal and Pixel Seal against a simple own mark against none needs his PC.

## 3. What the research found (sources named, no links; read 2026-12-20 and -21)

- **llama.cpp** (through the Context7 library docs): the answer-memory type can be f32, f16, bf16, f8_e4m3, q8_0, q4_0, q4_1, iq4_nl, q5_0 or q5_1 (default f16); a squeezed V cache needs flash attention, which is automatic and a hard error if switched off; the setting to keep the cache off the card is `--no-kv-offload` (C setting `offload_kqv`); layers on the card are `--n-gpu-layers`; the cache of a layer lives with the device that holds the layer; the GGUF header is the letters GGUF, a 32-bit version (3 today), and two 64-bit counts (tensors, keys): 24 bytes.
- **TurboQuant** (Google Research) squeezes the answer memory only, is not in llama.cpp's main code (forks only) and reports a perplexity rise of 1.1 percent to 7.6 percent: watch only.
- A recall report on squeezed answer memory (2026-06-10): q4_0 matched bf16 on a single-needle test, but its own author says the test was the wrong probe and a KL-divergence test should be used. We use a pinned KL-style test, not that one.
- **Expert offload for mixture-of-experts models** (`--n-cpu-moe`, `--moe-cache-mib`, pull request of 2026-10-07): helps only with a good hit rate; not in version 1.
- **K2-Horizon-7B** (the plan's coding model): the model page says Apache-2.0, but is inconsistent (7B in one place, 9B in another) and gives other benchmark numbers than the plan (SWE-bench Verified 72.4 percent, Terminal-Bench 2.1 44.6 percent instead of 70.6 and 39.1). **InternVL3-2B**: licence conflict (the metadata says Apache-2.0, the README says MIT; its language part Qwen2.5-1.5B is Apache-2.0). Both go into the licence ledger on entry.
- **Meta's Video Seal, Pixel Seal and ChunkySeal**: the repository states MIT for models, training code and evaluation tools (the licence of the weights is not stated separately: check the file before use). Pixel Seal hides 256 bits (ChunkySeal 1,024). Reported bit accuracy for Pixel Seal after H.264: 1.00 at CRF 23, 0.98 at CRF 30, 0.77 at CRF 40, 0.52 at CRF 50; after JPEG quality 40 about 0.98; after strong crops about 0.58; deliberate attacks were not evaluated. Video Seal embeds at about 0.42 seconds per second of video on a GPU.
- **Why 192 and 176** (exact binomial tails, checked with fractions): two unrelated 256-bit numbers agree on 192 or more bits with chance 2.45e-16; against a million records 2.4e-10. At 176 the chance is 9.4e-10 per record, 9.4e-4 against a million. At 168 it would already be 0.32 against a million, so 176 is the lowest "Weak" line that is still rarely wrong. The payload is forced to have 96 to 160 ones so it is not an all-zero or all-one pattern.

## 4. Claude's calls (the owner can overrule each)

1. No HTTP server and no port; models are used as a library inside `sul-ai.exe`.
2. The accuracy loss of a plan is the sum of the model variant's loss and the answer-memory loss (the cautious reading).
3. His accuracy-loss limit and speed floor are his to set, after measuring; squeezing the answer memory to 8 or 4 bits happens only inside that limit and is shown to him.
4. TurboQuant is watch-only; expert offload is not in version 1.
5. Only GGUF version 3 is read; the limit is raised on purpose when the pinned llama.cpp build moves. At most 100,000 tensors and keys.
6. Mark records are a fifth personal pack type, included in the encrypted personal backup.
7. The user packet is personal only: encrypted backup, never public.
8. A plain unsigned copy of the provenance list is kept in the project (a folder outside the Markdown documents).
9. The readiness bar for an own model is not defined yet; until it is, no release build has a brain.
10. Because of that, voice answers, clip scoring and the like show "waiting for your own model" in release builds. This is flagged to him plainly.
11. The eyes (PP-OCRv5, InternVL3-2B) stay adopted; the coding AI is "own, made from an open model".
12. Ch. 19 open point 4 is settled by his answer (shrunk or distilled open models count as ours).
13. No CPU-thread cap while a game runs is designed yet (see section 5).

## 5. Needs the owner's PC, and still open

- Measure the real card and CPU memory speed, and how much CPU a game leaves free (the planner's speeds are estimates until then; a CPU-only run with few threads may be slower than the estimate).
- His readiness bar for each feature that needs the brain.
- His accuracy-loss limit and the fixed test set per model; the speed floor.
- The licence ledger entries on entry: K2-Horizon-7B, InternVL3-2B, Video Seal and Pixel Seal (and the licence of their weight files).
- The mark trial: how invisible it is, how many bits survive a Discord-style re-encode, how slow the export gets.
- Where model files are hosted, the address in the signed model list, and where the provenance snapshot lives.
- His release key (note 0035 section 5).

## 6. Task cards (written 2026-12-21; each rule set was built once in a scratch copy and broken on purpose)

| Card | What | Notes |
|---|---|---|
| T-026 | new crate `sul-govern`, `fit.rs`: where a model sits while a game runs | after T-023 |
| T-027 | new crate `sul-pack`, `rules.rs`: what a `.sulpack` may hold and when it loads | new crate recipe in the card |
| T-028 | `sul-trust` `provenance.rs`: the source-code list | uses `sha2`, `hex` |
| T-029 | `sul-clip` `mark.rs`: grading a read-back, when the mark goes in | no embedder yet |
| T-030 | `sul-trust` `model_file.rs`: model file checks, the brain rule | |

Scratch result: 56 tests in five modules, clippy with warnings as errors clean. 181 deliberate breaks: 177 caught by tests, 2 caught by the compiler, 2 harmless survivors (a paragraph rule that counts a blank line, which is not an `Agent:` line anyway, and a repeated-path check that a later check also makes). The first pass found 6 real test gaps and 4 checks that a later check already made; the tests were added and the checks removed. The code was also put into the repository checkout once, without committing, and then removed: formatting, clippy, the tests of `sul-trust` and `sul-clip` (106 and 80 passed) and the guard tests passed.

## 7. Example numbers from the planner (estimates, not measurements)

Settings: context 4,096 tokens, speed floor 10 tokens per second, loss limit 30 per thousand. The model shapes are illustrations only. Speed is estimated as memory speed divided by the bytes read for each token (card 427,246 MiB/s, CPU assumed 34,332 MiB/s); it must be measured on his PC.

| Model (illustration) | Game leaves the card free | Game takes the whole card |
|---|---|---|
| Own medium model, 155 MiB, 12 layers | all on the card, about 2,100 tok/s | CPU only, about 169 tok/s, 203 MiB of RAM |
| A 2B-class model, 1,200 MiB, 28 layers | all on the card, about 325 tok/s | CPU only, about 26 tok/s, 1,312 MiB of RAM |
| A 7B coder, 6,616 MiB | about 62 tok/s | waits (too slow), also with 3,000 MiB left on the card |

What follows: a small own model can sit completely in RAM and leave the card to the game; the 7B coder cannot answer inside a game, which matches the rule that the coding AI never runs in a game.
