# Decision 0043: deep research for SUL: faster, and features nobody had planned

Date: 2026-12-29 (Toronto). Records D-205 (`SUL-DECISIONS.md`). It goes deeper than note 0042, which read the shared list as short rows: here the strongest sources were opened, SUL was measured, and about 170 pages were read. Every new feature was looked up in the whole plan first (a text search over all documents); "new" means no hit. The owner asked for "optimizations and performance improvements along with features and functionalities that we haven't thought of before or want to implement".

**How to read it:** section 1 is done, section 2 is what building must respect, section 3 lists the new features by rank, section 4 corrects the plan, section 5 holds his choices. When a build step starts, read its lines in sections 3 and 4. Names only, no addresses: the shared list has the links and licences.

## 1. Built and measured

| What | Before | After |
|---|---|---|
| Opening SUL | The opening picture held the page back for 1.8 s, then the games were fetched; the window was white for a moment | The picture lasts 0.8 s and the games load behind it; the window has the picture's colour from its first moment (since D-214). Filmed in the cloud with 34 made-up games, three times each: the games are on the screen 2.0 to 2.1 s after the window appears, then 1.0 s |
| A sleeping hard disk | SUL looked at every game folder before the window could answer, so a drive that had to spin up held up everything | That work runs on its own thread; the list of games answers first |
| Copying a build | One file at a time | Up to four at a time when both drives are solid. GitHub's Windows machine, 3,005 files, 0.94 GB: 1,034 to 2,173 ms, then 657 to 718 ms; in two later runs 1,198 to 1,254 ms, then 1,040 to 1,064 ms. Hard disks and unknown drives stay one at a time |
| A game on a hard disk (D-206) | It waits for the drive | A "Warm up" button reads it into free memory first. GitHub's Windows machine, 273 files, 0.89 GB in mixed order: 28.5 s from the drive, 0.3 s after the warm-up |
| Knowing what SUL costs | Start-up time and memory only | `Speed` workflow (started by hand): where the start goes, what the window costs open, resting and closed, copy speeds. `src-tauri/examples/window_cost.rs`, `copy_speed.rs` and `warm_up.rs` in `crates/sul-core/examples` |

