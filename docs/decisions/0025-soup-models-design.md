# 0025 — Stage 2: Soup Models (Ch. 19), designed for the owner's rig

Date: 2026-12-09. Documents and one arithmetic script only; no change to the Rust workspace. The chapter is `SUL-ARCHITECTURE.md` Ch. 19; the numbers are reproduced by `docs/investigations/soup-models-estimates-2026-12-09.py`.

## 1. What was asked, and what was done

The owner gave the go for Stage 2 on 2026-12-07 (D-172) and said to build the application around the rig (RTX 3060 Ti 8 GB, Ryzen 5 5600X, 64 GB RAM, 500 GB NVMe). Ch. 19 is written as a **design**: nothing was trained and nothing was run on the owner's machine. The owner's 2026-12-08 rules (three-way trials, the licence ledger, adopt-or-own) are applied throughout (decision 0024).

## 2. Claude's calls, for the owner to overrule

1. **The open models stay the baseline and the yardstick.** An own model replaces one only when it beats it on a task suite and fits the rig's budget row. Vision, Deep Coder and OCR stay adopted; an own from-scratch model of 100 to 450 million parameters will not match a 2B or 7B model there.
2. **The first own model is the tool router at S (118 M) or M (254 M) size**, backed by the evidence of one study that a 350 M model fine-tuned on tool use did well; the verifier, the archive coder and the embedding model follow. Both sizes train on the rig in days to a couple of weeks by my arithmetic (assuming 6 to 13 useful TFLOPS, not measured).
3. **What binds is training time, the GPU shared with a game and the cores the game also uses, not model size** (own models are 70 to 280 MB at 4 bits).
4. **First trials:** the trainer (own Soup, nanochat, nanochat-rs or own kernels), the tool router (from scratch, an open small model as it is, a pruned and distilled one), the runtime, the attention mix, 4-bit against ternary. The third version of the router trial is informational: the owner decides whether a pruned and distilled model counts as "from scratch".
5. **Large teachers cannot run on the rig and no money is available for hosted ones**, so synthetic data comes from a 7B open model on the card (a guessed rate, to be measured) unless a free hosted tier whose terms allow it is found.
6. **No FP8 on this card**, and Kaggle's T4 has no bf16, so the fastest published recipes need changes that are measured, not assumed.

## 3. Not established (each is measure first)

The card's real memory speed and variant; the real training throughput and whether PyTorch's fast paths work on Windows; quality of 4-bit and ternary weights at 100 to 450 M parameters; the cost to a game's frame times of an AI job on the same GPU; the licence terms of each teacher and dataset; Windows version and the 2 TB drive.

## 4. Open for the owner

Whether Ch. 19 is approved; whether a pruned and distilled model may carry the "from scratch" name; the smoke test's result on the 3060 Ti (idle and beside a game); the go for Stage 3.
