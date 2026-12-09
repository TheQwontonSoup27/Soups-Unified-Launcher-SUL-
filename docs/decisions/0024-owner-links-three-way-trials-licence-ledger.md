# 0024 — The owner's message of 2026-12-08: 298 links, the three-way trial rule, "do not force open source", and re-applying licence refusals

Date: 2026-12-08 (the owner's message: 17:17 Toronto time; sent again 2026-12-09 01:14). Documents only; no change to the Rust workspace. The links are in `docs/references.md` section 12; the reading of them is `docs/investigations/owner-links-2026-12-08.md`.

## 1. What the owner said

| Point | The owner's words (short) | Effect |
|---|---|---|
| The rig, the automation question, no licence, a visitor notice, the go for Stage 2 | The same paragraph as 2026-12-07 (decision 0023) | Already answered; no change (section 2 repeats the one open item) |
| Composio | "utilize the plugin I just added, its called composio mcp" | Used for tool discovery; paid runs are asked about first (section 6) |
| Open source | "do not force open source code" | Read two ways, both honoured (section 4): SUL need not adopt open-source code where own code is better, and SUL is not made open source by what it uses |
| The updated handoff | "read the updated handoff ... I had Copilot write that" | **The Copilot-written update was not found**; the repository's own `HANDOFF.md` (the 2026-11-20 version) was read (section 6) |
| Links | 298 links "to utilize in any ways possible"; a link is useless only if it is "simply ads that don't do anything"; "add every link" | Every link is listed (references section 12) with a class and a verdict |
| Licence refusals | "make sure that a link that has been declined through licence get reapplied" | Section 3 |
| Fair use, never sold | "this is all completely legal and fair use, I will never sell this as a product" | Recorded as the owner's statement; it lets the non-commercial class through; two cautions in section 3 |
| Tools | "use any tool you can use" | Done within the rules of section 6 |
| **Three versions at once** | When it is unclear whether to write new code or use existing code: write it in our own code, in the code it was originally made in, and perhaps a fastest alternate; test them side by side and decide one by one when the whole app is compiled | Section 2 (D-173) |

## 2. The three-way trial rule (D-173)

The rule is written into Ch. 18 section 18.15. In one paragraph: when the choice between writing and adopting is unclear and matters, build up to three versions (A own Soup Code, B the original code in its own language, C a fastest alternate), test them on the same inputs and tests on the owner's rig, measure speed, memory, video memory, CPU, size, security and licence class, throw out any that fail a test, and decide module by module when that module is joined into the whole application. **Claude's calls, open to overrule:** trials are not run for settled adoptions (zstd, GGUF), for glue, or when the choice is not unclear; a rough cut of each version comes first and only the winner is polished; a trial version in Rust, C or C++ is not a product crate, so the Rust freeze (D-166) holds, and if it wins it enters through the compatibility layer with the owner told; the first trial is the Soup Models trainer (own, nanochat as written, nanochat-rs or own kernels).

## 3. The licence ledger and re-applying licence refusals (D-174)

Ch. 18 section 18.16 sets the classes. **"Re-applied" is read as:** a licence refusal stops being a reason not to trial something and becomes a check at the point where the owner picks the licence and the product is put together. Section 4 of the investigation lists each earlier licence refusal (libobs-rs, Smelter, Twenty and FinceptTerminal, MobileLLM-R1, BLT, Liquid LFM2, the Gemma family, cmix) and where it now stands. The structural refusals (kernel drivers, anti-cheat bypass, voice cloning, game hooking) are not about licences and stay.

**Two cautions, for the owner to weigh (not legal advice):**
1. **Fair use is not a licence.** It is a defence a court judges after the event. Code with no licence file still may not be copied; an own version of the idea is fine, or the author can be asked.
2. **"Never sold" does not remove copyleft.** The GPL and AGPL apply when a copy is handed to anyone, sold or free. While SUL stays on the owner's PC nothing is owed. If SUL is ever given to others, GPL code inside it would require the whole to be offered under the GPL, which cannot sit beside "all rights reserved" (decision 0023). So GPL and AGPL code may be trialled now, and joining the shipped product waits for the licence choice.
Non-commercial code and weights fit "never sold"; they bind the owner later: nothing derived from them can ever be sold.

## 4. "Do not force open source"

Two readings, both honoured. (a) **SUL is not forced to use open-source code:** the adopt-or-own rule (D-168) already says own code where it is measurably better; the three-way trial makes that a measurement. (b) **SUL is not forced to become open source:** the licence stays undecided and all rights stay reserved (D-172); the ledger keeps strong-copyleft code out of the shipped product unless the owner chooses otherwise. If the owner meant something else, they should say.

## 5. The links

298 links; 224 are GitHub projects, 74 are account pages, topic pages, advertisements, articles and sites. Counts by class and the reading are in the investigation. In short: 190 have some use (the main yield is for Soup Models: nanochat, nanochat-rs, llama.cpp, Medusa, teacher-model candidates; then agent memory, scraping, game-editor tool servers, media and UI libraries, defensive network tools); 24 are in the list but **not applied** because they profile named people or are attack tools (investigation section 6); 84 have no use found, mostly advertisements and unrelated projects with the same names. Sixteen links had advertising tracking tails, which were dropped.

## 6. What could not be done, and what is open

* **The updated handoff was not found.** `HANDOFF.md` in the repository is the old one (written 2026-11-09, trimmed 2026-11-20); it was read, and its rules (commit with explicit paths, say what was only tested in the container, a resent message already done gets one line) are followed. No newer handoff is on any of the repository's 15 branches, in its pull requests or issues, or among the files attached to this session. The owner should paste it or attach it. Composio's GitHub tool has no connection yet; a connection would let Claude look in the owner's other repositories if that is where it lives (the owner decides).
* **Composio:** used to see what it offers. Its instant web fetcher bills the owner (about $0.003 a page, $0.007 a search); nothing was spent; Claude asks before any paid or bulk run.
* **Not opened:** 64 account, topic and advertisement pages (their rows say so).
* **Still open from decision 0023:** the 2 TB drive and the Windows version; the lower-tier reading; the test route; running the smoke test on the 3060 Ti (idle and beside a game) and returning `smoke-result.txt`; limits on outside pull requests.
* **Stage 2** continues (Ch. 19), informed by these links.
