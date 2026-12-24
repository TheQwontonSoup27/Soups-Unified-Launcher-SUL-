# Decision 0038: lutcore, a processor-only engine for ternary models: its licence class, where it fits the plan, and a backlog of ways to use it

Date: 2026-12-24 (Toronto). Records D-197 (`SUL-DECISIONS.md`). The owner added one project to his standing request and asked for it to be added and for ways it could be implemented to be backlogged. Research and backlog only: nothing was built, run or copied. The project was cloned read-only to be read; its address and status are in `docs/references.md` section 14.

## 1. What the owner said

He sent the standing request again (same text) with the project name `marcin-titkin/lutcore` added, and explained that the link was added to the message after several retries caused by session limits. His instruction: add it, and backlog ways it could be implemented. No question was asked of him; the choices below are Claude's, flagged in section 6.

## 2. What lutcore is (read 2026-12-24 at commit 9407cd185)

- A command-line program in C++20 that runs **two specific models** on the processor alone, with no graphics card: a ternary build of Nemotron 3.5 Lightning (about 30 billion parameters, about 3 billion used per word, a 8.81 GiB GGUF file) and `maple-preview` (20.2 billion, about 0.87 billion used per word, 5.49 GiB). A "ternary" model stores each weight as one of three values, so it takes about 2 bits per weight.
- How it is fast, as its README says (not checked by me): lookup-table kernels that use the processor's byte-shuffle instruction, a one-bit shortlist to cut the output layer's memory traffic, a key-and-value memory laid out per head and read in two passes, 2 MiB memory pages, and one thread team per word.
- The author's figures, all from one Intel N100 mini PC with single-channel DDR4-3200: 15.39 tokens a second sustained over 150 s against 4.96 for llama.cpp on the same file (best run 20.20 after a later kernel), and 63.87 against 31.28 for a llama.cpp fork on Maple. Its output checks use 64 tokens per domain, which the README itself calls a small sample. Its ledger marks a run that overheated as "throttled", so it reports sustained, not burst, speed.
- Limits that matter for SUL: **only those two model families** (not any GGUF file); **Linux-only code** (memory mapping, huge pages, OpenMP through g++), no Windows build; **no server or library interface**, only a chat, a prompt and a prompt-file mode; needs x86-64 with AVX2 and F16C (his Ryzen 5 5600X should have both, to be confirmed by a processor report).
- Maturity: 11 commits over 2 days (2026-12-23 and -24), tags v0.1.0 and v0.2.0, one developer, Linux CI with sanitiser tests. Its GGUF loader opens the file once and checks string lengths, array counts, alignment and tensor offsets before using anything (it also caps tensors and keys at 100,000, the same figure as T-030).
- **Not read:** the SIMD kernel source, the website, the model weights or their licences. **Not run:** every speed above is the author's.

## 3. The licence class (D-174)

The licence is GNU AGPL-3.0-or-later: strong copyleft, and the README says anything derived from it or any network service powered by it must publish its full source under the same licence. The author offers a commercial licence on request. Under the ledger (Ch. 18 section 18.16):

- **Allowed now:** reading it, and running it as a separate program or scratch build on the owner's own PC for a measurement (a trial).
- **Not allowed:** copying its code into SUL, linking it, porting it by reading its kernels, or putting it into an installer. That needs the owner's recorded choice of a compatible licence, and he has said not to force open source (2026-12-08) and that SUL is a private copy (2026-12-09). The public SUL repository carries none of it.
- **Weights are separate:** both models carry their upstream licences, which were not read. Each gets a ledger row before any use (class "custom terms").

## 4. Where it fits the plan

