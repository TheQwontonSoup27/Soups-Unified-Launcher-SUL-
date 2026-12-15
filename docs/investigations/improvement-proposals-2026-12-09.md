# Improvement proposals, 2026-12-09: a sweep of the architecture against the owner's 298 links

The owner asked, after Ch. 19 was written: "look through references and suggest ways we can improve the application, optimize it, add features or even full on modules, do not worry about development time." This is the opening sweep of Stage 3 (SESSION_STATE.md: "re-plan the rejected and parked ideas, sweep every module for improvements"). **Nothing here is built.** Each item is a proposal: what it is, where it would land (chapter), what route it takes under the owner's rules (adopt through a compatibility layer / mimic the idea in own code / own from scratch / a three-way trial, D-168 and D-173), and a short note on why. "Development time" is left out of the weighing, as asked; what is weighed is whether the thing earns its place under the owner's standing priorities (fastest, most performant, least VRAM/RAM/CPU, most optimal AI, security) and the licence ledger (decision 0024).

The pentest, red-team, Wi-Fi-attack and person-finding tools are **not** in this document. They were held out by D-177 and D-178; on 2026-12-10 the owner dropped that whole class from the plan himself (D-179, decision 0028), so there is nothing left in dispute. Proposal 29 and the items it names (fuzzing, dependency auditing, the network-declaration view) are ordinary defensive checks of SUL's own code and are not part of what he dropped; he is asked whether to keep them. See `docs/investigations/owner-links-2026-12-08.md` sections 9 and 10.

**Proposal 29 is done, not just proposed**: `SUL-ARCHITECTURE.md` Ch. 16 §16.20 is written (decision 0027). What remains for Stage 3 is the `xtask`/CI wiring (the `security-audit` subcommand and the fuzz harness crates), not the documentation.

Every item below cites the link it came from; the link's full reading (licence, what it is) is `docs/references.md` section 12 and `docs/investigations/owner-links-2026-12-08.md` section 5.

## How to read a proposal row

- **Route: adopt** — use the project unmodified or through a thin compatibility layer, keeping its notice (permissive licence only).
- **Route: mimic** — study the idea or the measured numbers and write an own version in Soup Code; nothing is copied.
- **Route: own** — build from scratch; the link is context or a yardstick, not a dependency.
- **Route: trial** — a three-way trial under D-173 because it is genuinely unclear which of the above wins; a rough cut of each, measured on the rig, one winner joined.
- **Route: reference** — read for the idea only; no code path at all (common for no-licence or copyleft projects, or where the fit is loose).

## Ch. 01 — Core Platform

