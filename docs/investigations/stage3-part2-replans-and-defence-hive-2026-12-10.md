# Stage 3, part 2 (2026-12-10 to 11): a flag, the parked ideas re-planned, the defensive hive, the self-checks

Part 1 was the 33 proposals (`improvement-proposals-2026-12-09.md`). This part answers the owner's replies of 2026-12-10 (decision 0029, D-180): finish the plan rewrite before any compiler code; take the self-checks first; keep everything that has no attack code; and design **defensive** logging in the hive that records breach types and programs and what to do about them. Nothing here is built except what section 4 says. Every number marked "my arithmetic" is a calculation from stated assumptions, not a measurement on the rig.

## 1. A flag the owner asked for: the inherited plan holds an offensive module

The owner's rule (2026-12-10): if something in the plan needs red-team or attack content, flag it and skip it. While reading Ch. 14, Claude found that **the plan Claude inherited from the supplied spec (not something earlier Claude sessions added) contains `sul-security-toolkit`**, release R3, 74 mentions in `SUL-ARCHITECTURE.md` (Ch. 1, 8, 12, 14, 15 section 2.6 and 15.7, Ch. 16), plus gate rows, guards and Tier 1 events. **No code, config or test exists for it** (searched `crates`, `xtask`, `src-tauri`, `ui/src`, `.github`: one text string in `sul-compat`'s table of unbuilt items).

| Item in the plan | What it is | Claude's reading under D-179 |
|---|---|---|
| A.141 Shannon "autonomous pentester (white-box, exploit-driven)", the `pentest_app(target_url)` agent tool | An AI that attacks a web application | **Out** (the dropped class) |
| A.142 hashcat wrapper, nuclei wrapper, mitmproxy interception | Password cracking, a vulnerability scanner, a traffic-interception proxy | **Out** |
| A.184 "WiFi security audit tool" (`aircrack-ng`) | Wireless attack tooling | **Out** |
| A.163 WASM isolation for the security toolkit | Exists only to contain the above | **Out** with them |
| A.151 automated vulnerability remediation | Patches what the tools above find | **Out as written** (its input is the tools above); a defensive version fed by SUL's own checks (section 4) is possible |
| Tier 1 events `security:enable_*`, toggles `[features] security.*`, Ch. 1 step 4.22, the Ch. 12 toolkit check, the Ch. 14 matrix row | The switches and checks around the module | **Out** with it |
| A.193 "Zero-Breach offline spyware IOC scan" (offline signatures, no upload, never auto-deletes) | A defensive scanner | **Keep.** It is the natural seed of section 3 |
| A.150 "agentic code review and binary audit", Ghidra MCP | Reads code and compiled files; Ghidra is a reverse-engineering tool that is also what malware analysts use, and the owner dropped "malware samples" | **Owner decides** |

Removal from the text is Stage 4 (Ch. 1, 8, 12, 14, 15, 16) and Stage 5 (Brief line 89, the ledger, whose gate rows are append-only and are marked superseded by decision 0029 rather than deleted). Until then the text stays as written and nothing is built from it. This is not a licence or a hardware question.

## 2. The four parked ideas, re-planned (D-167 said these four are re-planned in Stage 3)

All four keep the rule that made them hard: a game running leaves SUL at most 3 GB of video memory (Brief section 7.5), the first own model is 118 to 254 million parameters (Ch. 19), the rig is 8 GB, 64 GB RAM, 6 cores. Each ends with the **gate** that decides it.