- Ch. 19 section 19.8 already has the runtime trial **T3**: A an own kernel set, B llama.cpp, C a ternary or low-bit library (bitnet.cpp, T-MAC), and it says a processor-only profile "may win and leave the GPU to the game: measure first". lutcore is a second candidate for C, and the only one aimed at exactly that case.
- D-195 left open "the real CPU speed and the CPU a game leaves free" and has no CPU-thread cap during a game. A ternary model that takes 5.5 or 8.8 GiB of his 64 GB of RAM and none of the 3060 Ti's 8 GB of video memory is a way to give J.A.R.V.I.S. a brain that does not touch the game's card. Whether it is fast enough on his Ryzen while a game runs is not known.
- Against that: the two models are not the ones the plan names (J.A.R.V.I.S.'s own model from scratch; the coding AI made from an open coding model), so today lutcore could run a developer stand-in only (D-195). What Flint 1.1 and Inkling 2 Mini are built on is not recorded; if they are ordinary dense models, lutcore cannot run them.

## 5. The backlog (in the order Claude would take it)

Each item says what it is, what it costs, its licence effect, and what decides it. None is a task card yet: a card is written when the owner picks the item.

**B-1 Keep it listed and watch it (done by this note).** References entry, licence row, matrix row. Look again when trial T3 is run: has it a Windows build, a library or server interface, more model families, a changed licence, other maintainers.

**B-2 Measure it on his PC as the processor-only yardstick (trial T3, scratch only).** Through WSL2 (Windows' built-in Linux): build it the author's way, run the author's own test target and sustained benchmark on each model with a game running, and write down tokens a second, delay to the first word, how much processor the game keeps and the game's frame times; run the same file through llama.cpp and, where it can read the file, bitnet.cpp for comparison. Numbers are marked "through WSL2" because it adds its own overhead. Nothing is added to the repository except the numbers. Needs him (his PC, about 15 GB of disk, the weights' licences read first, about an hour). Decides whether a processor-only brain can leave a game's frames alone.

**B-3 Take the ideas, not the code (own kernel set, trial option A).** The ideas in the README (lookup-table ternary kernels, the one-bit output shortlist, per-head key memory, huge-page arenas, one thread team per word) are described in public research (BitNet, T-MAC and others). SUL's own kernels are written by the local coders from those papers and from measurement. **Claude has read only the README and build files, not the kernels, and the coders are not to be given lutcore's source**, so the work stays clean of the AGPL. Large and late (Stage 6 build plan). Licence: ideas are free, code is not.

**B-4 Quote sustained speed in the model picker and the cost meter.** lutcore tests 150 s with temperature logging and found a run that throttled. The hardware-tailored model picker (#24) and the clip recorder's cost meter (T-025) should show sustained numbers, not a first-minute burst. Small: one rule and one test when the picker's card is written. No licence effect.

**B-5 Check that the fast loop compiled to what was meant.** Its CI counts the shuffle instruction (at least 4) and forbids the slow extract instruction in the hot loops by reading the compiled output. SUL's own kernel crate can do the same on Windows (with llvm-objdump or dumpbin) once kernels exist. Small, late. No licence effect.

**B-6 Hold a model file open while checking and loading it.** Its loader opens the file once and uses that one open for every check, so a file swapped in between cannot escape. SUL's T-030 checks a header and then lets llama.cpp open the file by name; on Windows the host can hold the file open with writing denied from the check to the end of the load, and T-030 can add a deeper structure check (string sizes, array counts, offsets inside the file) as defence in depth, since llama.cpp does its own checks of a depth not verified here. Claude's suggestion; small; fold into T-030 or a new card when the owner agrees. No licence effect.

**B-7 A bridge to a separately installed lutcore ("bring your own engine"), only if B-2 says it matters.** SUL's model host would start a lutcore he installed himself as a child process and talk over a pipe. It is a weak fit for J.A.R.V.I.S.: no server mode (each start loads 8.8 GiB in 5 to 11 s), no streamed answers or tool calls, Linux-only (so inside WSL2), and the host in D-195 has no port by design. It would be a new declared surface, a pipe only. Licence: a separate program he installs, which the ledger allows as a trial; SUL's installer must not carry it.

**B-8 Ask the author for a commercial licence.** The README offers one through a GitHub issue. A licence would make vendoring and a Windows port legal, at an unknown price and with SUL depending on a two-day-old one-developer project. Only the owner contacts anyone; Claude drafts a message if he asks. Wait for B-2.

**B-9 Use its model families as candidates (not the engine).** As a developer stand-in for J.A.R.V.I.S. before his own model exists (D-195: never shipped), as a base to shrink or distil into SUL's own model (D-195: allowed), and as a yardstick in the suite an own model must beat (decision 0025). Needs the weights' licences recorded and a runtime that runs them (the README says mainline llama.cpp does not support Maple).

**Not planned:** copying, linking, vendoring or porting lutcore's source into SUL; shipping it in an installer; offering it as a service to anyone.

## 6. Claude's calls (the owner can overrule each)

1. lutcore is class "strong copyleft": trial only, never in the shipped product without his recorded choice.
2. Nothing is built or carded now. B-2 needs his PC; the rest wait on its result.
3. The order of the backlog (measure first, then ideas, then small rules that cost nothing, then the bridge, then a licence).
4. The coders never see lutcore's source; Claude read only its README, ledger, build files and loader limits.
5. The author's speeds are treated as unverified until measured here.
6. No contact with the author before he decides.

## 7. Needs the owner, and still open

- Whether to run B-2, and what Flint 1.1 and Inkling 2 Mini are built on.
- The two models' weight licences (to read and record in the ledger).
- Whether he would ever record a compatible licence choice or ask for a commercial licence (B-8).
- Whether B-6 is to be folded into T-030.
- Real speeds on his Ryzen with a game running (also D-195's open item), and his memory layout (single or dual channel), which sets how fast any such engine can be.