**Where the time and memory go** (GitHub's Windows machine, run 52484925273): SUL's own code is about 1% of the start, the page engine nearly all of it. Open: 336 MB held in 8 processes. Minimised: 265 MB. With the page part closed: 38 MB in 2 processes; it comes back in 0.3 s (0.8 s the first time) and nothing leaked in two rounds.

## 2. Measured or read, and left out (do not try again without a new reason)

- **`content-visibility: auto` on the game cards** (the usual web advice): slower here. Scrolling 200 games on a slow processor went from 17 to 22 ms a frame, 2,000 games from 23 to 146 ms. Under about 500 games the page needs nothing; above that, build a list that only draws what is visible.
- **Putting mod files in place several at a time:** one at a time was fastest on Windows (400 files: 274 ms, against 371 to 490 ms).
- **Closing and re-adding the page inside the same window:** needs Tauri's `unstable` switch, and with it a frameless window loses its draggable borders. If SUL is to sleep fully (step 8), close the window and keep a small placeholder in the taskbar, shown without taking the focus.
- **A Dev Drive for games:** nobody has published a gain, and some copy protection dislikes it. For copies of builds it stays choice C of note 0042.
- **Suspending a game to free the graphics card:** no tool gives the memory back, and online games disconnect.
- **`tauri-specta`:** still a release candidate for Tauri 2.

## 3. New features, by rank

Size: S = about a session, M = a few, L = many. "Step" is where it joins `docs/BUILD-ORDER.md`.

### Games that load and run better

| # | Feature | Why it should work | Step, size | Check first |
|---|---|---|---|---|
| 1 | **Warm-up.** Built 2026-12-29 (D-206), started with a button; a list of ticked games has one button for all (D-208). SUL reads the next game's files into Windows' own file memory while the PC is idle, so a game on a hard disk loads from memory | Forum test, one game, cold starts: hard disk 12.1 s, SATA SSD 3.9 s, in memory 3.8 s. Two new free programs do this (AsterCache; HDD Game Accelerator, also Rust and Tauri). It only reads, so there is nothing for anti-cheat to object to | 2, S | His own times per game; keep it only where it helps. Ordinary reads (never the "sequential" hint, Windows drops those pages first), low disk priority but normal memory priority, small files first, stop when a game starts. Nothing to gain on an NVMe drive, or in games that read past Windows' file memory |
| 2 | **Fast-drive adviser.** Built 2026-12-29 (D-220). Names the games worth the fast drive, by hours played and size, and opens the game's properties in Steam, where its own Move is | PC World, same kinds of drive: Cyberpunk loads in 6 s from NVMe and 63 s from a hard disk; Marvel Rivals 8 and 67 s | 2, S | Whether that address of Steam opens the right window on the owner's PC |
| 3 | **After-the-update card.** Built 2026-12-29 (D-221), with Steam's own news instead of patch notes in short. Steam's build number changed: mods off first, "the first start will rebuild shaders", check the files if it crashes | Helldivers 2 is patched about every six weeks, and guides name old shader files and left-over mods as the usual causes of trouble. Steam's news needs no key | 2 and 4, M | The manifest fields `buildid` and `StateFlags`: read on the owner's PC (D-221) |
| 4 | **Performance memory.** Each session's average and worst moments are kept with the game's build number, the driver, the Windows build and the mods; SUL says when an update made a game slower | It happens: a Windows update of October 2025 cost one game 33 to 50% (Digital Foundry); NVIDIA 621.47 lowers the worst moments by up to 18% where the processor is the limit (one tester) | 8, M | Needs frame times (choice D of note 0042). Compare the middle of many sessions; stay silent inside the normal spread |
| 5 | **Tweak judge.** No tweak is applied on faith: SUL plays it on and off over several sessions and keeps only what it can measure | Most published tweaks come without numbers | 8, M | Same measuring; undo for each one |
| 6 | **Make room.** Which programs hold graphics memory before a game starts, with one click to close each (it asks, never by itself) | Helldivers 2 guides ask for about 500 MB free on 8 GB cards; a browser can hold as much | 8, S | Windows' counter `Local Usage`, not `Dedicated Usage`, which counts a window several times (GPU Taskman, MIT, explains it); the total comes from the card's own counter. Windows can list an old graphics card first, so pick the card by what it is. Measure before building: when little is open there is little to win |
| 7 | **Why did it stutter?** After a session: "shaders were being built", "graphics memory was full", "another program was busy" | Windows already records it; Microsoft's DxTimingCaptureLibrary (MIT) reads it. Stuttometer shows the idea works, but is GPL: ideas only | 8, L | An administrator's yes; how it behaves beside anti-cheat |
| 8 | **Quiet the others.** While a game runs, chosen programs get Windows' efficiency mode; put back afterwards | On a six-core Ryzen, YouTube and Discord cost the worst moments 0 to 10%, the average almost nothing (TechSpot) | 8, S | Only his own ordinary programs, only what the tweak judge confirms |
| 9 | **Free-speed check-up.** Resizable BAR, PCIe width, highest refresh rate, memory speed, power plan, drive health: one page, green or "here is how" | Resizable BAR alone gave this card 10% in one 2026 game | 7, S | Read only; it explains and never changes firmware |

### Looking after games

| # | Feature | Why | Step, size | Check first |
|---|---|---|---|---|
| 10 | **Why did it crash?** Built 2026-12-29 (D-222), from Windows' own log; the logs of Unreal and Unity are not read yet. One plain sentence with the evidence below it | FrameFault (MIT, Rust, November 2026) reads Windows' event log and the logs of Unreal and Unity, no administrator needed. SUL only had notes about its own crashes | 2, M | How many games write a log of their own instead |
| 11 | **Clean-game check.** Which files in a game's folder did Steam not put there? | Left-over mod files stop Helldivers 2 from starting. Steam's own manifests on the PC name every file with its checksum; `steamroom` (MIT or Apache) reads them | 4, M | Whether the manifests of installed games are complete on his PC |
| 12 | **Mod detective.** A mod breaks the game: SUL switches half of them off, he plays, answers yes or no; 30 mods take five rounds | Players do this by hand; only Minecraft has a tool | 4, S | Undo of mod sets must be solid first |
| 13 | **What changed?** "It worked yesterday": one list of game updates, driver, Windows updates, mods and settings since the last good session | All of it can be read without administrator rights | 2, M | – |
| 14 | **Ready at eight.** An hour before he usually plays: updates done, space, controller battery, anti-cheat service. No warm-up by the clock: the owner starts that himself (D-208) | Joins 1 and 3 | 4, M | Waking the PC needs S3 sleep; ask before it wakes anything |
| 15 | **Finish, then sleep.** SUL waits for Steam's downloads and puts the PC to sleep | Steam's manifests say how far a download is | 2, S | – |
| 16 | **Tidy up after play.** Store programs a game opened are closed when it ends | Playnite has it; people like it | 2, S | Off by default; never Steam while it downloads |

### Playing

| # | Feature | Why | Step, size | Check first |
|---|---|---|---|---|
| 17 | **Mission diary for Helldivers 2.** SUL reads the results screen: planet, difficulty, kills, deaths, accuracy, samples; personal bests and trends | The game keeps totals, not single missions. The one tool found (MLHD2) is typed in by hand. It only looks at the picture, as recording programs do | 6, M | The text reader on his real screens |
| 18 | **Second-screen board.** Elite Dangerous: route, fuel, cargo, warnings. Helldivers 2: Major Order and front. Both: temperatures, frame rate, clip state | Elite writes an official journal for tools (`ed-journals`, licence to check; EliteAssist as an example). More than 30% of Overwolf's users have several screens | 6, M | The Helldivers address is unofficial and asks for a contact address: his choice. No graphics acceleration beside a game |
| 19 | **Elite clips from the journal.** Exact moments (destroyed, bounty) with no screen reading | Same journal | 5, S | – |
| 20 | **Quick open.** One key, two letters, Enter | Fastest way to a game, a clip or a setting | 2, S | A shortcut for the whole PC is a new permission: his yes |
| 21 | **Where was I?** A note to himself on each game's card, typed or spoken when he stops; shown when he returns | Helps most after weeks away | 2 (spoken: 9), S | – |
| 22 | **I have 40 minutes.** A pick that fits the time and the mood; or the backlog one card at a time, left or right | Free web tools do it with a public profile; SUL can do it on the PC | 2, S | Session lengths come from `sul-stats` |
| 23 | **Other stores.** Epic, GOG, EA, Ubisoft, Xbox, Battle.net, Amazon, itch.io | Playlite (MIT, Tauri 2, Rust and React, very close to SUL) already finds them | 2, M | Finding and starting only; no accounts |
| 24 | **Screenshot shelf.** Every screenshot from Steam, NVIDIA and Windows, by game | 0 hits in the plan | 5, M | – |
| 25 | **The PC's own record.** Heat over months ("time to dust the fans"), drives, a program that suddenly writes a lot (two graphics drivers of 2026 wrote up to 30 GB an hour), and "what would a new part give me?" from his own numbers | Built from what steps 7 and 8 measure anyway | 8, M | Graphics driver tools give most of it without an administrator |

Lower down, kept for later: a button "What can we play together?" (what each game can do is known since D-224); remembering volume and sound device per game; power cost per session; a home app for Windows' Xbox mode (needs a signed package); hours to finish a game; price alerts; settings finder (FrameForge, MIT, tries it).

## 4. What this changes for steps that are already planned

- **Step 7 and the tweak list (Ch. 13):** "standby memory cleaning" and "SysMain suppression" must not be offered as gains. That memory is Windows' file cache: emptying it throws away the very files that make games load quickly. One test found no difference on 16 GB and a much slower PC on 4 GB.
- **Step 7, updates:** done 2026-12-29 (D-209): Tauri 2.12 with Rust 1.90. SUL refuses every camera, microphone and location question of the page. The two known holes in Tauri of 2026 were already closed in 2.11.6. All 637 building blocks were checked against the public OSV list on 2026-12-29: nothing open in the program itself that matters.
- **Step 9, voice:** Whisper is the wrong tool for listening live (24.7% wrong words when fed in pieces, against 8.2% for NVIDIA's streaming Nemotron 0.6B in the same Microsoft study). For English commands Moonshine v2 Small is the light choice (123 million parameters, 7.8%, MIT). To speak: Phonon 31m (Apache-2.0, a Rust library, a 65 MB file, starts within milliseconds on a processor; listeners preferred it to Kokoro). Leave its voice-copying script out: that refusal is structural. Piper is GPL now.
- **Step 10, J.A.R.V.I.S.:** D-031 turned mixture-of-experts models down as a poor fit for the memory budget (D-167 kept only small experts of SUL's own). That has changed: Qwen4-35B-A3B (Apache-2.0, December 2026; uses tools, understands pictures) keeps its parts in the PC's normal memory and only the busy ones on the graphics card. With llama.cpp, which D-195 already puts inside `sul-ai.exe`, one user reached about 40 tokens (word pieces) a second on an 8 GB RTX 2070 Super, another 17 on a 4 GB card, and old four-core processors alone made 6. Strata (MIT) is faster, 57 to 77 on 8 GB cards and 98 on exactly this card (Linux, a stronger processor, no screen attached), but it is a separate program that is not signed and answers on a local port, which D-195 rules out: a yardstick, not a part. **The brain rule stays:** a release only ever has SUL's own model. Qwen4 may be the stand-in on his PC until then, and its licence allows SUL's own model to be made from it, which counts as ours by his answer. Plan: the large model outside games; during a game a small one, or the processor alone, so the game keeps the graphics card. Ask before the download of about 35 GB.
- **Step 4, Helldivers 2:** cosmetic mods work again since hotfix 7.2.3 (2026-11-11), "never officially supported"; gameplay mods are forbidden and can cost the account. Update 8.0.0 came on 2026-12-08. Mod managers copy numbered patch files into the game's data folder; the last one wins.
- **The start:** done 2026-12-29 (D-214): Windows leaves SUL's window out of the picture until it is painted. Tauri 2.12 alone did not end the white frame on his PC (D-209, D-213).
- **Page engine care:** Epic's launcher uses the same engine and was reported to grow to 21 GB in a day. SUL should reload its page when it has been minimised for long and holds more than about 600 MB.
- **CI:** a run takes about 3.5 minutes, not 16 (card 06).

## 5. His choices (one at a time)

| | Question | Claude's advice |
|---|---|---|
| G | Which new feature first? | Answered 2026-12-29: the warm-up (D-206). Next advice: the after-the-update card (3) |
| H | May SUL download Qwen4 (about 35 GB) to his PC as J.A.R.V.I.S.'s stand-in until SUL's own model is trained? | Yes, when step 10 starts |
| I | A shortcut that works everywhere on the PC (20)? | Yes |

The six questions of note 0042 stay open; B (the opening picture) is built at 0.8 s and can be changed back in one line.

## 6. Not proven

Everything in section 3 is an idea with evidence from elsewhere, not a result of SUL's. What only the owner's PC can show: the gain of the warm-up for each game, the speed of Qwen4 on Windows with screens on the same card, and whether Steam's manifests are complete. Pages read as stored copies may be some weeks old; read a source again when its step starts.