**D-035, 64K context for combat.** The old rejection: about 6 to 7 GiB of cache at 64K in 16-bit for the open 2B model (106 KB per token, my arithmetic from the ledger's figure). Three routes, run as a three-way trial (D-173):
- **A, own small model with a 3:1 local-to-global attention mix** (Ch. 19 section 19.5). Cache of the global layers at 64K, 16-bit, from the per-token figures in `soup-models-estimates-2026-12-09.py`: XS 101 MB, S 201 MB, M 336 MB, L 403 MB (8-bit halves these). Fits the 3 GB ceiling with room to spare *if* the model can use 64K, which is a training question, not a memory one.
- **B, the open 2B model with a compressed cache.** 64K at 8-bit is 3.25 GiB and at 4-bit 1.62 GiB (my arithmetic), the latter plus about 1.4 GB of weights is already at the ceiling. Only a stronger cache compressor (the ledger names STAR-KV, claim unverified here) makes this fit.
- **C, retrieval instead of raw context**: keep the 2K to 16K windows and pull passages from the archive (proposal 34's neighbour, Ch. 11 `.sularc`).
- **Gate:** accuracy at long context on SUL's own tool-and-combat tasks, with measured footprint inside the ceiling. Compatible: profiles and router stay; no claim until measured.

**D-031, mixture of experts.** The old rejection was a tier-budget mismatch, not a flaw of the technique. Re-planned as **research on a small own model whose experts live in the 64 GB of system RAM**, with the trunk and the few active experts on the card. The arithmetic that decides whether it is worth trying: a 20 to 40 million parameter expert at 4.89 bits is 12 to 24 MB; copying one over PCIe at the *theoretical* 15.75 GB/s (generation 3) or 31.5 GB/s (generation 4) takes 0.4 to 1.6 ms (my arithmetic; the board's PCIe generation is unconfirmed, and real rates are lower). Many copies per word would be too slow, so the design lives or dies on keeping the hot experts resident. **Gate:** at equal video memory, beat a dense model on SUL's task suite at 30 or more words a second beside a game. Compatible: experts belong to one checkpoint, so the one-model rule of D-033 holds.

**D-033, ensembling for combat.** Stays rejected as ensembling; re-planned as **one trunk with several small heads** (and swappable adapters per profile): a tool-call head, an action head, and a small *verifier head* that gives a cheap second opinion from the same trunk. Heads are megabytes, so the ceiling holds and D-002's single-checkpoint design stands. **Gate:** on SUL's tool suite (trial T2), heads match separate models' pass rate within a stated margin, and the verifier head catches a measured share of bad tool calls.

**D-024, desktop-overlay streaming.** Re-planned for release R4 on SUL's own video and transport code (Soup Media). Shape: capture through the operating system's own screen-capture interface (no hooking, so kernel anti-cheat titles are untouched), encode on the card's separate video engine (documented generally; **its effect on frame times on this rig is unmeasured**), send over an own encrypted transport with pairing. Kernel code and the declined libraries stay declined (D-014, D-015, D-027). The emulation Share-Play stays R1. **Gate:** end-to-end delay, CPU use and the game's frame times with and without streaming, measured on the rig; a three-way trial of the transport when R4 starts.

## 3. Proposal 34: a defensive breach-and-response hive (the owner's request)

**What the owner asked:** instead of attack tooling, a hive that SUL creates and updates, where the application can log certain types of breaches and programs, and what can be done in response. The application was never meant to attack; it defends.

**What already exists.** Ch. 14 section 14.13.5 logs incidents to `sul-hive-mind` (tampered files, hooks, RWX regions, foreign threads, image hollowing, live-code refusals, vault tamper and decoy access, quarantined files with hash and source, malicious mod patterns, model and LoRA tampering) with a privacy rule (hashes, reasons and event types only; no contents, no user paths). `sul-watchdog` already writes a hash-chained local threat log, refuses to append after a break, and **reports and never acts**. The owner's rules: known-harmful alterations are handled automatically, unknown ones manually; the hive-mind AI and Jarvis may add to the known-harmful hash list. **What is missing is the response half**: the log says what happened, nothing says what to do.

**Design (Claude's call, for the owner to overrule): the Defence Ledger, three layers, data not code.**
1. **Local ledger, always on, offline.** Each incident type from the list above becomes an entry: *signal class* (a closed list), *what SUL saw* (types and hashes only, never contents), *severity* (confirmed violation or suspicious signal, kept distinct as the project rules require) and *response* (a playbook id). Stored in the existing hash-chained threat log; nothing leaves the machine.
2. **Signed incoming feed, read-only.** Known-harmful hashes, known-bad program families (the A.193 spyware indicator list is the first content) and **response playbooks**, updated by the maintainer (the owner) and proposed by the hive-mind AI, signed with the existing release chain, fetched through the hive fetch that is already declared (no new network surface). A playbook is **data**: a plain-language "what happened, what to do" text for the user plus a closed list of safe automatic actions SUL already has (quarantine the copy, restore from the signed baseline, re-verify, roll back a mod, refuse to launch, ask the user). A playbook cannot contain code or a new action, so the feed cannot make SUL do anything it could not already do. Known-harmful matches act automatically; unknown ones ask (the owner's rule). AI-proposed additions need the owner's approval before they are signed.
3. **Outgoing reports, opt-in, default off.** If the owner ever wants breach types shared back, the report is built with the `sul-crash` share-safe rules (previewed, digest-bound approval) and carries only signal class, hash and version. The owner decides whether layer 3 exists at all; layers 1 and 2 stand without it.

**Route: own** (it extends Ch. 14 and `sul-trust`; the installed-package inventory idea of proposal 27 and the A.193 scan feed it). No trial needed: it is a data design with no performance question. **Gate:** every signal class has a playbook; a playbook cannot name an action outside the closed list (a test over the feed); a tampered feed is refused (signature test); a match on a made-up hash triggers exactly the documented response. **Open for the owner:** whether layer 3 exists; whether SUL keeps a user-readable "what happened" screen; who may sign (only the owner, or also the hive-mind AI's proposals after approval).

## 4. The self-checks (the owner's first pick, proposals 29 and 26)

- **Dependency audit and licence check, `cargo-deny`.** Config only, no Rust code written: a `deny.toml` for the Windows target covering known vulnerabilities, licences (the licence ledger's rule: strong copyleft never in the shipped product), banned or duplicate crates and unknown sources. See the result in decision 0029 section 4 (what it found on the real dependency tree, and whether it runs in CI).
- **Fuzzing SUL's own parsers.** Real fuzzing needs the nightly compiler and new third-party crates, neither of which can be installed here and both of which are the owner's call. A **no-new-crate step** is possible on the stable compiler: tests that feed each parser (IPC frame, ring slot, quarantine record, manifest, configuration, watchdog baseline, the share-safe scanner) a fixed-seed stream of random and mangled bytes and require "no panic, no hang". It adds tests to existing crates (the freeze forbids new product crates, not tests); **proposed, waiting for the owner's go.**
- **Network-use view (sniffnet).** Nothing in SUL touches the network yet (`sul-net` is empty), so there is nothing to compare against. Until the first network code arrives, this is a manual check the owner can run: start sniffnet, start SUL, compare against the declared list. The own-versus-adopted trial starts with the first real network call.

## 5. Open for the owner

1. The toolkit flag (section 1): confirm "out" for the whole offensive group, and decide A.150 / Ghidra MCP.
2. Proposal 34: layer 3 or not; the "what happened" screen; who signs.
3. The no-new-crate fuzz step (section 4): go or not.
4. Stage 4: the go to start rewriting Ch. 1 to 17 one at a time (the owner's order is plan first, compiler after).
5. Still waiting on the owner's PC: the smoke-test printout (T0), the 2 TB drive and Windows version.