1. **The launcher's own downloader.** `myominnoo/pelican-down` (no licence; pure-Rust segmented/resumable download manager) is a reference for resuming large game and mod downloads reliably — pause, resume, parallel segments, checksum on completion. **Route: mimic** (no licence file, so the idea only; Soup's own downloader already needs this for game installs and mod packages).
2. **A minimal local server pattern.** `maximmasiutin/TinyWeb` (no licence; tiny Windows web server in C++) is a size/approach reference for any place SUL serves itself a local page (the overlay's WebView content, a local API for companion tools). **Route: reference** — Soup's own HTTP serving is written from scratch regardless; this just confirms a tiny server is a reasonable size target.

## Ch. 03 — Game Library, Virtualization Core, and Mod Toolchain

3. **AI-assisted mod building, driven through a game editor's own MCP server.** `ivanmurzak/Unity-MCP` and `CoplayDev/unity-mcp` (Apache-2.0/MIT), `chongdashu/unreal-mcp` and `ChiR24/Unreal_mcp` (MIT), `hi-godot/godot-ai` and `IvanMurzak/Godot-AI-Terrain3D` (MIT/Apache-2.0) all show the same idea: an MCP server inside the game engine's own editor, so an AI assistant can read and change a scene, a material, a terrain, a quest graph — by calling the editor's own API, not by poking at file formats blind. This is a strong fit for SUL's mod toolchain: a modder using SUL's AI assistant to edit a mod project in Unity/Unreal/Godot, the same way these projects let Claude or another model edit a scene. **Route: mimic** (the pattern, not the code — these are per-engine servers; SUL would write its own thin MCP bridge per engine, reusing the public editor APIs those projects already proved reachable this way). Worth a dedicated subsection in Ch. 03 if the owner wants modding assistance as a named feature.
4. **Mesh and navigation references, if SUL ever renders 3D itself** (a mod preview, a terrain editor pane): `zeux/meshoptimizer` (MIT) for vertex/index compression and LOD generation, `recastnavigation/recastnavigation` (Zlib) for navmeshes, `jrouwe/JoltPhysics` (MIT) for rigid-body physics, `TokisanGames/Terrain3D` (MIT) for a terrain system reference. **Route: trial for meshoptimizer specifically** (A own compressor, B meshoptimizer through a compatibility layer, C a fastest alternate) since asset compression is a concrete, measurable win for mod package size; the rest stay **reference** until SUL actually needs in-process 3D rendering, which nothing currently in the plan calls for.
5. **Emulation-frontend references.** The GPL "Victory"/"LNX-xsp" family (Xbox-Series-software-on-Windows frontends, run from files the owner supplies) are architecture references only for how a compatibility-layer frontend is structured — GPL means tool-only, never linked in. **Route: reference.**

## Ch. 04 — Audio Pipeline and Voice Stack

6. **Local voice-assistant loop patterns.** `glensk/my-stt-tts` and `sancliffe/ollama-STT-TTS` (Apache-2.0) are small, fully-local speech-to-text/text-to-speech loops; `t0mer/tts-stt` (Apache-2.0) is a similar small web app. All three are patterns for SUL's own voice pipeline (wake word or push-to-talk → local STT → local model → local TTS), not dependencies. **Route: mimic.**
7. **Text-to-speech only, never cloning.** `BernieTv/ElevenLabs-Clone` (MIT) is a self-hosted voice studio; its voice-cloning half is out (the structural refusal, CLAUDE.md, stays absolute), but its plain multi-voice TTS half is a reasonable reference for a local TTS service shape. **Route: reference**, TTS-only.
8. **Meeting/voice transcription, low priority.** `vexa-ai/vexa` (Apache-2.0) and `vivek-nexus/transcriptonic` (MIT) show live transcription patterns; relevant only if SUL ever adds a "transcribe what I'm saying to a teammate" feature, which is not currently planned. **Route: reference, parked.**

## Ch. 06 — Broadcast Engine

9. **Automatic highlight clipping.** `artbyjazi/autoclip` and `zhouxiaoka/autoclip` (both MIT) are local-first AI video clippers that find and cut the best moments from a recording. This is a genuinely new feature SUL does not have yet: after a capture session, an own small model scores segments (kill, clutch, laugh, whatever the game and the owner's own highlight model define) and the broadcast engine renders clips automatically. **Route: mimic for the pipeline shape, own model for the scoring** (this is exactly the kind of narrow task a tiny own-trained classifier is good at, matching the Ch. 19 philosophy). Proposed as a named feature: "Auto-clip" in Ch. 06.
10. **A free, scriptable video editor to study or adopt pieces of.** `opencut-app/opencut` and `storytold/effectcraft`/`aflahzaman/effectcraft-opensource-aftereffects-alternative` (all MIT) and `kumoproductions/mcp-aftereffects` (MIT, drives After Effects by MCP — a pattern for driving a real editor from an agent, same idea as item 3 above but for media) give real, permissively-licensed editing code. **Route: trial for the editor's rendering core** (A own Soup Media renderer, B adopt pieces of OpenCut/EffectCraft through a compatibility layer, C whichever profiles fastest) if the owner wants in-app clip editing beyond auto-clip; otherwise **reference** for now.
11. **Faster clip export.** `mattdesl/gifenc` (MIT, fast GIF encoder) is a small, concrete win for exporting short clips as GIFs for sharing; worth adopting directly given its size and permissive licence. **Route: adopt** (or mimic in Soup if the dialect doesn't yet have a GIF encoder and one is wanted natively).

## Ch. 07 — Overlay Architecture

12. **Web UI/animation libraries for the overlay's WebView content.** `mrdoob/three.js`, `pixijs/pixijs`, `darkroomengineering/lenis`, `juliangarnier/anime`, `pmndrs/react-spring`, `konvajs/konva`, `jonobr1/two.js`, `tweenjs/tween.js`, `jeremyckahn/shifty`, `phaserjs/phaser` (all MIT) — standard, well-licensed choices for whatever the overlay draws (HUD elements, transitions, a mini-game-like widget). **Route: adopt**, picked per actual need rather than all at once; no proposal to use all of them, just a known-good shelf.
13. **A non-WebView lightweight overlay element.** `DEEIX-AI/cpui` (Apache-2.0, Rust, renders natively on the CPU, no GPU, 27 MB idle, verified on Windows/macOS/Linux) is a serious candidate for any overlay element that should not cost a WebView's memory and GPU footprint — a small HUD widget, a quick settings popover, a status toast. **Route: trial** (A own Soup UI toolkit, B cpui through its Rust crate during the trial window, C plain Win32/Direct2D) — this is exactly the kind of "unclear whether to write or adopt" case D-173 exists for, and cpui's own numbers (0.1 ms per 800×600 frame, 27 MB idle) are a real yardstick to beat or adopt.

## Ch. 08 — Vision, Search, RAG, and Multi-Modal Assisted Control

14. **Multimodal retrieval for the archive and in-app search.** `hkuds/rag-anything` (MIT) is a framework for retrieval across mixed content (text, images, tables); its approach is a pattern for Ch. 11's archive search and Ch. 08's own RAG, not a dependency to pull in whole. **Route: mimic.**
15. **On-screen text translation, screen-reading half only.** `HIllya51/LunaTranslator` (GPL) and `VUILabsAI/Luna-Translator` (Apache-2.0) both do OCR-plus-translate overlays for games; LunaTranslator's game-hooking half conflicts with SUL's no-hook rule and is GPL besides, so it is reference only, but the pattern (screen-region OCR → own small translation model → overlay the result) fits Ch. 08's OCR work and Ch. 07's overlay without any hooking. **Route: mimic the screen-reading half only; never the hook.**

## Ch. 10 — Local AI (agents, memory, tool use)

16. **Context compression — a direct hit on the owner's own stated priority (fewest tokens).** `headroomlabs-ai/headroom` (Apache-2.0) compresses tool output, logs and history before it reaches a model, with its own measured 21-57% reduction on real agent scenarios and 90%+ on repeated structured data, running entirely locally with no network call. This is a stronger, more concretely measured idea than the LLMLingua mimic already in the survey (D-170), and it is Python/TypeScript, not Rust, so it cannot simply be linked in. **Route: trial** (A own Soup compressor built on the same idea — pattern-align repeated content, protect rare "signal" lines like the FATAL-line example — B a compatibility shim around headroom's algorithm description if its approach is reusable without copying its code, C LLMLingua's token-pruning approach as the alternate). This should be one of the earlier Ch. 19/Ch. 10 trials, since it compounds: every token saved is saved on every call to every own or teacher model.
17. **An assistant memory layer.** `mem0ai/mem0` (Apache-2.0) and `supermemoryai/supermemory` (MIT) are both memory-layer libraries for agents (their own benchmark numbers are unverified, not reproduced here). **Route: trial** (A own memory store matched to SUL's own small models and token budget, B mem0's approach, C supermemory's approach) only if SUL's assistant needs cross-session memory beyond what Ch. 14's hive-mind design already covers; check Ch. 14 first so this doesn't duplicate an existing design.
18. **A tool registry pattern.** `HKUDS/CLI-Anything` (Apache-2.0, wraps arbitrary command-line tools as agent-callable tools) is a pattern for how SUL's own AI exposes its internal capabilities (launch a game, start a capture, run a scan) to itself in a uniform way. **Route: mimic.**
19. **Agent-trust testing idea.** `ifixai-ai/ifixai` (Apache-2.0, tests whether an agent can be trusted to do its job within rules) is a pattern for Ch. 14's verifier gates and `sul-trust`'s own test suite — not a dependency, a test-design idea. **Route: mimic.**
20. **Multi-agent framework patterns, reference only.** `microsoft/autogen`, `foundationagents/metagpt`, `crewAIInc/crewAI-examples` — all patterns for how a team of specialised small models might coordinate, relevant only if Ch. 14's hive-mind design wants a second opinion on its own shape. **Route: reference.**

## Ch. 11 — Data Pack Strategy and .sulpack Format

21. **An adaptive page extractor.** `d4vinci/Scrapling` (BSD) adapts to a site's layout changes automatically; a real trial candidate for the daily packet's own fetchers. **Route: trial** (A own extractor, B Scrapling through a compatibility layer, C a fastest alternate) — BSD is clean enough to adopt outright if it wins.
22. **Source candidates for the daily packet.** `public-apis/public-apis` (MIT, a maintained list of free public APIs) as a source of concrete, licensed API endpoints the digest can pull from; `huginn/huginn` (MIT, agents that watch the web and act) as the pattern for the digest's own watch-list jobs. **Route: reference for huginn (own implementation); adopt public-apis as a curated input list, not code.**
23. **Firecrawl stays a separate service only.** AGPL, so never linked into SUL; its pay-per-use API through Composio remains available for occasional, owner-approved bulk fetching, never run automatically. No change from decision 0024.

## Ch. 13 — Hardware-Tailored Integration and Advanced Optimization

24. **A hardware-tailored model picker — this chapter's own idea, already proven elsewhere.** `huggingbay.xyz` is an independent catalogue of open models filtered by what fits the viewer's own RAM/VRAM, with licences shown per model and a free desktop app. This is close to exactly what Ch. 13 wants for choosing which own or teacher model variant to run given the current machine and whether a game is running. **Route: mimic** (no code to adopt — it is a hosted catalogue, not a library — but its filtering idea, shown per-model licence included, is worth building into SUL's own model-selection logic).

## Ch. 14 — Autonomous Hive-Mind and Safety Protocol

25. **Browser-driving agent patterns, parked.** `browserbase/stagehand` (MIT) and `browser-use/browser-use-pi` (MIT) are real, permissively licensed libraries for an agent that drives a real browser (clicking, filling forms, reading pages). Relevant only if SUL ever wants an in-app feature like "check the store page / patch notes for me" beyond the existing fetch-based daily packet. **Route: reference, parked** — nothing currently in the plan calls for live browser automation, and it is a meaningfully larger security surface than a fetch-only digest.

## Ch. 15 — Sensing, Security, and Handoff Features

26. **A declared-network-surface view — adopt directly, strong fit.** `GyulyVGC/sniffnet` (MIT, Rust, cross-platform network-traffic monitor) is close to a ready-made version of "show the user everything SUL's own process sends and receives," which backs up Ch. 16's "telemetry and uploads are opt-in and minimal" claim with something the owner (or anyone) can actually watch. **Route: trial** (A own minimal monitor scoped to SUL's own process, B sniffnet's approach adopted through a compatibility layer, C a fastest alternate) — likely a quick win given sniffnet is already a finished, permissively licensed Rust project.
27. **An installed-package inventory pattern.** `perplexityai/bumblebee` (Apache-2.0, read-only inventory of packages and extensions) is a pattern for `sul-trust`'s own inventory of what is installed and running, feeding the trust and quarantine layers. **Route: mimic.**
28. **Remote handoff reference, GPL tool-only.** `kunkundi/crossdesk` (GPL) is a lightweight remote-desktop reference for the handoff feature's shape; GPL means reference only, never linked in — SUL's own handoff implementation is unaffected.

## Ch. 16 — Threat Model, Licensing, Anti-Cheat

29. **Write D-177's policy into the chapter itself, not only the decision ledger.** A short, plain section — "how SUL finds its own bugs": `cargo audit`/`cargo deny` in CI for dependency CVEs and licences, `cargo fuzz` targets against SUL's own parsers (save files, IPC, config, mod manifests, `.sulpack`), `cargo clippy`/`cargo geiger` for unsafe-code review, and sniffnet (item 26) for a live view of the declared network surface — so a reader of the architecture sees the actual self-testing plan without having to find D-177 in the decision ledger. **Route: own** (a documentation addition, no new code beyond what items 26-27 and the fuzz harness already need); proposed as the concrete answer to the owner's "find our own vulnerabilities before someone else does" goal.
30. **BlueTeam-Tools as a pointer list, not a dependency.** `A-poc/BlueTeam-Tools` (defensive tools: Sysmon, Nmap used defensively, OpenVAS, Lynis and the like) is useful only as a reading list for whoever sets up the fuzzing/auditing pipeline in item 29 — it names well-known, separately run tools, none of them bundled into SUL. **Route: reference.**

## Ch. 18 — Soup Code

31. **Study material for the stage-0 compiler and the language itself.** `codecrafters-io/build-your-own-x` (tutorials for building a language, a database, a neural network from scratch) is reference reading for whoever writes the stage-0 Soup compiler and the Soup Models trainer; no code is taken. **Route: reference**, already noted in the earlier investigation.

## Ch. 19 — Soup Models

32. **headroom (item 16) belongs here too, as Soup Models' own context compressor**, not only as an agent-memory idea — it is the most concretely measured "fewest tokens" win in the whole link set and should be an early trial, ahead of items that only help readability or convenience.
33. **meshoptimizer-style quantization ideas (item 4) for model weights, not just meshes** — the same quantize-to-small-integer-types idea the project already applies to 3D vertex data is the same idea GGUF and ternary weights already use for model weights; no new action, just confirmation that the pattern SUL is already using elsewhere (Ch. 19's own quantization) rhymes with a well-tested graphics technique.

## Summary table (priority is Claude's read of impact against the owner's own stated priorities; not a ranking of "easy first")

| # | Proposal | Chapter | Route | Why it's worth doing |
|---:|---|---|---|---|
| 16 | headroom-style context compression | 10, 19 | trial | Directly serves "fewest tokens"; compounds on every model call |
| 26 | sniffnet-style declared-network view | 15, 16 | trial | Backs the opt-in-telemetry claim with something checkable; likely a fast adopt |
| 29 | "How SUL finds its own bugs" section | 16 | own (docs) | The real answer to the owner's self-testing goal, without the risk of D-177 |
| 9 | Auto-clip (own scoring model) | 06 | mimic+own | A genuinely new feature, not just an optimisation, fitting the Ch. 19 small-model philosophy |
| 3 | AI-driven mod editing via engine MCP servers | 03 | mimic | A new modding-assistant feature with real, proven prior art |
| 24 | Hardware-tailored model picker | 13 | mimic | This chapter's own stated purpose; huggingbay already proves the filtering idea works |
| 13 | cpui as a native overlay-element trial | 07 | trial | A concrete memory/CPU win for the overlay if it beats a WebView element |
| 21 | Scrapling for the daily packet | 11 | trial | Clean BSD licence; adaptive extraction is a real gap-filler |
| 4 | meshoptimizer for mod asset compression | 03 | trial | Concrete, measurable win for mod package size |

## Open for the owner

Which of these to approve for a trial or a build, in what order; whether Ch. 06's auto-clip and Ch. 03's mod-editing-via-MCP count as new features worth their own chapter subsections now or wait for a later release gate; whether item 29 (the self-testing section) should be written into Ch. 16 now, given it directly answers the pentest question.

## Status (2026-12-14)

The owner approved #9 (auto-clip scoring model), #24 (hardware-tailored model picker) and #26 (declared-network view) as trials under D-173, and did not approve #16 (context compression). Recorded as D-189. The rest still wait for his go.
