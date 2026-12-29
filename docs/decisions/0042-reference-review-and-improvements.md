# Decision 0042: the whole reference list, read for SUL: what was built, what was left out, what comes with which step

Date: 2026-12-29 (Toronto). Records D-203 (`SUL-DECISIONS.md`). The owner asked to "go through the references thoroughly ... see where you can implement improvements, expansions, fixes, or optimizations", to add ideas of Claude's own and from online research, and to implement them, one by one where a choice is his.

**How it was done.** All 35 sections of the shared list were read as short rows (851 links after this session). "Security testing tools" and "Finding and profiling people" were read and stay out (D-179). About fifteen web searches checked the strongest finds. A row in section 3 is a plan, not a promise: its current documentation is read again when its step is built.

## 1. Built now (tested, in the app)

| What | Before | After | Idea from |
|---|---|---|---|
| Checking a game's files (`sul-core/drive.rs`, `sul-trust/manifest.rs`) | One file at a time | Up to four at once on a solid-state drive, still one at a time on a hard disk or when Windows does not say. A file of another size is reported without reading it. 2.07 GB in 6,012 files: 1.62 s, then 0.82 s (cloud workspace, 2 threads, files already in memory). GitHub's Windows machine, drive reported as solid, 8,126 small files: 0.38 s, then 0.21 s | The plan's `rayon` line; done with the standard library |
| **Play time (a fault found on the way)** | A game "ended" when a page happened to ask, so a session could gain hours | A sleeping thread notes the moment the program closes | Reading the code for the row below |
| **Opening SUL twice (a fault found on the way)** | Two copies could save over each other's library | The second one shows the first one's window and stops before it opens a file | Tauri's plugins |
| Resting while minimised (`src-tauri/rest.rs`) | The page stayed active behind a game: 355 MB held while minimised, 341 MB while open (run 52474882007) | The page is hidden, a moving background stops, the page engine is asked to use little memory: 283 MB while minimised, 341 MB while open (run 52477012550; one run each) | Microsoft's page-engine performance guide |
| Test runs on GitHub | Everything compiled each time; building blocks named by movable tags | Compiled libraries are kept: a whole run took 12.5 minutes before (run 52466311605) and 3.5 minutes after (run 52477012550); every block pinned to a commit; the jobs' key can only read | `rust-cache` |
| Numbers on every push | None | Start-up time, memory open and minimised, file check speed | Own |

## 2. Tried or weighed, and left out

- **Tauri's own "single instance" add-on:** turns on a networking library inside SUL; the network guard refused it. Replaced by about 60 lines on a named Windows event.
- **Leaving out unused window commands** (`removeUnusedCommands`): the program came out at the same 21,021,808 bytes the way SUL is built.
- **Reading Windows' own journal of changed files** to skip checks: needs an administrator.
- **Hashing while copying** a build: would save one read, but loses the independent second look and Windows' instant copy (section 3, step 4).
- **Splitting the interface into parts:** it is one 401 KB file read from inside the program; nothing a person would notice.
- **Newer Tauri add-ons (2.5 and later):** need Rust 1.90 to 1.94; the project promises 1.90 since D-209.

## 3. What joins which step of `docs/BUILD-ORDER.md`

| Step | Improvement | From (licence) | Look at first |
|---|---|---|---|
| 2 Your time | Covers from the pictures Steam already keeps on the PC: no download | Playnite's approach (MIT) | The real folder on his PC |
| 3 Safe saves | Keep each different piece of a save once, squeezed, so 24 copies cost little more than what changed; repair a damaged copy from spare pieces | Own idea; `zstd`; `reed-solomon-simd` (MIT/BSD) | Real save sizes |
| 4 Mods and builds | A second copy of a game in seconds, taking almost no room, when it is on a Dev Drive; a short code that shares a mod set; a quick check (size and date) beside the full one, always named as quick | Windows block cloning; r2modmanPlus (MIT); own | Choice C below |
| 5 Clips | Picture goes from the screen to the encoder without leaving the graphics card; kept clips shrink to AV1 while the PC is idle | `windows-capture` 2 (MIT; the plan says 1.5); SVT-AV1 4.3 (BSD with patent licence) | Its new interface; the licence text |
| 6 Screen reading | PP-OCRv6 instead of v5; read only the parts of the screen that changed | `oar-ocr` (Apache-2.0; newest needs Rust 1.95) | An older version for 1.90, or a newer Rust |
| 7 Security | A check for secrets before each push; a second list of known faulty libraries | betterleaks, osv-scanner | Their current licences |
| 8 Game first | Real frame times from outside the game, so SUL's jobs step back by measurement; HDR and refresh rate per game, put back afterwards | PresentMon (MIT); Playnite and Winhanced have the second | Choices D and E |
| 9 Voice | One library for wake word, speech to text, the voice lock and speaking, instead of four | `sherpa-onnx` with its own Rust crate (Apache-2.0) | Speed beside a game; each model's licence |
| 10 AI | A small model that guesses ahead for the large one (faster, same answers); fewer words sent; locked-down add-ons | llama.cpp; toon, headroom; wasmtime | What fits beside a game |
| 11 Installer | Build the final program from a recording of real use; try `mimalloc` | cargo-pgo; plan | Measure on Windows; keep only a gain |

## 4. His choices (asked one at a time; nothing waits for them now)

| | Question | Claude's advice |
|---|---|---|
| A | Should SUL minimise itself when it starts a game, and come back after? | Yes, with a switch |
| B | The opening picture always lasts 1.8 seconds. Shorter? | 0.8 seconds |
| C | Set aside part of a drive as a Dev Drive for mod builds? | Decide at step 4, with his drive's numbers |
| D | Allow frame measuring? It needs an administrator's yes once | Yes, at step 8 |
| E | HDR and refresh rate per game? | Yes, if his screen has HDR |
| F | Shrink kept clips to AV1 while idle? | Yes, original kept until the new one is checked |

## 5. Not proven

The gain on his own PC and drives: `verify_speed` (its header says how) prints it, together with what Windows says the drive is. The figures from GitHub's machine vary from run to run.
