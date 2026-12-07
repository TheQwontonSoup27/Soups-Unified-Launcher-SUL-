# 0022 — The owner's answers on Ch. 18 (2026-12-06): approval, the machine to design for, Kaggle's limits, the licence options

Date: 2026-12-07 (the owner's message was sent 2026-12-06 22:44 Toronto time). Documents plus one test script; no change to the Rust workspace.

## 1. The owner's answers (to the five open points of decision 0021 section 7)

| Point | Answer | Effect |
|---|---|---|
| 1. Approve Ch. 18 and the syntax sketch | "Approved as you see fit" | Ch. 18 and the sketch stand as Claude's calls (decision 0021 section 3). It releases the stage-0 compiler work to the Stage 6 plan; **no compiler work is started now**. The owner can still overrule any choice |
| 2. The worst machine | "Let's focus on my machine and then work our way down" | Soup Models is designed for the owner's machine first, then stepped down tier by tier (section 2) |
| 3. Kaggle's real limits | "Is there anyway we can fix that?" | Tried other public sources and wrote a test the owner can run once (section 3) |
| 4. The repository licence | "What are the options?" | The options, with the facts that bear on them (section 4); the choice is the owner's |
| 5. "go" for Stage 2 (Ch. 19) | "Withheld until we clear up 1-4" | **Stage 2 does not start.** It waits for points 2 to 4 to be settled |

## 2. The machine: the owner's first, then down

**The owner's machine** (Brief section 7.1, the reference rig; to be confirmed by the owner, see below): GeForce RTX 3060 Ti with 8 GB of video memory, Ryzen 5 5600X (6 cores), 64 GB DDR4, a 500 GB NVMe drive (Samsung 970 EVO Plus) and a 2 TB hard drive for the game library.

**What actually limits the AI on this machine** (it is not the whole machine; SUL runs beside a game): the video memory (the Brief's posture: idle at most 500 MB, with a game running at most 3 GB for the combat AI, 2 GB with it off), the CPU cores the game also wants, and, on the same card, the owner's own training runs. System RAM (64 GB) and the NVMe drive are not binding. So "optimal" here means: the best model that lives inside about 3 GB of video memory next to a game, and a training setup that fits 8 GB.

**The proposed steps down** (a proposal for the owner to change; each step removes one thing, and Stage 2 gives every step its own **measured** budget table, with no number promised before it is measured):

| Tier | Machine | What it means for Soup Models |
|---|---|---|
| 1. Reference | The owner's rig above | The first design target and the first measurements; the full feature set |
| 2. Mid | 4 to 6 GB of video memory or an integrated GPU, 16 GB RAM, 4 cores, a solid-state drive | The same model family, smaller or more heavily quantised; some features move to the CPU |
| 3. Low | No discrete GPU, 8 GB RAM, 2 to 4 cores | CPU-only models (the ternary-weight route of the survey); one specialist loaded at a time |
| 4. Floor | No GPU, 4 GB RAM, two older cores, a hard drive, Windows 10 (the proposal of decision 0020) | The smallest specialists; the slowest and the most compressed |

**For the owner to confirm** (needed before Stage 2): (a) that the rig in the Brief is the real machine today (graphics card, processor, memory, drives, Windows version); (b) whether tiers 2 to 4 are the right steps down or there are real machines to name instead.

## 3. Kaggle's limits: what could and could not be fixed

- **Could not be fixed directly:** Kaggle's own documentation pages render only in a browser, so the tool that reads pages for Claude gets a title and no text (tried again on 2026-12-07). This session has no browser control on the owner's plan.
- **What several independent 2026 guides agree on** (all second-hand; one of them cites Kaggle's command-line documentation and announcements): about **30 GPU hours a week**, shared across the GPU types and **counted while a GPU session is open**, not only while cells run; the free GPU is **two NVIDIA T4s of 16 GB each** (one guide says the older P100 was retired on 2026-09-15); sessions up to **12 hours** on a GPU and **9 hours** on a TPU; interactive sessions stop when idle (20 and 60 minutes were quoted); **"Save & Run All"** and the command `kaggle kernels push` run a notebook without a browser open; the quota resets **every Saturday at 00:00 UTC**; GPU use needs a verified phone number; about 20 GB of saved files; no root access; outbound internet is generally allowed.
- **What none of them settles:** whether a notebook may run a hand-written GPU program of our own and how long it may run unattended in practice. That is the question that matters for Soup Tensor (Ch. 18 section 18.8).
- **The fix: measure it.** `docs/investigations/free-compute-smoke-test.py` is one script the owner pastes into one notebook cell on Kaggle (and, if wanted, on Colab) with a GPU switched on; it prints the machine, loads and runs a tiny hand-written GPU function through NVIDIA's driver with no toolkit and no compiler, and checks the internet. The owner copies its printout back. **Its limits:** it was checked as far as this container allows (the GPU text assembles with NVIDIA's own `ptxas` for two GPU generations; the "no GPU" path ran), and it has **never run on a real GPU**; a failure message names the step that failed, which is also useful.
- **What it means for training** (reading, not measured): 30 hours a week is a limit on how much, not on what: both free GPU services run ordinary programs, which is why the owner's preference for "compute that does not limit the model type" ranks them above TPUs (D-168). A long run has to be cut into pieces of at most 12 hours that save a checkpoint and resume. The owner's own PC has no weekly limit but one 8 GB card.

## 4. The repository licence: the options (not legal advice; the choice is the owner's)

**Facts that bear on it:**
- The repository on GitHub is **public and has no licence** (checked 2026-12-07). With no licence the default is that nobody else may copy, change or use the code; GitHub's terms let others view and fork a public repository. (As Claude understands it; a lawyer should confirm.)
- The workspace's `Cargo.toml` already **declares `MIT OR Apache-2.0`**, but there are no licence files and the owner has not confirmed it (SESSION_STATE).
- **The code SUL depends on does not force a choice.** Of 512 third-party Rust packages in the Cargo graph (including the Tauri shell), 0 requires SUL to be copyleft: nearly all are MIT, Apache-2.0, BSD, ISC, Zlib, Unicode or public-domain-style; 5 are MPL-2.0 (changes to those files would have to be shared; unmodified use is fine); 1 offers LGPL as one of three choices (MIT or Apache is picked). **Not tallied:** the npm packages of the web UI and the non-Rust parts the plan adopts (llama.cpp is MIT, zstd BSD, the models and datasets have their own licences, decision 0021).
- A licence applies to **copies already given out**; it cannot be taken back for them. Changing it later is easy only while the owner is the sole copyright holder (outside contributions complicate it). The licence file needs the **copyright holder's name**.

| Option | In plain words | Good for | Cost |
|---|---|---|---|
| A. `MIT OR Apache-2.0` (what the workspace declares; the Rust norm) | Anyone may use, change, sell or keep their changes private, if they keep the notices; the Apache half adds an explicit patent permission | Openness, adoption, matching every dependency | No control: a company could build on SUL and keep its changes closed |
| B. Apache-2.0 only | The same, one licence, with the patent permission | A single clear text | The same |
| C. MIT only | The same, the shortest text, no patent clause | Simplicity | The same, and no patent permission |
| D. GPL-3.0 | Anyone may use and change it, but anything they distribute built on it must also be GPL | Keeping forks open | Companies cannot embed SUL in closed products; some contributors avoid it |
| E. AGPL-3.0 | Like D, and it also covers running it as a network service | Keeping even hosted versions open | The same as D, stricter |
| F. Source-available (for example a non-commercial or "business source" licence) | The code can be read, but others may not use it commercially (or not until a set date) | Keeping the right to sell SUL | Not "open source"; people cannot freely build on it; contributors usually sign an agreement |
| G. No licence (today) | Nobody else may use or copy it; public on GitHub means viewing and forking | Keeping everything, deciding later | Nobody can legally use or contribute; the plan's adopt-and-share flows have nothing to share |

**Separate choices, not one:** the code, the compiler (a permissive compiler licence does not put a licence on the programs it compiles), the **AI weights** (for example Apache-2.0, or a custom licence with an acceptable-use policy as Amazon's Ergo has), and the data and documents (the datasets the plan trains on need attribution, decision 0021). The refusals (kernel drivers, kernel anti-cheat, voice cloning) are rules of the product and do not depend on the licence.

**Claude's lean, for the owner to overrule:** if the aim is for others to be able to read, use and build on SUL, **A**, because it matches the declaration and every dependency; if the owner wants to keep the right to sell it, **F** or **G** for now, since a more open licence can be added later but a permissive one cannot be withdrawn for copies already given out. **The deciding question: do you want others to be able to use and build on SUL freely, and do you want to keep the right to sell it?** Before any commercial plan, a lawyer.

## 5. Open points

1. The owner confirms the machine and the tiers (section 2).
2. The owner runs the smoke test on Kaggle (and Colab if wanted) and pastes the printout back (section 3).
3. The owner answers the licence question (section 4).
4. Then Stage 2 (Ch. 19, Soup Models) waits only for the owner's "go".
