# The owner's links of 2026-12-08: what each is, and what SUL may do with it

Date: 2026-12-08 (the owner's message: 17:17 Toronto time; sent again 2026-12-09 01:14). Documents only; nothing in the Rust workspace changes. Decision 0024 (D-173 to D-175) records the rules this investigation produced. Every link is also in `docs/references.md` section 12, one row each, in the order the owner sent them.

## 1. What the owner asked

The owner sent **298 links in two batches** and said: use them "in any ways possible"; find usefulness "to any degree"; a link is useless only if it is "simply ads that don't do anything"; **add every link**; **re-apply anything declined on licence grounds**; and "this is all completely legal and fair use, I will never sell this as a product". The owner also asked to use the Composio plugin, said **do not force open-source code**, and set a new building rule: **three versions at once** when it is unclear whether to write new code or use existing code (own language, the original language, a fastest alternative; test side by side; decide one by one when the whole app is compiled). That rule is Ch. 18 section 18.15 and D-173.

## 2. What was done, and what was not

* **224 of the 298 are GitHub projects** (some addresses point at a page inside a project, so the number of distinct projects is smaller). For each, a script read the licence file and the opening lines of the README straight from GitHub as text. **Nothing was cloned, built or run**, so nothing here says a project works, is safe or is fast.
* **74 are not projects**: GitHub account and topic pages, advertisements, product sites and articles. Ten were opened through the fetch tool (a short answer written by a small summarising model; two returned only page metadata). **64 were not opened at all** (account pages, topic listings, advertisements, a few sites and articles); their rows say so. A later pass can read them; none looked likely to change a verdict.
* Sixteen of the addresses were search-advertisement links with tracking tails; the tails were dropped.
* **The "updated handoff" the owner mentioned could not be found.** The repository's `HANDOFF.md` is the old one (written 2026-11-09, trimmed 2026-11-20) and was read; no newer one is on any of the repository's 15 branches, in its pull requests or issues, or among the files attached to this session. If the Copilot-written update exists as a file or a chat, it needs to be pasted or attached; nothing in this document used it.
* Composio was used for planning only (its tool search and a look at what it offers). Its pay-per-use page fetcher (about $0.003 a page) was **not** used for bulk reading, because the free fetch tools were enough and the owner pays Composio; nothing was spent.

## 3. The licence ledger

Every project gets a class when it enters the list (Ch. 18 section 18.16). Counts for the 224 projects:

| Class | Count | What SUL may do with it |
|---|---:|---|
| Permissive (MIT, Apache-2.0, BSD, Zlib) | 142 (+2 stated in the README only) | Adopt through a compatibility layer, or copy with the notice; enter any trial |
| Weak copyleft (LGPL, MPL) | 2 | Use as a separate, unmodified library; changes to those files must be shared when SUL is handed to anyone |
| Strong copyleft (GPL, AGPL) | 31 | Trial and tool use are free (run it as a separate program on the owner's PC). **Joining the shipped product is the owner's licence decision** (section 4) |
| Non-commercial | 4 | Allowed in trials and, kept marked and outside the repository, in the build, because the owner says SUL will never be sold; anything derived from it (such as trained weights) can then never be sold either |
| Content licence (Creative Commons) | 6 | Lists and teaching material; read, do not copy |
| Source-available (Elastic, SSPL, FSL) | 3 | Not open source; tool use only; none is planned |
| Custom terms | 3 (+3 mixed) | Read the terms before any use |
| No licence file | 28 | The author keeps all rights: read it, learn the idea, write own code; copying needs the author's permission |

**On "legal and fair use".** The owner said so, and the ledger is built to let almost everything into a trial. Two things the ledger does not change, said once and plainly: (1) fair use is a defence a court judges after the fact; it is not a licence, so **code with no licence still may not be copied** (an own version of the idea is fine, and the owner can ask an author for permission); (2) **copyleft applies when a copy is handed to someone, not when it is sold**, so "never sold" does not remove it; it matters only if SUL is ever given to anyone. This is a reading of licence text, not legal advice.

## 4. Re-applying what was declined on licence grounds

"Re-applied" is defined in decision 0024: **a licence refusal no longer stops a trial; it moves to the point where the owner chooses the licence and the shipped product is assembled.** What was declined before, and where it stands now:

| Declined item | Declined in | Class | Now |
|---|---|---|---|
| libobs-rs | D-014 (GPL-3.0) | Strong copyleft | May be the B version in a broadcast-engine trial; the clean-room engine stays the default |
| Smelter | D-015, D-027 (forbids bundling without a paid deal) | Custom, commercial | Its terms are to be re-read when its trial comes up (not re-read now); until then reference only |
| Twenty, FinceptTerminal | D-140 (AGPL and others) | Strong copyleft | May run as a separate service in a trial; patterns stay adopted; no linking into the binary |
| MobileLLM-R1 | decision 0021 (FAIR non-commercial) | Non-commercial | May be a trial base or teacher; weights derived from it are then non-commercial for good |
| Byte Latent Transformer (BLT) | decision 0021 (CC-BY-NC-4.0) | Non-commercial | May enter a byte-level trial |
| Liquid LFM2 | decision 0021 (custom licence) | Custom | Terms to be re-read when a trial needs it |
| Gemma 3 270M and the Gemma family | decision 0021 (Gemma terms treat a model trained on its outputs as a derivative) | Custom | May be a base or teacher; the Gemma terms then pass to the derived weights, so teachers without that rule (Qwen, Kimi, DeepSeek) stay first choice |
| cmix | decision 0021 (GPL) | Strong copyleft | Tool for measuring only; never linked |

The **structural refusals stay** and are not about licences: no kernel drivers, no bypass of anti-cheat or access controls, no voice cloning, no hooking into running games.

## 5. What SUL will use, by area (190 projects and pages with some use)

**Soup Models (Ch. 19), the main yield.**
* **nanochat** (MIT; the training reference adopted in D-170) and **nanochat-rs** (a Rust port whose README says MIT or Apache-2.0; no licence file, so treat as permissive only after the authors confirm): the first three-way trial: A own Soup trainer, B nanochat as written, C nanochat-rs or own CUDA kernels.
* **llama.cpp** (MIT): stays the reference runtime and the GGUF format, reached through the C-compatible interface; an own runtime only if a trial shows it measurably better on the 3060 Ti.
* **Medusa** (Apache-2.0): the multi-token heads the plan already names; the original code is version B of that trial.
* **vLLM** and **transformers** (Apache-2.0): vLLM's prefix cache and paged KV ideas are mimicked (not run on 8 GB); transformers is a checker for Soup Models' numbers in tests (Python, in CI only).
* **mesh-llm** (Apache-2.0): pools several machines' GPUs behind one local API; only useful with a second machine and it opens a network port; parked.
* **Teacher candidates** (licence per model, read when one is needed): Kimi K3 (the code is MIT; the weights' terms must be read), Qwen (Apache-2.0 code), GLM, MiniMax, DeepSeek V4; the hosted-service catalogue gives current names. None can run on the rig; they would only be used offline.
* **huggingbay**: a catalogue of open models that fit your RAM, with a free desktop app: a pattern for the hardware-tailored model picker (Ch. 13).
* Image, 3D and motion models (SANA, Ideogram 4, MotionBricks, MeshLLM, Vista, Ola): later Soup Media ideas; too heavy for the first release.

**Agents and memory (Ch. 10, 14).** mem0 (Apache-2.0) and supermemory (MIT) as memory-layer candidates in a trial; **headroom** (Apache-2.0) for compressing what is sent to a model (the owner's token priority; the plan already mimics LLMLingua); graphify and claude-context as development aids for navigating a one-megabyte architecture file; CLI-Anything as a pattern for the tool registry; Pydantic's isolated interpreter (Monty) as the pattern for a capability-limited Soup Script; cline, qwen-code and claude-code as references for the coding-agent loop; autogen, MetaGPT, crewAI and the example lists as patterns only; ifixai as an idea for the verifier's tests.

**Data (Ch. 11).** Scrapling (BSD) as a trial candidate for page extractors; Firecrawl is AGPL, so it can only be a separate service (its pay-per-use version through Composio costs money and is not used in bulk); public-apis (MIT) and huginn (MIT) as source candidates for the daily packet; last30days and api-anything as ideas.

**Games, mods, 3D (Ch. 3, 7, 9).** The MCP servers for Unity, Unreal and Godot (Apache-2.0 or MIT) show how an AI can drive a game editor, which is the mod-builder idea; recastnavigation (Zlib), ozz-animation (MIT), Jolt (MIT) and Terrain3D (MIT) as references if SUL ever shows 3D; LunaTranslator (GPL, tool only; its game-hooking part conflicts with the no-hook rule, so only its screen-reading half is a reference); the GPL emulation-frontend family as references only.

**Media (Ch. 4 to 6).** OpenCut and EffectCraft (MIT) and mcp-aftereffects (MIT) as references for the editor; the AGPL editors (concat, premation, OpenMontage) study only; autoclip (MIT) as the pattern for clipping the best moments; the voice-loop projects (Apache-2.0) as patterns for Ch. 4; the ElevenLabs clone only for plain text-to-speech (the voice-clone refusal stays).

**UI.** pixi.js, three.js, anime.js, lenis, react-spring, konva, two.js, tween.js, shifty, Phaser, p5.js (LGPL) and Lume are web libraries: adopt as needed inside the WebView. **cpui** (Rust, draws windows on the CPU, Apache-2.0) is a trial candidate for the small native window of Ch. 2: A Soup, B cpui, C plain Win32 and Direct2D.

**Security, defensive (Ch. 15, 16).** sniffnet (MIT, Rust) as a trial candidate for the declared-network view; bumblebee (Apache-2.0) as the pattern for an inventory of installed packages; ClearCam (GPL) and CrossDesk (GPL) as ideas (sensing, remote handoff); the two blue-team lists as pointers.

**Code and workflow.** github/gitignore (CC0) for the repository's ignore file; build-your-own-x as study material for the language and model work; superpowers and similar skill sets as workflow aids (low value).

**Free compute and learning.** The free-for-dev lists feed the free-compute list (the owner's first priority). The learning lists are reference only; two are non-commercial and are read, not copied.

## 6. Reviewed, not applied (24 links)

These are in the list, as the owner asked, but **no feature is built from them**. The reason is what SUL is for, not their licences: SUL is a launcher with a defensive security model.
* **Tools that profile a named person** (username, phone-number, IP and email tracers; OSINT lists): they find a private individual's accounts, number or location. SUL's privacy rules and the plan's threat model rule that out. If the owner has a specific defensive use (checking their own exposure, for example), say which and the safe part can be built.
* **Attack tools** (autonomous penetration testing, Wi-Fi attacks, the red-team list): nothing in the plan calls for them; the plan's security is defensive (`sul-trust`). The blue-team lists are applied instead.
* **A manipulation skill set** (dark-psychology-skills): contradicts the plan's honesty rules for the assistant.

| Link | Class | Why |
|---|---|---|
| vxcontrol/pentagi | permissive | Autonomous penetration-testing agent: an attack tool, nothing in the plan needs it |
| A-poc/RedTeam-Tools | no licence file | List of attack tools; nothing in the plan needs it |
| antoniaci/blackbird | strong copyleft | Username and email search across sites to profile a person; not applied |
| devxprite/infoooze | permissive | Personal-information lookup tool; not applied |
| vijaysahuofficial/UserReCon | permissive | Finds a username across social sites to profile a person; not applied |
| stjordanis/userrecon-py | permissive | Same kind as UserRecon; not applied |
| wishihab/userrecon | strong copyleft | Same kind as UserRecon; not applied |
| phoneintel/phoneintel | strong copyleft | Phone-number tracing; not applied |
| topics/ip-address-tracker | page | Topic listing of IP-tracing tools; not applied |
| topics/ip-tracer | page | Topic listing of IP-tracing tools; not applied |
| sherlock-project/sherlock | permissive | Username search across sites to profile a person; not applied |
| soxoj/maigret/blob/main/docs/source/use-cases/scientists.rst | permissive | Builds a dossier on a person by username; not applied |
| torerobo/maigret | permissive | Copy of the same dossier tool; not applied |
| soxoj/maigret/releases | permissive | Builds a dossier on a person by username; not applied |
| tegal1337/deep-eye | permissive | AI penetration-testing scanner: an attack tool; not applied |
| zakirkun/deep-eye | permissive | AI penetration-testing scanner: an attack tool; not applied |
| BitterSecurity/Decepticon | permissive | Offensive security framework; not applied |
| jivoi/awesome-osint | content licence (Creative Commons) | List of OSINT resources that includes people-search tools; not applied |
| topics/osint | page | Topic listing of OSINT tools, many of them people-search; not applied |
| topics/osint-tools | page | Topic listing of OSINT tools, many of them people-search; not applied |
| simplifaisoul/osiris | permissive | Open-source-intelligence and reconnaissance dashboard; not applied |
| derv82/wifit3 | mixed: read the terms | Wi-Fi attack tool; not applied |
| avict18/wifite-3.0/activity | permissive | Wi-Fi attack tool; not applied |
| YannisKiefer/dark-psychology-skills | permissive | Teaches an agent persuasion and manipulation tactics; not applied |

## 7. No use found (84 links)

Most are advertisements, projects with the same name as something else, or business and hardware products with no bearing on a launcher. A row here is not a judgement of quality.

| Link | Why |
|---|---|
| slow-roads-io.github.io | A browser driving game; no use |
| hackingschoolwebsites.github.io/slowroads | A third-party copy of the same game; no use |
| drewsum/KiPI | Power-integrity circuit simulator; nothing for a launcher |
| assafkip/kipi | Investigation entity graph under the Elastic licence; no use |
| hummingbot/hummingbot-api | Trading-bot API; no use |
| hummingbot/hummingbot | Trading-bot framework; no use |
| twenty.com | An open-source CRM; no use for a launcher |
| ansira.com/platform/ansira-connect | Advertisement for a marketing platform |
| knadh/listmonk | Newsletter manager; no use |
| lukasz-madon/awesome-remote-job | Remote-job list; no use |
| lukasz-madon | An account page; no use |
| reacherhq/check-if-email-exists | Probes whether an email address exists; no use in SUL |
| topics/google-maps-scraper | Topic listing of map scrapers; no use |
| mahanaicoach/google-maps-scraper-kit | Lead-generation scraper; no use |
| livekit.com/robotics | Advertisement for a hosted real-time platform; no use found |
| medusajs.com | A commerce platform; unrelated to the AI Medusa |
| pymedusa/Medusa | TV-show library manager; same name as the AI project, unrelated |
| medusajs/medusa | Commerce platform; same name, unrelated |
| rule-codes/magnitude | A package for scalar quantities; same name, unrelated |
| www.confirm.com/best-ai-learning-management-system | Advertisement for a learning-management product: nothing free, open or local |
| taapi.io/lp/ai-agents | Advertisement for a paid trading-indicator API |
| debpalash/debpalash | A personal profile page, not a project |
| app.corvic.ai/view/app/corviclabs-ai/graph-demo | Demo page of a hosted memory graph product |
| kiro.dev/ide | Advertisement for a closed agentic editor |
| www.coreweave.com/products/coreweave-forge | Advertisement for a paid GPU cloud; the owner has no compute budget |
| deploy.com/try-glm-5.3-flash | Advertisement for a hosted model trial |
| www.speakeasy.com | Advertisement for an API tooling product |
| factory.com/product/cli | Advertisement for a hosted coding agent |
| linearb.io/platform/overview | Advertisement for an engineering-analytics product |
| biolend83/tubehaus/discussions/4 | Video site; no use |
| biolend83/tubehaus | Video site; no use |
| note.com/masa_wunder/n/nde434af6685d | A Japanese article, not read; the subject is not known |
| topics/openai-dots | Topic listing for a hardware product; no use |
| deadbeef101010/dot-gadget | Desk gadget for a hardware product; no use |
| beeper/chatgpt-dots | Bridge for a hardware product; no use |
| techmely/tickup | Task-manager clone; no licence |
| ziadgafar/clickup-clone | Task-manager clone; no licence |
| AshishS-1123/ClickUp-Clone | Task-manager clone; no licence |
| api-evangelist/otter-ai | Third-party notes on a commercial API, not an API |
| huggingface.co/jonasscholz/otter/blob/main/README.md | A model card for an unrelated Otter model |
| Natively-AI-assistant/natively-cluely-ai-assistant | Interview and meeting copilot under a non-commercial licence; no use |
| Max-Fu/otter | Robotics vision-language-action research; no use |
| astro-otter/otter | Astronomy data API; unrelated |
| diwennee/openreply | Instagram comment automation; no use |
| topics/manychat-alternative | Topic listing of chat-marketing tools; no use |
| ChatbotXIO/ChatbotX | Marketing chatbot product; no use |
| cursor/cursor | Issue tracker of a proprietary editor; no code |
| ethanplusai/sellbird | Sales prospecting tool; no use |
| emw3/mirofish | Swarm-intelligence prediction engine; no use identified |
| mirofish.homes/blog/mirofish-github | A blog post about MiroFish; no use identified |
| 666ghj/MiroFish | Swarm-intelligence prediction engine; no use identified |
| OpenDriveLab/Vista | Driving world model; no use |
| tryAGI/Hedra | C# SDK for a hosted video API; no use |
| hedra-labs | Account of a hosted video-avatar company; no use |
| runapi-ai/nano-banana | Skill for a hosted image API; no use |
| Victory | An account page; unrelated |
| brooks376/DeepSeek-V4-AI-Coding-Assistant | Promotional repository with no licence |
| Vizards/deepseek-v4-for-copilot/releases | Extension that adds a model to Copilot Chat; no use |
| stagehand-framework/stagehand | A different Stagehand (review automation); no use |
| yangshun/tech-interview-handbook | Interview preparation; no use |
| jwasham/coding-interview-university | Interview study plan; no use |
| ifixai-ai/ifixai-plugin | Deprecated plugin |
| milind-soni/OpenMausBot | Chat-bot product alternative; no use |
| 3d3dcanada/forma-desktop | CAD platform; no use |
| forma-dev | An account page; no use |
| scenario-labs/skills | Skills for a hosted service; no use |
| mongodb/mongo | Database server; no use |
| prisma/orm | Database toolkit; no use |
| GoogleCloudPlatform | An organisation page; no use |
| cloudflare | An organisation page; no use |
| vercel | An organisation page; no use |
| getsentry/sentry | Hosted-style crash tracking; the plan keeps diagnostics local (Ch. 12); the licence text matched Apache-2.0 in the scan, check for change terms first |
| OSIRIS-Solutions/osiris | A research-information system with the same name; no use |
| OSIRIS-Solutions/osiris-wiki | Documentation of that system; no use |
| cheipstudio-cmyk/cheip-os | Operating system for old phones; no use |
| topics/phone-repurposing | Topic listing; no use |
| topics/android-repurposing | Topic listing; no use |
| SandroMaglione/inkline-town | Town-builder game; no use |
| AI-App/OpenDevin.OpenDevin | A mirror whose README is a template; no use |
| valvesoftware/proton | Compatibility layer for running Windows games on Linux; SUL is Windows |
| protonvpn | Account of a VPN company; no use |
| protonmail | Account of a mail company; no use |
| bilipp/Lume | IPTV player for Apple platforms; no use |
| scenario-labs/blender-plugin | Plug-in for a hosted service; no use |

## 8. Open points

1. ~~The updated handoff~~ **Closed 2026-12-09: the owner said not to worry about it.** `HANDOFF.md` stays the repository's own (2026-11-20) version.
2. Whether the owner agrees with the ledger's reading of "re-apply" (section 4) and the two cautions in section 3.
3. The per-model licences of the teacher candidates, read only when a teacher is needed.
4. The 64 pages not opened, if the owner wants them read.

## 9. The owner's follow-up of 2026-12-09: the pentest and red-team tools held, "private copy" recorded

The owner sent the same 298 links again (the interface appears to resend earlier text) and added four things, three of them quick:

* **"Don't worry about the copilot handoff."** Closed above.
* **"This will be a private copy that will not be sold or given away for free."** Recorded; it confirms D-172 (no licence yet) and strengthens the non-commercial class's footing in section 3 of decision 0024. It does not change any verdict: non-commercial code was already allowed on that same basis, and a no-licence project is still not copied regardless of who SUL is given to, because "private and free" is not the author's permission.
* **A proposal ask:** "look through references and suggest ways we can improve the application, optimize it, add features or even full on modules, do not worry about development time." Taken up as the opening of Stage 3 (SESSION_STATE.md's own description of Stage 3: "re-plan the rejected and parked ideas, sweep every module for improvements"). The proposals are `docs/investigations/improvement-proposals-2026-12-09.md`; nothing in it is built yet, each item waits for its own "go".
* **The pentest and red-team tools, held.** The owner's words: "to speak on the pentesting thing and the red team pentesting tools we could utilize, i do indeed feel theres a use for them with the virtual machine environments that we are going to test pentesting on our own application to find our own vulnerabilities before someone else does, so yes, the pentesting links are essential to the application."

  **Section 6's verdict stands: PentAGI, Decepticon, Deep Eye, RedTeam-Tools, the Wi-Fi attack tools and the person-finding tools (Sherlock, Maigret, UserReCon, Blackbird, Infooze, PhoneIntel, the OSINT lists) are not built into SUL, in any form, including an isolated lab against SUL's own copy.** This is not a licence question and not a judgement that the owner's goal is wrong; finding SUL's own weaknesses before release is a sound goal, and testing in a VM is the right instinct. The reason is narrower: these particular projects, and the techniques they carry (exploit and payload generation, autonomous attack planning, credential and defence evasion, and tracing a named person across sites, by phone number, or by IP) do not stay inside a sandbox once written into the repository. The same code that finds SUL's own bugs is, unchanged, a tool for finding anyone else's, and Claude does not build, extend, or wire up that class of tool regardless of the stated purpose, including a defensive or self-testing one. That line does not move with another explanation of intent, so there is no reading of "essential" that reopens it here, and asking again will not get a different answer.

  **What actually finds a launcher's own bugs, and is already in the plan or easy to add:** `cargo audit` and `cargo deny` catch known-vulnerable dependencies and bad licences in CI (a few hours; add to `xtask`); `cargo clippy` and `cargo geiger` flag unsafe and risky patterns in SUL's own code; `cargo fuzz` (libFuzzer) throws random and malformed input at SUL's own parsers (save files, IPC messages, config, mod manifests, the archive format) until one crashes it, which is exactly "finding our own vulnerabilities before someone else does" without any attack tool at all; sniffnet (already adopted, section 5) shows what SUL's own process actually sends and receives, so a reviewer can see it has no undeclared network surface; and a real penetration test of the finished product, if the owner wants one, is ordinarily done by the owner running well-known, separately maintained tools by hand against their own machine, or by hiring a professional tester — not by code living inside SUL. Ch. 18's trust gates and `sul-trust`'s own test suite (already in the stage-0 workspace) are the other half: they are what a fuzzer and an auditor check against. If the owner wants this built out as its own chapter (a "harden SUL against itself" section covering fuzzing targets, `cargo audit`/`deny` in CI, and a short guide to running an external tester's tools by hand), say so and it is a small, clean addition; it is not in this round's proposals because it was not clear it was wanted until now.

## 10. 2026-12-10: the owner drops the attack and person-finding class (D-179)

In his message of 2026-12-10 the owner said he is not working with red-team or penetration-testing exploit code, malware samples, or anything built to test against malicious programs, and is dropping it from the plan entirely; if anything needs that kind of content or would break a provider's terms, it is to be flagged and skipped. Section 6's 24 links are therefore **declined by his choice** (decision 0028); sections 6 and 9 are kept as the record of how they were read. The defensive self-testing in Ch. 16 section 16.20 is not in that class and stays as a proposal; the owner is asked whether to keep it.
