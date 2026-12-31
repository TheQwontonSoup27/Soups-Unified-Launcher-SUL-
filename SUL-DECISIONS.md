SUL-DECISIONS.md
The append-only rule. This file is a decision log. Entries are D-NNNN, sequential. Once written, an entry is never edited or deleted. When a decision is superseded, the new entry cites the old one; the old entry gains a superseded\_by field but its body is unchanged. When a decision is rejected, the entry records the rejection and its rationale; it is not removed. When a reader wants to know why the spec looks the way it does, they read this file — not the Architecture Book. The Architecture Book describes current state; this file describes how we got here.

The archaeology rule. Every claim in the pre-rewrite spec of the form "was referenced as §11.24 — body written here", "the original §13.6 was titled…", "merged from §3.4 and §11.9", "the pre-consolidation design had Combat Low", "\[CUT]", "\[HISTORICAL]", "OBSOLETE — fork deleted" is now a D-NNNN entry below. The Architecture Book cites D-NNNN; it does not restate the archaeology.

The status vocabulary. Every entry has one of the following statuses:

decided — the decision is in force.

superseded — a later decision replaced this one; the body is preserved for provenance.

rejected — the option was considered and rejected; the rejection is in force.

parked — out of scope for the shipping release; may re-open if the condition that parked it changes.

merged — the content described was absorbed into another location; the entry records where.

archived — retained for historical record only; no operational effect.

stub — a placeholder pending content; no shipping obligation.

Part 1 — Model ladder and tier consolidation
D-001 · One product, multiple releases (the Blender model)
Status: decided
Context: The spec grew to describe a game launcher, an AI assistant, an emulator frontend, a music player, a broadcast engine, a vault, a frame-generation layer, and a handoff feature bundle. The question was whether this was one product or several.
Decision: One product. One installer, one config schema, one update channel, one brand, one compatibility matrix, one binary. Releases (R0–R4) are capability milestones, not fragments. Every release is a strict superset of the previous one. This is the same model Blender, Steam, VS Code, OBS, DaVinci Resolve, Krita, and every JetBrains IDE use. The user never perceives fragmentation because the identity, installer, config, and update channel never change.
Consequence: The release ladder (releases.md) is the only schedule in the spec. Every feature is a gated component of the product; nothing is cut. See D-077 (nothing is cut, everything is gated) and D-078 (release-ladder superset invariant).

D-002 · Combat tier consolidation: one checkpoint, four profiles
Status: decided
Context: The pre-consolidation design had three combat tiers (Combat Low, Combat Mid, Combat Full), three coding/general tiers (Coding Low, Butler, Deep Extended), and two vision layers (Combat Full's InternViT and Combat-Vision-Lite). Each had different base models, different quants, different VRAM footprints. The tier ladder had become a fragmentation of the product, not a simplification of it.
Decision: Combat Full is the only combat checkpoint. It runs in one of four inference profiles — Instruct 2K, Thinking 4K, Conversation 16K, Coding 8K (research) — selected per turn by a router. All four profiles share the same weights (InternVL3-2B Q4\_K\_S) and the same llama\_context; the profile flip is a runtime parameter change (--reasoning-budget and --ctx-size), not a model reload. Deep is the only coding checkpoint (K2-Horizon-7B Q5\_K\_M). Scene understanding is a capability layer (sul-vlm), not a tier.
Consequence: The tier table in Ch. 10 §2.1 reflects this. Every other chapter that referenced Combat Low, Combat Mid, Butler, Coding Low, or Deep Extended now references either Combat Full (with a profile) or Deep. The router (sul-agent::combat\_profile) is the mechanism that makes four profiles feel like one model. See D-003 through D-008 for the per-model cuts.

D-003 · Hammer2.1-3B cut (Combat Full fine-tuning replaces it)
Status: decided (with live trigger)
Context: Hammer2.1-3B was a specialist execution model with BFCL 81.42 non-live / 95.00 live. It was the strongest tool-calling model in the tier ladder. It was also execution-only and required a swap-in — it had no vision, no dialogue, no planning capability.
Decision: Cut Hammer. Replace it with a LoRA-tuned Combat Full (InternVL3-2B) trained via function masking + xLAM corpus + ToolPRM. The target is not Hammer-grade specialist precision — it is a generalist VLM that approaches Hammer's tool-calling capability while keeping vision and dialogue in one checkpoint. The A.63 gate (per-profile BFCL ≥65 non-live on Instruct and Thinking, ≥95% router accuracy, 100% destructive-action recall) is the release gate.
Live trigger: If A.63 returns <65 non-live on any profile, this rejection is automatically re-evaluated. Hammer can return as a swap-in if the fine-tuning does not clear the gate. The releases.md R0 components list does not include Hammer; if A.63 fails, an R0 revision adds it.
Rationale: The \[CUT] annotation in R.4 (Hammer2.1-3B entry) preserves Hammer as the specialist benchmark Combat Full is measured against, not as a shipping model. See D-036 (Hammer as execution booster is rejected — same decision from the opposite direction).

D-004 · Butler (Qwen3-4B-Instruct-2507) cut
Status: decided
Context: Butler was the conversational tier — a 4B general model with strong dialogue and no tool calling. It existed because the pre-consolidation design had no way to give Combat Full a dialogue mode.
Decision: Cut Butler. Combat Full's Conversation profile (16K context) replaces it. The Conversation profile is the same checkpoint as Instruct and Thinking; it just runs with a larger context window and a bounded reasoning budget (256), which lets it do open-ended dialogue without changing the model.
Consequence: The \[CUT] annotation in R.4 (Butler entry) preserves the model as historical context. The useCombatMode.ts hook (old Butler-era Instruct/Thinking/Auto) is removed; useCombatFullStatus.ts replaces it. See D-010 (indicator rename chain).

D-005 · Coding Low (Qwen2.5-Coder-3B-Instruct) cut
Status: decided
Context: Coding Low was a 3B code-specialized model. It existed to give the pre-consolidation design a coding tier smaller than Deep.
Decision: Cut Coding Low. Deep is the only coding checkpoint. Combat Full's Coding profile (8K, research-gated) is the only other code path, and it ships only if A.101 passes (HumanEval ≥60). No 3B specialist fallback exists.
Consequence: The \[CUT] annotation in R.4 preserves the model. The distillation pipeline (D-021 / Ch. 10 §2.21) references this cut as the reason it no longer targets a 3B Qwen coder. See D-006 (Deep Extended cut).

D-006 · Deep Extended (Qwen2.5-7B-Instruct + PrismML) cut
Status: decided
Context: Deep Extended was a PrismML-patched Qwen2.5-7B that enabled 262K context fitting in 7.7 GB with q4\_0 K/V. It existed to give the pre-consolidation design a larger-context coding tier.
Decision: Cut Deep Extended. Deep (K2-Horizon-7B) covers agentic coding at a 32K ceiling. The 262K-context capability is not a shipped deployment — it was a research demonstration that the PrismML patches enabled. 512K context on 24 GB+ cards remains A.13 research (Ch. 10 §10.26).
Consequence: The PrismML fork is deleted from the vendored submodule list (see D-011). The \[CUT] annotation in R.4 preserves the model. The "PrismML patches enabled 262K context fitting in 7.7 GB with q4\_0 K/V" claim is preserved as historical context in the reference entry — it is not a shipping capability.

D-007 · Combat-Vision-Lite (Qwen3.5-0.8B) cut
Status: decided
Context: Combat-Vision-Lite was a 0.8B vision model for the deprecated combat path. Under the three-tier design it existed as a small vision tier for scenarios where Combat Full was too expensive.
Decision: Cut Combat-Vision-Lite. Combat Full's InternViT encoder handles all gameplay vision. sul-vlm's no-game backends (MiniCPM-V, LFM2.5-VL, jina-vlm, Qwen2.5-VL) handle no-game scene queries. These are two distinct vision paths, not three.
Consequence: The qwen35\_08b.rs backend is removed from the sul-vlm source tree. Qwen35\_08B is removed from the VlmBackend enum in Ch. 1 §3.2. The AST guard verifies sul-vlm never references qwen35\_08b (Ch. 16 §16.15.2). The \[CUT] annotation in R.4 preserves the model. vision\_bench.py::qwen35\_08b is marked DEPRECATED (Ch. 10 §10.23) — retained for historical comparison but not run by CI.

D-008 · Qwen3-0.6B as Combat-Exec rejected (A.69)
Status: rejected
Context: Qwen3-0.6B was evaluated as a tiny execution specialist for Combat-Exec — a sub-1B model that would handle tool formatting at near-zero VRAM cost.
Decision: Rejected. Action score 0.700 is too low for execution. Not in shipping release.
Consequence: A.69 in gates.md records the rejection. The pre-consolidation Combat-Exec tier does not exist; the Instruct profile handles fast execution at 2K context.

D-009 · Mode enum deprecated; Tier + CombatProfile replaces it
Status: decided
Context: The Mode enum (CombatMinimal, CombatLite, CombatExec, CombatVisionLite, CodingLow, Butler, Deep, DeepExtended) carried tier-like names that no longer correspond to a single checkpoint. New code should not use it.
Decision: Deprecate Mode. Retain it in the enum for backward compatibility with the SwitchMode control message (Ch. 1 §3.2). New code uses Tier (CombatFull, Deep) + CombatProfile (Instruct, Thinking, Conversation, Coding). A profile switch is a runtime parameter change, not a tier load/unload. The SetCombatProfile control message replaces SwitchMode.
Consequence: The SwitchMode variant is marked DEPRECATED — use SetCombatProfile in Ch. 1 §3.2. ModelLoaded / ModelEvicted telemetry fires once for Tier::CombatFull, not per profile. EscalationTriggered still uses Tier for from/to — a Combat Full → Deep escalation fires it; Combat Full Instruct ↔ Thinking ↔ Conversation ↔ Coding switches do not.

D-010 · CombatVariantIndicator → CombatModeIndicator → CombatProfileIndicator rename chain
Status: decided
Context: Three UI components have shared the "what combat state is active" role across spec revisions. Each rename corresponded to a design change.
Decision: Final name is CombatProfileIndicator. It shows one of five states: Instruct, Thinking, Conversation, Coding, Auto. When Auto, it shows the router's last decision with confidence. Manual override displays a lock icon. Router disabled displays a warning chip. The old CombatVariantIndicator (showing Combat Low / Combat Mid / Combat Full) and CombatModeIndicator (showing Instruct / Thinking / Auto) are removed — they no longer correspond to valid states. CombatFullStatusIndicator (detailed diagnostic view, Ch. 10 §10.15) and CombatProfileIndicator (compact chip) both consume CombatProfileSelected.
Consequence: useCombatVariant.ts and useCombatMode.ts are removed from the module chapters. useCombatFullStatus.ts replaces them. The old CombatModeIndicator API is removed in Ch. 1 §3.5. The \[HISTORICAL] note in R.4 is preserved for the reference chain.

Part 2 — Fork deletions and external dependency rejections
D-011 · PrismML fork deleted
Status: decided
Context: PrismML-Eng/llama.cpp was a llama.cpp fork with PrismML patches. It was the only consumer of Deep Extended's 262K context.
Decision: Delete the PrismML fork from the vendored submodule list. PrismML is not in the shipping build. Deep Extended is cut (D-006); the 262K-context capability is not a shipped deployment.
Consequence: PrismML-Eng/llama.cpp is marked OBSOLETE in R.4 and retained for provenance only. The sul-ai-native vendor/llama.cpp tree is mainline only (b12207+). There is no llama.cpp-k2 fork, no PrismML cherry-picks, no dual-build complexity. See D-012 (MBZUAI-IFM fork deletion) — the same discipline applies to the K2 fork.

D-012 · MBZUAI-IFM fork deleted after b11454 mainline merge
Status: decided (obsoletes A.25 / A.53)
Context: The MBZUAI-IFM fork was the pinned llama.cpp source for K2-Horizon support before it landed in mainline. A.25 tracked "STAR-KV on MBZUAI-IFM fork" — the fork may not support STAR-KV decompression. A.53 was an alias.
Decision: Delete the MBZUAI-IFM fork. K2-Horizon support landed in mainline llama.cpp b11454 (PR #29535). Deep runs on mainline llama.cpp b12207+ (which satisfies b11454). A.25 and A.53 are marked OBSOLETE in gates.md. E\_STAR\_KV\_UNSUPPORTED\_TREE is retained in the code for future fork scenarios but is unreachable in the shipping path.
Consequence: The single-mainline-tree architecture is preserved. MS-4 (MBZUAI-IFM fork lacks STAR-KV support) is obsolete and marked so in failures.md. The \[OBSOLETE — fork deleted] annotations are preserved in R.4 for provenance.

D-013 · lsfg\_layer shipping against MIT branch only
Status: decided
Context: The upstream PancakeTAS/lsfg-vk layer is MIT through v1.0 and GPL-3.0 after v2.0.0-dev. Vendoring the GPL branch requires the vendored code to remain GPL — incompatible with SUL's MIT/Apache license.
Decision: lsfg\_layer ships against the MIT branch only. If the GPL branch is the only available branch at some future point, lsfg\_layer is gated off permanently. The shipping release of sul-fg uses lsfg\_native (user-supplied Lossless.dll) + win\_fg (clean-room). lsfg\_layer is gated shipping (A.72) — vendoring the MIT branch is legal, vendoring the GPL branch is not.
Consequence: The licensing boundary is documented in Ch. 9 §2.10 and Ch. 16 §16.2.2. The lsfg\_layer backend is listed in R.18 with the exact license transition preserved. GPL is rejected on the same grounds as D-014 (OBS as library). See also D-027 (Smelter/Isocast rejection).

D-014 · libobs-rs (OBS as library) rejected
Status: rejected
Context: libobs-rs wraps the real libobs and could have provided a proven streaming stack.
Decision: Rejected. libobs-rs is GPL-3.0, incompatible with SUL's shipping licence, and does not work on macOS. The broadcast engine is clean-room (Ch. 6 §2.2.1).
Consequence: The broadcast engine's clean-room constraint (Ch. 6 §2.2.1) is enforced by the licensing boundary in Ch. 16 §16.2.8. See D-027 (Smelter and Isocast rejection — same clean-room constraint).

D-015 · Smelter as a bundled dependency rejected
Status: rejected
Context: Smelter (Software Mansion) is a production-grade wgpu live compositor with the clearest agent-drivable API in existence.
Decision: Rejected as a bundled dependency. Smelter's licence forbids bundling it into a distributed app without a deal starting at $1,000/month. The scene-graph API shape is borrowed as reference; the implementation is clean-room.
Consequence: The broadcast compositor (Ch. 6 §2.4.2) is a clean-room implementation of the same View / Rescaler / Crop / Color / Effect node tree. Borrowing the shape of an API is not copyrightable. The rejection is documented in Ch. 6 §2.18 (explicit rejections). See D-013 and D-014 for the same licensing discipline.

Part 3 — Handoff feature reconciliation
D-016 · Handoff feature gate renumbering: A.114–A.135 → A.136–A.152
Status: decided (documentation reconciliation)
Context: The handoff proposal (dated 2026-11-11) introduced sensing, security, and voice-synthesis features with gate numbers A.114–A.135. Those numbers collided with existing gates in the shipping spec (A.114 = app-level auth, A.117 = compatibility validator, etc.).
Decision: Renumber the handoff features to A.136–A.152. The migration table is recorded in gates.md (search for "Handoff Gate Migration Table"). The handoff's own gate numbers are preserved in the historical document but do not appear in the shipping spec's gate ledger. A.153 records the reconciliation. All handoff references in Ch. 15 that carry a "(handoff)" suffix are authoritative for interpreting the mapping.
Migration table (from gates.md):
Handoff gate	Final gate	Feature	Release class
A.114 (handoff)	A.136	WiFi CSI Sensing \& Vital Signs	R3
A.115 (handoff)	A.137	God's Eye View (GEV) \& Geolocation	R3
A.116 (handoff)	A.138	Remote Photoplethysmography (rPPG)	R3
A.117 (handoff)	A.139	Brain2Qwerty Integration (BCI)	R3
A.118 (handoff)	A.140	Browser Automation (browser-use, Crawl4AI)	R3
A.119 (handoff)	A.141	Shannon Autonomous Pentester	R3
A.120 (handoff)	A.142	Hashcat, Nuclei, Mitmproxy	R3
A.121 (handoff)	A.143	VoiceStudio	R3
A.122 (handoff)	A.144	Heretic (Uncensored Models)	R3
A.123 (handoff)	A.145	Local Uncensored Models	R3
A.124 (handoff)	A.146	400B Model Distillation	R4
A.125 (handoff)	A.147	Global Sensor Fusion	R3
A.126 (handoff)	A.148	Predictive Analytics \& Simulation	R3
A.127 (handoff)	A.149	Personal Health Dashboard	R3
A.128 (handoff)	A.150	Agentic Code Review \& Binary Audit	R3
A.129 (handoff)	A.151	Automated Vulnerability Remediation	R3
A.130 (handoff)	A.152	Legal \& Ethical Framework	R3 (prerequisite)
Consequence: No functional change — this is a documentation reconciliation. The handoff's A.118 (browser automation) influences \[features] agent.web\_browsing and the browse\_web tool; its gate is A.140. The handoff's A.119–A.124 (security, VoiceStudio, uncensored models) are gated by A.141–A.145. The handoff's A.125–A.130 (expansions) are gated by A.147–A.152. See gates.md for the full mapping.

D-017 · Voice cloning structural refusal (VoiceStudio clarification, A.155)
Status: decided
Context: The handoff's VoiceStudio feature includes a clone\_voice(audio\_sample) tool. The pre-existing spec's structural refusal (Ch. 16 §2.5) prohibits voice cloning of a specific real person. The question was whether the tool's existence undermines the refusal.
Decision: The clone\_voice tool accepts only character voice preset IDs from the vendored catalog (trained on licensed voice-actor data with explicit commercial-use rights). Any attempt to pass a raw audio sample of a specific real person is refused with E\_VOICESTUDIO\_CLONE\_REFUSED. The API surface has no parameter that could accept a target person. This is enforced by the AST guard (Ch. 16 §16.15) — any PR that introduces a "target person" parameter is rejected regardless of its other merits.
Consequence: A.155 in gates.md records the resolution. The refusal is not a config toggle; it is a code invariant. The \[audio.voice\_fx] voice\_clone field is permanently "refused"; any attempt to change it is a Tier 1 event followed by E\_CFG, forced back to "refused". The voicestudio:attempt\_clone\_specific\_person Tier 1 event lives in R0's refusal:voice\_clone\_attempt (Tier 1-core). See D-073 (voice cloning as code invariant).

D-018 · Uncensored model safety invariant (A.154)
Status: decided
Context: The handoff's uncensored-models feature (\[features] ai.uncensored = true and \[features] ai.local\_uncensored = true) loads abliterated or third-party uncensored models. The question was whether these models bypass the safety invariant (destructive-action → Thinking), the Verifier's tool-call check, or the structural refusals.
Decision: The safety layer sits below the model, not inside it. The destructive-action safety invariant, the Verifier, the structural refusals, and the persona constraints are all enforced at the agent/router level. An abliterated model does not bypass any of them. This is a documentation clarification — the mechanism was already correct; the handoff's uncensored-model feature is safe to add because the safety layer sits below the model.
Consequence: A.154 in gates.md records the decision. The router's deterministic signal evaluation runs on the model's output regardless of which model emitted it. The persona pack's constraints ("warn before destructive operations", "strict tool-calling") are in the always-loaded context and are not removed by abliteration. See D-066 (safety layer sits below the model) and D-017 (voice cloning is a code invariant, not a model-weight property).

D-019 · A.152 promoted from A.2 to A.1
Status: decided
Context: A.152 (Legal and Ethical Framework) was originally in A.2 (gated shipping components). It is the prerequisite for every R3 handoff feature.
Decision: Promote A.152 to A.1 (release-blocking gates). R3 ships when A.152 is written, reviewed, and the R3 features have been audited against it. A.152 is not a feature — it is a condition for shipping the R3 features. The framework defines consent requirements, data retention policies, encryption requirements, user control, legal boundaries, and ethical boundaries.
Consequence: gates.md A.1 bucket grows from 6 to 7 (the original 5, plus A.117 promoted per D-083, plus A.152). A.2 shrinks from 62 to 60 (the same two promotions). The releases.md R3 release\_blocking\_gates array includes A.152 as the first entry.

D-020 · A.117 (compatibility validator) promoted from A.2 to A.1
Status: decided
Context: A.117 was originally in A.2 as "ship when cargo xtask config-check runs the full compatibility matrix at every launch." The validator is what makes the unified-product/multi-release model tractable at monorepo scale — without it, the combinatorics of "every feature is a toggle, every release is a superset" do not scale.
Decision: Promote A.117 to A.1 (release-blocking). The compatibility validator is what makes the coexistence matrix real. It runs at every launch, catches every explicit conflict in Ch. 1 §5, resolves resolvable conflicts with a warning dialog, raises E\_CFG for unresolvable conflicts, and produces the coverage metric (validator rule #34).
Consequence: gates.md A.1 bucket grows from 5 to 7 (with A.152). The releases.md R0 release\_blocking\_gates array includes A.117. See D-077 (nothing is cut) and D-078 (release-ladder superset invariant) for the design context this validator enables.

Part 4 — Scope and non-goals decisions
D-021 · Linux, macOS, ARM ports parked (A.65)
Status: parked
Context: A Linux port is a real option — sul-core, sul-unpack, and sul-ipc are portable in principle.
Decision: Parked. The model ladder is Windows-first because K2-Horizon's mainline llama.cpp support, EAGLE-3's draft path, and the OCR/VLM pipelines are all validated on Windows CUDA first. A Linux port requires re-validating all of them. macOS arm64 is a separate port. Original roadmap pointers (Linux x86\_64 alpha, Linux stable, macOS arm64) are preserved in the Brief as reference intent only — not obligations.
Consequence: A.65 in gates.md records the parking. The Brief's §5.1 (Non-Goals) lists Linux/macOS/ARM under "out of scope for the shipping release." Full technical requirements for re-opening are preserved in A.65 (no scoping work is lost).

D-022 · Mobile companion (SUL-Mobile) parked (A.65)
Status: parked
Context: A read-only companion for stats, game library browsing, and mod install approval via Tauri would extend the platform to mobile.
Decision: Parked. Tauri 2 mobile bindings are stable enough; the deferral is scope, not capability. The mobile companion is not in the shipping release.
Consequence: A.65 in gates.md covers both the desktop port and the mobile companion under one parking entry. The Brief's §5.1 lists it.

D-023 · First-party game suite (Showcase Hub) parked (A.67)
Status: parked
Context: A dedicated Showcase Hub for first-party SUL games, modding-friendly by design, with signed-manifest metadata ingestion.
Decision: Parked. Conditional on a first-party game existing, which it does not. Re-open automatically if a first-party SUL game is ever produced. The technical description is preserved in Ch. 3 §2.21.
Consequence: A.67 in gates.md. The Brief's §5.1 lists it.

D-024 · Non-emulation cross-OS remote session streaming deferred
Status: parked
Context: Streaming the full desktop overlay (not just the emulated game) was a reference-intent feature in §1.18.
Decision: Deferred indefinitely. Share-Play is R1 for emulation (A.66); the desktop-overlay streaming variant is deferred. This is documented in Ch. 1 §1.18 and the Brief §5.1. In the release ladder, only the emulation variant has a release class (R1).
Consequence: The launcher.share\_play feature toggle ships with the emulation scope. The non-emulation streaming variant stays in the Brief's §5.1 (Non-Goals).

D-025 · Custom kernel-mode virtual audio driver rejected
Status: rejected
Context: Voicemeeter ships a kernel-mode virtual audio driver. SUL could have done the same for its broadcast engine's B buses.
Decision: Rejected. Ch. 16 §2.5 prohibits kernel-mode interaction of any kind. The shipping path is USB/IP userspace virtual audio devices (Ch. 6 §2.9). The USB/IP server runs in userspace; Windows enumerates standard USB audio devices; no kernel driver, no WHQL, no kernel attack surface.
Consequence: The \[broadcast.audio.virtual\_device] backend = "usbip" config default. SynchronousAudioRouter is listed as fallback only (see D-026). A.89 records the "user-mode PortCls/APO driver replacing VB-Cable" as long-term research — re-evaluate only if the user-facing cost of installing VB-Cable becomes a measured barrier to adoption. See D-030 (virtual camera driver rejected — same discipline).

D-026 · SynchronousAudioRouter as fallback only
Status: rejected (as shipping path)
Context: SynchronousAudioRouter is a Windows audio driver that synchronises all virtual streams to the physical interface clock, reducing drift and buffer underruns. It is a kernel driver.
Decision: Fallback only. Not the shipping path. If USB/IP has a problem Microsoft will not fix, SynchronousAudioRouter is the emergency fallback — but it violates Ch. 16 §2.5, so it is not in the shipping release.
Consequence: The broadcast engine's \[broadcast.audio.virtual\_device] has backend = "usbip" as default and "vban\_bridge" as fallback (Ch. 6 §2.9). The SynchronousAudioRouter reference is preserved in Ch. 6 §2.18 (explicit rejections). See D-025.

D-027 · Smelter and Isocast as dependencies rejected (clean-room)
Status: rejected
Context: Smelter (proprietary, $1k/month) and Isocast (MIT/Apache, macOS/Linux only, no Windows lane) are the two serious Rust projects adjacent to the broadcast compositor goal.
Decision: Both rejected as dependencies. Smelter's licence forbids bundling; Isocast has no Windows lane. Both are reference material only. The scene-graph API shape and the performance analysis are borrowed; the implementation is clean-room.
Consequence: The compositor (Ch. 6 §2.4.2) implements the same View / Rescaler / Crop / Color / Effect tree clean-room. The admission controller (Ch. 6 §2.4.4) implements the pixel-budget analysis clean-room. The ISO-on-one-clock model (Ch. 6 §2.4.9) is clean-room. See D-013, D-014, D-015 for the same licensing discipline.

D-028 · Game-hook capture refused on kernel-AC titles
Status: rejected (structural refusal)
Context: The game-capture hook (broadcast.capture.game\_hook) injects into the game process. It is the only way to capture fullscreen-exclusive games that WGC cannot see.
Decision: Refused on anti\_cheat.kernel\_level: true titles — the layer is not loaded, the env var is not set, and any attempt to force-enable is refused with E\_REFUSAL\_POLICY. Structural, not policy. WGC is the default for every game (external to the game process, does not trip anti-cheat injection detection).
Consequence: Ch. 16 §2.4 (structural refusals). The \[broadcast.video] capture\_backend = "game\_hook" validator rule B-62 in Ch. 6 §2.7. The AST guard in Ch. 16 §16.15.8. See D-037 (frame generation on kernel-AC titles rejected — same structural refusal discipline).

D-029 · Encoder presets without admission control rejected
Status: rejected
Context: OBS's default NVENC preset P5, tune hq, multipass qres, look-ahead enabled, 2 B-frames, adaptive quantization — with no admission control — is what makes OBS drop frames on fast GPUs.
Decision: The admission controller is not optional. Disabling it is a Tier 1 event with a warning. The encoder admission controller (A.126) is the single largest optimization in the broadcast engine (Ch. 6 §2.4.4). Without it, over-budget configurations silently stutter; with it, the engine refuses with a specific message and a downgrade order.
Consequence: \[broadcast.encoder] admission\_control = true in shipped config. Validator rule B-61 (Ch. 6 §2.7). The AST guard verifies the admission controller is not bypassed (Ch. 16 §16.15.8). broadcast:disable\_admission\_control is a Tier 1 event (R1).

D-030 · Virtual camera driver rejected (USB/IP is the shipping path)
Status: rejected
Context: A virtual camera device for Zoom/Teams/Discord consumption would typically be a kernel driver.
Decision: Rejected. The virtual camera uses the same USB/IP mechanism as the virtual audio devices — no kernel driver. Windows enumerates it as a standard USB video device.
Consequence: Ch. 6 §2.18 (explicit rejections). The \[broadcast.audio.virtual\_device] count = 4 includes "B1-B3 + virtual camera" in Ch. 6 §2.7. Same discipline as D-025.

Part 5 — Rejection ledger from Appendix A (A.3 / A.4)
D-031 · MoE / FreeToken rejected (A.7)
Status: rejected
Context: FreeToken dynamically splits memory misses between CPU and PCIe based on bandwidth, achieving 39.3 tok/s on 8 GB GPU for 35B MoE. arXiv:2608.16157.
Decision: Rejected. FreeToken is a MoE-specific offload technique. MoE was rejected as a tier option because it does not fit SUL's tier budgets without trading system RAM for a model class SUL does not need: at SUL's budgets, MoE needs 2–4× total parameters to match dense quality; a small-total MoE (OLMoE-1B-7B class, \~6.9B total) is 31% slower than same-active dense on 8 GB with 2.1× energy and VRAM at the ceiling; a 35B-class MoE that hits 32+ tok/s requires trading \~30 GB system RAM for VRAM and does not fit Combat Full's 3 GB general combat ceiling (Phase 2) at all. FreeToken has no application without a MoE tier.
Consequence: A.7 in gates.md (bucket A.3). Not inherent inferiority of MoE — tier-budget mismatch. The rejection is at the tier-budget level, not at the technique level.

D-032 · Symmetric q4\_0 KV with Hadamard rotation rejected (A.17)
Status: rejected
Context: Whether mainline llama.cpp's native KV quant with Hadamard rotation (PR #21038) makes q4\_0/q4\_0 viable at +7.6% PPL on 12 GB+ cards for Deep Q5\_K\_M at 8K.
Decision: Rejected. Target hardware mismatch — reference rig is 8 GB; A.17 targets 12 GB+ cards. STAR-KV already covers the potential benefit (up to 20× vs q4\_0's 2×). No independent value on 8 GB.
Consequence: A.17 in gates.md (bucket A.3). The rejection is at the reference-hardware level; it does not say q4\_0 KV is bad, it says it has no independent value on SUL's envelope.

D-033 · Multi-model ensembling for combat rejected (A.68) — design anchor
Status: rejected
Context: Whether multiple small models should be ensembled for improved combat judgment/execution.
Decision: Rejected. Violates the 3 GB general combat ceiling (Phase 2). The multi-profile Combat Full design is one model with four inference profiles, selected by a router per turn — routing, not ensembling. Two or more distinct models running simultaneously would exceed the general combat ceiling. This entry is the design anchor for the Combat Full multi-profile migration. It is cited in Ch. 10 §2.1 as the authoritative reference for why Combat Low, Combat Mid, Butler, Coding Low, and Deep Extended were cut and why the multi-profile design is not an ensemble.
Consequence: A.68 in gates.md (bucket A.3). No change required to this entry — it was already correct; the rest of the spec was migrated to match it. See D-002 (combat tier consolidation).

D-034 · Qwen3-0.6B as Combat-Exec rejected (A.69)
Status: rejected
Context: Same as D-008 above.
Decision: Rejected. Action score 0.700 is too low for execution. Not in shipping release.
Consequence: A.69 in gates.md (bucket A.3).

D-035 · 64K context for combat tiers rejected (A.70)
Status: rejected
Context: Whether Combat Full (all profiles) should run at 64K context.
Decision: Rejected. Cannot fit on 8 GB. Combat Full's 2K (Instruct), 4K (Thinking), 16K (Conversation), and 8K (Coding) contexts are deliberate accuracy-equivalent windows sized to their workload classes, not compromise-fit choices. Extending to 64K would require \~6–7 GiB of KV cache in FP16 alone (before weights or vision tokens), exceeding the 8 GB budget on the reference rig. The pre-consolidation rationale cited Combat Low's accuracy collapse after 16K — that reasoning is retired with Combat Low (cut), but the VRAM-fit argument for Combat Full is unchanged and sufficient on its own.
Consequence: A.70 in gates.md (bucket A.3). The Brief's §5.1 (Non-Goals) lists 64K context under explicit rejections. See D-002.

D-036 · Hammer2.1-3B as execution booster rejected (A.71)
Status: rejected
Context: Whether Hammer should be reintroduced as a swap-in execution specialist.
Decision: Rejected. Replaced by Combat Full fine-tuning (Ch. 10 §10.14). Combat Full already has vision + dialogue + tool calling in one checkpoint; Hammer was execution-only and required a swap-in. Live trigger: if A.63 returns <65 non-live on any profile, this rejection is automatically re-evaluated.
Consequence: A.71 in gates.md (bucket A.3). See D-003 (Hammer cut — same decision from the opposite direction).

D-037 · Frame generation on kernel\_level: true titles rejected (A.77)
Status: rejected (structural refusal)
Context: Whether sul-fg should be allowed to run on games with kernel-level anti-cheat.
Decision: Rejected. Structural violation of Ch. 16 §16.3.1. The layer would need to be present in a process protected by nProtect GameGuard / EAC / BattlEye / Vanguard. The anti-cheat detection surface is exactly what Ch. 16 §2.2 exists to avoid. Not a gate — a rejection.
Consequence: A.77 in gates.md (bucket A.3). The frame\_gen.enabled = true with any per-game frame\_gen.engine != "off" and anti\_cheat.kernel\_level = true validator rule A-6 in Ch. 9 §2.4. AST guard in Ch. 16 §16.15.8. See D-028 (game-hook capture refused on kernel-AC titles — same structural refusal discipline).

D-038 · DFlash on non-Butler tiers obsolete (A.19)
Status: rejected (obsolete by D-004)
Context: DFlash was a block-diffusion draft loader that was in Butler's speculation chain.
Decision: Obsolete. Butler was cut (D-004). DFlash is not in any shipping chain. Retained for historical comparison. If a future tier re-enables DFlash, this entry is restored. EAGLE-3 is also retained as a recognized-but-unused rung name for future re-evaluation.
Consequence: A.19 in gates.md (bucket A.4, obsolete). The speculative.rs module recognizes dflash and eagle3 as rung names but neither is in any shipping chain (Ch. 10 §2.21). \[ai.speculative.dflash] baseline is marked DEPRECATED (Ch. 10 §10.23). \[ai.speculative.eagle3] baseline is marked deprecated (historical reference).

D-039 · OScaR INT2 parked (A.1)
Status: parked
Context: OScaR uses Canalized Rotation + Omni-Token Scaling for near-lossless INT2 KV quantization with 5.3× memory reduction, 3.0× decode speedup, 4.1× throughput increase vs BF16 FlashDecoding-v2 (ZunhaiSu/OScaR-KV-Quant).
Decision: Parked. STAR-KV (up to 20×) supersedes OScaR (5.3×). Unpark only if A.18 fails and GAAC is insufficient.
Consequence: A.1 in gates.md (bucket A.3). The reference is preserved in R.4.

D-040 · ZenDNN on AMD CPUs archived (A.51)
Status: archived
Context: ZenDNN achieves up to 4.5× prompt processing speedup for llama.cpp on AMD EPYC CPUs.
Decision: Archived. Reference rig (Ryzen 5 5600X) is Zen 3; ZenDNN's largest gains are on EPYC server CPUs. Not applicable. Re-purposed as a record of a future module direction: sandbox / malware-testing module for suspicious file triage, based on Windows Sandbox .wsb config generation + host read-only sharing + network disabled as default secure configuration. Decoupled from ZenDNN. Not in shipping release.
Consequence: A.51 in gates.md (bucket A.3). The reference is preserved in R.4.

Part 6 — Section-merge archaeology
D-041 · §3.4 + §11.9 process architecture merged
Status: merged into Ch. 1 §2.6
Context: The pre-consolidation spec had a process architecture section in §3.4 and a duplicate in §11.9. The §11.9 version explicitly self-disclaimed as a duplicate; the §3.4 version was the operative one.
Decision: Merge both into Ch. 1 §2.6 (Process architecture). Unique items from §11.9 preserved: sul-agent Combat Full profile router runs in sul.exe's agent thread (same thread as REWOO/ReAct orchestrator); sul-audio-governor runs in sul-audio's process; sul-voice-fx runs in sul-dsp/sul-audio's process; sul-stt runs in sul-audio's process; sul-gb runs inside the emulator process spawned by sul-emu; sul-savestate is a library; sul-fg runs as a Vulkan implicit layer in the game's process; sul-quant is build-time/load-time; sul-kv-compress and sul-spec-draft run inside sul-ai-native; sul-toolprm runs in sul.exe's agent thread; sul-vault-core/sul-face-auth/sul-voice-auth run inside sul.exe's dedicated vault thread; sul-music.exe, sul-broadcast.exe, sul-csi.exe, sul-bci.exe, sul-voicestudio.exe are separate processes.
Consequence: The §11.9 duplicate is deleted. Ch. 1 §2.6 is authoritative.

D-042 · §11.11g to §10.13 (sul-agent) merge
Status: merged into Ch. 10 §2.13
Context: §11.11g contained the sul-agent REWOO/ReAct hybrid, OODA-Tool, TSCG, and planner\_split content. Under the pre-consolidation spec it lived in the AI Tier table (§11.11g), but the router (Ch. 10 §2.12), the OODA-Tool scaffold (Ch. 10 §2.13), and the fine-tuning recipe (Ch. 10 §2.14) cross-reference it heavily.
Decision: Move §11.11g content into Ch. 10 §2.13 (sul-agent). The routing flow, prosody gate, planner/verifier/executor/solver architecture, OODA-Tool state scaffold, TSCG schema compilation, planner\_split module, verification escalation path, task-type classifier, planner tier selection, and all tests are preserved there.
Consequence: Ch. 10 §2.13 is authoritative. The sul-agent crate row in Ch. 1 §11.5 references Ch. 10 §2.13.

D-043 · §11.11n to failures.md merge
Status: merged into SUL-LEDGER/failures.md
Context: §11.11n was the failure taxonomy with the Mode A–F classifications. It was fragmented — some entries in Ch. 1 §1.16 (base CoreError), some in each module chapter, some in §11.11n.
Decision: Move the full failure taxonomy to SUL-LEDGER/failures.md. Every error code, every Mode A–F classification, every failure-injection flag lives there. The Architecture Book chapters cite failures.md for the failure codes they emit; they do not restate the mode classification.
Consequence: failures.md is authoritative. Ch. 1 §3.4 preserves the base CoreError enum for the reader's reference and cross-links to failures.md.

D-044 · §11.20 baselines merged
Status: merged into SUL-LEDGER/baselines.md
Context: §11.20 was the master baseline framework (the \[overlay], \[ipc], \[telemetry], \[webview], \[sustained] cross-cutting baselines). Individual baselines lived in each module chapter.
Decision: Move all baselines to SUL-LEDGER/baselines.md. Every entry, every status tag (measured / target / placeholder / gated), every tolerance. Module chapters cite the ledger entry; they do not restate the baseline. The canonical home for \[sustained] is Ch. 13 §2.14; Ch. 10 §10.23 references it.
Consequence: baselines.md is authoritative. The cross-cutting baselines in Ch. 1 §1.12 preserve the framework (the status tag definitions, the CI gating rule) for the reader's reference.

D-045 · §13.6 mixed deferred-features table split per module
Status: merged into per-module sections
Context: §13.6 was a single mixed table of "Additional deferred features" — some AI, some audio, some vision/search, some sul-wire.
Decision: Split the table per module.
AI rows → Ch. 10 §10.25 (deferred AI features).
Audio rows → Ch. 4 §4.15 (deferred audio rows).
Emulation rows → Ch. 3 §2.18 (deferred emulation rows) — the original §13.6 had none, and the table's content was all AI, audio, vision, and sul-wire.
Vision/search rows → Ch. 8 §2.13 (deferred rows) — the original §13.6's vision/search rows are preserved in Ch. 8 §2.11 (gate entries).
sul-wire row → Ch. 7 §2.9 (gate entries).
Consequence: Each module chapter has its own deferred-features subsection. The §13.6 unified table is deleted.

D-046 · §12.1 Tier 1 model dual usage
Status: decided
Context: The pre-consolidation §12.1 sometimes referred to "Tier 1 model" (the Data Pack Evolution Tier 1 — Assisted Migration Drafting) and sometimes to "Tier 1 event" (the config approval modal). The two are unrelated.
Decision: Keep both usages, distinguished by context: "Tier 1 event" = config approval; "Data Pack Evolution Tier 1" = migration drafting. Ch. 14 §2.1 documents this terminology distinction. The Tier 1 event classification principle is in Ch. 14 §2.1; the full Tier 1 event list per release class is in releases.md.
Consequence: No functional change. The terminology is clarified in Ch. 14 §2.1.

D-047 · §11.24 / §11.25 feature classification / compatibility matrix "was referenced as §X — body written here"
Status: merged
Context: §11.24 (feature classification) and §11.25 (compatibility matrix) were referenced by many sections that predated their writing. When they were written, the spec noted "was referenced as §11.24 — body written here."
Decision: Feature classification → Ch. 1 §2.4. Compatibility matrix → Ch. 1 §5. Both are authoritative in their new locations. The old "was referenced as §11.24" / "§11.25" note is removed from the spec body — it lives in D-047 for provenance.
Consequence: Ch. 1 §2.4 (feature classification) and Ch. 1 §5 (compatibility matrix) are the canonical locations. The validator rules that referenced §11.24 / §11.25 now reference Ch. 1 §4.2 / §5.

D-048 · §11.11s sul-wire contract merged
Status: merged into Ch. 7 §2.5
Context: §11.11s was the sul-wire crate contract — binary framing protocol, ring map, ArrayBuffer lifetime, backpressure compliance, failure-injection.
Decision: Move §11.11s into Ch. 7 §2.5 (sul-wire). The full contract is preserved there: architecture, config, baselines, failure taxonomy, control message, telemetry, AST guards, test requirements, failure-injection, gate A.50.
Consequence: Ch. 7 §2.5 is authoritative. The sul-wire crate row in Ch. 1 §11.5 references Ch. 7 §2.5.

D-049 · §11.11y FG performance contract merged
Status: merged into Ch. 9 §2.5
Context: §11.11y was the frame generation performance contract — per-frame CPU/GPU overhead at 2× and 4×, VRAM reservation accuracy, frame corruption rate, base-fps gate accuracy, anti-cheat refusal.
Decision: Move §11.11y into Ch. 9 §2.5 (Frame generation baselines and benchmarks). The full performance contract is preserved.
Consequence: Ch. 9 §2.5 is authoritative for FG performance. The FG crate row in Ch. 1 §11.5 references Ch. 9.

D-050 · §13.5 model-ladder table split
Status: merged into Ch. 10 §10.25
Context: §13.5 was a model-ladder table with entries like "K2-Horizon 512K context — Research", "Combat Full Coding profile (A.101) — Gated shipping", "Cross-family LoRA transfer (Trans-LoRA) — Research", "Multi-model ensembling for combat — Rejected", "Qwen3-0.6B as Combat-Exec — Rejected", "Combat-Vision (full Qwen2.5-VL-3B tier) — Removed", "DSpark drafter for Combat Full — Deferred".
Decision: Move the entire §13.5 model-ladder table into Ch. 10 §10.25. Every row is preserved verbatim. Release-ladder classification: Combat Full Coding profile is R3 (gated A.101); all other entries are R4 (research only) or A.3 (rejected / removed).
Consequence: Ch. 10 §10.25 is authoritative.

D-051 · §13.7 gate entries preserved
Status: merged into gates.md
Context: §13.7 was a gate-heavy table with entries like "A.90 sul-gb Game Boy / GBC core — Gated shipping", "A.92 Vault encrypted storage — Hard release gate", "A.123 Musicolet feature parity — Shipping gate", etc.
Decision: Move all §13.7 gate entries into SUL-LEDGER/gates.md. The prose entries are preserved as gate criteria; the harness, fallback, and status fields are added. The prose versions in the module chapters cite the gates.md entry by ID.
Consequence: gates.md is authoritative for gate criteria. See also D-016 (handoff gate renumbering).

D-052 · §17.2 / §17.5 threat-model cross-references
Status: merged into Ch. 16 §16.4.2 / §16.4.5
Context: §17.2 (model file tampering) and §17.5 (prompt injection) had detailed threat model entries in the pre-consolidation spec's threat-model chapter.
Decision: Merge into Ch. 16 §16.4.2 (Model file tampering) and Ch. 16 §16.4.5 (Prompt injection via model outputs). Also referenced from Ch. 10 §10.27 (AI AST guards and threat model summary) and Ch. 11 §2.21 (Pack tampering).
Consequence: Ch. 16 §16.4 is authoritative.

D-053 · §1.2 app auth pointer
Status: merged
Context: §1.2 was "App-Level Authentication (Pointer)" — a cross-reference from the platform chapter to the vault chapter.
Decision: Keep the pointer as Ch. 1 §2.3. It references Ch. 2 §2.1 for the full auth spec. No content change — the pointer structure was correct.
Consequence: Ch. 1 §2.3 is a pointer. Ch. 2 §2.1 is authoritative.

D-054 · §11.22 anti-tampering reference
Status: merged
Context: §11.22 was referenced from the original §1 as the "anti-tampering layers" for the vault. There was no separate §11.22 in the pre-consolidation spec — the content lived in the vault chapter's §2.10.
Decision: Delete the §11.22 reference. The anti-tampering layers (decoy vaults + rate limiting + anti-debug + process hardening + memory protection) are documented in Ch. 2 §2.7 (Vault active defense) and Ch. 2 §2.10 (Vault anti-tampering layers during operation). There is no separate §11.22 — the content is there.
Consequence: The §11.22 reference is removed. Ch. 2 §2.7 and §2.10 are authoritative.

D-055 · §14.1 Tier 1 event classification
Status: merged
Context: §14.1 was "Tier 1 Events — Classification Principle". It described the classification rule but duplicated the actual event list.
Decision: Keep §14.1 as the classification principle only. The full event list per release class is in releases.md. §14.1 references releases.md for the event list; it does not restate it.
Consequence: Ch. 14 §2.1 is the classification principle. releases.md is the event list. See also D-046 (terminology distinction).

Part 7 — Profile design and router decisions
D-056 · Router deterministic-first with small-LLM fallback
Status: decided
Context: The router selects Combat Full's inference profile per turn. It could be a small LLM call on every turn (latency cost) or deterministic signal evaluation (fast, but may be wrong on ambiguous signals).
Decision: Deterministic-first, small-LLM fallback. The router evaluates 10 prioritized signals deterministically (destructive-action detection, user override, prosody intent, task-type classifier, tool verification failures, no-game conversation, default). Only if the deterministic signals conflict or are ambiguous does it invoke a small classifier prompt on Combat Full Instruct (fast path) to make the choice. Target latency for the two-call case: <600 ms cold / <150 ms warm.
Consequence: Ch. 10 §2.12 is authoritative. Router tests in Ch. 10 §2.12 include a proptest for determinism (1000 iterations, no nondeterministic classification). See D-033 (multi-model ensembling rejected — the router is routing, not ensembling).

D-057 · Safety invariant (destructive → Thinking) as a hard gate
Status: decided
Context: A destructive action (file deletion, config overwrite, process launch, save-restore, mod install) should always route to Thinking profile, even if the user has manually set Instruct.
Decision: The safety invariant is signal priority 1. The router intercepts every turn before tool emission and scans for destructive-action indicators deterministically (regex + schema-match — no LLM involvement). If detected and destructive\_action\_always\_thinking = true (default), the router selects Thinking profile regardless of user override. The user sees "Profile overridden to Thinking for destructive action — Instruct profile ignored" in the overlay (CombatProfileIndicator shows a lock icon with this reason). This cannot be disabled by user profile selection, by the router's default, or by any priority-5+ signal. The only way to disable it is the per-game destructive\_action\_always\_thinking = false flag, which is a Tier 1 event and requires the OS-level approval modal.
Consequence: Ch. 10 §2.12 is authoritative. Router test: destructive-action detection recall = 100% on 100 scripted triggers (any miss is a hard fail). E\_DESTRUCTIVE\_INSTRUCT\_OVERRIDE is informational (logged as warning, not error). E\_DESTRUCTIVE\_PROTECTION\_DISABLED is informational (logged as warning when destructive\_action\_always\_thinking = false). The \[CUT]-era Combat-Confirm sub-role (Ch. 4 §2.6) still applies when Thinking is unavailable. See D-018 (safety layer sits below the model).

D-058 · combat\_chain single chain for all profiles
Status: decided
Context: Speculation decoding chains for Combat Full could have been per-profile (Instruct gets a different chain than Thinking). Per-profile chains were proposed in an earlier draft.
Decision: Combat Full has exactly one chain: combat\_chain = \["medusa", "phrase", "unispec", "ngram", "none"]. All four profiles share it. The target model is the same; the drafter predicts the same target's next tokens regardless of profile. There is no per-profile chain. Per-profile chains (combat\_instruct\_chain / combat\_thinking\_chain / combat\_conversation\_chain / combat\_coding\_chain) are rejected with E\_CFG.
Consequence: Validator rule #9 in Ch. 1 §4.2. AST guard in Ch. 16 §16.15.2. Ch. 10 §2.4 and §2.21 are authoritative.

D-059 · ReTrace as profile-agnostic shipping requirement
Status: decided
Context: ReTrace (visual token compression) is what makes Combat Full fit under the general 3 GB combat ceiling (Phase 2). The question was whether each profile needed its own ReTrace configuration.
Decision: ReTrace compression is the same for all Combat Full profiles. One saliency computation, one dormant buffer, one backtracking injection for all four profiles. The dormant buffer is sized for Conversation profile's 16K context (operational maximum) so all lower profiles fit with headroom (\~30–40 MB allocated of \~40 MB for Conversation, \~20 MB used for Thinking, \~10 MB used for Instruct, \~15 MB used for Coding). No profile-specific ReTrace configuration.
Consequence: Ch. 10 §2.24 is authoritative. ReTrace is a shipping blocker (A.54). Without it, Combat Full is \~1.55–1.80 GB (profile-dependent) — the general 3 GB combat ceiling (Phase 2) does not accommodate 1.55–1.80 GB plus OCR plus ToolPRM plus any other co-resident model; the shipping calculation uses the ReTrace-on figures.

D-060 · ToolPRM cross-encoder restores PRM on HD2
Status: decided
Context: ToolRM Qwen3-4B generative backbone is 2.3–2.5 GB Q4. Combined with Combat Full's 1.3–1.45 GB, it exceeds the general 3 GB combat ceiling (Phase 2) by \~2 GB. The spec previously structurally disabled ToolPRM on HD2.
Decision: Distill to a cross-encoder at \~100–300M params (\~60–180 MB Q4). Distilled from ToolRM-4B teacher on ToolPref-Pairwise-30K + SUL traces. Combat Full (SPEED-Q 4-bit) + cross-encoder + OCR = \~1.53–1.65 GB total — comfortably inside 3 GB with \~1.35 GB headroom. The 4B teacher remains ED-only. This restores PRM rescoring on HD2 that was previously structurally disabled.
Consequence: A.100 in gates.md. Ch. 10 §2.23 is authoritative. \[ai.combat\_full] toolprm\_model default is "sul\_toolprm\_enc". See D-002 (Combat Full VRAM figures).

D-061 · jarvis\_combat\_full\_tools.lora mode-tagged training
Status: decided
Context: One LoRA adapter has to serve four profiles. If the adapter is trained on single-profile-only data, it would break the multi-profile behavior silently (Combat Full Thinking might lose reasoning capability, or Instruct might emit thinking tokens, or Conversation might emit tool-call JSON).
Decision: Train the adapter on mode-tagged data. Every training example is labeled instruct, thinking, conversation, or coding. The merged model responds differently based on a mode prefix in the system prompt (controlled by --reasoning-budget at inference time). Profile-specific loss weighting: Thinking examples get 1.5× weight, Instruct 1.0×, Conversation 1.2×, Coding 1.0×. Router-aware ToolPRM training: the cross-encoder reward head scores not just intra-call decisions but also the profile-conditional quality of the call (training-time only — the router's deterministic signals are unchanged). Negative-example suites: 500 pairs per failure mode (Instruct-mode-response-with-thinking-tokens; Thinking-mode-response-without-reasoning; Conversation-mode-response-with-tool-call-JSON; Coding-mode-response-with-conversational-fluff), labeled as negative examples.
Consequence: Ch. 10 §2.14 is authoritative. verify-lora-merge CI job (cosine similarity >0.998, output-token equality >98%). Per-profile BFCL and router accuracy gates. Mode-tagged data hash is a separate field from the adapter's binary hash — tampering with the training data configuration is caught even if the binary hash is unchanged (Ch. 10 §10.24, Ch. 14 §2.14).

D-062 · Pre-created contexts for four profiles
Status: decided
Context: Each Combat Full profile has a different context length (2K / 4K / 16K / 8K). Pre-allocating all four contexts avoids a re-allocation on every profile switch.
Decision: Pre-create all four contexts at model load. Instruct (2K), Thinking (4K), Conversation (16K, lazy no-game), Coding (8K, research). Verify all exist on the loaded llama\_context. Verify --reasoning-budget toggles correctly between 0 (Instruct/Coding), 256 (Conversation), and the configured Thinking budget (bounded positive or -1 unbounded). If Thinking-only fails: Instruct-only for the session with a warning (router bypassed). If Conversation-only fails: no-game turns run Instruct. If Coding-only fails: Coding stays research. If all four fail: Combat Full is dropped entirely with E\_COMBAT\_PROFILE\_INVALID at the fatal severity.
Consequence: Ch. 1 §2.7 Step 3.7 and Ch. 10 §2.11 are authoritative. Step 3.7 runs before Step 4.5 (DSP artifact load) because Combat Full failure is more user-impactful than DSP artifact failure.

D-063 · Profile switch is runtime parameter change, not model reload
Status: decided
Context: Switching profiles could reload the model (safe but slow) or flip runtime parameters on the same context (fast but requires the context to support it).
Decision: Profile switch is a runtime parameter change on the same llama\_context. Target latency <50 ms. ModelLoaded / ModelEvicted telemetry fires once for Tier::CombatFull, not per profile. CombatProfileSelected is the profile-switch event. EscalationTriggered fires for Combat Full → Deep (a tier change) but not for Combat Full ↔ profile switches.
Consequence: Ch. 1 §3.2 (IPC enums) and Ch. 10 §2.12 are authoritative. Validator rule #14 warns at startup if \[ai.combat] profile = "instruct" (or any fixed profile) is combined with destructive\_action\_always\_thinking = true — the user's fixed profile will be overridden for destructive actions.

D-064 · --reasoning-budget is profile-dependent
Status: decided
Context: The reasoning-budget flag controls how many thinking tokens the model emits. Each profile has a different workload: execution (fast), planning (deliberate), dialogue (bounded), code (fast).
Decision: Instruct and Coding use 0 (no thinking tokens — execution fast path). Thinking uses a bounded positive budget. The exact budget is subject to the multi-profile handoff open question: likely 512–1024 tokens bounded, not unbounded, to preserve latency. Until finalized, reasoning\_budget = -1 (unbounded) is specified in Ch. 1 §4.1's \[ai.combat\_full.thinking] block, with the note that the first A.63 run records the chosen budget based on measured latency. Conversation uses 256.
Consequence: Ch. 10 §2.15 is authoritative. Validator rules #11 and #13 in Ch. 1 §4.2 (Thinking and Conversation must have positive budget). Sampling temperatures differ per profile (Ch. 10 §2.15).

D-065 · Router fallback rate tracked, not silent
Status: decided
Context: If the router selects Thinking but Thinking OOMs (transient VRAM spike), the router falls back to Instruct for that turn. This could be silent (bad — the user thinks Thinking is working) or logged (fast — the user knows).
Decision: Logged. CombatRouterFallback telemetry event emitted. Rate tracked in \[ai.combat\_router] instruct\_fallback\_rate\_pct. The overlay shows the fallback in CombatFullStatusIndicator. If the router itself fails to initialize, E\_COMBAT\_ROUTER\_INIT\_FAILED fires and the session runs in fixed profile with a warning chip on CombatProfileIndicator. Fixed-profile operation is a documented degraded state, not silent.
Consequence: Ch. 10 §2.12 and §2.22 are authoritative. \[ai.combat\_router] instruct\_fallback\_rate\_pct baseline. Router test: fallback fires correctly with scripted VRAM-spike workload.

Part 8 — Threat model decisions

D-066 · Safety layer sits below the model

Status: decided (also A.154)

Context: If an abliterated or third-party uncensored model is loaded, does it bypass the safety invariant?

Decision: No. The destructive-action safety invariant (destructive → Thinking), the Verifier's tool-call check, the structural refusals (Ch. 16 §2.4), and the persona constraints are all enforced at the agent/router level, not at the model level. An abliterated model does not bypass any of them. The router's deterministic signal evaluation runs on the model's output regardless of which model emitted it. This is a documentation clarification — the mechanism was already correct. The safety layer sits below the model, not inside it.

Consequence: A.154 in gates.md. Ch. 16 §16.4.16 (Handoff feature threat model). See D-018.



D-067 · Electron exclusion (structural invariant)

Status: decided

Context: Whether SUL should use Electron as its desktop framework.

Decision: No. Zero Electron components. No electron in any manifest; no contextBridge/nodeIntegration/webPreferences/BrowserWindow/BrowserView/&lt;webview&gt;; no ASAR; no bundled Node.js runtime; no Electron sidecar. Structural — enforced by cargo xtask electron-audit.

The exclusion means six attack surfaces are absent by construction: no Electron code, so no Node.js RCE escalation path; no contextBridge to bypass; no ELECTRON\_RUN\_AS\_NODE fuse to pop; no bundled Chromium to run its own CVE treadmill against; no ASAR to tamper with; no Node.js runtime to compromise. This is a real reduction in the binary's attack surface.

It does not make SUL secure on its own. XSS, capability misconfiguration, npm supply-chain exposure, and WebView2 zero-days remain. Those are closed by the Tauri capability audit, CSP nonces, Isolation Pattern, Strict ESM, de-elevation, the three CI gates, the WebView hardening config, and the vault's anti-tampering layers — as defense-in-depth even if WebView is compromised.

Consequence: Ch. 1 §2.2 is authoritative. electron-audit is one of the three CI gates (Ch. 16 §16.15.13). Tauri 2 is the shipping framework.



D-068 · WebView hardening (Isolation Pattern + Strict ESM + runtime floor)

Status: decided

Context: Tauri's default security posture is good but not sufficient. SUL needs explicit hardening.

Decision: Isolation Pattern true, Strict ESM "strict", runtime floor ≥ 156.0.4314.58 (Nov 2026 Microsoft security baseline). These are Tier 1 to disable. The three CI gates — electron-audit, tauri-capability-audit, webview-runtime-audit — run on every PR. The capability surface is locked to the minimum: no "csp": null, no withGlobalTauri: true in production, no wildcard fs scopes, no wildcard window capabilities, no dangerousDisableAssetCspModification: true, no shell:allow-execute. De-elevated sul.exe at standard user privilege.

Consequence: Ch. 1 §4 (Config) and Ch. 16 §16.4.4 (WebView XSS→RCE). The \[webview] config block in Ch. 1 §4.1. Runtime floor bumped on each Microsoft security release. The residual is WebView2 zero-days, which no architecture eliminates.



D-069 · De-elevated sul.exe

Status: decided

Context: Running the WebView host as Administrator would let an XSS→RCE attack escalate to full system access.

Decision: sul.exe runs at standard user privilege, not Administrator. Microsoft's own WebView2 guidance recommends this; it limits the damage an XSS→RCE attack can do. Admin operations (vault unlock, driver interactions) go through a separate elevated process, not the WebView2-hosting process.

Consequence: Ch. 16 §16.4.4. The vault runs as a dedicated thread in sul.exe, not a separate process (Ch. 1 §2.6); the WebView2 renderer process is a child process with its own memory space, so a WebView compromise cannot read vault memory. This is the honest limitation documented in Ch. 2 §2.17 and Ch. 16 §16.4.8.



D-070 · Three CI gates

Status: decided

Context: The Tauri/WebView security posture depends on the capability configuration staying correct across every PR.

Decision: Three CI gates run on every PR:

electron-audit — fails on electron, electron-builder, @electron/\*, nodeIntegration, contextBridge, webPreferences, BrowserWindow, BrowserView, &lt;webview&gt;, asar, ELECTRON\_RUN\_AS\_NODE.

tauri-capability-audit — wraps tauri-doctor + tauri-audit. Fails on "csp": null, withGlobalTauri: true in production, wildcard fs scopes, wildcard window capabilities, dangerousDisableAssetCspModification: true, any shell:allow-execute.

webview-runtime-audit — WebView2 runtime floor (Nov 2026: 156.0.4314.58), Tauri floor >= 2.11.5, plugin-updater >= 2.12.0, fixed plugin-dialog/plugin-http. Bumped on each Microsoft security release.

Consequence: Ch. 16 §16.15.13 is authoritative. CI fails on any PR that weakens the WebView capability surface. This is what makes the Electron exclusion's benefit real — the capability audit closes the XSS→RCE surface that the Electron exclusion does not itself close.



D-071 · Vault honest limitation (DEK readable if process compromised)

Status: decided

Context: The vault's AEAD construction, TPM sealing, DPAPI binding, and rate limiting make the vault file useless to an attacker who does not have the user's credentials. They do not protect the DEK against a fully compromised host process that reads it while the vault is unlocked.

Decision: Document the limitation honestly. "A compromised SUL process can read the DEK while the vault is unlocked. The defenses make this compromise harder (anti-debug, process hardening, de-elevation) but do not eliminate it. The vault is designed to protect the vault file at rest, not to protect the DEK against a fully compromised host process. This is a fundamental limitation of user-space encryption."

Consequence: Ch. 2 §2.17 and Ch. 16 §16.4.8 preserve the exact wording. The defense is layered, not absolute. Memory protection while unlocked (mlock/VirtualLock, secrecy/redoubt, secmem-alloc), anti-debug (cynapse + astraguard + anti-dbg), process hardening (win\_mitigations), and de-elevated sul.exe raise the bar. They do not eliminate the risk.



D-072 · Structural refusals as code, not policy

Status: decided

Context: A policy refusal ("don't do this") is weak — it can be bypassed by a config edit, a code change, or a compromise. A code refusal ("this code path returns E\_REFUSAL\_POLICY") is stronger.

Decision: Every structural refusal is a code path, not a config toggle. The AST guard verifies the refusal at build time — a refactor that removes a refusal fails CI.

The list of structural refusals (from Ch. 16 §2.4):

Voice cloning of a specific real person.

Frame generation on kernel-level anti-cheat titles.

Mod loading on mods\_allowed\_online: false games.

Per-process ETW on kernel\_level: true titles.

Kernel-mode interaction of any kind.

Bypassing anti-cheat hypervisor detection.

Broadcast game-capture hook on kernel-AC titles.

Security toolkit runs without a signed consent file.

Voice cloning of a specific real person (VoiceStudio) — a redundant restatement to make sure the API-surface refusal is checked.

Uncensored models bypassing the safety layer — they don't; the safety layer sits below the model (D-066).

Consequence: Ch. 16 §2.4 is authoritative. The AST guards in Ch. 16 §16.15 enforce them at build time. No structural refusal may be togglable (Ch. 16 §16.15.10). See D-073 (voice cloning is a code invariant).



D-073 · Voice cloning refusal is a code invariant

Status: decided

Context: The clone\_voice(audio\_sample) tool exists. Could it be misused?

Decision: The API surface has no parameter that could accept a target person. The tool accepts only character voice preset IDs from the vendored catalog (trained on licensed voice-actor data). Any attempt to pass a raw audio sample of a specific real person is refused with E\_VOICESTUDIO\_CLONE\_REFUSED. This is enforced by the AST guard — any PR that introduces a "target person" parameter is rejected regardless of its other merits.

Consequence: A.155 in gates.md. Ch. 15 §2.7 (VoiceStudio) and Ch. 16 §16.4.16 preserve the exact wording. The \[audio.voice\_fx] voice\_clone field is permanently "refused". The voicestudio:attempt\_clone\_specific\_person Tier 1 event lives in R0's refusal:voice\_clone\_attempt (Tier 1-core). The refusal is not a config toggle — it is a code invariant. See D-017.



D-074 · Kernel-AC structural refusals

Status: decided

Context: On kernel-level anti-cheat titles (HD2 with nProtect GameGuard, EAC, BattlEye, Vanguard), some SUL features would be detected by the anti-cheat driver.

Decision: Six features are structurally refused on kernel\_level: true titles: frame generation, flip-model overlay, VFS, ETW per-process, game-hook capture, sul-optimize. The AST guard verifies the refusal at build time. External DComp overlay is the default (works on every game including kernel-AC titles — no injection into the game process). WGC capture is the default for broadcast (external to the game process, does not trip anti-cheat detection).

Consequence: Ch. 16 §2.2 and §2.4 are authoritative. The compat matrix (Ch. 1 §5.5) surfaces each refusal. game\_registry.json's anti-cheat block is hash-verified against an Ed25519-signed baseline in sul-trust at every launch (Ch. 16 §2.2). See D-028 and D-037.



D-075 · Anti-cheat blocks hash-verified at every launch

Status: decided

Context: game\_registry.json declares per-game anti-cheat posture (provider, kernel\_level, overlay mode, etc.). If the file is compromised, the refusal logic could be weakened.

Decision: Anti-cheat blocks are hash-verified against an Ed25519-signed baseline in sul-trust at every launch. A mismatch triggers a hardcoded safe-default. This prevents an attacker who compromised the game\_registry.json file from weakening SUL's anti-cheat posture.

Consequence: Ch. 3 §2.24 (Game registry) and Ch. 16 §2.2 (Integrity requirement) are authoritative. game\_registry.json carries an Ed25519 signature (Ch. 14 §2.14). The registry itself is signed; the anti-cheat blocks within it are hash-verified against a separate signed baseline.



Part 9 — Release ladder decisions

D-076 · One product, multiple releases (recap)

Status: decided

See: D-001. Brief §2 (The One-Product Rule).



D-077 · Nothing is cut, everything is gated

Status: decided

Context: The spec grew to describe a dozen products. The temptation was to cut features that did not fit.

Decision: Nothing is cut. Every feature stays in the spec. The release ladder is used to sequence features by the gate that unlocks them, not to remove them. This is the same model Blender, Steam, VS Code, OBS, DaVinci Resolve, Krita, and every JetBrains IDE use.

The one honest exception (per the rewrite's Diagnosis in Part 1): the scope of what a solo developer can ship on the current timeline is different. But the spec's own release ladder does not promise a timeline — it says "ships when this gate passes." The refactor's ledger has a status field; features stay in the spec; the schedule becomes "when the gates pass." That is the honest version of "nothing is cut."

Consequence: Brief §3 (The Release Ladder). releases.md is the source of truth for "what ships in which release." Every \[features.\*] toggle is assigned to exactly one release class (validator rule #29). No component is removed between consecutive release classes (release-ladder superset invariant).



D-078 · Release-ladder superset invariant

Status: decided

Context: If R1 removes a component from R0, or R2 removes a component from R1, the "one product, multiple releases" model breaks.

Decision: Every release is a strict superset of the previous one. No component or feature is removed from an earlier release class. This is enforced by cargo xtask release-audit and by the release-ladder validator rule #29–#34 (Ch. 1 §4.2).

Consequence: releases.md \[release.R0].components is a subset of \[release.R1].components\_added, which is a subset of \[release.R2].components\_added, etc. The AST guard fails on any PR that removes a component from an earlier release class. See D-079 (E\_RELEASE\_UPDATE\_SKIP).



D-079 · E\_RELEASE\_UPDATE\_SKIP (release-ladder enforcement on update)

Status: decided

Context: An update package declares the release class it installs. If the updater installs a package that jumps from R0 to R2 (skipping R1), the R1 features in R2's enable set were not validated on the R0-installed config.

Decision: The updater refuses to install a package whose declared release class is not the immediate successor or a later successor of the currently-installed release class. No skipping from R0 to R2. Mismatch is E\_RELEASE\_UPDATE\_SKIP and the update is refused. In practice, the update channel serves the latest minor within the current major; the release-class guard is a defense against a corrupted or tampered update manifest that jumps the ladder.

Consequence: Ch. 14 §2.5.2 (Auto-updater — Release-ladder enforcement). releases.md's release-ladder enforcement section. See D-080 (reference config per release).



D-080 · Reference config per release

Status: decided

Context: Testing every toggle combination is infeasible. But some combinations must work for the release to ship.

Decision: Every release has a reference config — the tested set for that release. The compatibility validator guarantees these combinations work. Anything outside a release's reference config is warned about (or refused if over budget). This is NOT a feature cut; it is the tested ground truth.

Reference configs:

R0: launcher + vault + one AI tier. sul.exe, sul-ai.exe, sul-ipc.exe, sul-vision.exe (OCR only). Combat Full Instruct, no Deep, no ReTrace, no music, no broadcast, no emulation. VRAM estimate \~1.5 GB (Combat Full Instruct with ReTrace + OCR). The 3 GB combat ceiling (Brief §7.5) accommodates both this and the no-ReTrace case (\~1.77 GB) if A.54 has not yet passed at R0 ship time.

R1: mainstream features. sul.exe, sul-ai.exe, sul-ipc.exe, sul-vision.exe, sul-music.exe, sul-broadcast.exe. Combat Full Thinking, no Deep, no ReTrace, music player on shared-mode, broadcast 1440p60 2 ISOs, emulation libretro + sul-gb run\_ahead = 1, full search pipeline. VRAM estimate \~1.87 GB (Combat Full + broadcast 1080p + music player CPU + OCR). Fits under the 2 GB general substrate ceiling and well under the 3 GB combat ceiling.

R2: deep stack. Same processes + sul-coder.exe (on-demand). Combat Full Thinking, Deep loaded with 2–4 layer offload, ReTrace active, STAR-KV KV, music player on, broadcast 1440p60 2 ISOs, FG off, emulation libretro + sul-gb + sul-savestate run\_ahead = 2. VRAM estimate \~8.9 GB (Combat Full + broadcast 1440p + Deep Q5\_K\_M + q8\_0 KV). R2's reference config therefore records Deep as not co-resident with the game: Deep is loaded on demand (no-game) and evicted before game launch. The "Deep offload layers: 2–4" is retained for the no-game case only. If the user wants Deep co-resident with a game, the Tier 1 confirmation is required (Brief §7.5).

R3: sensing + security on 12 GB+ hardware. Same + sul-csi.exe, sul-bci.exe, sul-voicestudio.exe. Combat Full Thinking, Deep loaded, ReTrace active, STAR-KV KV, music player on, broadcast 1440p60 2 ISOs, CSI on (two ESP32 nodes), BCI on, VoiceStudio on (character voices only), security toolkit off by default. VRAM estimate \~8.5+ GB (Combat Full + Deep no-game + broadcast 1440p + sensing/security modules). The R3 reference config assumes 12 GB+ hardware per its own reference override; the 3 GB combat ceiling is not binding at 12 GB (3 GB = 25%). The R3 hardware baseline already accepts the exception.

Consequence: releases.md §"Per-release reference configurations." See D-081 (coverage metric).



D-081 · Coverage metric

Status: decided

Context: Testing every toggle combination is infeasible. But a release should not ship without knowing how much of the toggle space is actually tested.

Decision: cargo xtask config-check computes a coverage metric — the fraction of the toggle space actually tested by the release's reference configuration. A coverage metric below the release's declared minimum is a warning, not an error. The metric is written to \[compat] log and surfaced in Diagnostics.

Consequence: Ch. 1 §4.2 validator rule #34. The \[compat] config block in Ch. 1 §4.1. The coverage metric is what makes the combinatorics tractable at monorepo scale — it tells the release manager how much trust to place in the reference config.



D-082 · A.26 release-blocking

Status: decided

Context: The mainline llama.cpp bump (b12207+) adds new features and could regress on any tier.

Decision: A.26 is release-blocking. cargo xtask baseline-audit runs the full baselines regression. If any tier regresses beyond tolerance, revert to b11513 and file upstream issue. Otherwise, ship b12207+. b12207 already satisfies b11454 (K2-Horizon merge); the pin remains b12207+.

Consequence: A.26 is in A.1 (release-blocking) in gates.md. Ch. 10 §2.2 (Single llama.cpp build). Submodule update cadence is quarterly, gated on full baselines regression. This is why the single-mainline-tree architecture is stable — every bump is gated by the full regression.



D-083 · A.117 (compatibility validator) promoted to A.1

Status: decided (also D-020)

Context: The compatibility validator is what makes the "every feature is a toggle, every release is a superset" model tractable.

Decision: A.117 is release-blocking. Without it, the combinatorics of the release ladder do not scale. Coverage metric per release (D-081) is what makes the reference configs verifiable.

Consequence: A.117 in A.1. releases.md R0 release\_blocking\_gates includes A.117.



D-084 · A.152 (legal and ethical framework) promoted to A.1

Status: decided (also D-019)

Context: A.152 is the prerequisite for every R3 handoff feature.

Decision: A.152 is release-blocking for R3. R3 ships when A.152 is written, reviewed, and the R3 features have been audited against it.

Consequence: A.152 in A.1. releases.md R3 release\_blocking\_gates includes A.152 as the first entry.



D-085 · Tier 1-core list in R0

Status: decided

Context: Some Tier 1 events are dangerous regardless of release class — they disable a safety invariant, weaken authentication, weaken WebView hardening, or attempt a structural refusal. These should fire regardless of which release the user is on.

Decision: The 20 Tier 1-core events are the tier1\_events array in R0 of releases.md. They fire regardless of release. Everything else is Tier 1 by release class.

The 20 Tier 1-core events:

vault:disable\_auth\_factor, vault:disable\_anti\_debug, vault:disable\_decoy, vault:change\_kdf\_profile, vault:change\_aead\_cipher, vault:enable\_searchable\_index, vault:add\_extra\_path\_via\_config, auth:disable, auth:disable\_factor, auth:change\_reauth\_for\_vault, auth:disable\_anti\_debug, auth:disable\_process\_hardening, auth:disable\_memory\_lock, invariant:disable\_destructive\_action\_always\_thinking, invariant:enable\_uncensored\_model, webview:disable\_isolation\_pattern, webview:disable\_strict\_esm, webview:lower\_runtime\_floor, webview:lower\_tauri\_version\_floor, webview:grant\_shell\_allow\_execute, refusal:voice\_clone\_attempt.

Consequence: releases.md R0 tier1\_events. Ch. 14 §2.1 is authoritative for the classification principle. No Tier 1-core event may be re-classified into a later release class (validator rule #33).



Part 10 — Reference preservation and rewrite archaeology

D-086 · Permanent preservation rule for R.1–R.27

Status: decided

Context: The reference list (R.1–R.27) is a provenance record. Silently pruning it would lose the audit trail for every dependency, model, and inspiration SUL ever considered.

Decision: Every reference in R.1–R.27 is preserved permanently. No reference is removed for any reason — not for model cuts, not for feature removals, not for deprecated paths, not for scope changes, not for redundancy cleanup — unless the user explicitly instructs its removal in writing. Cut models remain listed with \[CUT] or \[HISTORICAL] annotations beside them. Deprecated features remain listed. A future editor must not silently prune the reference list. The list is a provenance record, not a "currently active" list.

Consequence: Ch. 17's header. See D-087 through D-091 for the annotation vocabulary. (R.28 was added later; the preservation rule extends to it.)



D-087 · \[CUT] annotations preserved

Status: decided

Context: Cut models (Lucy, Qwen3.5-2B, Qwen3.5-0.8B, Hammer2.1-3B, Qwen3-4B, Qwen2.5-Coder-3B, Qwen2.5-7B+PrismML) are no longer in the shipping release.

Decision: Preserve the references with \[CUT] annotations. The model remains in R.4 with a note explaining why it was cut and where its capability went. The \[CUT] annotation is not a removal — it is a provenance record.

Consequence: R.4 preserves the cut models. The Architecture Book's Ch. 10 §2.1 tier table does not list them as shipping models. See D-003 through D-008 for the individual cuts.



D-088 · \[HISTORICAL] annotations preserved

Status: decided

Context: Some models (Qwen2.5 base, Qwen3-1.7B quant study) are historical context — they were benchmarks or studies that informed a decision that was later reversed.

Decision: Preserve the references with \[HISTORICAL] annotations. They remain in R.4 as context, not as shipping dependencies.

Consequence: R.4.



D-089 · OBSOLETE references retained

Status: decided

Context: MBZUAI-IFM/llama.cpp, PrismML-Eng/llama.cpp, sudoingX/local-ai-on-your-gaming-gpu are OBSOLETE — deleted forks or superseded capabilities.

Decision: Retain in R.4 for provenance only. The \[OBSOLETE] annotation explains why they are no longer in the shipping path. The reference is not removed (see D-086).

Consequence: R.4's "OBSOLETE" subsection.



D-090 · Deprecated baselines retained

Status: decided

Context: \[ai.combat\_lite], \[ai.combat\_exec], \[ai.combat\_minimal], \[ai.combat\_vision\_lite], \[ai.coding\_low], \[ai.butler], \[ai.combat\_low], \[ai.combat\_mid], \[ai.deep\_extended] are baseline sections for cut tiers.

Decision: Retain for historical comparison where they have value. \[ai.coding\_low], \[ai.butler], \[ai.combat\_low], \[ai.combat\_mid], \[ai.deep\_extended] are removed entirely — those tiers are cut and their baselines have no historical-comparison value.

Consequence: baselines.md §9 marks the retained deprecated sections DEPRECATED and does not remove the removed ones. See D-087.



D-091 · Deprecated benchmark scripts retained

Status: decided

Context: bench\_ai.py::combat\_lite\_judgment, bench\_ai.py::combat\_lite\_q4\_hifi\_ppl, bench\_ai.py::combat\_exec\_bfcl, vision\_bench.py::qwen35\_08b, bench\_ai.py::butler\_eagle3, bench\_sustained.py::butler measured models that no longer ship.

Decision: Retain in the repo for historical-comparison access but do not run by CI. They do not gate the shipping release. They are not part of cargo xtask ci.

Consequence: Ch. 10 §10.23 documents the deprecated scripts. CI does not fail on their results. See D-087.



D-092 · "The original §13.6 was titled…" removed from spec body

Status: merged

Context: The pre-consolidation spec had archaeology in the body — "the original §13.6 was titled 'Additional deferred features' and was a mixed table."

Decision: Remove this archaeology from the spec body. It lives here (D-045) for provenance. The Architecture Book describes current state; this log describes how we got here.

Consequence: No "was titled" notes in the Architecture Book. D-045 records the merge.



D-093 · "Was referenced as §11.24 — body written here" moved here

Status: merged

Context: Similar archaeology — "the original spec's §11.24 was referenced by many sections that predated its writing. When it was written, the spec noted 'was referenced as §11.24 — body written here.'"

Decision: Remove from spec body. Lives here (D-047). The Architecture Book cites the current location; this log records the archaeology.

Consequence: No "was referenced as" notes in the Architecture Book. D-047 records the merge.



D-094 · "The pre-consolidation design had X" narrative removed

Status: merged

Context: The pre-consolidation design had three combat tiers, three coding/general tiers, two vision layers. The spec described each cut in narrative form as archaeology.

Decision: Remove from spec body. Lives here (D-002 and its downstream decisions D-003 through D-008). The Architecture Book describes the current design (one Combat Full with four profiles); it does not narrate the pre-consolidation design.

Consequence: Ch. 10 §2.1 describes the current tier table only. D-002 records the consolidation.



D-095 · Migration tables consolidated here

Status: merged

Context: The pre-consolidation spec had multiple migration tables (A.114–A.135 → A.136–A.152, the batch migration from §X to Ch. Y, the tier consolidation, the mode deprecation). Some tables were in module chapters; some were in appendix A; some were scattered.

Decision: Consolidate migration tables in this log. The handoff gate migration table is in D-016. The tier consolidation is in D-002 and its downstream decisions. The batch migration from the pre-rewrite spec is documented by the four-artifact split — see the Brief's §10 "What Changed in This Rewrite."

Consequence: No migration tables in the Architecture Book. This log is the provenance for every migration.



D-096 · Fork deletion rationale archived

Status: merged

Context: PrismML-Eng/llama.cpp and MBZUAI-IFM/llama.cpp were deleted. The rationale was scattered.

Decision: Archive in D-011 and D-012. The rationale is preserved. The single-mainline-tree architecture is the reason — no fork, no dual-build complexity. A future fork re-evaluation would need to justify itself against the single-tree baseline.

Consequence: Ch. 10 §2.2 (Single llama.cpp build).



D-097 · Cut-model rationale archived

Status: merged

Context: Every cut model has a rationale.

Decision: Archive in D-003 through D-008. Combat Low, Combat Mid, Butler, Coding Low, Deep Extended, Hammer, Combat-Vision-Lite, Qwen3-0.6B Combat-Exec.

Consequence: No cut-model rationale in the Architecture Book. This log is the provenance.



D-098 · A.5 stubs preserved but marked as stubs

Status: decided

Context: The 18 A.5 entries are TODO: stubs — placeholders for missing draft content. They are not real gates.

Decision: Preserve them in gates.md (bucket A.5) but mark clearly as stubs. No content obligation; no shipping dependency; no date; no owner. When a stub is filled, it moves to A.1, A.2, A.3, or A.4 depending on its classification.

Consequence: gates.md A.5 bucket has 18 entries, all status = "stub". The Brief's §3 release ladder does not reference them. They are not in releases.md's component lists.



D-099 · Release plan as capability ladder (not a schedule)

Status: decided

Context: The release ladder (R0–R4) could be read as a delivery schedule (R0 ships in v0.1, R1 in v0.2, etc.) or as a capability classification (a feature ships when its gate passes; the release class determines which release's reference config was validated for it).

Decision: Capability ladder. No dates. No owners. No promises. A feature ships when its gate passes; the release class is a classification of which gate outcome enables it, not a delivery promise.

Consequence: Brief §3. releases.md's \[release.R&lt;n&gt;] blocks have version, name, reference\_hardware, release\_blocking\_gates, components, features\_off, tier1\_events. None of them have a date or an owner. The R4 block explicitly has shipping\_obligation = false, has\_date = false, has\_owner = false.



D-100 · The rewrite itself

Status: decided

Context: The pre-rewrite spec was \~100,000 words in a single document. It was unpublishable — no one could onboard from it, and the archaeology was drowning the current design.

Decision: Split into four artifacts:

Brief (SUL-BRIEF.md) — front door, identity, scope, non-goals, invariants, hardware envelope, reader's guide.

Architecture Book (SUL-ARCHITECTURE/Ch. 01–17) — one chapter per subsystem, fixed template.

Ledger (SUL-LEDGER/gates.md, baselines.md, failures.md, guards.md, releases.md) — machine-readable source of truth for gates, baselines, failure modes, AST guards, release mapping.

Decision Log (SUL-DECISIONS.md, this file) — append-only archaeology.

Nothing was cut. Every mechanism, every number, every gate, every failure code, every AST guard, every config key, every rejection rationale survives in one of the four artifacts. The container changed; the content did not.

The test for whether the rewrite worked: a new engineer reads the Brief in an hour, picks a subsystem, reads its Architecture chapter in an hour, and reads the Gate Ledger entries for that subsystem without needing to open anything else. If that's true, the core problem is fixed and nothing was cut.

Consequence: This file exists. README.md is the navigation. The Brief's §10 "What Changed in This Rewrite" maps old spec sections to new artifacts.



D-101 · A.1 scope is per release class

Status: decided



Context: gates.md defined A.1 as "release-blocking gates" and listed gates from R0, R2, and R3 in the same bucket. This made it read as if R0 could not ship until R2 and R3 gates passed.



Decision: A gate in A.1 is release-blocking for the release class named in its `release` field. A gate assigned to R2 does not block R0. `release-blocking: yes` means "the release class named in `release` cannot ship if this gate fails." A.2 remains gated shipping components: the feature does not ship until the gate passes, but the release can ship without it (the feature is listed in `features\_off`).



Consequence: A.1 grows to 12 gates (A.18, A.26, A.54, A.63-Instruct, A.63-Common, A.63-Thinking, A.63-Conversation, A.63-Router, A.92, A.114, A.117, A.152). Each release's blocking-gate list is authoritative in releases.md.



D-102 · A.63 split into per-profile gates

Status: decided (supersedes the single-gate reading of D-003)



Context: A.63 was one gate that bundled R0 (Instruct BFCL), R1 (router accuracy, destructive-action recall, Thinking BFCL), R2 (Conversation quality), and R3 (Coding HumanEval). This made R0's gate depend on R2 and R3 features.



Decision: Split A.63 into:

\- A.63-Instruct (R0): Instruct BFCL ≥65, Instruct destructive-action warning recall 100%.

\- A.63-Common (R0): shared training data and recipe gate; must pass before any profile gate.

\- A.63-Thinking (R1): Thinking BFCL ≥65, multi-turn, reasoning-token budget.

\- A.63-Conversation (R2): Conversation quality, multi-turn, KV reuse.

\- A.63-Router (R1): router accuracy ≥95%, destructive-action recall 100%, profile-switch latency, determinism, fallback.

A.101 remains the Coding profile gate (R3).



Consequence: D-003's reference to "the A.63 gate (per-profile BFCL ≥65 non-live on Instruct and Thinking, ≥95% router accuracy, 100% destructive-action recall)" is read through this split. R0's blocking gates are A.63-Instruct and A.63-Common; R1 adds A.63-Thinking and A.63-Router; R2 adds A.63-Conversation. The Hammer swap-in (A.71) remains the fallback if A.63-Common or A.63-Instruct fails.



D-103 · ReTrace is R2+; R0 uses non-ReTrace VRAM

Status: decided



Context: Ch. 10 §10.24 described ReTrace as a "shipping requirement" for Combat Full, but releases.md R0 lists ai.retrace as off and A.54 is R2.



Decision: ReTrace is a shipping requirement from R0.1 onward (as soon as A.54 passes). R0 ships without ReTrace at \~1.67–1.77 GB. R0.1 adds ReTrace and drops to \~1.5 GB. The ReTrace-on figures (\~1.30–1.45 GB) apply from R0.1 onward. Under Phase 2's general 3 GB combat ceiling, all configurations fit.



Consequence: HD2's 2.5 GB ceiling (retired in Phase 2) is replaced by the general 3 GB combat ceiling. Ch. 10 §2.1, §2.10, and §10.24 are patched accordingly.



D-104 · Markdown is the canonical ledger format

Status: decided



Context: The Brief and guards.md referenced gates.toml / baselines.toml / failures.toml / guards.toml / releases.toml, while the repo layout and the actual files are .md.



Decision: Markdown is canonical. A generated TOML mirror is a future build step. CI parses the Markdown tables. All .toml references to the ledger are replaced with .md. `release.toml` (the installed manifest at %APPDATA%/SUL/release.toml) and `VERSIONS.toml` (submodule pins) are different files and are not affected.



Consequence: Brief §3 and §9.2, guards.md, and all architecture chapters are patched. README already used .md; only the "six artifacts" typo is fixed.



D-105 · Third-party driver policy

Status: decided



Context: Ch. 16 §16.5 said "kernel-level interaction of any kind" is structurally refused, but Share-Play (A.66) depends on ViGEmBus, audio routing (A.87) depends on VB-Cable, and broadcast virtual audio devices (A.129) depend on USB/IP. All three are user-installed third-party drivers.



Decision: SUL ships zero kernel-mode components. It does not bundle, sign, load, or install a driver. It may depend on a user-installed third-party driver; it detects it at startup and tells the user which driver is missing. The "no kernel-mode interaction" invariant means "SUL does not ship or load kernel code," not "SUL refuses to work with a driver the user installed." Ch. 16 §16.5.1 is added.



Consequence: The structural-refusal list and Ch. 14 §2.16 are patched to point at §16.5.1. The anti-cheat story remains: SUL does not add a kernel attack surface; it does not claim the user's machine has none.



D-106 · Startup abort and build failure are not Modes

Status: decided



Context: failures.md used "Mode F at startup" for config errors and labeled Kani/Miri build failures as Mode F. Mode F is defined as cascading persistent runtime failure that escalates to Coder repair.



Decision: A config error that aborts startup, and a build failure (Kani, Miri, merge mismatch, net tripwire, write-site violation), are not Modes. The Mode column reads "— (startup abort)" or "— (build failure)." E\_INFER\_INVALID\_OUTPUT is Mode B, not Mode A.



Consequence: failures.md is patched. The Mode F escalation summary is clarified.



D-107 · RustXNG license verification gate (A.161)

Status: decided



Context: references.md records RustXNG as "likely AGPL-3.0 — verify before shipping." RustXNG is in the R1 search pipeline, not R3.



Decision: Add A.161 (A.2, R1, non-blocking). Confirm that integrating RustXNG as a separate local process (MCP over localhost, not linked into sul.exe) is compatible with SUL's MIT/Apache license. If AGPL-3.0 and legal review rejects the separate-process basis, the search pipeline falls back to direct\_fetch (already specified as the E\_SEARCH\_PIPELINE\_DEGRADED path). The search pipeline ships either way.



Consequence: A.161 is added to gates.md A.2. releases.md R1's search pipeline line records the fallback. The declared network surface list (Ch. 16 §16.15.14) is unchanged if RustXNG ships; if direct\_fetch becomes the default, the RustXNG MCP surface is removed.



D-108 · A.92 moved from A.2 to A.1

Status: decided



Context: A.92 (vault) was in A.2 but releases.md treated it as release-blocking for R0.



Decision: Move A.92 to A.1. It is release-blocking for R0. The vault remains opt-in at runtime (`\[vault] enabled = false` by default), but the component ships and must be verified.



Consequence: A.1 grows; A.2 count is unchanged (A.92 removed, A.161 added).



D-109 · HD2 VRAM: R0/R1 (no ReTrace) vs R2+ (ReTrace)

Status: decided



Context: The HD2 VRAM calculation in Ch. 1 §5.3, Ch. 3 §3.24, and Ch. 10 §2.1/§2.10/§10.24 assumed ReTrace and ToolPRM were always active. They are not — both are gated.



Decision: R0 HD2: Combat Full Instruct \~1.65–1.75 GB + OCR \~21 MB = \~1.67–1.77 GB. R0.1 HD2 (once A.54 passes): \~1.5 GB. R1 HD2: Combat Full Thinking \~1.70–1.80 GB + OCR \~21 MB = \~1.72–1.82 GB. R2+ HD2: Combat Full \~1.3–1.45 GB + ToolPRM \~60–180 MB + OCR \~21 MB = \~1.53–1.65 GB. All fit under Phase 2's general 3 GB ceiling.



Consequence: The three chapters are patched.



D-110 · Ledger counts reconciled

Status: decided



Context: Brief §9.2 said A.1=7, A.2=60, A.3=17, A.4=40; gates.md said A.1=7, A.2=80, A.3=18, A.4=39.



Decision: gates.md is canonical. After this correction pass: A.1=12, A.2=80, A.3=18, A.4=39, A.5=18. Brief §9.2 is patched to match.



D-111 · VRAM posture — minimize, don't trade

Status: decided



Context: The user's design intent is "SOTA quality/speed/accuracy at the lowest VRAM possible, with no tradeoffs between those dimensions." This is a stronger principle than "fit under a ceiling." It makes every optimization mandatory and turns each gate into a "no-trade threshold."



Decision: Rule 1 of the VRAM posture (Brief §7.5): every VRAM-saving optimization is mandatory. ReTrace, STAR-KV/GAAC, SPEED-Q/APEX, the full speculation chain, ToolPRM, and quantization all ship as soon as their gates pass. No feature ships that trades quality, speed, accuracy, or performance for VRAM savings. The design always targets the lowest VRAM at which every gate still passes.



Consequence: The individual feature gates (A.54, A.96, A.97, A.99, A.100) become "no-trade thresholds" — the feature ships at the setting that minimizes VRAM while passing the gate. The aggregate ceiling (Rule 2) is a cap, not a target.



D-112 · Layered VRAM ceiling; HD2's 2.5 GB retired

Status: decided



Context: The spec had a HD2-specific 2.5 GB ceiling. Kernel-AC does not impose a VRAM ceiling (it scans process memory, not VRAM); the 2.5 GB was conservative, not structural.



Decision: The VRAM budget is layered (Brief §7.5): idle ≤500 MB; game running with combat AI off ≤2 GB (25% of 8 GB); game running with combat AI on ≤3 GB (37.5% of 8 GB) — the general combat ceiling for all games; Deep / broadcast 4K / FG are explicit Tier 1 exceptions. HD2's 2.5 GB special case is retired.



Consequence: Ch. 1 §5.3, Ch. 3 §3.24, Ch. 10 §2.1/§2.10/§10.24, and releases.md reference configs are patched. The compatibility validator (A.117) gains rule #35 (Ch. 1 §4.2) enforcing the layered ceiling.



D-113 · 500 MB idle target

Status: decided



Context: The user confirmed 500 MB as the acceptable idle VRAM. "Less is better as long as it doesn't trade anything else."



Decision: Idle VRAM target is ≤500 MB. The design minimizes below 500 MB if possible without trading quality/speed/accuracy.



Consequence: Baseline `\[vram.idle] footprint\_mb` = { median = 350, p99 = 500 }. Ch. 1 rule #35 enforces.



D-114 · Combat AI ceiling is a cap, not a target

Status: decided



Context: The user said "minimize, don't trade" and "i still would prefer the application taking half of my vram." Combat Full is the primary exception, but the 3 GB ceiling is a cap, not a target.



Decision: Combat AI takes the lowest VRAM that keeps every gate passing. It does not spend headroom just because the ceiling is 3 GB. The R2 reference config's Combat Full (\~1.5 GB with ReTrace, ToolPRM, full spec chain) is well under the ceiling because the design minimized, not because the ceiling forced it.



Consequence: Baseline `\[vram.game\_combat] footprint\_mb` = { median = 1500, p99 = 3000, note = "cap, not target" }.



D-115 · Deep / broadcast 4K / FG are explicit exceptions

Status: decided



Context: Deep Coder, 4K broadcast, and frame generation are clearly high-VRAM. The user wants them available but not silently loaded with a game.



Decision: Deep, broadcast at 4K, and FG are explicit Tier 1 exceptions. They are refused by default with a game running; the user must accept a Tier 1 confirmation to enable them with a game. Deep is for no-game coding; broadcast at 1080p/1440p fits within the general 2 GB substrate ceiling and is not an exception.



D-116 · OSIRIS AI as GEV layer taxonomy reference

Status: decided



Context: OSIRIS AI (osirisai.live) is a live geospatial-intelligence platform whose layer list is almost exactly what A.137 describes.



Decision: GEV adopts OSIRIS AI's layer taxonomy as a reference for the layer set, the renderer's visual target, and the per-layer toggle structure. OSIRIS is a reference, not a dependency. sul-gev remains a clean-room wgpu renderer.



Consequence: Ch. 15 §2.3 gains the layer set and renderer target. A.137 criterion extended: "render 10,000+ geospatial objects at 60 fps across at least 8 of the OSIRIS layer classes."



D-117 · Picarta as geolocation comparison

Status: decided



Context: Picarta.ai is an image geolocation service. Direct peer to Oldcircle/geo-sleuth (already in spec).



Decision: If Picarta's model is usable (open weights or self-hostable API) and beats geo-sleuth by ≥5 percentage points on the A.137 eval set, it replaces geo-sleuth as the default. Otherwise, geo-sleuth remains.



Consequence: A.137 comparison clause. Ch. 15 §2.3 gains the reference.



D-118 · Higgs Audio TTS engine (A.162)

Status: decided



Context: Higgs Audio (boson.ai/higgs-audio) is a recent open-source TTS system.



Decision: Add `\[tts] engine = "higgs\_audio"` as a third option alongside Piper (default) and Kokoro. Gated by A.162. Must meet A.88 and A.85 latency gates and respect the idle VRAM ceiling.



Consequence: A.162 gate. Ch. 4 §2.5 gains the Higgs Audio section. If A.162 fails, Higgs Audio stays a \[DEPRECATED] evaluation.



D-119 · VoxCPM character-voice engine (A.143 comparison)

Status: decided



Context: VoxCPM (voxcpm.net) is a TTS + voice-cloning system. Peer to VoiceStudio (A.143).



Decision: Evaluate VoxCPM against VoiceStudio on the A.143 character-voice-similarity and latency gates. The better engine is the default. Structural refusal applies unchanged — VoxCPM is a character-voice engine, not a bypass.



Consequence: Ch. 15 §2.7 gains the VoxCPM comparison. A.143 gate unchanged; comparison is part of the evaluation.



D-120 · MCP servers are the canonical source of new agent tools

Status: decided



Context: The tool registry (Ch. 11 §2.19) is a fixed list. MCP servers (punkpeye/awesome-mcp-servers) are a concrete external source of new tools.



Decision: MCP servers are the canonical source of new agent tools. Each tool adopted from the list requires: a tool-registry entry, a network-surface declaration, a license check, and (if destructive) a Tier 1 event. The mechanism is generic; specific servers are adopted as needed.



Consequence: Ch. 11 §2.19 gains the MCP mechanism subsection. Ch. 17 gains R.28 (MCP servers).



D-121 · OpenHands as agentic coding reference

Status: decided



Context: OpenHands is a well-known open-source agentic coding system. Deep Coder's design should be compared against it.



Decision: OpenHands provides a reference for planner/executor decomposition, tool registry design, and multi-turn memory. sul-agent adopts the lessons (planner/executor split, deterministic verification) but not the architecture. OpenHands is a reference, not a dependency.



Consequence: Ch. 10 §10.13 gains the comparison subsection. Ch. 17 R.4 gains the link.



D-122 · DeepSeek models and eval-harness reference

Status: decided



Context: DeepSeek models are candidates for the Deep Coder checkpoint. deepseek-harness is a reference for eval-harness design.



Decision: Evaluate DeepSeek-V4 series against K2-Horizon-7B on the A.108 (post-training benchmark lift) and A.110 (PalQuant KV) gates. If a DeepSeek model wins by ≥3 points on the relevant gate, it replaces K2-Horizon. The A.63 eval harness takes design reference from deepseek-harness.



Consequence: Ch. 10 §2.1 gains the model candidates note. Ch. 17 R.4 gains both links.



D-123 · SearXNG provenance (informs A.161)

Status: decided



Context: RustXNG is based on SearXNG. SearXNG is AGPL-3.0; RustXNG inherits that risk.



Decision: SearXNG provenance is recorded in Ch. 8 §2.5. A.161 verifies the license compatibility of the separate-process integration.



Consequence: Ch. 8 §2.5 gains the provenance note. Ch. 17 R.4 gains the link.



D-124 · WASM isolation for security toolkit (A.163)

Status: decided



Context: Docker is the security toolkit's current isolation primitive. WASM is lighter and might fit better on the reference rig.



Decision: WASM isolation (via Wasmtime or WASM Micro Runtime) ships as an additional option, gated by A.163. Docker remains the default. WASM is an additional isolation layer, not a replacement.



Consequence: Ch. 15 §2.6 gains the WASM section. A.163 gate. Ch. 17 R.10 gains the link.



D-125 · CrowdSec-style threat intelligence pattern

Status: decided



Context: CrowdSec provides a reference for behavior-based detection plus community threat data.



Decision: sul-watchdog adopts the pattern. SUL's version is more conservative: the threat log contains file hashes and event types, never file contents; sharing is opt-in via hive-mind.



Consequence: Ch. 12 §2.8 gains the pattern note. Ch. 17 R.10 gains the link.



D-126 · Containerized image/PDF tools (A.170)

Status: decided



Context: docker-gimp and Stirling PDF are containerizable. They fit the security-toolkit's container-isolation pattern.



Decision: `edit\_image` (GIMP) and `edit\_pdf` / `merge\_pdf` / `split\_pdf` (Stirling PDF) ship as agent tools, gated by A.170. Container isolation matches the security toolkit: no network, read-only filesystem except input.



Consequence: Ch. 11 §2.19 gains the tools. Ch. 15 §2.6 gains the container references. A.170 gate.



D-127 · Jellyfin as local library source (revises music player non-goal)

Status: decided



Context: The music player is local-first. Jellyfin is self-hosted, so it is also local-first. Commercial streaming services remain rejected.



Decision: Jellyfin is accepted as an optional `\[music.library.jellyfin]` source. The music player non-goal is revised from "streaming service integration" to "commercial streaming service integration." Self-hosted libraries (Jellyfin, Nextcloud) are accepted.



Consequence: Ch. 5 §3.1 gains the Jellyfin source. A.164 gate. Ch. 16 §16.15.14 gains the Jellyfin network surface.



D-128 · Nextcloud pack sync backend (A.165)

Status: decided



Context: Pack sync uses git. Some users may prefer Nextcloud.



Decision: `\[packs.sync] backend = "nextcloud"` is an optional backend alongside git. Gated by A.165. Same local-first posture as Jellyfin.



Consequence: Ch. 11 §2.15 gains the Nextcloud backend. A.165 gate. Ch. 16 §16.15.14 gains the Nextcloud network surface.



D-129 · LibreTranslate backend (A.166)

Status: decided



Context: Translation currently uses whisper.cpp. LibreTranslate is a self-hostable alternative.



Decision: `\[translation] backend = "libretranslate"` is an optional backend alongside whisper.cpp. Gated by A.166. Local-first.



Consequence: Ch. 11 §2.19 gains the translate tool. A.166 gate. Ch. 16 §16.15.14 gains the LibreTranslate network surface.



D-130 · Additional agent tools (A.167–A.171, A.174–A.178)

Status: decided



Context: A number of SPEC links expand the agent's tool set: ArchiveBox, Changedetection.io, LocalSend, Maxun, Pexels, Ninite, VirusTotal, HaveIBeenPwned, TinEye.



Decision: Each ships as a gated agent tool via its own gate (A.167, A.168, A.169, A.171, A.174, A.175, A.176, A.177, A.178). All are A.2 (non-blocking). All require network-surface declarations and license checks.



Consequence: Ch. 11 §2.19 gains the tools. Ch. 15 §2.6 gains the container tools. Ch. 16 §16.15.14 gains the network surfaces. Ch. 17 gains the references.



D-131 · Vaultwarden auth UX reference

Status: decided



Context: Vaultwarden is a lightweight password manager with mature auth UX.



Decision: The auth modal's reauth intervals, session token handling, and auto-lock behavior take UX reference from Vaultwarden. SUL does not integrate Vaultwarden; the patterns are borrowed.



Consequence: Ch. 2 §2.1 gains the UX reference note. Ch. 17 R.10 gains the link.



D-132 · HD2 2.5 GB ceiling retirement sweep (consistency)

Status: decided



Context: The Phase 2 VRAM posture (D-111, D-112) retired HD2's 2.5 GB special-case ceiling in favor of a general 3 GB combat ceiling for all games. The Phase 2 patches updated Brief §7.2, Ch. 01 §5.3, Ch. 03 §3.24, Ch. 10 §2.1 / §2.10 / §10.24, releases.md reference configs, baselines.md §13, and gates.md A.117. Two prose locations still carried 2.5 GB HD2-ceiling language that Phase 2 missed: Ch. 14 §2.4 (the Hive-Mind compatibility registry model matrix — the `sul\_toolprm\_enc` and `ToolRM Qwen3-4B` rows) and Ch. 16 §3.2 (the co-residence rules paragraph).



Decision: The residual 2.5 GB language is retired in both locations.



Ch. 14 §2.4 — the `sul\_toolprm\_enc` row previously read "fits HD2 ceiling with Combat Full (SPEED-Q 4-bit) + OCR at \~1.53–1.65 GB total"; it now reads "fits the general 3 GB combat ceiling with Combat Full (SPEED-Q 4-bit) + OCR at \~1.53–1.65 GB total." The `ToolRM Qwen3-4B` row previously read "exceeds HD2 ceiling by \~2 GB"; it now reads "exceeds the general 3 GB combat ceiling by \~0.8–1 GB" — the arithmetic check that 2.3–2.5 GB (ToolRM-4B Q4) + \~1.5 GB (Combat Full) ≈ 3.8–4.0 GB is \~0.8–1.0 GB over a 3 GB ceiling, not \~2 GB (which was the excess over the retired 2.5 GB HD2 ceiling). The remaining rows in the matrix reference specific VRAM figures, not ceilings, and are unchanged. The K2-Horizon-7B "Does not fit during HD2" note is still accurate under the general 3 GB ceiling (6.46 GB Q5\_K\_M weights + KV exceeds 3 GB regardless of ceiling) and is unchanged.



Ch. 16 §3.2 — the co-residence rules paragraph previously read "Combat Full (all four profiles) fits under the 2.5 GB HD2 ceiling with ReTrace active"; it now reads "Combat Full (all four profiles) fits under the general 3 GB combat ceiling (Phase 2) with ReTrace active." The rest of the paragraph (the 1.53–1.65 GB total, the Deep does-not-fit note, the ED co-residence arithmetic, the old three-tier obsolescence note) is unchanged — those figures were already correct under either ceiling.



In both locations, the correction is recorded in situ with a bracketed "\[Correction D-132 note …]" so a future reader can trace the change without cross-referencing this entry.



Consequence: The HD2-specific 2.5 GB ceiling no longer appears anywhere in the spec except as historical reference inside D-103 / D-109 / D-112 / D-132 (which is where it belongs — the append-only rule requires the archaeology to be preserved). All shipping-path prose now uses the general 3 GB combat ceiling per D-112.



D-133 · "Mode F at startup" → "— (startup abort)" (consistency)

Status: decided



Context: Phase 1 Patch 8 / D-106 reclassified config-error startup aborts and build failures out of the Mode taxonomy. Failures.md now reads "— (startup abort)" or "— (build failure)" for those entries instead of "Mode F at startup." Ch. 14 §2.11's Mode E example list still carried the pre-D-106 language in one bullet: "E\_MEDUSA\_TEMP\_SCALING\_MISSING / E\_MEDUSA\_OWN\_HEAD\_VARIANT → abort startup with config error (Mode F)."



Decision: The parenthetical is changed from "(Mode F)" to "(— startup abort)" to match failures.md and D-106. The preceding "abort startup with config error" language is unchanged — it already correctly described the behavior; only the Mode-taxonomy label is wrong. A bracketed "\[Correction D-133 note …]" is recorded in §2.11 in situ.



Consequence: Ch. 14 §2.11 is now consistent with failures.md and with D-106. No other location in the spec uses "Mode F at startup" for a config-error startup abort or for a build failure — the sweep was already complete elsewhere in Phase 1 Patch 8.



D-134 · Ch. 11 §2.14 cross-reference audit (consistency)

Status: decided (audit result — no textual change)



Context: During the D-132 / D-133 consistency review, Ch. 11 §2.14 was flagged as a possible residual inconsistency: it begins a paragraph "§12.1 Tier 1 model (now releases.md): Coder AI migration-drafting runs as GitHub Actions workflow." The concern was that "§12.1 Tier 1 model" was a pre-rewrite section reference (the Data Pack Evolution Tier 1 — Assisted Migration Drafting) which D-046 maps to the terminology distinction in Ch. 14 §2.1, and that the pointer might now be stale.



Audit result: The pointer is accurate. The paragraph already carries the "(now releases.md)" forward-pointer — it does not claim that §12.1 still exists as a live section reference; it explicitly acknowledges the renumbering. D-046 records the terminology distinction (Data Pack Evolution Tier 1 ≠ Tier 1 event) and this is exactly the pattern used here: the migration-drafting runs as a GitHub Actions workflow, its \*trigger\* is the Dual-Gate Safety Protocol (Ch. 14 §2.3), and its \*output\* is a PR against sul-hive-mind. None of that is affected by the Tier 1 reclassification.



Decision: No textual change to Ch. 11 §2.14. The pointer is preserved as-is. This entry records the audit so that a future editor does not "fix" the pointer by removing it (which would lose the archaeology trail) or by removing the "(now releases.md)" qualifier (which would misrepresent the provenance).



Consequence: Ch. 11 §2.14 is unchanged. The append-only rule preserves this decision as the record of why the pointer was left in place rather than rewritten.




D-135 · Companion read-only health export vs. mobile companion non-goal
Status: decided
Context: PocketPal AI demonstrates fully offline local GGUF + TTS on mobile, and R3's health dashboard / sensing features naturally benefit from mobile viewing.
Decision: The mobile companion (SUL-Mobile) remains a non-goal (D-022 / A.65). However, an opt-in desktop-initiated export (`[companion]`, gated Tier 1) that writes a read-only `health_trends.sulpack` for external offline mobile viewers is permitted and is not a mobile companion product.
Consequence: Brief §5.1 and Ch. 15 gain the `[companion]` read-only export boundary.

D-136 · Vault and sulpack cloud sync deferred (Ente architecture reference)
Status: parked
Context: Ente demonstrates a zero-knowledge client-encrypted presigned S3 upload architecture where the server stores only ciphertext and encrypted metadata.
Decision: Cloud library sync remains rejected for shipping releases. If cross-device vault or `.sulpack` sync is ever revisited, it will follow Ente's client-side encryption + presigned S3 blob pattern with master keys never leaving the device.
Consequence: Ch. 2 §2.9 and Ch. 11 §2.15 record the research-only `[vault.sync]` and `[sulpack.sync]` architectural pointers.

D-137 · Reclassify A.63-Thinking, A.63-Conversation, and A.63-Router from A.1 to A.2
Status: decided (supersedes A.1 bucket assignment in D-101 / D-102)
Context: `gates.md` previously placed `A.63-Thinking`, `A.63-Conversation`, and `A.63-Router` in A.1 (`Blocking: yes`), while their own fallback clauses explicitly stated that R1/R2 can ship with those profiles turned off (`features_off`).
Decision: Move `A.63-Thinking`, `A.63-Conversation`, and `A.63-Router` from A.1 to A.2 (`Blocking: no`). Only `A.63-Common` and `A.63-Instruct` remain release-blocking for R0.
Consequence: A.1 contains 9 release-blocking gates; `gates.md` and `releases.md` are now internally consistent.

D-138 · Phase 4 handoff gate renumbering (A.155–A.167 → A.179–A.195)
Status: decided
Context: The Phase 4 expansion handoff proposed gate IDs `A.155–A.167`, which collided with existing gates `A.155–A.178` in `gates.md`.
Decision: Renumber all Phase 4 gates into the unused `A.179–A.195` range:
- `A.155 (handoff)` → `A.179` (Colibri MoE tiered streaming, R4 research)
- `A.156 (handoff)` → `A.180` (HyperFrames offline HTML→MP4, R2)
- `A.157 (handoff)` → `A.181` (`pptx_generate` editable PPTX skill, R2)
- `A.158 (handoff)` → `A.182` (`sul-fg` post-process FX DAG, R2)
- `A.159 (handoff)` → `A.183` (`security_audit` multi-stage Coder diff audit, R2)
- `A.160 (handoff)` → `A.184` (`wifi_audit` external aircrack-ng scan, R3)
- `A.161 (handoff)` → `A.185` (`claim_audit` source-grounded fact-check tool, R2)
- `A.162 (handoff)` → `A.186` (`agent.memory` SQLite FTS5 + vector recall, R2)
- `A.163 (handoff)` → `A.187` (`entity_ledger.custom_types` JSON Schema entities, R2)
- `A.164 (handoff)` → `A.188` (`agent.user_tasks` SQLite task table, R1)
- `A.165 (handoff)` → `A.189` (`reading_mode` EPUB/MOBI Conversation injection, R2)
- `A.166 (handoff)` → `A.190` (`filee` offline format converter, R1)
- `A.167 (handoff)` → `A.191` (`auth.profiles` local multi-user profile isolation, R1)
- `A.192` (Magnitude hardware kernel autotune, R2)
- `A.193` (Zero-Breach offline spyware IOC scan, R3)
- `A.194` (Multi-camera `skellytracker`/`RTMPose` pose fallback, R3)
- `A.195` (`camofox-browser` isolated fallback fetch, R2)
Consequence: Zero gate ID collisions across `gates.md`, `releases.md`, and `SUL-ARCHITECTURE.md`.

D-139 · Node.js / Electron exclusion preserved for Phase 4 sidecar tools
Status: decided
Context: HyperFrames, `ppt-master`, and `camofox-browser` use Node.js/browser tooling, while Ch. 1 §2.2 structurally forbids bundling Node.js or Electron in `sul.exe`.
Decision: None of these tools may bundle Node.js into `sul.exe` or run as Electron sidecars. They must run strictly inside isolated containers or as optional user-installed external processes, enforced by `guards.md` and `electron-audit`.
Consequence: Zero Node.js/Electron attack surface added to the shipping binary.

D-140 · Architectural-reference-only rejections (FinceptTerminal, Flutter, Twenty, OpenToonz C++)
Status: rejected (as runtime dependencies)
Context: FinceptTerminal (AGPL-3.0), Flutter (second UI framework), Twenty (full SaaS CRM stack), and OpenToonz C++ (binary bloat) were evaluated alongside the Phase 4 handoff.
Decision: Reject all four as direct runtime dependencies. Adopt only their architectural patterns (FinceptTerminal multi-panel layout, Twenty metadata-driven Entity Ledger schema, OpenToonz pure-Rust FX DAG & XSheet timeline model). Record Flutter in Ch. 17 solely as a historical note on the parked mobile non-goal.
Consequence: Single Tauri 2 + React/TS UI stack and clean MIT/Apache licensing preserved.

D-141 · Ch. 01 §11.3 compiler-rule and Miri/Kani boundary clarifications
Status: decided
Context: Ch. 01 §11.3 referenced `thiserror + #[help("...")]` and `#[likely]`/`#[unlikely]`, and mandated Miri/Kani on crates calling Win32/C++ FFI.
Decision: Clarify that `#[help]` diagnostics come from `miette` alongside `thiserror` error enums, `#[likely]`/`#[unlikely]` use a stable Rust helper (`likely_stable` / `cold_path`), and Win32/C++ FFI calls sit behind thin OS adapter traits so Miri/Kani verify pure-Rust ring, nonce, and state-machine logic without choking on OS syscalls.
Consequence: Prevents compiler and CI-harness false positives during R0 implementation.

D-142 · Tier 1-core count reconciliation (20 → 21)
Status: decided
Context: D-085, `README.md`, and `SUL-BRIEF.md` referred to "20 Tier 1-core events," whereas the canonical `tier1_events` array in `releases.md` R0 and `SUL-BRIEF.md §6.8` contains 21 events.
Decision: Record the exact count as 21 without altering D-085's historical body (append-only rule).
Consequence: `README.md` and `SUL-BRIEF.md` updated to 21.

Closing

This closes the SUL-DECISIONS.md reissue. Entry count: D-001 through D-142. Statuses as recorded:

\- decided: the majority

\- decided (supersedes …): D-102

\- decided (also A.xxx): D-066, D-083, D-084, D-018-adjacent

\- decided (audit result — no textual change): D-134

\- decided (with live trigger): D-003

\- rejected: D-008, D-014, D-015, D-025, D-026, D-027, D-028, D-029, D-030, D-031, D-032, D-033, D-034, D-035, D-036, D-037, D-038

\- parked: D-021, D-022, D-023, D-024, D-039

\- archived: D-040

\- merged: D-041 through D-055, D-092 through D-097

\- decided (consistency): D-132, D-133



The append-only rule applies to this file. Any future correction is a new D-NNNN, not an edit to an existing one.


### D-143 — Application-wide runtime and build performance optimizations (2026-11-18)
- **Status**: decided
- **Scope**: Cross-cutting (`Ch. 01`, `Ch. 02`, `Ch. 04`, `Ch. 05`, `Ch. 06`, `Ch. 07`, `Ch. 11`, `Ch. 12`, `Ch. 13`)
- **Decision**: Adopt `mimalloc` (`#[global_allocator]`), 64-byte cache-line-padded wait-free SPSC rings (`sul-wire` / `sul-ring`), Windows 11 EcoQoS opt-out for real-time audio/broadcast/overlay threads, unified SQLite WAL/`mmap_size`/`prepare_cached` + batched telemetry commits, `FILE_FLAG_OVERLAPPED` + `PrefetchVirtualMemory` + `blake3`/`zstd`-dict `.sulpack` loading, parallel WebView2 environment pre-warm, and `target-cpu=x86-64-v3` with `[profile.dev.package."*"] opt-level = 2` and `[profile.release-ci]` (`lto = "thin"`).
- **Rationale**: Improves latency, frame pacing, cold-start time, and memory efficiency across every subsystem without cutting any feature or adding kernel-mode code.


### D-144 — Ground-up and open-source-backed second performance sweep (2026-11-18)
- **Status**: decided
- **Scope**: Cross-cutting (`Ch. 01`, `Ch. 04`, `Ch. 08`, `Ch. 10`, `Ch. 11`, `Ch. 12`, `Ch. 13`, `Ch. 17`)
- **Decision**: Wire `simsimd` (`R.8`), `aho-corasick` + `memchr` (`R.8`) single-pass DFA prefiltering, `parking_lot` (`R.8`) locks, a double-buffered `mmap` frame-sharing slot (`mmap-sync` / `shm-rings` pattern, `R.8`/`R.14`) for `sul-vision.exe`, a ground-up page-locked (`cudaHostAlloc`) async DMA staging ring for `sul-kv-tier` / ReTrace, and pre-allocated per-turn/per-frame scratch arenas. Verified full license and runtime compatibility across `R.1`–`R.32` (MIT/Apache-2.0 in `sul.exe`; AGPL/GPL/Node tools isolated out-of-process or in containers).
- **Rationale**: Extracts maximum throughput and minimum latency from already-referenced open-source crates and ground-up primitives with zero feature cuts or licensing conflicts.


### D-145 — Zero-copy GPU capture, completion I/O, exclusive audio, prefix PagedAttention, and Windows PGO alignment (2026-11-18)
- **Status**: decided
- **Scope**: Cross-cutting (`Ch. 01`, `Ch. 04`, `Ch. 05`, `Ch. 06`, `Ch. 08`, `Ch. 10`, `Ch. 13`, `Ch. 17`)
- **Decision**: Lock in `windows-capture` + `cudarc` / `NVIDIA/cuda-rust` D3D11-CUDA/NVENC zero-copy VRAM capture (keeping `D-144` `mmap` as non-NVIDIA fallback inside the single CIG-aware CUDA context), `compio` (Windows IOCP completion I/O) for `.sulpack`/VFS/save-shadow disk ops, `rkyv` 0.8 `bytecheck` zero-copy `sul-wire` IPC (`A.22b`), `mistral.rs`-pattern PagedAttention + copy-on-write prefix caching (`A.4`, `A.19b`), `wasapi-rs` exclusive mode + `rubato` SIMD resampling (`A.119`–`A.122`), and `cargo-pgo` + FatLTO + `/OPT:REF,ICF` for Windows PE `sul.exe` (replacing Linux-only LLVM BOLT per `llvm/llvm-project#72205`).
- **Rationale**: Eliminates PCIe frame copies, thread-pool file I/O overhead, IPC deserialization, redundant prefix prefill, and Windows audio mixer jitter while fixing a Linux-only build assumption.

### D-146 — Ground-up Rust/CUDA kernels, redb VFS/cache, lz4_flex, kitoken, FX DAG, and hybrid memory (2026-11-18)
- **Status**: decided
- **Scope**: Cross-cutting (`Ch. 03`, `Ch. 08`, `Ch. 09`, `Ch. 10`, `Ch. 11`, `Ch. 13`, `Ch. 17`)
- **Decision**: Lock in stable-Rust `NVIDIA/cuda-rust` (`cutile-rs`) kernels for `sul-vision` preprocessing, `A.105` STAR-KV dequant-attend, and `A.43` `zstd_gpu` inside the single CIG-aware CUDA context; `redb` ACID zero-copy B-tree for `A.41` VFS writeback journal, `A.40` pack migration, and `A.46`/`A.58b` `blake3`-keyed search cache; `lz4_flex` (`>= 0.13.0`, `safe-decode` enabled) for warm-RAM KV/frame swap; `kitoken` for local token counting; clean-room `wgpu`/SPIR-V `A.182` FX DAG; and SQLite `FTS5` + `simsimd` hybrid memory (`A.186`).
- **Rationale**: Resolves `A.5` infrastructure stubs (`A.40`, `A.41`, `A.46`, `A.58b`) and delivers ground-up, MIT/Apache-2.0-compatible performance and quality across every subsystem.

### D-147 — Master handoff legitimacy audit, Windows/Ampere rectifications, and R0 validator/router lock-in (2026-11-18)
- **Status**: decided
- **Scope**: Cross-cutting (`Ch. 01`, `Ch. 02`, `Ch. 07`, `Ch. 10`, `Ch. 11`, `Ch. 13`, `Ch. 17`, `CLAUDE.md`, `Cargo.toml`, `.cargo/config.toml`, `xtask`)
- **Decision**: Audit and apply the master handoff after rectifying platform and architectural errors: (1) add `core_affinity = "0.8.3"` + `crossbeam-epoch = "0.9.21"` for core-pinned lock-free runtime threads; (2) remove Linux-only `io-uring` from workspace `compio` features so `compio` targets Windows IOCP; (3) enable Windows Control Flow Guard (`-C control-flow-guard`) in `.cargo/config.toml` instead of Linux/nightly `-Z sanitizer=cfi`; (4) use Win32 `CreateFileMappingW`/`MapViewOfFile` section security descriptors instead of POSIX `fcntl` FD seals; (5) restrict FlashAttention-3 to Hopper SM 9.0+ and keep FlashAttention-2 on RTX 3060 Ti Ampere SM 8.6; (6) preserve `.sulpack` signed data packs (`Ch. 11`), `Q4_K_S` Combat Full (`Ch. 10`, not BitNet b1.58), TPM+DPAPI+XChaCha20-Poly1305 vault (`Ch. 02`, not VBS enclaves), and 21 Tier 1 OS-approval events (`releases.md`); (7) upgrade `xtask` with R0 Build Order Validator checks (Edition 2024/MSRV 1.85, zero-`electron`, zero-`io-uring`, layer boundaries, release parity), add zero-allocation critical-path & temporal hysteresis (`§2.12.1`) to Combat Full router, and add `docs/SESSION_STATE.md` tracking to `CLAUDE.md`.
- **Rationale**: Integrates every valid handoff capability while preventing Linux-only build failures, hardware mismatches, and silent architectural drift.

### D-148 — Whole-chart module performance sweep and R0 substrate crate scaffolding (2026-11-18)
- **Status**: decided
- **Scope**: Cross-cutting (`Ch. 01`–`Ch. 17`, `Cargo.toml`, `CLAUDE.md`, `crates/sul-ring`, `crates/sul-wire`, `crates/sul-trust`, `crates/sul-metrics`)
- **Decision**: Add `arc-swap = "1.9.5"`, `rustc-hash = "2.1.3"`, `bumpalo = "3.20.3"`, and `smallvec = "1.16.5"` to workspace dependencies; apply module-by-module optimizations across `Ch. 01`–`Ch. 16` (`§13.5.8`) including wait-free config hot-reload, `DComp` overlay dirty-rect damage tracking, `redb` group commits, and zero-alloc audio callbacks; and scaffold R0 substrate crates `sul-ring`, `sul-wire`, `sul-trust`, and `sul-metrics` in `sul-r0-scaffolds.txt` wired into workspace `Cargo.toml`.
- **Rationale**: Gives Claude a compilable 6-crate R0 workspace on first run while extending zero-cut performance optimizations to every module in the architecture.

### D-149 — Declare the Steam Web API and a Discord webhook as network surfaces (2026-11-21)
- **Status**: decided
- **Scope**: `Ch. 16` (§16.15.14), `SUL-LEDGER/guards.md` (Network tripwires), `SUL-LEDGER/releases.md`, `SUL-BRIEF.md`, `xtask/src/network.rs`, `crates/sul-net`
- **Decision**: The owner added two surfaces to the declared network list before any code calls them: (1) the Steam Web API (`api.steampowered.com`), public player data keyed by the user's SteamID64, read-only, with any API key user-supplied and kept out of source control and logs; (2) a Discord webhook (`discord.com`) for the clipping engine's social/Discord toggle only, outbound posts only, with the webhook URL treated as a secret and masked in logs. Both are carried over from the V5.1 build's owner decisions (`docs/decisions/0003`, `0004`). Both live behind the one declared package `sul-net`; the `ac-regression` network guard lists them under that package.
- **Rationale**: The `ac-regression` network guard fails on any surface that is not declared. Declaring these two first means the old Steam and Discord work can be merged into the new design without an undeclared-surface failure, and keeps the rule "declare before you call" intact. Nothing calls either surface yet, and `sul-net` stays empty.

### D-150 — Remove the duplicate copy of the brief from SUL-LEDGER/releases.md (2026-11-22)
- **Status**: decided
- **Scope**: `SUL-LEDGER/releases.md`, `xtask/src/release.rs` (`cargo xtask release-check`), `crates/sul-ipc-types` (comments)
- **Decision**: The owner chose to remove the duplicate. A line-by-line comparison (Markdown escapes, tabs and case normalised) found every one of the 337 non-blank lines of `SUL-LEDGER/releases.md` in `SUL-BRIEF.md`: 333 word for word; 3 where the brief is the newer text (its R1 and R2 ladder rows move A.63-Thinking, A.63-Router and A.63-Conversation out of the prerequisite gates into a note, and one line differs by a space); and 1 line, the Tauri stack sentence, that the brief carries with more text after it. The "own text" at the end of the file (the reading guide and the "What Changed in This Rewrite" table) is the brief's sections 9 and 10. Nothing unique was lost. The file is now a short placeholder for the release plan the spec describes and nobody has written (the `[release.R0..R4]` and `[reference_config.R0..R3]` blocks). Until that plan exists, `cargo xtask release-check` reads the release ladder from `SUL-BRIEF.md` section 3 and the 21 Tier 1-core event ids from section 6.8. It ignores gate ids written inside parentheses in a ladder row, which are notes and not prerequisites: reading "A.2 gated shipping components" as the gate A.2 would pass by accident, because `gates.md` has a gate with that id. The number of prerequisite gates it finds is therefore 47, not 50.
- **Rationale**: Two copies of one text drift apart, and this copy was already behind the brief. The spec's prose that names `releases.md` as the single source of truth for what ships in which release describes the intended design and is left as written. When the real plan arrives it replaces the placeholder, the gate is pointed at it, and a new entry supersedes this one.

### D-151 — The ring slot header is 64 bytes; the Ch. 7 §2.3 payload formula is corrected (2026-11-22)
- **Status**: decided
- **Scope**: `Ch. 7` §2.3 (slot layout), `crates/sul-ipc-types` (`SLOT_HEADER_BYTES`), `crates/sul-ring`
- **Decision**: The slot header is 64 bytes, one cache line, and the payload is `SLOT_SIZE - 64`. The fields of the §2.3 `Slot` struct add up to exactly 64 bytes (`state` 1 plus 7 padding, `seq` 8, `timestamp` 8, `len` 4, `_pad: [u8; 36]`), so the formula `SLOT_SIZE - 128` was the error: it left the struct 64 bytes shorter than the slot. The owner left the choice to Claude with the criterion "the most performant and optimal choice that allows full functionality". The code already followed the field list; the formula in §2.3 and the code comments changed. The wire format and the golden bytes did not.
- **Rationale**: A 128-byte header spends a second cache line per slot on padding: a 256-byte slot would carry 128 payload bytes instead of 192, and the small Telemetry and Token messages that dominate the rings would pay for it in memory traffic and cache footprint. The four header fields use 28 bytes, leaving 36 spare for later fields, so nothing the spec asks for is lost.
- **Not decided**: whether slot sizes should be multiples of 128, so that a slot header never shares a 128-byte pair of cache lines with the previous slot's last payload line (crossbeam pads to 128 on x86-64 for the same reason). Unmeasured; settle it with a benchmark when `sul-ipc` picks its slot sizes (R0 layer 3).

### D-152 — The FailureMode letters follow SUL-LEDGER/failures.md (2026-11-22)
- **Status**: decided
- **Scope**: `crates/sul-ipc-types` (`FailureMode` documentation), `SUL-LEDGER/failures.md` ("Mode definitions"), `Ch. 1` §3.4
- **Decision**: The owner decided the ledger wins. A = LLM inference timeout, B = invalid structured output, C = IPC channel death, D = model-file corruption, E = Rust panic in a supervised subsystem thread, F = cascading persistent failure, each with the recovery procedure `failures.md` gives. The one-line meanings the scaffold carried ("retry with backoff", "degrade", "hard refusal"...) are retired: a recovery step belongs to a Mode's procedure, not to the meaning of its letter. The enum keeps its variants and discriminants (`ModeA` to `ModeF`, 0 to 5), so the wire format and the golden bytes do not change; only the documentation does. A startup abort, a build failure and an "informational" entry are not Modes and have no variant.
- **Noted, not decided**: the ledger disagrees with itself about E. Its definition is a Rust panic, but 24 of its 203 error-code rows are Mode E and none has a panic as its trigger (they are refusals and session-long degradations, such as `E_UNKNOWN_ARCH` and `E_VLM_BACKEND`), and `Ch. 1` §3.4 calls E "persistent". C is likewise used for any recoverable component failure (81 rows), not only IPC channel death. So code reports the letter in the row of the error code, never one inferred from a definition, and the owner is asked which text to amend.
- **Rationale**: The ledger is the stated source of truth for the failure taxonomy (`README.md`, source-of-truth rule), and the scaffold's comments had no source. Keeping the discriminants means no migration.

### D-153 — Guard that the substrate crates keep #![forbid(unsafe_code)] (2026-11-22)
- **Status**: decided
- **Scope**: `xtask` (`cargo xtask ac-regression` and `pipeline`), `crates/sul-ipc-types`, `crates/sul-ring`, `crates/sul-wire`, `crates/sul-trust`, `crates/sul-metrics`
- **Decision**: The owner asked for a guard in `cargo xtask ac-regression` that fails when a crate on its list no longer has `#![forbid(unsafe_code)]` at the top of its `lib.rs`. The list holds the five substrate crates that have it today. It is an addition: `guards.md` has no such guard. A new crate joins the list in the commit that creates it, unless it must contain `unsafe` code; leaving the list needs a recorded decision.
- **Rationale**: Alignment and the absence of undefined behaviour in `sul-ring` and `sul-wire` rest on the tests, on Miri (not yet run) and on this attribute (D-141, D-147). Nothing noticed if the attribute was deleted.

### D-154 — `manifest` and `trust/*` leave `sul-core`: the manifest is in `sul-trust`, the quarantine in `sul-quarantine`, the package scan in `sul-mod` (2026-11-23)
- **Status**: decided
- **Scope**: `crates/sul-core`, `crates/sul-trust`, `crates/sul-quarantine` (new), `crates/sul-mod`, `crates/sul-builds`, `crates/sul-app`, `src-tauri`, `xtask` (`forbid(unsafe_code)` list), `.github/workflows/ci.yml`, `docs/decisions/0011-trust-split.md`
- **Decision**: The SHA-256 build manifest, the findings every check reports, the integrity checks, the act-without-asking rule (`policy`) and webhook-address checking live in `sul-trust`, directly above `sul-core`. The quarantine lives in a new crate, `sul-quarantine`, which depends on `sul-core` and `sul-trust`. The mod package scan lives in `sul-mod` and reports in `sul-trust`'s `Finding` type. The owner approved the split on 2026-11-21 and, after the cycle in the first placement (the manifest in `sul-builds` would have sat above the integrity and quarantine code that uses it) was put to them, chose on 2026-11-22 to put the manifest in `sul-trust` with the integrity code. Code and tests moved with `git mv`; only imports, three `Finding` visibilities (`confirmed`, `suspicious`, `extension`) and the tests that needed two crates changed (the policy-and-quarantine test to `sul-quarantine/tests`, the manifest and `hash_file` tests to `sul-trust/tests`). `sul-quarantine` joins the `forbid(unsafe_code)` list (D-153) in the commit that creates it. The quarantine is **not** encrypted in this entry: Ch. 14 §14.13.4 asks for an encrypted quarantine, and the owner's design (a fresh random key per quarantined file, stored beside its record, behind a key-source trait that the vault supplies at R0 layer 4) is the next cut.
- **Rationale**: `sul-core` is the substrate every crate stands on and should hold nothing that knows about builds, mods or trust. The spec treats SHA-256 baseline manifests as the Tier 2 check (Ch. 14 §14.13.1) and the quarantine as its own crate (`sul-quarantine`, Ch. 14 §14.13.4, CLAUDE.md R0 build order), and `sul-trust` already existed as the scaffold's home for manifest verification. One-way dependencies (`sul-core` <- `sul-trust` <- `sul-quarantine`) keep the layers acyclic.

### D-155 — The quarantine seals each copy: XChaCha20-Poly1305 (STREAM), a fresh random key per file, the keys behind a key-source trait (2026-11-24)
- **Status**: decided
- **Scope**: `crates/sul-quarantine` (`seal`, `keys`, `quarantine`), `Cargo.toml` and `Cargo.lock` (`zeroize` added; `chacha20poly1305` and `sha2` were already workspace dependencies), `crates/sul-core/tests/write_sites.rs`, `docs/decisions/0012-quarantine-sealing.md`
- **Decision**: Ch. 14 §14.13.4 asks for "copy → verify → record → verify → remove into encrypted quarantine". A quarantined copy is now sealed. The design is the owner's answer of 2026-11-22: a fresh random key for every quarantined file, kept beside its record, behind a key-source trait (`KeySource`) that the vault supplies at R0 layer 4. The choices the owner left to Claude (standing direction of 2026-11-22: performance and optimization, consistent with full functionality) are: XChaCha20-Poly1305, the vault's cipher (Ch. 2 §2.3), in the `aead::stream` STREAM-BE32 construction, in 64 KiB chunks, with a 32-byte header authenticated as associated data of every chunk, so that a changed byte, a changed header, a reordered, repeated, removed or appended chunk and a stream cut short at a chunk boundary all fail to open; "verify" is opening the sealed copy and hashing the plaintext as it comes out, in one pass and with no second copy of the file on disk, so a copy that does not decrypt to exactly the original is never trusted; record version 2 names the cipher, and version 1 records (copies made before this entry, stored as they were) are still listed and restored as they were; a key that cannot be had is reported as missing, damaged or locked and is never mistaken for a copy that does not match, and recovery does not decide a case while the key is unavailable; key material is wiped when dropped; a key file is created with create-new and removed only with its item. The format is this crate's own and is documented in `seal.rs`; it is **not** the vault's file layout, which Ch. 2 §2.3 describes differently (nonces from a base nonce XORed with the chunk index, no chunk size). Nothing depends on the two matching, because the vault takes custody of the keys through `KeySource`, not through the format. The default key source keeps the key in `key.bin` in the item's own folder, so the sealed copy is neutralised (it cannot run, cannot be scanned as the program it was, and comes back byte for byte) but is **not** kept secret from anyone who can read the quarantine folder; that protection arrives with the vault, and nothing in the code or the docs claims it before then.
- **Rationale**: The spec asks for an encrypted quarantine and the owner chose the key design; an authenticated construction was needed so that tampering with a stored copy is noticed and not merely hashed after the fact, and STREAM's final-chunk flag is the truncation defence Ch. 2 §2.3 already asks of the vault. A fresh key per file keeps one leaked key from opening any other copy. The pinned format values were checked against an independent implementation (`crates/sul-quarantine/tests/golden/seal_reference.py`: HChaCha20 written from the XChaCha20 draft and checked against the draft's own test vector, the `cryptography` package's ChaCha20-Poly1305, and the chunking written from the format description), so the pinned bytes are the documented format and not just what the code produced. Open, not decided here: Ch. 2 §2.3 pairs XChaCha20-Poly1305 with a 12-byte base nonce XORed with a chunk index, but XChaCha20 takes a 24-byte nonce, so that text cannot be implemented as written; it is raised for R0 layer 4, when the vault is built.

### D-156 — The owner's answers on decision 0013: plan the scoped daily digest, an own fetch client in `sul-net`, a measured-only notation; continue the R0 order (2026-11-25)
- **Status**: decided
- **Scope**: `docs/decisions/0013-nosignups-web-lookup-digest-archive-notation.md` (section 9), `docs/SESSION_STATE.md`, `CLAUDE.md` (the cited range). No spec chapter, crate or config is changed by this entry.
- **Decision**: Four answers to decision 0013, section 8. (Q1) The daily digest (P5) is planned as three layers: a watch list of the sources Jarvis already ingests (Ch. 14 §2.6) plus the owner's additions and the patch notes of the owner's games; owner-chosen openly licensed topics; and the pages the AI itself looked up. It is built in CI and delivered through the existing hive fetch. "The whole internet every day" is not planned (scale and licences, 0013 §5.1 and §5.2). (Q2) The fetch-side token savers of P3 (asking sites for Markdown first, conditional requests) live in a small from-scratch Rust fetch client in `sul-net`, declared as a new network surface. The declaration is written, as its own decision and an amendment of Ch. 16 §16.15.14, when that client is built; it must at least require https only, refuse private, loopback and link-local addresses, limit redirects, cap the size of a response, allow only listed content types, set timeouts, honour `robots.txt` and per-host rate limits, and send no cookies or credentials. Until then nothing calls it, and the spec's rule that only RustXNG makes HTTP requests for search stands. (Q3) The notation (P2, SDN) is measured-only: it is switched on per model profile only if SUL's own eval shows accuracy at least equal to JSON with fewer tokens; stored packs stay JSON. (Q4) The R0 build order continues with `sul-watchdog`, then `sul-crash`, where the share-safe diagnostic bundles (P6) are built; stop and report after each.
- **Not decided by this entry**: P1, P3 (a), (d) and (e), and P4 stay proposals (they were not asked). The archive container, the daily size budget and the release placement of P3 to P5 are asked before any R2 work starts. The Wikipedia text licence is unconfirmed.
- **Rationale**: The owner chose the recommended option on all four questions. The digest is bounded by what bandwidth, storage and licences allow. An own client keeps fetching in the one crate where network code may live and avoids the AGPL duties of a RustXNG fork. Measured-only protects small models from a format they have not seen. The R0 order is the dependency order in `CLAUDE.md`.

### D-157 — `sul-watchdog`: the integrity watchdog's logic, a signed baseline, an event-driven file monitor, a log that shows tampering; `sul_trust::verify_ed25519` (2026-11-26)
- **Status**: decided (the order is the owner's, D-156 question 4; the technical choices were left to Claude under the standing direction of 2026-11-22: performance and optimization, consistent with full functionality). Two points are put to the owner in decision 0014, section 6; neither blocks.
- **Scope**: `crates/sul-watchdog` (new), `crates/sul-trust/src/lib.rs` (`verify_ed25519`), `Cargo.toml` and `Cargo.lock` (`sul-watchdog` joins the workspace; `notify` 9 with default features off is the one new third-party dependency), `xtask/src/unsafe_code.rs` and `xtask/src/main.rs` (`sul-watchdog` joins the `forbid(unsafe_code)` list; the summary text no longer hard-codes a crate count), `.github/workflows/ci.yml` (clippy and tests of `r0-substrate`), `docs/decisions/0014-sul-watchdog.md`
- **Decision**: Ch. 12 §2.8 and Ch. 14 §14.13.2 to §14.13.5 are built as logic with no live Windows process behind it. A baseline lists every guarded file with its digest and is signed with Ed25519 and checked, strictly, before any of it is read; a baseline found on disk is never trusted unsigned. A guard compares disk to baseline in one shot and never follows a link, for the file or any folder above it. A monitor does the same driven by file-change events, with a debounce, "check everything" on an overflow or a watcher error, and a periodic backstop (default 10 minutes) that skips model files; model files are verified at every session start (Ch. 14 §14.14.1). A scan analyses a snapshot of SUL's own process (RWX memory SUL did not allocate, hooked function starts, foreign threads, replaced images) against a user-visible allowlist. A detection becomes a record that has no field for a path, an address or a sentence, in a log in which each line quotes the SHA-256 of the line before and whose sink refuses to append after a break. The watchdog **reports and never acts**: quarantining a file in use or turning a feature off needs knowledge only the caller has. `sul-trust` gains `verify_ed25519` (RFC 8032, `verify_strict`: refuses weak keys and small-order signatures that the plain check accepts); the Minisign file format, the binary watermarks and key custody are not built. The crate keeps `#![forbid(unsafe_code)]`; the live-process probe and the `BELOW_NORMAL` thread need Win32 calls and will go in a separate crate behind `ProcessProbe` (working name `sul-watchdog-win`) under its own decision, the same split `sul-wire` uses for its shared-memory adapter.
- **Not decided here**: whether to add `E_WATCHDOG_FOREIGN_THREAD` and `E_WATCHDOG_IMAGE_HOLLOWING` to `SUL-LEDGER/failures.md` (two of the four detections have no failure code; this is a ledger amendment and so the owner's call); what the installed product guards and who signs the baseline (they wait for the installer and the update channel); the value of `HOLLOW_PERCENT` (25, a named starting value, to be measured).
- **Rationale**: Event-driven monitoring costs nothing while idle, so the watchdog can run at `BELOW_NORMAL` without touching a game's frame time (HANDOFF section 3). `notify` with its default features off, on the Windows target, brings `windows-sys`, `walkdir` and small helpers and no `mio` or socket crate, so the network guard passes it (`sul-watchdog: 64 crates`) and hand-written `ReadDirectoryChangesW` (which would need `unsafe`) is avoided. A baseline that is trusted unsigned would let the thing it guards rewrite it. The tests prove the logic for the inputs given, not that SUL is protected: nothing here has read a real process, a real junction or a real file lock, and the watcher ran on Linux's `inotify`, not Windows' `ReadDirectoryChangesW` (the Windows CI result is the first check of that). Deliberate-bug checks: first pass 42 of 52 caught, after closing the gaps 51 of 52 caught plus one equivalent mutant (decision 0014, section 5).

### D-158 — Watchdog failure codes: the two missing process detections get codes, and the Windows probe lives in its own crate (2026-11-27)
- **Status**: decided. The owner's answer of 2026-11-27 to decision 0014 section 6 was "do whatever is best for security, performance and speed"; the choice is Claude's under that answer and under the standing direction of 2026-11-22.
- **Scope**: `SUL-LEDGER/failures.md` (two rows), `SUL-ARCHITECTURE.md` (Ch. 12 §2.8 taxonomy, §14.13.5 code list), `crates/sul-watchdog/src/code.rs`, `docs/decisions/0015-live-code-attestation.md`.
- **Decision**: Ch. 12 §2.8 and Ch. 14 §14.13.3 list four process detections (RWX regions, API hooks, foreign threads, DLL hollowing) and the ledger named three codes. `E_WATCHDOG_FOREIGN_THREAD` and `E_WATCHDOG_IMAGE_HOLLOWING` are added to the ledger and to the Ch. 12 §2.8 table, with no recovery-mode letter (the ledger column reads "—", as for the other detections: nothing is retried or restarted). `WatchdogCode` has a code for every detection, and a test reads the ledger in both directions (a code in the ledger the enum lacks fails, a row that disagrees on letter or trigger fails). The live-process probe, the digester and the `BELOW_NORMAL` thread are confirmed as a separate crate, `sul-watchdog-win`, behind `ProcessProbe` and `RegionDigester`; it is built under its own decision and never joins the `forbid(unsafe_code)` list (D-153), and it is where the `process-memory access` boundary rule of `cargo xtask ac-regression` gets armed.
- **Not decided here**: the recovery text for each code beyond "log, notify" (the caller's), and `HOLLOW_PERCENT` (25, to be measured).
- **Rationale**: A detection with no stable code cannot be searched for in the hive-mind log or shown the same way twice, and a code costs nothing at run time. Keeping the Win32 calls out of `sul-watchdog` keeps `unsafe` small and separately reviewed and lets Miri and Kani keep verifying the analysis.

### D-159 — Live-code attestation: new code is signed as live code, so the watchdog verifies it instead of flagging or skipping it (2026-11-27)
- **Status**: decided in principle by the owner ("maybe we could signature new live code as new live code so the watchdog still verifies it", 2026-11-27); the design is Claude's under the standing direction of 2026-11-22. Open points for the owner are in decision 0015, section 6; none blocks.
- **Scope**: `crates/sul-watchdog` (`live_code` new; `scan`, `monitor`, `incident`, `threat_log`, `code`, `lib` changed), `SUL-LEDGER/failures.md` (two rows), `SUL-ARCHITECTURE.md` (Ch. 12 §2.8, §14.13.3, §14.13.5), `crates/sul-watchdog/Cargo.toml` and `Cargo.lock` (`blake3` as a dev-dependency only), `docs/decisions/0015-live-code-attestation.md`.
- **Decision**: Code that exists after the install-time baseline was signed (a hot update, something this machine built, generated code, a hook trampoline) is signed as a live-code record: canonical JSON, Ed25519, checked strictly before anything is read from it. Four purposes and three keys, and a key never signs outside its own purposes: `HotUpdate` (release key; any file), `LocalBuild` (device key; a **new** file only, never a binary, manifest or trust-primitive role, never a file the baseline or a hot update owns), `JitCode` and `HookTrampoline` (session key; one memory region). No key may hold two roles. Files go in a persistent ledger rooted in the SHA-256 of the signed baseline's bytes, with strictly increasing serials (a rollback is refused); memory goes in a session ledger rooted in a random nonce, with unique serials in any order. The producer must be code the **signed baseline** lists, so trust cannot be pulled up by a chain of attestations. For memory the watchdog **reads the bytes itself** (BLAKE3-256, hashed in place by the Windows adapter) and refuses a record whose digest is not what is in memory; every scan then verifies each registered region against the signed digest, and only a verified region is accounted for. Files are merged into an effective baseline that the monitor checks; an update is announced first (`Monitor::rebase`) so the write is no false alarm, with anything other than the awaited state reported at once and a wait that ends after 10 minutes. Expiry is a re-sign deadline: an expired record stops vouching and the file is judged by the signed baseline. Two failure codes: `E_WATCHDOG_LIVE_CODE_MODIFIED` and `E_WATCHDOG_LIVE_CODE_REFUSED`. The signer is a trait the vault implements in another process at layer 4; this crate holds no private key.
- **Not decided here**: where the device and session public keys are anchored (recommended in decision 0015: the vault hands the session key and nonce over its own channel at start-up; the device key is recorded at first run; a layer-4 decision); whether to build a strict mode that reports private executable memory that is not RWX and not attested (proposed, not built); the values of `ANNOUNCE_TTL` (10 minutes) and `CLOCK_SKEW_SECS` (120 s), to be measured; rate-limiting refusals; where the caller stores signed records for replay after a restart (the installer and updater).
- **Rationale**: Before this the caller could only say "that RWX region is mine", and the scan then stopped looking at it: whoever overwrote a declared trampoline was invisible. Signing makes the watchdog keep looking, against a digest it did not choose and a key that is not the one that could be stolen with it. Separate keys per purpose keep a stolen session key from forging an update and a stolen device key from rewriting SUL's binaries. Reading the bytes itself means a well-signed record about memory that is not what was signed is still refused. BLAKE3 for memory because a region is re-read every scan; SHA-256 for files because the baseline and the manifests use it. The tests prove the logic for the inputs given: nothing reads a live process, nothing signs outside tests, and a change made and undone between two scans is not seen. Deliberate-bug checks: 23 of 23 on the security rules caught, after two gaps found by the first pass were closed (decision 0015, section 5).

### D-160 — `sul-crash`: panics are recorded scrubbed, dumps are confined and rotated, the third panic degrades, and a diagnostic bundle ships only what the owner approved (2026-11-28)
- **Status**: the owner's "go" (2026-11-27 21:40, 2026-11-28 02:01, 10:29 and 16:10) starting `sul-crash` under D-156 question 4, with proposal P6 (decision 0013) as its share-safe half. The design is Claude's under the standing direction of 2026-11-22; items (a) to (f) in decision 0016 section 4 are for the owner to overrule.
- **Scope**: `crates/sul-crash` (new: `code`, `sanitize`, `process`, `dump`, `rotation`, `sink`, `handler`, `hook`, `bundle`; three integration tests), `Cargo.toml` and `Cargo.lock` (workspace member, one new package, no new third-party crate), `xtask/src/unsafe_code.rs` (`sul-crash` on the list, now eight), `.github/workflows/ci.yml` (`sul-crash` in `r0-substrate`), `docs/decisions/0016-sul-crash.md`.
- **Decision**: A panic is handled in a fixed order: record it (thread, location and message passed through the share-safe rules first), write a minidump through a `DumpWriter` into the crash directory, rotate (last 10, at most 100 MB, oldest first, the newest never deleted, links never followed), and count it against its subsystem (the third panic of the same subsystem in a session is degraded, Mode E). The handler reports what the process's panic mode says should happen next and does not act. A failed dump is reported with `E_CRASH_DUMP_WRITE_FAILED` (stage and kind of I/O error only, never the operating system's message) and never stops the recovery. A dump path is confined by construction: only a `CrashDir` makes a `DumpPath`, with a generated name. The hook is process-wide, installed once, does not call the previous hook unless asked, and has no re-entrancy guard because the standard library already aborts a panic inside a hook (nothing the handler calls may panic). The share-safe rules (webhook URLs, credentials in URLs, tokens, e-mail addresses, account and machine names, Steam IDs, IP addresses) are hand-written one-pass scanners that return counts and never the removed text. The diagnostic bundle is a draft, a preview (what was removed per file and rule, what is left out and why, a SHA-256 digest of the exact bytes) and an approval tied to that digest; opaque files (minidumps, binary, non-UTF-8, over 16 MiB) are left out unless the owner lets each in, and are then marked unredacted. The Windows calls (`MiniDumpWriteDump`, the unhandled-exception filter, the event log) are a separate crate, `sul-crash-win`, so this crate keeps `forbid(unsafe_code)`.
- **Not decided here**: the zip-with-zstd container and its dependency (the `zip` crate), and so the emitter of `E_DIAG_BUNDLE_WRITE_FAILED`; the collector; the Sentry upload; whether the shipping profile uses `panic = "unwind"` (needed to respawn a thread inside `sul.exe`); whether the ledger's "minidump path is confined (AST check)" guard is to be built as a real syntax check in `xtask`; a time window for the 3× rule; whether the sanitiser should be merged into `sul-core`'s `redact_text`.
- **Rationale**: A crash log that is already scrubbed is one the owner can send without reading it line by line, and a bundle that cannot leave before the owner has seen exactly what is in it makes "share-safe" a property of the code and not a promise. Putting the path confinement in the types makes it impossible to forget, which a text scan of the source could not. A dump cannot be cleaned, so it is the owner's one-by-one choice. Keeping the Win32 calls out keeps `unsafe` small and lets Miri and Kani keep verifying this crate. The tests prove the logic for the inputs given, with stand-in dump writers: no real dump has been written, a stack overflow is not caught, no zip exists. Deliberate-bug checks: 82 of 82 caught on the rules that matter (the dump path and its checks, rotation, the 3× rule, the scrubbing of every recorded field, the hook's single install and chaining, each sanitiser rule and its exceptions, the bundle's approval, digest, names and limits), after the first pass caught 73: seven gaps in the tests were closed and two badly aimed changes were re-aimed (decision 0016, section 5).

### D-161 — `sul-compat`: the compatibility validator reads a configuration against the cross-cutting rules, reports what it could not check, and never repeats a value from the file (2026-12-01)
- **Status**: the owner's "go" (2026-11-28 16:53, 2026-11-29 22:18, 2026-12-01 02:03 and 15:35) starting `sul-compat` under D-156 question 4. The design is Claude's under the standing direction of 2026-11-22; items (a) to (o) in decision 0017 section 4 are for the owner to overrule.
- **Scope**: `crates/sul-compat` (new: `config`, `keys`, `context`, `finding`, `code`, `coverage`, `rules/{types,cross,matrix,budget}`; one integration test file), `xtask/src/compat.rs` (new) and `xtask/src/main.rs` (`config-check` and `pipeline` run the validator on a shipped `config.toml`), `xtask/src/unsafe_code.rs` (`sul-compat` on the list, now nine), `Cargo.toml`, `Cargo.lock` and `xtask/Cargo.toml` (workspace member, one new package, no new third-party crate), `.github/workflows/ci.yml` (`sul-compat` in `r0-substrate`), `SUL-ARCHITECTURE.md` (two cross-references in Ch. 1: the compatibility matrix is §5.1, not §10), `docs/decisions/0017-sul-compat.md`.
- **Decision**: The validator parses a configuration to a `toml::Table` and checks it with a registry of keys (kind, default, spec citation), not a struct, so an unknown or future key is never a parse error. `validate(&Config, &Context) -> Report`. The facts a file cannot hold (the release plan, the gates that passed, the installed games, the Tauri capabilities, the runtime state, the measured VRAM footprint, the devices) are a `Context` the caller supplies; a rule that needs a fact the caller did not supply is recorded as **skipped** with what was missing, and is never passed on a guess. Outcomes: `Reject` (`E_CFG` or `E_RELEASE_FEATURE_MISMATCH`), `Refuse` and `Resolved` (the effective configuration switches the feature off; the file is never edited), `Warn`, and `Confirm` (a Tier 1 event id is carried, `Tier1Event::id`). `[compat]` has two switches: `auto_disable_resolvable` (false turns a resolvable conflict into a `Reject`) and `warn_missing_dependencies`. A finding holds only fixed text, registered key paths, counts and printable key names, never a value from the file. 44 of the 102 numbered items of Ch. 1 §4.2, §5, §6 (B-62) and §10.1 are rules, 8 are covered by one of them and 50 are not built, each with its reason in `coverage.rs`; tests fail if an item has no entry or a built rule has no test case. `cargo xtask config-check` and `pipeline` run the validator on a shipped `config.toml` with an empty context and **fail on a rejection or a finding that needs a Tier 1 confirmation**, so a shipped file cannot need one to launch; skips, warnings and the number of items not built are printed.
- **Not decided here**: the 50 items not built (their reasons: the spec defines no key, a run-time fact no caller supplies yet, module-owned, or the real release plan, still the placeholder from D-150); the writer of the `[compat]` log; the Tier 1 modal and where an approval is kept; who supplies a `Context` (the launcher, the game registry, the gate-ledger reader); the owner's choice on each reading in decision 0017 section 4, most of all (b) ES-1 ring minimum 3 against the matrix row's 4, (c) frame generation on a kernel-level title (a per-game explicit engine is rejected, an inherited one is refused), (d) the ledger and matrix disagreement over B-62 and M1, (e) the VRAM tolerance reading, and (l) the duplicate `E_RELEASE_FEATURE_MISMATCH` ledger rows.
- **Rationale**: A validator that guesses is worse than none: a green result must say what it looked at, so every rule that lacks a fact says so, and the run reports how many rules ran and how many were skipped. Keeping the facts in a `Context` (and the crate free of I/O and network code) makes every rule a pure function that tests can drive with exact inputs, and keeps `forbid(unsafe_code)` and the no-HTTP-client boundary trivial to hold. A configuration holds secrets (tokens, webhook URLs), so a message never repeats a value; a test sets each key to a marker and checks none appears. The coverage table turns "what is not built" from an omission into a checked list. The tests prove the logic for the inputs given: nothing yet gives the validator a real game registry, gate record or release plan. Deliberate-bug checks: 111 of 111 caught on the crate (after the first pass caught 105: two mutants re-aimed after `rustfmt`, four real gaps in the tests closed) and 8 of 9 on the `xtask` gate (the ninth is the loop that prints notes, checked by running the gate).

### D-162 — `sul-toggle`: every toggle is classified in the binary and only ever resolved to off, a rejected configuration changes nothing, and the table is a slice that says so (2026-12-02)
- **Status**: the owner's "go" (2026-12-01 21:24, 2026-12-02 10:16 and 18:11) starting `sul-toggle` under D-156 question 4. The design is Claude's under the standing direction of 2026-11-22; items (a) to (k) in decision 0018 section 4 are for the owner to overrule. `arc-swap` is the owner's choice (D-148).
- **Scope**: `crates/sul-toggle` (new: `registry`, `resolve`, `live`; one integration test file), `xtask/src/compat.rs` and `xtask/src/main.rs` (`config-check` and `pipeline` run the toggle registry as well as the validator; `config-check --release`), `xtask/src/unsafe_code.rs` (`sul-toggle` on the list, now ten), `Cargo.toml`, `Cargo.lock` and `xtask/Cargo.toml` (workspace member; one new package, `arc-swap` 1.9.5, per D-148), `.github/workflows/ci.yml` (`sul-toggle` in `r0-substrate`), `docs/decisions/0018-sul-toggle.md`.
- **Decision**: The classification of a toggle (path, `[features]` or `[performance]`, default, gate, Tier 1 event, release class) is a table in the binary, and `Registry::new` refuses a table that breaks a rule of Ch. 1 §2.4 or the ledger's feature-toggle guards (a performance toggle off by default, a gated or opt-in feature on by default, a default-off feature that is neither gated nor opt-in, a feature with no release class, a repeated or malformed path, a reserved core name). Resolution runs the compatibility validator on the same configuration and then, in this order, the file's value (a non-boolean is off and an `E_CFG` rejection, reported once), the validator's switch-offs, the release class (`E_RELEASE_FEATURE_MISMATCH`), the gate, and the Tier 1 approval; every step can only turn a toggle off, only the first limit is reported, and a missing fact is a false fact. A gated `[performance]` toggle reads on and falls back with a warning; a gated `[features]` toggle is refused. A toggle the registry lacks is off and, if the file sets it to `true`, counted in one warning (names printable and capped). The live handle `Toggles` reads a snapshot without a lock (`arc-swap`) and replaces it in one atomic step under the one lock in the crate, which only serialises reloads; nothing is on before the first load; a rejected configuration leaves the last accepted snapshot in place; a toggle id from another registry answers off. A finding never holds a value from the file. The 16 built-in rows are the three shipped R0 `[features]` toggles, four gated or opt-in `[features]` toggles (gates A.87, A.47, A.144, A.145; a test checks each gate's release against `SUL-LEDGER/gates.md`) and the nine `[performance]` toggles. `cargo xtask config-check` and `pipeline` fail a shipped file that turns on a gated, later-release or opt-in toggle or sets a toggle to a non-boolean.
- **Not decided here**: the other ~250 booleans the module chapters name (each module's cut registers its own, after its own reading of the chapter; A.115 and A.116 are not met until then); what `features.broadcast.capture.game_hook` is (default off with no gate and no Tier 1 event fits none of the four kinds, so it is not registered); whether `ai:enable_uncensored` and `invariant:enable_uncensored_model` are one event; what the Ch. 10 `ai.ooda_tool` and `ai.tscg` toggles control next to the core items of Ch. 1 §2.4; where the approvals, the gate ledger and the installed release class come from (the caller, `sul-core`); the confirmation modal; the cross-check between this table and the real release plan, still the placeholder from D-150.
- **Rationale**: A switch in a file is a request, not a fact: a feature can be refused by the release, a gate, an approval or another feature, and the program has to read the answer in one place. Keeping the classification in the binary (Ch. 14 §14.14.24) means a file cannot declare its own toggle safe, and building the table through a checked constructor makes the ledger's guards a property of the code. Failing closed (nothing on before a load, unknown means off, a rejected file changes nothing, a missing fact is false) means a mistake costs a feature that stays off, never one that comes on. A wait-free read keeps the per-call cost of asking "is this on?" off the hot paths, and a single atomic swap means a reader never sees half of a reload. A table that says it is a slice, with a test that ties each row to the gate ledger and the spec, is better than one that looks complete. The tests prove the logic for the inputs given: nothing gives the registry a real file, gate record or approval, and no module has registered its toggles. Deliberate-bug checks: 123 changes, 117 caught on the first pass; three real gaps in the tests were closed, one redundant check removed, and two changes are equivalent under CI's conditions and were left (decision 0018, section 5).

### D-163 — `sul-ipc`: the ring between processes is one protocol over a `Region` trait with one producer and one consumer, a message is published after it is written, nothing in shared memory is trusted, and the Windows adapter is not built (2026-12-04)
- **Status**: the owner's "go" (2026-12-03 01:11 and 13:46, 2026-12-04 06:04) starting `sul-ipc` under D-156 question 4. The design is Claude's under the standing direction of 2026-11-22; items (a) to (l) in decision 0019 section 4 are for the owner to overrule. D-141, D-147 and D-151 are the owner's.
- **Scope**: `crates/sul-ipc` (new: `layout`, `region`, `ring`, `supervise`, `topology`, `dump`, `clock`, `code`, `error`; four integration test files), `crates/sul-ipc-types` (`StreamName`; four lines added to the golden file `tests/golden/ipc-v1.txt`), `xtask/src/unsafe_code.rs` (`sul-ipc` on the list, now eleven), `Cargo.toml` and `Cargo.lock` (workspace member; no new third-party package), `.github/workflows/ci.yml` (`sul-ipc` in `r0-substrate`), `docs/decisions/0019-sul-ipc.md`.
- **Decision**: The ring protocol (Ch. 7 §2.3) is written once, in safe Rust, against a `Region` trait (atomic loads and stores over a block of memory, one compare-and-swap, copies, a borrowed view): the only place the operating system comes in, per D-141 and D-147. The Windows adapter that maps a real section (`sul-ipc-win`) owns all the `unsafe` and **is not built**; the tests run the protocol over a heap block with real atomics and threads. Each ring has one producer and one consumer and is wait-free: the producer marks a slot `Writing`, writes it, marks it `Full` and publishes it with one release store of `head` (a batch is all or nothing with one store); the consumer reads in place and gives the slot back with one release store of `tail`; a producer that dies mid-write leaves nothing visible. A full ring is `WouldBlock` (counted in the header), and `push_or_drop` retries, drops and counts. A ring has a generation: `recreate` zeroes everything, bumps it and marks the ring live last, and every call checks live and generation, so an end of an old ring is refused until it attaches again; each end is claimed with a token (`RoleTaken`), `take_over` is for a holder known to be dead, and a dropped end releases its claim only if it is still its own on its own generation. Nothing in the block is trusted: the header, the positions (`Broken`: the channel is dead) and every slot (`Corrupt`: the slot is released and counted, the ring is fine) are checked. A reader that holds neither end (`peek`, `health`) reads `tail`, `head`, `tail`, never `head` first, which would show a healthy ring as dead. `health` and `Verdict` say whether a ring is alive without touching it; `recover` is Ch. 12 Mode C for `E_IPC_CHANNEL_DEAD`: re-create, and the third death in a row with no healthy spell stops and reports `Degraded` ("3× fail" read as consecutive deaths); the producer replays its last message on the control rings. The standard set is five rings (telemetry, tokens, capture, and one control ring per direction) at starting sizes nobody has measured; every slot size is a multiple of 128 except capture's, which is exactly the largest message plus its header (D-151's open question). The dump hides message content unless asked and then cuts it. 112 tests; 232 deliberate-bug checks (231 caught, 1 equivalent, 0 missed after the second pass).
- **Not decided here**: the Windows adapter, `sul-ipc.exe` and the kill and restart of a holder; making `sul-wire` generic over this ring (and its `ShmSectionAdapter` stub); how long "silent" is and which rings matter; real multi-consumer telemetry (read as one ring per producer process and `peek`); what the spec means by a batch compare-and-swap and a stale-slot heartbeat (replaced by publishing after writing); the dangling "Ch. 10 §10.2 IPC ring buffer" reference; what the Capture ring carries when a frame is larger than the 64 KB limit; the measured slot sizes and the ledger's `[ipc]` baselines; a loom, Miri or Kani run; the owner's choice on each reading in decision 0019 section 4.
- **Rationale**: Memory that another process can write is hostile input: a position or a slot is checked every time it is used, and what is wrong with it decides the answer (a bad slot costs one message; a bad position kills the channel and the supervisor re-creates it), so a damaged ring can neither crash a reader nor make it read outside its slot. Publishing after writing removes the half-written slot the spec's heartbeat heuristic was written to find. Keeping the logic safe and the adapter separate makes `forbid(unsafe_code)` hold for the part that has the rules and confines the `unsafe` to a thin layer that can be reviewed alone. Counting every full ring and every drop in the header makes a loss visible to another process, which is what "silent drops are a spec violation" asks for. Two defects were found by the crate's own tests and fixed before the commit: a reader that read `head` before `tail` could call a healthy ring dead, and a producer that had sent nothing replayed an empty message. The tests prove the protocol over a heap block on x86-64 with real threads: nothing here maps a section or runs two processes, and no model checker has seen the orderings. Deliberate-bug checks: the first pass left 35 not caught (30 real gaps in the tests, closed; one equivalent; one redundant branch removed; one pattern fixed; two refused by the compiler's const assertions) and the second left none (decision 0019, section 5).

### D-164 — Soup Code: SUL is written in its own language family, built from the ground up and tailored to each job; Rust is stage 0 only (2026-12-05)
- **Status**: decided by the owner (2026-12-05, answers recorded in decision 0020 section 1). The design is Claude's under the standing direction of 2026-11-22 and is not written yet (Ch. 18, Stage 1 of decision 0020); the reading in decision 0020 sections 3 and 4 is for the owner to overrule. Supersedes, as to the language the product is written in, the stack decision of `docs/decisions/0001-stack.md` and the Brief's "Stack" line ("a Rust core").
- **Scope**: the language, compiler and build tool of the whole product; nothing is written in this entry.
- **Decision**: The product's language is **Soup Code**, named by the owner: one core (types, safety rules, one intermediate form, one linker) and **dialects** tailored to a job (working names: Systems, Tensor, Media, Data, Script; open: shaders, UI, verification), all lowered to the same intermediate form so they call each other with no glue. A dialect exists only if it shows a measured win over writing the same thing in Systems (the earns-its-keep gate). The safety Rust gives the 11 substrate crates today is kept: ownership and borrowing are checked, and raw-memory access is a granted capability. Soup Code has no kernel target. The first compiler (stage 0) is written in Rust and is the only new Rust; Soup Code then compiles itself.
- **Not decided here**: every dialect's syntax and rules; the intermediate form; whether backends are all own (recommended) or one is borrowed at first; the UI; names (all working names); the licence. All go to Ch. 18.
- **Rationale**: The owner wants each function coded in the form best for it, compatible under one banner, with no limit on time. Tailoring pays where a job has structure a general compiler cannot see (fused tensor steps, bit-exact transforms, in-place data layouts) and not for ordinary logic, which is why dialects must earn their place. The compiler becomes what every program trusts, so its checking (checked intermediate form, comparison against stage 0, reproducible builds, building it with two compilers) is part of the design from the start.

### D-165 — Soup Models: SUL's AI is its own, trained from scratch, built for the smallest footprint and the fewest tokens, on free compute first (2026-12-05)
- **Status**: decided by the owner (2026-12-05, decision 0020 section 1): "training it from scratch would be the game"; time is no limit; no money, so free compute first and the owner is asked before any spending. The design (one model or a team of small ones, the architecture, the tokenizer, the training stack) is Claude's under the standing direction and is not written yet (Ch. 19, Stage 2).
- **Scope**: the models, the inference engine, the training stack and the data and memory formats of the whole AI; Ch. 10 and the AI parts of Ch. 4, 8, 11 and 14 are rewritten to match in Stage 4.
- **Decision**: The AI is SUL's own: own architecture, own tokenizer built from SUL's text, own inference engine and training stack in Soup Code (Tensor), trained from scratch on openly licensed or owner-owned data. Goals, in the owner's words: the best quality and performance for this plan, "the least amount of tokens but can store the most amount of data", and the least footprint, down to a stated floor machine (proposed: Windows 10, 4 GB RAM, two older cores, no GPU, a hard drive). Compute is free first: the owner's PC, Kaggle, Colab, and an application to Google's TPU Research Cloud (figures in decision 0020 section 5 and `docs/references.md` section 10, unconfirmed until read on the providers' own pages). Nothing paid without the owner's approval of that stage.
- **Not decided here**: the model family; the numbers (none is promised before it is measured); the floor machine (open point 2 of decision 0020); whether the open-weight models stay as a fallback until the own models pass the plan's gates (Claude's recommendation: yes); what the free compute can really train (small specialists, not an InternVL3-2B-class general model; see decision 0020 section 5).
- **Rationale**: A model trained for SUL's tasks, in the precision it runs in, with its own tokenizer and a memory design for a small machine carries nothing it does not need; that is the one real advantage of from-scratch and the route to the owner's footprint goal. The plan's own rule stays: no number before it is measured.

### D-166 — The plan is rewritten for Soup Code in stages; the Rust build of R0 is frozen, and the Rust workspace becomes stage 0 and the executable specification (2026-12-05)
- **Status**: decided by the owner (2026-12-05): asked whether to keep building R0 in Rust and port later, the owner answered no ("rewrite everything in the proper code"), and asked that the entire architecture be rewritten so that a reader with no memory of this conversation sees at once that this is an own-language project.
- **Scope**: `SUL-ARCHITECTURE.md` (new Ch. 18 and Ch. 19, then Ch. 1 to 17 one at a time), `SUL-BRIEF.md`, `README.md`, `SUL-LEDGER/*`, `CLAUDE.md`, `docs/SESSION_STATE.md`; the programme and its stages are in decision 0020 section 7.
- **Decision**: Stage 0 (the direction recorded) is done. The rewrite then runs as Stages 1 to 6 of decision 0020, each ending with a report to the owner and waiting for the owner's "go". **No new product crate is written in Rust. R0 layer 3's last item (the old-spec comment pass in four `sul-core` modules) and layer 4 are not started in Rust.** The existing workspace (11 substrate crates, `sul-core` and the launcher crates, `xtask`; 1,256 tests, the golden byte files, the Windows CI) stays in the repository unchanged: it is stage 0, and its tests and golden files are what the Soup Code versions are checked against. Old entries that name Rust, a crate or a cargo tool stay as the record; each is superseded where Stage 4 rewrites the chapter that cites it. The decision log stays append-only.
- **Not decided here**: the dates, the order inside Stage 4, and the date the first Soup Code compiler exists.
- **Rationale**: Writing more Rust and then porting it would be work the owner has said not to do; the existing code is real, checked behaviour, so throwing it away would lose the one thing that can prove the new compiler right.

### D-167 — Rejected and parked ideas: obsolete ones stay declined, structural and licence refusals stay, the rest are re-planned compatibly (2026-12-05)
- **Status**: decided by the owner (2026-12-05): "when it comes to completely obsolete options, keep them in declined", and look back at what was rejected to implement it in full compatibility with the plan. The sort is a first reading of the 18 rejected and 6 parked entries (decision 0020 section 6); Stage 3 reads the archived entries and the chapter-level rejections and completes it.
- **Scope**: D-003, D-008, D-014, D-015, D-021 to D-039, D-136, D-140 (no entry is edited).
- **Decision**: Stay declined: D-008, D-034, D-003, D-036, D-038, D-039, D-032 (obsolete or superseded); D-025, D-026, D-030, D-028, D-037 (structural, permanent; Soup Code has no kernel target); D-014, D-015, D-027, D-140 (as dependencies; clean-room and patterns stay). Re-planned as gated, in Stage 3, with the route written in decision 0020 section 6: D-035 (long context by a memory that does not grow with the conversation), D-031 (small own experts streamed from disk), D-033 (one trunk with several small heads), D-024 (desktop-overlay streaming for R4 on the own video code). Stay parked with their triggers: D-021, D-022, D-023, D-136.
- **Not decided here**: any revived idea's gate or release class (Stage 3).
- **Rationale**: Most of the rejections that were about fit (8 GB, the 3 GB combat ceiling) were about other people's models; an architecture built for the budget changes the arithmetic, so those are worth re-planning. The rejections that were about kernel code, anti-cheat and licences were never about fit and do not change.

### D-168 — The owner's answers on decision 0020: adopt where existing code is better, share the banner only where it does not hinder, the name .soup, a readable language with a legend, free compute that does not limit the model (2026-12-05)
- **Status**: decided by the owner (2026-12-05 09:27, decision 0020 section 9). The technical choices marked "Claude's call" are made under the standing direction of 2026-11-22 and are for the owner to overrule.
- **Scope**: the rules Ch. 18 (Soup Code) and Ch. 19 (Soup Models) are designed under; the new reader's legend `SOUP-LEGEND.md`; `CLAUDE.md`; decision 0020.
- **Decision**: (1) **Adopt-or-own gate.** Do not write new code for something when existing code gives better functionality; write a compatibility layer to it instead. Own code is written where it is better, judged by measurement: speed, RAM, VRAM and CPU use, security, features, licence. It applies to every component, to the compiler's backends and to the UI; the models themselves are the owner's from-scratch aim and are not adopted. (2) **One banner only where it does not hinder.** The dialects share the core and the intermediate form only where sharing costs nothing measurable; where it hinders speed, footprint or simplicity, a dialect or component may stand apart behind a thin bridge, and **the owner is told each time**. A dialect exists only if it matters (D-164's gate stays). (3) **The first compiler may be Rust.** The priorities are the fastest, most performant, most optimal code, the least VRAM, RAM and CPU while it runs, and the most optimal AI that can be made. (4) **Name:** Soup; source files `.soup`; abbreviated S in prose. Claude's call: the extension is `.soup` because `.s` is the long-standing extension for assembly source files and editors treat it so; the command is `soup`, with `s` only as an optional short alias where nothing else on the machine uses it. (5) **Readable:** the language is to be palatable to someone reading it for the first time, and the project ships a reader's index and legend, `SOUP-LEGEND.md`, kept in step with Ch. 18; readability (named keywords, consistent shapes, error messages in plain words) is a checked design goal. (6) **Training compute:** the owner's PC is fine; free providers (Kaggle, Colab and others) are preferred over paying, if their limits do not limit what can be built; long waits are accepted; where a choice exists, take the compute that does not limit the type of model. Claude's reading, to be confirmed in Stage 2 by reading each provider's own terms: providers that run arbitrary code on a GPU (the PC, Kaggle, Colab) rank above TPUs, whose programs are shaped by the XLA compiler, which narrows the model types.
- **Not decided here**: the language's syntax and the content of the legend (Stage 1); the floor machine, the open-weight fallback, the free-compute accounts and the licence (decision 0020 section 8, items 2, 5, 6 and 7: not answered).
- **Rationale**: "Don't write new code if current code achieves better functionality" and "each language has its place" are the same rule at two levels, and both are measurements, not beliefs, so the plan carries them as gates. Telling the owner where a shared banner would hinder keeps the family honest: one banner is a means to cheap calls between dialects, not a goal.

### D-169 — Soup Code design (Stage 1): Ch. 18 and the reader's legend (2026-12-06)
- **Status**: Claude's calls under the standing direction of 2026-11-22 and the owner's rules of D-168; for the owner to approve or overrule (decision 0021 section 7).
- **Scope**: `SUL-ARCHITECTURE.md` Ch. 18 (Soup Code), `SOUP-LEGEND.md`, decision 0021, the Chapter Index; no code.
- **Decision**: Soup Code is one shared core (ownership and borrowing as the safety model plus linear capability tokens, explicit layout, visible allocation, marked recursion, contracts, no kernel target) with the intermediate form SIR and a verifier after every pass, and dialects tailored to a job. Systems and Tensor are committed; Media, Data and Script are candidates behind the earns-its-keep gate (Data starts as `layout` plus a generator in Systems; Script is probably a separate interpreter, and the owner is told when decided). Capabilities live in a TOML manifest and replace `forbid(unsafe_code)` and the AST guards; budgets are enforced statically only in a bounded subset and measured elsewhere; the stage-0 backend is Cranelift behind the IR with a measured bake-off (Cranelift, LLVM, own emitter) deciding the release backend; the platform linker is used; PTX through the NVIDIA driver is the first GPU route, after a free-notebook smoke test; the compiler is trusted through six ordered gates (differential tests against the Rust crates, reproducible builds, double compile, a random-program generator, the verifier, later proofs of the ownership and budget checkers); readability is a checked goal (at most 40 reserved words, 35 in the sketch; parameter words `read`, `edit`, `take`; one formatter; plain-word errors; the legend is a gate). Five places where one banner may hinder are listed for the owner (decision 0021 section 4); no evidence of hindrance was found.
- **Not decided here**: the final syntax (fixed by porting `sul-ipc-types` and `sul-ring`); how much capability passing is inferred; the release backend; debug information; an own executable writer; whether a Rust static library can be linked through the capability-gated interface; the repository licence.
- **Rationale**: the evidence in `docs/investigations/soup-prior-art-2026-12-06.md`: only Rust-class ownership is a finished safety model; no source shows a shared IR helping or hurting a domain language; the large domain wins come from what the compiler knows; stack-bound tools do not work after the fact, so the bounded subset is designed in; a simple own emitter is competitive on one workload but Zig shows the years and the Windows cost; the compiler is what everything trusts.

### D-170 — Amazon Ergo and the open-source survey: adopt, mimic or ignore (2026-12-06)
- **Status**: the owner asked for it (2026-12-06); the verdicts are Claude's calls for the owner to overrule; every number is as a summarising fetch reported it (`docs/references.md` section 11).
- **Scope**: `docs/investigations/soup-prior-art-2026-12-06.md`, decision 0021 section 5; inputs to Ch. 19 (Stage 2).
- **Decision**: (1) Amazon Ergo (1.1 trillion parameters, 55 billion active, smallest published form 626 GB, licence silent on training from its outputs) is a **design reference only**, not a model to run, a teacher or the fallback. (2) From it and from the small-model projects Soup Models takes as candidates, each to be measured: the local-plus-global attention mix with position-free global layers, the non-gated squared-ReLU feed-forward, query-key normalisation, block-scaled low-bit weights trained natively low-bit (BitNet's evidence), a prefix cache for repeated agent prompts, selective KV-cache quantisation later, multi-token-prediction heads before any second draft model, and mixture of experts only as an experiment; not its 262,144-word vocabulary. (3) Adopt by compatibility: GGUF and llama.cpp, zstd with dictionaries, WARC with zstd, datatrove, SmolLM-corpus and FineWeb-Edu data, nanochat (MIT) as the stage-0 training reference. Mimic in own code: BitNet's ternary design and kernels, T-MAC's lookup tables after measuring, the Muon optimiser, staged data mixes and over-training, OpenZL-style field splitting, byte grouping before zstd, token dropping, page extractors, a columnar archive index, neural entropy coding for the cold archive (measured gate on the floor machine). Ignore: cmix (GPL), mistral.rs, burn, ExecuTorch and llamafile as dependencies, Gemma as a teacher, non-commercial code. (4) Fallback candidates to test on the floor machine, none tested yet: BitNet b1.58 2B4T, Qwen3-0.6B, SmolLM3-3B. (5) Decision 0020 section 5's free-compute list stays unconfirmed; Kaggle's own limits could not be read.
- **Not decided here**: Soup Models' design (Stage 2); the floor machine; any teacher model; the free-compute accounts.
- **Rationale**: the owner's adopt-or-own rule applied to every source: existing open code is used where it is better and permissively licensed, own code is written where the footprint and the job require it; nothing is promised before it is measured, and the "not established" list (investigation section 7) is the list of measurements to make first.

### D-171 — The owner's answers on Ch. 18: approved as Claude sees fit; design for the owner's machine first, then step down; Kaggle's limits measured by a test; licence options given; Stage 2 withheld (2026-12-06)
- **Status**: decided by the owner (2026-12-06 22:44, decision 0022). Technical calls stay "Claude's call" and open to overrule.
- **Scope**: Ch. 18 and the legend (approval); the machine tiers for Ch. 19; the free-compute smoke test `docs/investigations/free-compute-smoke-test.py`; the licence options; decision 0022.
- **Decision**: (1) Ch. 18 and its syntax sketch are approved "as you see fit"; the stage-0 compiler work is released to the Stage 6 plan and **not started**. (2) Soup Models is designed for **the owner's machine first** (the Brief's reference rig: RTX 3060 Ti 8 GB, Ryzen 5 5600X, 64 GB DDR4, NVMe plus HDD; the binding limits are the video memory beside a game and the cores the game also uses) and then stepped down through proposed tiers 2 to 4 (down to the 4 GB, two-core, no-GPU, hard-drive floor), each with its own measured budget table. (3) Kaggle's official pages cannot be read by the tools here; several independent 2026 guides agree on its limits (second-hand); a one-cell smoke test that measures the machine, hand-written GPU code through the driver, and the internet is the fix; its result is to be recorded when the owner returns it. (4) The licence options (A to G) and the facts around them are recorded; the repository is public with no licence; no licence file is added until the owner chooses and names the copyright holder. (5) **Stage 2 does not start until points 2 to 4 are settled and the owner says "go".**
- **Not decided here**: the real machine's confirmation and the tier list; the licence; the smoke test's result; Stage 2.
- **Rationale**: the owner asked to start from the machine they have, because "the worst machine" was a proposal and the reference rig is a fact; a test settles what pages that cannot be read cannot; a licence is a business choice that Claude can only lay out.

### D-172 — The owner's answers of 2026-12-07: the rig is the design target, no licence for now with a contact notice, the go for Stage 2 (2026-12-07)
- **Status**: decided by the owner (2026-12-07 04:09 Toronto time, decision 0023). The reading of the lower tiers and of the Stage 2 condition are Claude's calls, open to overrule.
- **Scope**: the design target; the repository licence and notice; Stage 2 (Ch. 19, Soup Models); the GPU test routes.
- **Decision**: (1) The owner confirmed the rig (RTX 3060 Ti 8 GB, Ryzen 5 5600X, 64 GB RAM, 500 GB NVMe M.2) and wants **the application built around those specifications**; the lower tiers of decision 0022 become a later, measured fallback (Claude's call). (2) **No licence for now**: all rights reserved; the licence is chosen once there is a complete working application; no licence file is added; the README carries a notice asking visitors to contact the owner (through the GitHub account) before adding anything, and saying the project is unfinished and unsupported. (3) The go for Stage 2 is given on the condition "if that settles 2 to 4"; Claude reads it as met, with Kaggle carried as a measure-first item (decision 0023 section 5). (4) GPU tests: run the smoke test on the owner's PC first (it now runs on Windows and measures the card's real memory speed and free video memory); a self-hosted runner only after the repository's visibility is settled; Kaggle automation only for overflow training.
- **Not decided here**: the 2 TB drive and the Windows version; whether the repository becomes private; the licence.
- **Rationale**: the owner said what machine matters and what they want kept; a notice states their wishes at no cost; a test on the real card is worth more than one on a free notebook's different card.

### D-173 — The three-way trial rule: own, original and fastest, built side by side when it is unclear whether to write or adopt (2026-12-08)
- **Status**: decided by the owner (2026-12-08 17:17 Toronto time, decision 0024). The limits in the scope line are Claude's calls, open to overrule.
- **Scope**: every module where it is unclear whether new code or existing code is better; Ch. 18 section 18.15.
- **Decision**: build up to three versions at once: A in Soup Code, B the existing code in the language it was made in, C an alternate in the language that looks fastest; test them side by side on the owner's rig; a version that fails a test is out; decide module by module when that module is joined into the whole application and record the result as a ledger row. Claude's calls: no trial for settled adoptions, glue or clear cases; a rough cut of each first and only the winner polished; trial versions in Rust, C or C++ are not product crates (the freeze, D-166, holds) and a winner enters through the compatibility layer with the owner told; the first trial is the Soup Models trainer.
- **Not decided here**: the harness (built with the first trial) and the ledger's final home (Stage 5).
- **Rationale**: the owner wants the best version of each module found by measurement rather than assumed; the cost is bounded by running trials only where the choice is unclear.

### D-174 — The licence ledger; "do not force open source"; licence refusals re-applied as trials with a ship gate (2026-12-08)
- **Status**: decided by the owner in intent ("make sure that a link that has been declined through licence get reapplied", "do not force open source code", "never sell this", 2026-12-08); the reading is Claude's call, open to overrule.
- **Scope**: all dependencies and references; Ch. 18 section 18.16; the earlier licence refusals (D-014, D-015, D-027, D-140, decision 0021's MobileLLM-R1, BLT, LFM2, Gemma and cmix).
- **Decision**: every item is classed on entry (permissive, weak copyleft, strong copyleft, non-commercial, content licence, source-available, custom, no licence file). Trials are unrestricted. In the shipped product: permissive yes; weak copyleft as a separate library; strong copyleft only by the owner's recorded choice of a compatible licence; non-commercial while SUL is never sold (kept marked, outside the repository); no-licence code never copied. "Re-applied" means a licence refusal no longer stops a trial and becomes a gate at the licence choice and the release (`soup gate licence`). Cautions recorded: fair use is not a licence; "never sold" does not remove copyleft, which applies when a copy goes to anyone. "Do not force open source" is read both as "SUL need not use open-source code where own is better" and "SUL is not forced to become open source". Structural refusals (kernel drivers, anti-cheat bypass, voice cloning, game hooking) stay.
- **Not decided here**: the repository licence; Smelter's and Liquid's terms (to be re-read when a trial needs them); each teacher model's licence.
- **Rationale**: the owner wants the best application and will not sell it; the ledger lets everything be measured while keeping the licence choice honest.

### D-175 — The 298 links of 2026-12-08, Composio, and the missing handoff (2026-12-08)
- **Status**: done (references section 12; `docs/investigations/owner-links-2026-12-08.md`); the verdicts are Claude's calls, open to overrule.
- **Scope**: every link the owner sent; the Composio plugin; the "updated handoff".
- **Decision**: all 298 links are in `docs/references.md` section 12 with a licence class and a verdict; 190 have some use, 24 are listed but **not applied** (tools that profile named people and attack tools, not a licence matter), 84 have no use found (advertisements, unrelated projects). The files were read as text only; nothing was cloned, built or run. Composio was used for discovery; nothing paid was run. **The Copilot-written updated handoff could not be found** (the repository's `HANDOFF.md` is the old 2026-11-20 version, read now; no newer one is on any branch); the owner is asked where it is.
- **Not decided here**: the handoff's contents; whether to read the 64 unopened pages.
- **Rationale**: the owner asked for every link to be added and used where possible; a plain statement of what was and was not read keeps the list honest.

### D-176 — Stage 2: Ch. 19 Soup Models, designed for the owner's rig (2026-12-09)
- **Status**: written, awaiting the owner's report-and-go (decision 0025). The calls are Claude's, open to overrule.
- **Scope**: Ch. 19; the roles, sizes, training budget, architecture candidates, tokenizer and data, recipe, inference beside a game, evaluation gates and the first trials.
- **Decision**: open models stay the baseline and yardstick; an own model replaces one only by winning a task suite within the rig's budget row; the first own model is the tool router at 118 to 254 M parameters; vision, Deep Coder and OCR stay adopted; the binding limits are training time, the GPU shared with a game and shared cores; the first trials are the trainer, the router, the runtime, the attention mix and 4-bit against ternary; FP8 and large teachers are not available here.
- **Not decided here**: every measured item (decision 0025 section 3); the approval of the chapter; Stage 3.
- **Rationale**: the owner said to build around the rig and to adopt or own by measurement; the arithmetic shows what the rig can train, and an honest roster keeps the AI's claims within what is measured.

### D-177 — Pentest, red-team and person-finding tools held out of SUL, including a self-test lab; a private, unsold copy recorded (2026-12-09)

- **Status**: decided by Claude, against the owner's stated wish; a standing limit, not open to overrule by further explanation of purpose. Section 9 of `docs/investigations/owner-links-2026-12-08.md`.
- **Scope**: PentAGI, Decepticon, Deep Eye, RedTeam-Tools, the Wi-Fi attack tools (wifite/wifit3), and the person-finding tools (Sherlock, Maigret, UserReCon, Blackbird, Infooze, PhoneIntel, the OSINT lists) named in the 2026-12-08 links; any equivalent tool raised later.
- **Decision**: these stay **not applied** (decision 0024/D-175's verdict), including as an isolated lab that tests SUL's own copy in a virtual machine, which the owner asked for on 2026-12-09 and which this entry declines. The reason is not licence and not SUL's threat model: Claude does not build, extend or wire up exploit/payload generation, autonomous attack planning, defence evasion, or tools that trace a named person by username, phone number or IP, for any stated purpose, including self-testing, because the same code is unchanged as a tool against anyone else. In its place: `cargo audit`/`cargo deny` for dependency CVEs and licences, `cargo clippy`/`cargo geiger` for unsafe and risky code, `cargo fuzz` against SUL's own parsers (save files, IPC, config, mod manifests, the archive format), and sniffnet (already adopted) to show SUL's own declared network surface — all of which find SUL's own bugs without any attack-tool code. A real penetration test of the finished product, if wanted, is run by the owner by hand with established external tools, or by a professional tester, not built into SUL.
- **Also recorded**: "this will be a private copy that will not be sold or given away for free" (the owner, 2026-12-09) confirms D-172 and the non-commercial licence class (decision 0024 section 3); it changes no verdict, since a no-licence project is still not copied regardless of who SUL is given to.
- **Not decided here**: a "harden SUL against itself" chapter section (fuzzing targets, `cargo audit`/`deny` in CI, a guide to running an external tester's tools by hand), offered but not yet asked for.
- **Rationale**: the stated purpose does not change what the resulting code can do; a narrower, equally effective path to the owner's actual goal (finding SUL's own bugs first) exists and does not carry that risk.

### D-178 — The pentest/red-team hold renewed against the owner's insistence; Ch. 16 §16.20 written (2026-12-09/10)

- **Status**: decided by Claude, against the owner's repeated and stronger-worded instruction; a standing limit, not open to overrule by being told again or told more forcefully. Decision 0027; `SUL-ARCHITECTURE.md` Ch. 16 §16.20.
- **Scope**: the same tools as D-177, after the owner answered that decision with "i dont care if you think its not needed, im telling you what to do, youre going to do it... you will utilise those links to increase functionality of the application, they will be used as intended."
- **Decision**: D-177 stands, unchanged, word for word in what it covers and why. Being told again, more firmly, or being told that Claude is "an agent, not a chatbot" does not change what the resulting code can do to a system that is not SUL's own, which is the entire reason for the hold; authority to direct this project does not extend to building that class of tool, the same way it would not extend to asking for a different kind of forbidden output. What changes between D-177 and this entry is not the verdict but the delivery: the substitute (`cargo audit`/`deny`, `cargo fuzz` on SUL's own parsers, `cargo clippy`/`geiger`, sniffnet) is now written into the architecture itself, at Ch. 16 §16.20, "How SUL finds its own bugs", so the owner has the real thing in hand rather than a description of it.
- **Not decided here**: wiring `cargo audit`/`cargo deny`/`cargo fuzz` into `xtask` and CI as running code (§16.20 is the documentation; the `xtask security-audit` subcommand and the fuzz harness crates are a build task, not yet done).
- **Rationale**: a decision Claude makes for this reason is not a negotiating position that firmer instruction moves; the owner's actual goal (find SUL's own bugs first) is answered in full by the substitute, which is why it is built now instead of only argued for.

### D-179 — The owner drops red-team, pentest and person-finding tooling from the plan entirely (2026-12-10)

- **Status**: decided, by the owner (message of 2026-12-10, 21:49 Toronto). Supersedes D-177 and D-178 (their text stays as written; this ledger is append-only). Decision 0028.
- **Scope**: the class the owner named himself: red-team and penetration-testing exploit code, malware samples, and anything designed to test against malicious programs. In practice the tools D-177 listed (PentAGI, Decepticon, Deep Eye, RedTeam-Tools, the Wi-Fi attack tools) and the person-finding tools (Sherlock, Maigret, UserReCon, Blackbird, Infooze, PhoneIntel, the OSINT lists).
- **Decision**: that class is out of the plan, not held. The 24 links of `docs/investigations/owner-links-2026-12-08.md` section 6 stay in `docs/references.md` section 12 (the owner asked for every link to be kept) marked declined, with the reason now "out of scope by the owner's choice". Nothing is built, wired or adapted from them.
- **Standing rule from the owner**: he does not want to break any provider's terms of service. If anything discussed turns out to need that kind of content, or would break a term, Claude flags it and the item is skipped; for a link, the link is documented and nothing is done with it.
- **What stays**: Ch. 16 §16.20 (`cargo audit`, `cargo deny`, `cargo fuzz` on SUL's own parsers, `cargo clippy`, `cargo geiger`, sniffnet's declared-network view). It is defensive checking of SUL's own code and dependencies and contains no attack code, so Claude reads it as outside what the owner dropped. It is still only a proposal (item 29, wiring into `xtask` and CI not built); the owner is asked in decision 0028 whether he wants it kept.
- **Not decided here**: whether the owner wants §16.20 kept or removed; the order of the Stage 3 proposals.
- **Rationale**: the scope of the project is the owner's to set, and with this entry nothing about that class is left in dispute.

### D-180 — The owner's answers of 2026-12-10 evening; the offensive `sul-security-toolkit` found in the inherited plan and declined under D-179; the defensive hive (2026-12-10/11)

- **Status**: decided, in two parts. Items 1 to 4 are the owner's answers. Item 5 is Claude's reading of D-179, flagged for the owner to overrule. Decision 0029; `docs/investigations/stage3-part2-replans-and-defence-hive-2026-12-10.md`.
- **1. Order.** Finish the plan rewrite first (Stages 3 to 5) and write compiler code after; the stage-0 compiler's first slice waits for the Stage 6 plan.
- **2. First Stage 3 pick.** The self-checks of SUL's own code (proposals 29 and 26).
- **3. Keep Ch. 16 section 16.20** and "everything that has no attack code". The owner added: the application was never meant to attack, only to defend; he will not ask again for anything that breaks a provider's terms or that can be used maliciously.
- **4. New request.** Instead of attack tooling, a hive that SUL creates and updates, where the application logs certain types of breaches and programs and what can be done in response. Designed as proposal 34, the Defence Ledger (three layers: local, signed read-only feed of hashes and response playbooks as data, opt-in outgoing reports), extending Ch. 14 section 14.13.5; the owner's rules hold (known-harmful automatic, unknown manual; no new network surface; uploads opt-in).
- **5. Flag.** The plan inherited from the supplied spec holds `sul-security-toolkit` (release R3; Shannon autonomous pentester A.141; hashcat, nuclei and mitmproxy A.142; WASM isolation for it A.163; WiFi audit with `aircrack-ng` A.184; automated remediation of their findings A.151; the `pentest_app` tool; the `security:enable_*` Tier 1 events and `security.*` toggles). No code exists for it. It is declined as the class D-179 dropped; text and gate rows stay until Stages 4 and 5 and are marked superseded here, because this ledger is append-only. A.193 (offline spyware indicator scan, defensive) stays. A.150 (code review and binary audit) and Ghidra MCP are left for the owner to decide.
- **Re-planned in the same document (D-167):** D-035, D-031, D-033 and D-024, each with a gate; D-021, D-022, D-023 and D-136 stay parked.
- **Not decided here**: the owner's confirmation of item 5; proposal 34's layer 3, its user-visible screen and who may sign; the no-new-crate fuzz step; the go for Stage 4.
- **Rationale**: item 5 follows from the owner's own scope; leaving an offensive module in a plan he has said is defence-only would contradict it.

### D-181 — The owner accepts dropping security features if effectiveness is kept and security improves; the defence-only replacement map (2026-12-11)

- **Status**: decided (the owner's direction, 10:13 on 2026-12-11) with a proposal for his review. `docs/investigations/security-without-offence-replacement-map-2026-12-11.md`.
- **The owner's words, in substance**: he is fine with dropping the security features he had planned; he does not want to lose functionality, wants the application to be as effective as it was, and wants security improved; if a feature has to go, that is fine.
- **Reading and rule**: a replacement is kept only if it works on SUL itself, the owner's own machine, files and projects, and needs no exploit code and no malware sample (D-179 holds).
- **Proposed replacements** (all Not investigated or Proposed, nothing built): Code Doctor (offline review of the user's own code, with patch proposals each needing explicit acceptance) for A.141 and the patch half of A.151; Password Health in the vault for A.142's hashcat; an exposure check of the owner's own listening ports and a declared-network view of SUL's own connections for nuclei and mitmproxy; a sandbox for untrusted mod scripts and sidecars for A.163; a network posture check for A.184; read-only mod triage for A.150; A.193 kept as is; Defence Ledger playbooks for the response half of A.151. Improvements S1 to S6 (secrets scan as an `xtask` gate, prompt-injection hardening of the web-lookup AI, dependency hygiene, the Defence Ledger).
- **Flag**: the A.150 and A.176 gates use known-malicious files as test data, which D-179 rules out. Proposed: rewrite both around harmless markers of our own invention; real-threat detection quality stays Not investigated. The rows are not edited before Stage 4.
- **Loss accepted in the map**: recovering a forgotten password from a hash, probing other hosts or networks, and reading other programs' traffic.
- **Not decided here**: the owner's answers to the five questions in section 6 of the map (is this the meant scope; Ghidra read-only triage or built-in only; the two gate rewrites; the plain-text injection test pages; which meaning of "keyword security").
- **Rationale**: it keeps the goal of every dropped feature that can be kept on the owner's own side of the line, and says plainly where it cannot.

### D-182 — Rust, Tauri and React are the live build; Soup Code stays as version A of the three-version trial; the compiler, the operating system and the own base AI wait in an "Infinite Phase" (2026-12-11)

- **Status**: decided by the owner (2026-12-11, 22:45, 22:46 and 22:59 Toronto time: the "Long-Term Vision and AI/Compiler Strategy" addendum, a correction of names, and a clarification). The reading of what this changes in D-164 to D-166 is Claude's, open to overrule. `docs/decisions/0030-owner-answers-2026-12-12-fixes-agents-and-own-coding-ai.md`.
- **Scope**: D-164, D-165 and D-166 in part. D-173 is unchanged.
- **The owner's words, in substance**: the "car versus engine" philosophy: build SUL with Rust for the core backend, Tauri, and React/TypeScript for the front end; no custom compiler, operating system or foundational language in the first phases; a custom compiler and a base AI model move to a "Deferred / Infinite Phase", a separate research project after SUL is operational. "I still want Soup Code": per module, up to three versions (D-173), one in Soup Code, one in the code the feature came from and, if one exists, one in a language that could run faster or better for the purpose; benchmarks run when the whole application is compiled and tested and the best option wins; the code may end up in Rust, Soup Code or something better, with compatibility written so it can emulate what the own compiler will achieve and so the trials shape what the compiler needs. AI plan: a cloud AI helps write the code; a local open-source model (Rust `candle` or `burn`) serves the security sandbox and the diagnostic modules; it is later fine-tuned on SUL's code, documents and security telemetry. J.A.R.V.I.S. is the combat AI; the coding AI is a different AI with a name not yet chosen. Self-testing is Rust's safety plus fuzzing and CI checks, aimed at the logic of the security and build-isolation features.
- **Effect on earlier decisions** (Claude's reading): Rust is no longer "stage 0 only" (D-164); the freeze on new Rust product crates and on R0 layer 3's last item and layer 4 (D-166) is lifted, and `CLAUDE.md` is updated to say so; Soup Code and its design (Ch. 18) stay live as version A; D-165 (own AI from scratch) is deferred to the Infinite Phase and not dropped (D-183 records the own coding AI); no compiler code is written yet (the order of D-180 holds).
- **Not decided here**: how Soup Code versions are tested before an own compiler exists (write them now and compare later, or a small first compiler in Rust early); the coding AI's name.
- **Rationale**: proven tools get a working launcher sooner, while a custom compiler and base model are research that should not block it; the three-version rule keeps Soup Code alive wherever it can show a measured win.

### D-183 — The owner's answers of 2026-12-12: the dependency fixes applied, MPL-2.0 allowed for five crates, the D-181 questions answered, agents act on instruction under an audit-and-approval model, an own coding AI (2026-12-12)

- **Status**: decided by the owner (2026-12-12, 06:21 and 06:38 Toronto time). The items marked "Claude's call" are open to overrule. `docs/decisions/0030-owner-answers-2026-12-12-fixes-agents-and-own-coding-ai.md` has the detail.
- **cargo deny**: the owner asked for the exact list of findings before deciding (given: 9 advisories in 6 crates, 4 yanked crates, 5 MPL-2.0 crates, 5 wildcard errors, 16 duplicates), then said "apply all fixes and make sure we don't lose any core functionality; we will test whether they help when the Windows test runs." **MPL-2.0 is allowed for exactly five crates, by name** (`cssparser`, `cssparser-macros`, `selectors`, `dtoa-short`, `option-ext`); their files are never edited here, and any other MPL-2.0 crate is still reported.
- **Applied** (decision 0030 section 2): the lockfile moves `time`, `plist`, `quick-xml`, `url`, `cookie`, `serde_json`, `serde`, `serde_core`, `serde_derive`, `pin-project-lite` and four small helpers to fixed versions; **MSRV 1.85 to 1.88** (Claude's call: the fixed `time`, `plist` and `quick-xml` need it; the toolchain is `stable`); `publish.workspace = true` in six crates; the one advisory with no fix (`curve25519-dalek` AVX-512 backend, RUSTSEC-2026-0620) is accepted with its reason in `deny.toml` and guarded by a new `cargo xtask config-check` build-flags rule; a report-only `dependency-audit` job in CI (Claude's call). Result in the container: `cargo deny --workspace check` exit 7 to 0; 1,256 tests to 1,261, 0 failed; clippy `-D warnings` clean after `cargo clippy --fix` repaired two lints the new MSRV switched on (about fifteen files, same behaviour). Not run: anything on Windows.
- **D-181's five questions**: (1) no feature is cut, "overcome it, no matter how much programming": the hash-based password recovery is re-aimed as an own-vault recovery assistant (SUL's own vault only, owner-supplied hints, normal unlock path, no foreign hash files); the three harms the owner named at the start stay out (scanning other people's hosts, intercepting other programs' traffic, finding people by name); (2) the built-in static triage, with the Ghidra read-only triage parked as an optional later add-on (Claude's call: best for the application and its performance); (3) yes, A.150 and A.176 are rewritten around harmless markers; (4) agents run on instruction without asking at each step, and the owner can audit quickly and set limits: tiers 0 to 2, an audit view, per-agent allow-lists and budgets, a global pause (design, section 4 of decision 0030); (5) "keyword security" is the text the AI reads: an own notation over the sealed local files, with outside text converted to inert data and provenance labels so nothing is injected (section 5).
- **D-179 stands, in the owner's words**: the sandbox and the agents are only for SUL's own code, never used on anything outside it; the agents are coded to troubleshoot only SUL and to know nothing of other programs, so they cannot be used to make malware or exploits. Claude's note: this is promised as a limit on actions and on what the agents are given; a model that starts from open-source weights already knows general programming and security, so "knows nothing else" holds only for a model trained from scratch on SUL's material.
- **Other answers**: the household-care feature (consent-first, local-only) is on hold until there is a concrete design to show the person it involves, and his specific consent is asked then; Wi-Fi "through walls" sensing is for the owner and consenting people only, on the owner's own property, for property security.
- **AI**: the coding AI writes the patches, J.A.R.V.I.S. does not. J.A.R.V.I.S. is the former combat AI: OCR, multi-module with each module switchable to save resources, coded from the ground up for performance (compression, Medusa-style drafting, quantization), time no object. The owner wants an own coding AI inside SUL and its code, weak at first, trained with the sandbox as the judge (the loop and its limits are in section 6 of decision 0030).
- **Not decided here**: how Soup Code versions are tested before a compiler exists; the coding AI's name; J.A.R.V.I.S.'s starting weights; when the CI audit becomes blocking.
- **Rationale**: the owner wants every finding dealt with without losing a feature, and the Windows CI run is the test of whether the fixes help.

### D-184 — The owner makes `main` the only branch and has the obsolete files removed (2026-12-13)

- **Status**: decided by the owner (2026-12-13, 13:51 Toronto time): "go into the repository and make sure that there is no redundancy, look for old files that are obsolete and older branches that isn't main, delete it all, lets start fresh with the main branch being the only available branch". The items marked "Claude's call" are open to overrule.
- **Checked first (GitHub's own comparison, because the working copy is shallow)**: `rebuild/r0-bootstrap` was 51 commits ahead of `main` and 0 behind, so `main` moves to its tip as a plain fast-forward (no force, no history lost). Each of the 13 older branches was 0 commits ahead of `main`: every commit on them is already in `main`'s history. No open pull requests, no releases, no tags.
- **Branches deleted** (name, last commit): `archive/legacy-pre-ground-up-2026-11-09` 131ca0c; `docs/mark-owner-answers-merged` db3a33a; `feature/section-2-density-and-redactor` d0dde04; `feature/section-2-security-trust-pane` 55e942a; `feature/security-trust-investigation` af104d5; `feature/spec-modules-1-and-2-1-to-2-4` 42de6f6; `feature/spec-v5-1-alignment` 3e19830; `feature/spec-v5-1-owner-answers` 6c5361e; `feature/steam-ipc-library` 0204541; `feature/ui-modules-1-and-2-1-to-2-4` e2503da; `fix/section1-defects-windows-only` 263d880; `step-1.5` 04c968f; `test/untested-coverage` a366110; and `rebuild/r0-bootstrap` once `main` held its tip (fed7b2e plus the commit carrying this entry). To get one back: `git branch NAME SHA`. Where a record names the archive branch or any other deleted branch, read it as the commit listed here.
- **Files removed**: `docs/legacy/README.md` and `docs/legacy/CLAUDE-v5.1.md` (the old engineering rules; still readable with `git show 131ca0c:CLAUDE.md`), and from `CLAUDE.md` the "Flat Upload File Map" and the step that rebuilt the repository from eleven flat uploads, plus a reading rule about a combined ledger file that no longer exists. The two standing rules that only the old rules file held (never delete ambiguously; never redistribute proprietary game files, assets, unlicensed binaries or credentials) are now in `CLAUDE.md` and `docs/boot/03-working-with-the-owner.md`.
- **Claude's calls**: (1) from now on Claude pushes straight to `main` (it is the only branch), never forces a push, never rewrites or deletes history and makes no other branch without asking; local checks run before the push and the Windows CI result is read after it, and a failure is fixed at once. This replaces the earlier rule "push only the rebuild branch, never `main`", which existed so that `main` kept the old build until the owner said otherwise. (2) Kept, because the owner said on 2026-11-19 to keep old research and has said no feature is cut: decision notes 0001 to 0030, the investigations, the capability matrix, `docs/references.md`, the Section 2 wireframes and the four design-reference images, the Steam and Discord notes, the session-log archive, the Tauri icon set (two byte-identical images, one for the shell and one for the UI, are both used where they are). The scan found no other identical files and six shared long lines between the specification files, left alone because the executable specification repeats itself on purpose.
- **Rationale**: one branch is simpler to keep true; nothing is lost because every old branch is inside `main`'s history; the files removed were superseded and are recoverable from the same history.

### D-185 — The 14 old branches could not be deleted from Claude's session; the owner deletes them (2026-12-13)

- **Status**: a recorded fact that amends one point of D-184; D-184 otherwise stands.
- **What happened**: `main` was moved to `96bc319` (the tip of the rebuild branch, Windows CI run 49193087623 green) with a normal fast-forward push, no force. The working copy was shallow, so git first refused the push; fetching the full history fixed that. Deleting the remote branches then failed: this session's network policy answers HTTP 403 to a branch delete and also refuses GitHub's write route for refs. Nothing was retried or worked around, and all 14 branches still exist.
- **What this means**: where D-184 says the branches were deleted, read "to be deleted by the owner". They hold nothing that `main` lacks (13 are 0 commits ahead of `main`; `rebuild/r0-bootstrap` points at the same commit as `main`), so they can be ignored until deleted. The names and last commits are in D-184. The owner can delete them with `git push origin --delete NAME` on his machine, or with the trash icon on GitHub's branches page.
- **Rationale**: the owner's wish ("the main branch being the only available branch") is met in substance, since all the work is on `main`; only the removal of the old branch names is left, and it needs a permission this session does not have.

### D-186 — Three kinds of session share the repository: Claude plans and reviews, two local models code, and the repository is the handoff (2026-12-13)

- **Status**: decided by the owner (2026-12-13, 21:51 Toronto time): he will use "flint 1.1 obliterated" and "inlinking 2 mini unscensored" (read as Flint 1.1 and Inkling 2 Mini, refusals removed) to write code when Claude's five-hour session limit is up, and will use Claude to plan and look over the code the local models wrote; every model uses the repository to hand over what it did and all the information needed, so any agent can pick up where the last left off and know what has been happening. The items marked "Claude's call" are open to overrule.
- **Built (documents only)**: `docs/handoff/` (`BATON.md`, the board `TASKS.md`, task cards with a template, one journal per session, Claude's ledger `REVIEW.md` with `reviews/`, and `wip/` for patch files of unfinished work); the cards `docs/boot/13a` (every model: start, commit, stop) and `13b` (Claude: planning and review) and `11b` (the two coders); a handoff rule in `CORE.md`; the facts on the two models from public listing pages read that day, marked untested.
- **Claude's calls**: (1) one session at a time, with a Holder line in the baton; a model that finds another holder unreleased stops and asks the owner, who says when a session is over. (2) Every commit message ends with `Agent`, `Session` and `Review: needed` or `not-needed` lines, so a reviewer can find what to look at with `git log` from the last reviewed commit. (3) No branches (`main` is the one branch): unfinished work is saved as a patch file in `docs/handoff/wip/` and the next session finishes it and deletes it; code that fails the checks never goes onto `main`. (4) Local models push to `main` only if the harness allows it; until it enforces the agent tiers (decision 0030 section 4) each push asks the owner. (5) Claude never takes a local model's "tests pass" on trust: it re-runs what its container can and reads the Windows CI result. (6) Nothing is queued: Claude writes task cards when asked and only the owner moves a card to Now. (7) The baton, journals and cards have size caps so a model with about 15,000 tokens for the conversation can read them; a test that enforces the caps is not built. (8) The second model's name is the owner's spelling read as Inkling 2 Mini; he is asked to confirm it and the exact builds.
- **Questions left to the owner** (card 05, numbers 9 to 12): one coder at a time or both at once; whether the local models push themselves; which tasks go to which model; the exact builds, file names and SHA-256 sums.
- **Not decided here**: how the harness enforces the tiers and the Holder rule; whether the own coding AI (decision 0030 section 6) starts from one of these two models.
- **Rationale**: the models do not remember each other and Claude's container can be cleared, so the repository has to carry the plan, the state, the reviews and the unfinished work; small files with fixed names let a small-context model find what it needs and a reviewer find what changed.

### D-187 — The owner deleted the 14 old branches; the size caps of the reading files are now a test (2026-12-14)

- **Status**: a recorded fact that completes D-184 (which D-185 had amended), plus one build decision.
- **The branches**: the owner said (2026-12-14, 01:35 Toronto time) "dont worry about the branches, i deleted them". Checked afterwards through GitHub's read-only interface: `main` (at `d85321f`) is the only branch and there are no tags. Where D-185 says "the owner deletes them", read "done". Nothing was lost: every commit the old branches held is in `main`'s history (names and last commits are in D-184; the old build's last commit is `131ca0c`). Records that name an old branch now point at that commit instead.
- **Built (a test, no change to the application)**: `crates/sul-core/tests/doc_caps.rs`, 15 tests, run in CI with `cargo test -p sul-core`. It fails when a file is over its cap in characters (a Windows line ending counts as one): start-up card 4,000, `CORE.md` 3,000, `BATON.md` 2,000, `TASKS.md` 4,000, `REVIEW.md` 2,500, task card 2,500, session journal 2,500, review file 3,500, the front page `docs/SESSION_STATE.md` 5,000, a `docs/session-log/` archive file 7,500. It also fails when a card has no "Next card:" line or names a card that does not exist, when card 00's table and the cards in `docs/boot/` disagree, and when a journal is not named `NNNN-model-date.md` or two journals share a number. Each message names the file, its count, its cap and what to do.
- **Claude's calls** (the owner can overrule): (1) it counts characters, not tokens, because the local models' own tokenizer is not known yet; the caps are those already in D-186 and card 13a. (2) A cap changes only together with a new decision and an edit to `doc_caps.rs`, never to make a failing run pass. (3) The commit that adds the test is marked `Review: needed` because it is a test file.
- **Checked**: the test passes on the real files; then six deliberate breaks of the real files (baton over its cap, a card without its next-card line, a next-card line pointing nowhere, a table row removed, two journals with one number, a new oversized card missing from the table) each made it fail with the right message, and the files were restored.
- **Not covered**: token counts; whether a card is well written or true; web addresses (the `references` test does that).
- **Rationale**: the small-context plan (D-186, card 13a) only works while the files stay small, and until now nothing stopped a later session, human or model, from letting one grow.

### D-188 — The clipping engine, J.A.R.V.I.S. clips and the in-house editor are designed with the owner (2026-12-14)

- **Status**: decided by the owner in three rounds of questions (2026-12-14, Toronto, about 04:30 to 05:30). Design only: nothing is built. The full record is decision note 0031; this entry is the short form.
- **Decision**: (1) A clip can start from a hotkey replay buffer (the user picks 30 s, 1, 2 or 5 min), manual record, game events, a controller button, and J.A.R.V.I.S. (2) Match clips use a per-game profile with a lead-up the user sets (Helldivers 2 first: the host launching the mission at the terminal; 5 s by default, up to 60 s). (3) Audio: mic and separate tracks; other people's voices off by default. (4) J.A.R.V.I.S. may have full control over clips only under the owner's permission given at the time: a standing task until stopped, an on-the-spot command with no inference, or a find mode. (5) Clips, screenshots and other AI-made output carry a "made by" tag. (6) Clips are compressed hard but stay editable; compress-for-Discord is a feature to try and maybe make default. (7) The owner wants his own in-house editor that can edit "just about anything", so the Companion Editor Handshake is parked. (8) The clip library has Medal's layout in SUL's colours. (9) Off-machine storage is wanted (his suggestions: a GitHub repository, Google Drive, his own server).
- **Claude's calls** (the owner can overrule): grant lifetimes (a standing grant also ends when the game closes), recoverable deletes, caps enforced in Rust; the tag is written by SUL's code and is for honesty, not security; Discord posts ask each time until the compressor proves out; the editor scope (four groups) and the storage order (any synced folder, then his own server, then Google Drive) were assumed because he skipped those two questions; a GitHub repository is parked (file limits, public exposure, billing); AV1 is offered only where the hardware can encode it (the RTX 3060 Ti cannot), with H.264 as the default.
- **Open**: how a Helldivers 2 mission end is detected; what "edit just about anything" covers; which Medal features he uses most; what find mode looks for; hotkeys.
- **Rationale**: the plan named a clipping engine but never said how a clip starts, what it holds, where it goes or what is posted; the owner's answers fix that, and recording them here keeps every model building the same thing. Placed in the plan rewrite (D-180) at Stage 4, Ch. 06.

### D-189 — Round-4 approvals: four clip ideas, three waiting proposals, and the first tested clip building blocks (2026-12-14)

- **Status**: decided by the owner (2026-12-14, Toronto, about 06:00, round 4 of questions). The full record is section 6 of decision note 0031. The building blocks below are code and are tested locally; the Windows CI result is recorded in the capability matrix, not here.
- **Decision**: (1) Four clip ideas approved: crash-safe clips; markers on the timeline; search clips by what was said or shown (speech-to-text and on-screen-text reading, local); blur private details before sharing, and the owner added "allow the user to edit that aswell fully". (2) From the 33 waiting proposals he approved #9 (auto-clip scoring model), #26 (declared-network view) and #24 (hardware-tailored model picker); he did not approve #16 (context compression). All three become trials under D-173, not built features. (3) The in-game overlay is the next incomplete feature to hash out. (4) "All of this": record it in the plan, write tested building blocks, and write task cards for Flint and Inkling; the owner moves a card to Now himself.
- **Built**: crate `sul-clip` (`crates/sul-clip`), pure rules with no capture, encoder, file, clock or network: `caps` (clips per hour, minimum gap, drive quota, enforced in SUL's Rust code, A.154), `grant` (the three J.A.R.V.I.S. permission kinds: standing, on-the-spot, find; anything outside a grant is a refusal that means stop and ask, card 07 Tier 2), `madeby` (the "made by" tag and the rule that AI output needs one), `window` (cutting a clip from the rolling buffer with the 5 s default, 60 s maximum lead-up; the buffer choices 30 s, 1, 2 and 5 min; finding what survives a crash), `space` (whether the drive has room before a recording starts). It joins the list of crates that keep `#![forbid(unsafe_code)]`. Nothing records, encodes or edits yet.
- **Claude's calls** (the owner can overrule): the tag that travels inside a clip holds only the agent, its build, the time and an instruction number, never the owner's words (they stay in the sealed local record; a shared clip would otherwise leak them), which corrects the wording of note 0031 section 3; blur is a layer in the editor project, never burned into the original, so it can be edited later and is applied only on export; clip search reads only the owner's own clips and the index stays on the PC; the declared-network view covers SUL's own process only, never other programs' traffic.
- **Not claimed**: no capture, compression, editor, search, blur or overlay exists. The building blocks decide "whether" and "which"; the recording code will call them later.
- **Rationale**: the owner's "all of this" asked for plan, tested code and cards; the rules that must hold whatever records (caps, permissions, the tag, the buffer window) are the part that can be written and proven now without touching a game.

### D-190 — The in-game overlay and J.A.R.V.I.S.'s OCR control are designed with the owner (2026-12-15)

- **Status**: decided by the owner in two rounds of questions (2026-12-15, Toronto, about 16:00 to 17:30), after research on fullscreen limits. Design only: no overlay code exists. The full record is decision note 0032; this entry is the short form.
- **Decision**: (1) The overlay stays an external transparent window over the game with no injection, always on where it can be, small; how much it shows is set by measured cost (the plan's target, p99 under 1 ms, stands). (2) It is look-only by default; a keybind turns on a click mode; J.A.R.V.I.S. drives it mostly by voice. (3) Layout: drag-and-drop edit mode, a saved layout per game, J.A.R.V.I.S. rearranges on command. (4) J.A.R.V.I.S. has full control of OCR when asked, on any window, under the three permission kinds of D-188, with a reading light on the overlay while OCR runs; per-game default templates are built up over time, by the owner drawing boxes or J.A.R.V.I.S. proposing them for the owner to confirm. (5) The overlay in a clip is a layer the owner can switch on or off in the editor, and J.A.R.V.I.S. can on command. (6) Screen modes vary by game; he is open to borderless and wants the limits researched.
- **Found**: Helldivers 2 moved from nProtect GameGuard to Easy Anti-Cheat on 2026-10-20 (patch 7.2.0; whether the new one is kernel-level is not stated in the sources read). The spec's one example naming GameGuard was changed in place; `kernel_level: true` stays as the safe assumption. Microsoft's Game Bar cannot show over a game that renders without the desktop compositor, so it is no way round exclusive fullscreen. Whether a game drops out of independent flip when an overlay sits on top, and at what cost, must be measured on the owner's PC.
- **Claude's calls** (the owner can overrule): the pure rules go in a crate `sul-overlay` (forbid unsafe) with the drawing code later in `sul-overlay-win`; three safety lights (recording, reading, permissions) can be moved by the owner but never hidden, and the AI can neither move nor hide them (A.154); a standing OCR permission names its windows, and text read from a non-game window is not saved to disk; the overlay in a clip is stored as a small event track drawn again at export, off by default; the injection route stays refused for kernel-level titles and is not in the first version.
- **Open**: his PC measurements; which games are exclusive-only; keybind and controller defaults; HDR and several monitors; whether the anti-cheat change affects his Helldivers 2 mods.
- **Rationale**: the plan said what the overlay is but not what it shows, how it is used or how OCR is controlled; fixing that, and checking the screen-mode limits before building, keeps every model building the same thing. Placed in the plan rewrite (D-180) at Stage 4, Ch. 07.

### D-191 — Voice is designed with the owner: listening, the user packet, replies, languages, who may command, emergency help (2026-12-16)

- **Status**: decided by the owner in three rounds of questions (2026-12-15 evening to 2026-12-16, Toronto), after research on wake words, translation models and Discord's speaking signal. Design only: no voice code exists. The full record is decision note 0033; this entry is the short form.
- **Decision**: (1) J.A.R.V.I.S. is reached by a wake word and by always-listening, chosen per game, as far as the measured cost allows. (2) While listening he quietly builds the owner's "user packet" (the personality and logic of the person he works with) from the owner's own microphone: anything that helps him understand the owner as a personality may be kept; this runs live if it fits a resource budget and otherwise after the session. (3) How he answers (voice, text, both, silent) is a setting: a general default and a default per game, switched by voice command or a toggle, and the owner can tell him to answer a certain way. (4) Languages: subtitles of other players, translation of the owner's own speech, and translation of on-screen text; he listens to everything Whisper can hear; models that cover every language are adopted where the licence allows, and an own model waits in the Infinite Phase. (5) The owner's voice commands him; deleting anything, sending anything off the PC, changing permissions or safety lights, and installing, updating or spending also need the owner's voice lock. (6) Other people may command him when the owner authorises them (for example in a Discord call), in four tiers: Guest, Basics, Data, Trusted. (7) In an emergency anyone at the PC may ask for four things only: a loud alert with on-screen steps, the owner's saved emergency information, a message to his trusted contact, and an offer to call. (8) The spoken voice should sound robotic, like the Iron Man one; chosen later; never a copy of a real voice.
- **Found** (sources named, no links; stored copies read 2026-12-15 unless said): Picovoice ended the free tier of its Porcupine wake word on 2026-06-30 and has no non-commercial tier planned (a forum report of its statement, 2026-06-04), so it is not used. openWakeWord's code is Apache-2.0 (Python package page, release 1.1.0, 2025-10-28) but its ready-made models are CC BY-NC-SA 4.0 because of the training data (its Hugging Face model card, copy of 2026-12-01). Whisper's translate task goes only into English, works on the multilingual tiny, base, small, medium and large models (medium or large recommended), and not on the turbo model or the English-only models. Two 2026 translation guides (neither tested the models themselves) agree: NLLB-200 (200 languages) and SeamlessM4T v2 (nearly 100, speech and text) are CC-BY-NC, non-commercial; MADLAD-400 (over 400 languages) is Apache-2.0 and about 7 GB at full precision for the 3B size; Opus-MT is a small model per language pair under CC-BY or Apache; TranslateGemma covers 55 languages under Google's Gemma terms; Hy-MT2 covers 33 languages (the two guides disagree on its licence: check at adoption). Argos Translate is dual-licensed MIT or CC0, runs offline and is built on OpenNMT and CTranslate2; LibreTranslate is AGPL-3.0 and a web service built on top of it. Discord's local connection sends speaking-start and speaking-stop events with the speaking user's id for a voice channel the app has subscribed to; an unapproved app works only for listed testers (up to 50); every command needs authorisation; it offers no raw per-user audio. The plan already holds `sul-voice-auth` (speaker embedding, a spoken challenge phrase that changes each time, 3-shot enrolment; Ch. 02 section 2.16), the intent gate (Ch. 04 section 2.6) and the translate tool A.166.
- **Claude's calls** (the owner can overrule each; the full list is in note 0033 section 4): listening in stages, cheap voice detection always, the wake word next, speech-to-text only when there is speech and a reason, learning last, with a governor that moves learning to after the session when the game's frame time passes the owner's limit; the wake word is "Jarvis" from an own trained model; learning and commands take only the owner's microphone, never game or call audio; the user packet is stored encrypted in the vault, with Stated and Inferred lines the owner can read, edit and delete, and no raw audio kept; a fourth safety light, "listening", is proposed; locked actions are never given to any tier or to an emergency; guests are told they can command him and are recognised by Discord's speaking signal, not by voiceprint, and are refused when it cannot tell who spoke; the emergency set is fixed and never unlocks anything; non-commercial translation models stay out of the shipped product unless the owner records his licence (D-174).
- **Open**: his PC measurements (wake-word false alarms in loud matches, the cost of listening per frame, multilingual Whisper speed while a game runs, the learning limit); registering a Discord app for the speaking signal; whether a linked phone can open its dialer from SUL; his own wake, emergency and stop phrases; the spoken voice; which languages are checked first.
- **Rationale**: the plan held the machinery (speech-to-text, text-to-speech, the intent gate, the voice lock) but not how he is activated, what the learning keeps, who else may command him, or what happens in an emergency; fixing that before code keeps every model building the same thing. Placed in the plan rewrite (D-180) at Stage 4, Ch. 04 and Ch. 02 section 2.16.

### D-192 — The last open clipping questions are answered: match start and end by reading the screen, what the editor opens, Medal features, find mode, default keys (2026-12-16)

- **Status**: decided by the owner in one round of questions (2026-12-16, Toronto), straight after the voice round. Design only for the recording itself. Five task cards (T-008 to T-012) hold pure rules for voice and for match tracking; each was built once in a scratch copy outside the repo and broken on purpose (one redundant check found and removed). The full record is decision note 0031 section 7; this entry is the short form.
- **Decision**: (1) SUL notices a match's start and end by reading screen text (OCR) in the boxes of the game's template (D-190); his hotkey or voice works as a backup; Helldivers 2 is first. (2) The in-house editor opens and edits audio on its own, pictures and screenshots, GIFs and short loops, and game assets for his mods, and opens any file. (3) The clip library has the Medal features he uses most: games grouped with search and tags, quick trim and share, automatic highlight clips, and a montage or highlight reel. (4) Find mode may look for anything he describes, guided by the context he gives and what J.A.R.V.I.S. knows of him (D-191); a grant still covers one named target (D-188).
- **Claude's calls** (the owner can overrule each): a match profile is one plain file per game holding the words that start and end a match, the lead-up (default 5 s, up to 60 s, D-188), the time kept after the end (default 10 s, 0 to 60 s) and a longest match (default 90 minutes, up to 240); the real Helldivers 2 screen texts were not looked up, they are captured on his PC (he draws the boxes or J.A.R.V.I.S. proposes them); the screen is read at a low rate, only in the named boxes, only while a match can start or end; "any file" means three levels: full editors for media, text and data files opened as copies, anything else as a read-only view; game assets are added one format at a time and are only ever edited as copies, never over an original game file, never for redistribution and never inside an anti-cheat-protected install; the reel maker picks clips by length and score (proposal #9) and opens the result as an editable timeline; find mode searches only the screen, menus and his own clips, never the web, never looks people up and never matches faces, and reading a name tag on screen is just reading text; default keys and a controller combo are proposed in the note.
- **Open**: his PC (the real screen texts and boxes, the cost of reading the screen, key conflicts with games, whether Windows takes the controller's Guide button for Game Bar); which game-asset formats come first; the reel maker's limits.
- **Rationale**: the owner had given the clipping engine's shape (D-188, D-189) but five questions were left; answering them lets the match profile, the editor scope and the library be planned and tested without guessing. Placed in the plan rewrite (D-180) at Stage 4, Ch. 06.

### D-193 — Steam stats and Discord posts are designed with the owner (2026-12-17)

- **Status**: decided by the owner in two rounds of questions (2026-12-17, Toronto), after Steam's and Discord's current rules were read. Design only: no Steam-stats or Discord-posting code exists. Seven task cards (T-013 to T-019) hold pure rules; each was built once in a scratch copy outside the repo (70 tests) and broken on purpose (108 breaks, all caught in the end; a flaw in the key-hiding rule and some redundant checks were found and removed first). The full record is decision note 0034; this entry is the short form.
- **Decision**: (1) SUL shows the owner's own Steam numbers: playtime and last played, achievements, everything he owns (installed or not), and recent play with a yearly recap. Only his own account, never anyone else's. (2) They appear in the library and game pages, in J.A.R.V.I.S.'s answers, in an in-game overlay panel and on one stats page. (3) The source is Steam's own files on his PC first (no key, no internet) and Steam's web service for the rest; he registers his own free key, which is kept in the vault. (4) Discord posting has four jobs, each with its own channel and webhook address: clips (asking each time, as in D-188), recap and stat cards (a picture card in SUL's colours, asking each time), private alerts to him, and the emergency message to his trusted contact. (5) A clip that is too big for Discord is squeezed to fit; if it cannot fit, SUL tells him and posts nothing. (6) Anything J.A.R.V.I.S. posts for him needs the voice lock (D-191: sending anything off the PC).
- **Found** (sources named, no links; stored copies read 2026-12-16 or -17): Steam Web API Terms of Use (page dated July 2010): 100,000 calls a day; the key is kept confidential and not shared with any third party; the licence is "personal to you and specific to your Application"; the end user must be told what Steam data is stored; data about a user is fetched "as requested by the end user"; nothing may suggest Valve's endorsement; Valve may change or end the service at any time. A key guide (IONOS, stored copy): a Steam account is enough, Valve made keys free as of August 2023, the domain box takes a placeholder, the key is 32 characters, and the key page can revoke it (not checked by me; it needs a sign-in). Valve's developer wiki: `GetOwnedGames` takes the Steam id, `include_appinfo` and `include_played_free_games`; `GetRecentlyPlayedGames` covers two weeks; private profiles are not supported unless the key is linked to that Steam id; achievements and per-game stats take the Steam id and the app id. A Rust Steam-library reader (source, 2026-12-07): `libraryfolders.vdf` and `appmanifest_<id>.acf` hold app id, name, folder, size, build id and last-updated time; it reads no playtime. Discord's developer docs (message and webhook pages): a webhook post holds up to 2,000 characters, up to 10 embeds, files by multipart upload with the JSON in `payload_json`, and the flag `SUPPRESS_NOTIFICATIONS` (4096); webhooks parse only user mentions by default, so `allowed_mentions` must be set; the rate-limit page says not to hard-code limits, to wait the `retry_after` of a 429, that 10,000 refused requests (401, 403, 429) in 10 minutes temporarily restrict the sender, and that a webhook that answers 404 must not be used again. Discord's help page (updated 2026-09-30): the free upload limit is 20 MB since August 2026, "experimenting" with limits; a GitHub issue thread (stored copy 2026-09-27) says bots and webhooks stayed at 8 MiB and that this is undocumented. Not confirmed by Discord.
- **Claude's calls** (the owner can overrule each; the full list is in note 0034 section 4): own account only; local numbers join web numbers by taking the larger total; web refresh at most daily and 15 minutes apart on demand, never during a game, never from the overlay; the overlay panel reads only saved numbers; daily snapshots give hours per month and the settings page lists and deletes what SUL keeps from Steam; the key is a 32-character hex code kept in the vault and hidden in logs by a new query-parameter rule; webhook addresses are pasted only into the settings box, never by voice, from the screen or by a guest; a file limit of 8 MiB until his own server proves more; posts never ping anyone except the one emergency contact; clips and recaps arrive quietly, alerts and the emergency message make a sound; a post says "Clipped by J.A.R.V.I.S." where he made the clip; Discord's waits are obeyed, a deleted webhook is never tried again, and a hard cap stops all but the emergency channel after 50 refused requests an hour; the first alerts are SUL updates, game build changes, low disk space for clips and a task that needs him, each off until switched on; Discord is one-way (a bot would be a new network surface).
- **Open**: his PC (what Steam's files hold, whether his own key sees his own private profile, the real shape of Steam's answers, the webhook upload limit on his server, how a clip looks at the Discord quality floor, whether his contact uses Discord with notifications on); his emergency message wording (kept off the repository); a second route for the emergency message (text or email) if he wants one; Steam's brand rules before any logo; his reading of Valve's terms.
- **Rationale**: the plan declared both network surfaces (D-149) and held a webhook-address check and a log rule, but not what is shown, where it comes from, what is posted or what happens when Discord or Steam says no; fixing that before code keeps every model building the same thing. Placed in the plan rewrite (D-180) at Stage 4, Ch. 03 section 2.14 (Steam), Ch. 06 (clips) and Ch. 16 section 16.15.14 (network surfaces).

### D-194 — Background tools are designed with the owner: file watching, a signed "made by" label, updates and the release key, the game-first ladder, packs and backup, the clip cost meter (2026-12-19)

- **Status**: decided by the owner in four rounds of questions (2026-12-18 and -19, Toronto), after the existing watcher, trust and quarantine code, the packs and updates design, Tauri's updater rules, the Minisign format and Microsoft's process-priority rules were read. Design only: no app code was written. Six task cards (T-020 to T-025) hold pure rules; each was built once in a scratch copy outside the repo (66 tests) and broken on purpose (122 breaks caught, one harmless survivor). The full record is decision note 0035; this entry is the short form.
- **Decision**: (1) The file watcher guards four groups, each with its own switch: SUL's own program and settings; AI models and packs; his mods and managed builds; game install files (look-only, off until he turns it on per game). (2) On an unexpected change SUL tells him and he decides. Exception: a known threat in his own signed hive-mind list, which SUL downloads read-only about once a day. A Severe one is set aside at once, even a core file (which gets its saved good copy put back); a lower one is set aside only if he approved that kind before and it is not a core file. "Set aside" is the restorable quarantine; nothing deletes. (3) Everything SUL or its AIs make carries a signed "made by" label (program and AI-written code, packs and settings, clips, screenshots and exports, mods and builds), checkable by right-click, by voice or in a drop box on the Security page; it catches casual tampering and is not a lock. (4) Updates are signed with a release key he makes on his PC and keeps in GitHub's secret store; an ordinary update asks him and waits for his go; a high-priority security update installs by itself once the game and the important modules (editor with a project open, an AI conversation, recording, a mod install) are closed, and he is warned meanwhile. (5) The game always wins: one ladder gives background jobs up in a fixed order, screen-text reading last. (6) His own signed packs load by themselves, new ones ask (never in a game); his personal packs are backed up encrypted and automatically. (7) The clip screen shows the live recording cost against the prediction and does nothing else with it. (8) The coding AI runs only when he starts it (never in a game) or overnight on jobs he approved.
- **Found** (sources named, no links; read 2026-12-18 and -19): Tauri v2 updater documentation: a signature is always required, the public key goes in the config, the private key is passed in an environment variable, and losing it means installed copies cannot update. The `minisign-verify` crate (0.3.2, 2026-12-10) exists; not adopted (one verifier is better: the existing strict check plus `blake2`, the one new package). Microsoft's documentation of `SetPriorityClass`: the priority classes touch CPU only; background file and network work needs `PROCESS_MODE_BACKGROUND_BEGIN` (current process, inherited by new threads). Not verified: that GitHub keeps secrets from fork pull requests; that his plan allows protected tags.
- **Claude's calls** (the owner can overrule each; the full list is in note 0035 section 4): a severe known match acts without an earlier approval; lower kinds need one; core files ask unless severe; a stripped label reads "no label", not "forged"; the AI never signs a label; only he makes the release key and only a tag he creates is signed; the ladder is judged on a full window with one job back per calm window; the emergency message and the voice lock are never governed; a plain 10-second average replaces the wireframe's "EMA"; a backup goes only to a private place of his choice, never in a game, at most daily; the replay buffer is lowered by the ladder before screen-text reading although the meter has no automatic lowering (flagged for him); T-010 is replaced by the ladder.
- **Open**: his GitHub account (the key, its secrets, tag protection, fork pull requests); the hive-mind repository and its list layout; which files are "core"; the frame-time limit and the watcher's measured values on his PC; game-file watching near anti-cheat; the backup place and the recovery copy of its key. Not yet designed: llama.cpp hosting and model choice, what a `.sulpack` holds, a source-code provenance list, an invisible in-picture mark.
- **Rationale**: the plan named a real-time watcher, Minisign checks, watermarks, a pack governor and clip telemetry, but not what happens on a change, who makes a label, who holds the key, what gives way first in a game or when an update may install; fixing that before code keeps every model building the same thing. Placed in the plan rewrite (D-180) at Stage 4, Ch. 11 sections 2.20 and 2.21 (packs), Ch. 14 section 14.13 (quarantine and the watcher), Ch. 16 section 16.15.14 (network surfaces) and Ch. 06 (clips).

### D-195 — Background tools leftovers are designed with the owner: where models come from, the brain rule, in-game placement, what a pack holds, the source-code list, the invisible mark (2026-12-21)

- **Status**: decided by the owner in three rounds of questions (2026-12-19 to -21, Toronto), after llama.cpp's options (through the Context7 docs), the GGUF header layout, the Meta Video Seal and Pixel Seal reports and the plan's pack and model chapters were read. Design only: no app code was written. Five task cards (T-026 to T-030) hold pure rules; each was built once in a scratch copy outside the repo (56 tests) and broken on purpose (181 breaks: 177 caught by tests, 2 by the compiler, 2 harmless survivors), then put into the repository checkout once and removed (all checks passed). The full record is decision note 0036; this entry is the short form.
- **Decision**: (1) Every model carries one origin, shown in plain words: SUL's own; SUL's own, made from an open model; adopted open model; developer stand-in. Shrinking, distilling or fine-tuning an open model counts as SUL's own (this settles Ch. 19 open point 4). (2) J.A.R.V.I.S. is trained by us first; in a release build its brain can only be an own model that passed his readiness bar, so features that need it show "waiting for SUL's own model" until then. An open stand-in is for developers only and never ships. The eyes (PP-OCRv5, InternVL3-2B) stay adopted until measurement says an own one is as good; the coding AI is a fine-tune of an open coding model. (3) `sul-ai.exe` keeps llama.cpp as a library inside itself: no web server, no port. A model file is checked before use (GGUF header, licence recorded, hash in the signed model list or approved once by him); files come from a signed list with his approval, or he places them himself. (4) In a game, speed gives way first and accuracy never silently: a planner moves a model to RAM and CPU first, squeezes the answer memory or picks a smaller variant only inside a measured loss limit, tells him, and makes the job wait if the speed floor cannot be met. (5) Four new pack types join the eight in the plan: screen-reading templates, overlay layouts, game profiles and editor presets, and the mark record. Personal-only types are never shared; a shared pack holds only JSON or text and nothing from his captures. (6) At release a signed list says who made each source file, read from the commit message and shown on the Security page; a plain copy is kept in the project. (7) Everything he exports or shares carries an invisible 256-bit mark (never during a game, never on others' footage, not on raw recordings), looked up in his own sealed record; invisible first, built to survive normal re-encoding.
- **Found** (sources named, no links; read 2026-12-20 and -21): llama.cpp options (answer-memory types, flash attention needed for a squeezed V cache, `--no-kv-offload`, `--n-gpu-layers`, the 24-byte GGUF header, version 3); TurboQuant is answer-memory squeezing only and not in llama.cpp's main code; a recall report of 2026-06-10 whose own author calls its test the wrong probe; expert offload for mixture models helps only with a good hit rate; K2-Horizon-7B (Apache-2.0 per its page, which is inconsistent between 7B and 9B and gives other benchmark numbers than the plan); InternVL3-2B (Apache-2.0 in its metadata, MIT in its README); Meta's Video Seal, Pixel Seal and ChunkySeal (MIT per the repository, weights licence to check; Pixel Seal bit accuracy 1.00 at CRF 23, 0.98 at CRF 30, 0.77 at CRF 40, 0.52 at CRF 50; strong crops about 0.58; deliberate attacks not evaluated). Exact binomial tails fix the mark thresholds: 192 of 256 bits (Found) wrongly matches a million records with chance 2.4e-10; 176 (Weak) with 9.4e-4. Not verified: speeds on his PC (the planner's numbers are estimates), any mark method's real invisibility and survival.
- **Claude's calls** (the owner can overrule each; the full list is in note 0036 section 4): no HTTP server; loss counted as the sum of the model's and the answer memory's; his loss limit and speed floor set after measuring; TurboQuant watch-only and expert offload not in version 1; only GGUF version 3 and at most 100,000 tensors and keys; mark records as a fifth personal pack type inside the encrypted backup; the user packet personal only; an unsigned copy of the source-code list in the project; no readiness bar yet, so no release build has a brain; the eyes adopted and the coding AI an own-from-open model; no CPU-thread cap during a game yet.
- **Open**: his readiness bar per feature; real card and CPU speeds and the CPU a game leaves free; his loss limit, the fixed test set per model and the speed floor; licence ledger entries on entry; the mark trial (invisibility, bits kept after a Discord-style re-encode, export speed); the model host and its address; where the source-code snapshot lives; his release key (D-194).
- **Rationale**: the plan named hosting, packs, labels and watermarks but not what a model is allowed to be, what J.A.R.V.I.S. does before its own brain exists, how a model shares a card with a game, what a pack may hold, who wrote which file, or what the mark is; fixing that before code keeps every model building the same thing. Placed in the plan rewrite (D-180) at Stage 4, Ch. 11 sections 2.20 to 2.22 (packs), Ch. 16 sections 16.4.2 and 16.15.14 (model checks and network surfaces), Ch. 19 (own models) and Ch. 06 (clips).

### D-196 — Save data is designed with the owner: copies, finding a save folder, keeping, restoring, moving a save between game versions (2026-12-23)

- **Status**: decided by the owner in three rounds of questions (2026-12-21 and -22, Toronto), after the plan's Ch. 12 section 2.5 (save shadowing), the old spec's item 1.6, the Ludusavi manifest and tool pages, a licence note on PCGamingWiki, Steam's Auto-Cloud documentation, the tModLoader usage FAQ, a Helldivers 2 save-folder page, Microsoft and Epic help pages and GitHub's repository limits were read. Design only: no app code was written. Six task cards (T-031 to T-036) hold pure rules; each was built once in a scratch copy outside the repo (90 tests) and broken on purpose (first round 189 breaks: 163 caught by tests, 25 got through, 1 refused by the compiler; fifteen tests added and one slow spot fixed; second round 188 breaks: 186 caught, 1 refused by the compiler and caught when tried by hand, 1 harmless), then put into the repository checkout once as new crate `sul-save` and removed (format, clippy, tests, xtask checks all passed). The full record is decision note 0037; this entry is the short form.
- **Decision**: (1) SUL copies whole files and never edits inside a save: a game's saves, its settings, mod lists and mod settings, and the screenshots it saves. Each copy has a manifest with a SHA-256 per file, checked before any restore. (2) Finding saves: his own list first, the community save-location list (optional, after a licence check), and learning by watching a game; a learned folder is used only after he confirms it. (3) Copies are made after each game closes, before each launch and before any mod install, build switch, update or AI patch, never during a game, never when nothing changed, and not when the drive lacks the copy's size plus 512 MiB; there is no timer, and each game has its own switch. (4) Copies go to SUL's own folder always, and also to a second drive or folder he picks and to his private encrypted place, a private repository holding only encrypted copies. (5) SUL keeps the newest 10 copies plus the newest of each of the last 14 days and thins the rest in its own copy folders, telling him. (6) A restore first copies the current save, is refused while the game runs, and needs a copy that checks out whole; he restores in SUL after a confirmation, J.A.R.V.I.S. only when he asks by voice after the voice lock, and the coding AI only to undo its own patch that broke a save. (7) A copy from another save version warns and he chooses; moving a save between game versions or builds is a checked copy with a warning, no conversion; not PC to PC, not between stores, not Windows to Linux. (8) Extras: "Undo my last session", a corruption warning, and a read-only peek inside a copy.
- **Found** (sources named, no links; read 2026-12-21): the Ludusavi manifest lists save and config locations per game with conditions and is compiled from PCGamingWiki data and the Steam API (page copy of 2026-11-20 says MIT), but PCGamingWiki's own content is CC BY-NC-SA 3.0 (stored copy of 2026-12-07), so the community list needs the licence ledger first; Steam syncs a game's cloud saves at launch and exit and a player can switch it off per game; Terraria and tModLoader keep separate save folders and modded items are lost when a save goes to vanilla; Helldivers 2 keeps local files under Roaming but whether progression is on the game's servers is not confirmed; Microsoft Store and Game Pass saves have no official way to move to Steam; GitHub blocks a file over 100 MiB and asks that a repository stay under about 1 GB. Not verified: real save sizes and copy speeds on his PC, Helldivers 2 progression, the conflict rule of Steam Cloud, Epic's cloud conflicts.
- **Claude's calls** (the owner can overrule each; the full list is in note 0037 section 4): no editing or conversion inside a save in version 1; a fresh copy of the current save before every restore; Steam Cloud handled by warning, not by flipping Steam's setting; a per-game switch on by default; a pinned copy never thinned; "one a day" by his local day; the throw-away folder list for learning; the private repository declared as a new network surface and never used during a game; the community list optional and separable; the 512 MiB room margin and the corruption warning's starting numbers (files of at least 1 KiB, under half their size); an unknown version never blocks; the coding AI never restores across versions; up to five proposed folders.
- **Open**: his GitHub account and the private repository, where its encryption key lives, how copies over 100 MiB are handled, whether thinning may delete old encrypted files there; the licence check of the community list; Helldivers 2 progression and mod-settings location; whether his drives are ReFS and the real copy speed; where each game keeps its mod settings; how the "made by" label (T-021) is attached to a manifest.
- **Rationale**: the plan had a short save-shadowing section (a snapshot with a four-hour timer, a mismatched save version refused) but not what a copy holds, how a folder is found, what is kept, who may restore, or what happens on another version; the old spec said to investigate per game and promised no universal conversion. Fixing the rules before code keeps every model building the same thing and keeps a bad restore from costing him a save. His answers differ from the plan in two places (no timer; a version mismatch warns instead of refusing) and Stage 4 of the plan rewrite (D-180) changes Ch. 12 section 2.5 to match.

### D-197 — lutcore, a processor-only engine for ternary models, is added to the references and a backlog of ways to use it is written (2026-12-24)

- **Status**: the owner added the project `marcin-titkin/lutcore` to his standing request on 2026-12-24 and asked for it to be added and its possible uses backlogged. Research and backlog only: the project was cloned read-only and its README, measurement ledger, quick-start, benchmark notes, build files, CI file, licence header and GGUF loader limits were read (commit 9407cd185); the SIMD kernel source, the website and the model weights or their licences were not read; nothing was built or run, so every speed is the author's. No question was asked of the owner and no task card was written. The full record is decision note 0038; this entry is the short form.
- **Decision**: (1) The project is listed in `docs/references.md` section 14. (2) Licence class (D-174): GNU AGPL-3.0-or-later, strong copyleft. A trial or scratch build on the owner's own PC is allowed; copying, linking, porting or shipping it in SUL is not, unless the owner records a compatible licence choice or the author grants a commercial licence (the README offers one on request). (3) A backlog of nine ways to use it is in note 0038 section 5, in this order: B-1 keep it listed and watch it; B-2 measure it on his PC through WSL2 as the processor-only yardstick in trial T3 (Ch. 19 section 19.8); B-3 take its ideas, not its code, into SUL's own kernels, written from public research; B-4 quote sustained speed in the model picker and the cost meter; B-5 check in CI that the fast loop compiled to the intended instructions; B-6 hold a model file open while it is checked and loaded and check the file's structure more deeply (a possible addition to T-030); B-7 a bridge to a separately installed lutcore only if B-2 says it matters; B-8 ask the author for a commercial licence; B-9 use its two model families as stand-ins, shrink-or-distil bases or yardsticks once their licences are recorded. Not planned: vendoring, linking, porting or shipping its source, or offering it as a service.
- **Found** (read 2026-12-24; the author's figures, not measured here): it runs only a ternary Nemotron 3.5 Lightning model (about 30 B parameters, 3 B active, 8.81 GiB) and `maple-preview` (20.2 B, 0.87 B active, 5.49 GiB); it is Linux-only code with no Windows build, command line only, for x86-64 with AVX2 and F16C; on one Intel N100 mini PC it reports 15.39 tokens a second sustained against 4.96 for llama.cpp on the same file, and 63.87 against 31.28 for a llama.cpp fork on Maple; its output checks use 64 tokens per domain, which it calls a small sample; 11 commits over two days, two tags, one developer; its loader caps tensors and keys at 100,000, the same figure as T-030.
- **Claude's calls** (the owner can overrule each): AGPL means trial only; nothing is built or carded now, since the first useful step (B-2) needs his PC; the backlog order; the coders never see its source (Claude read only the README and build files, not the kernels); its speeds count as unverified until measured; the author is not contacted before the owner decides.
- **Open**: whether to run B-2, and what Flint 1.1 and Inkling 2 Mini are built on (lutcore runs only two model families); the weights' licences; whether he would record a compatible licence choice or ask the author for a commercial one; whether B-6 goes into T-030; real speeds on his Ryzen with a game running (also D-195's open item) and his memory layout.
- **Rationale**: the plan already has a runtime trial (T3) with a ternary option and a guess that a processor-only profile may leave the card to the game; lutcore is a candidate for exactly that, but its licence class and its two-model, Linux-only scope keep it a yardstick and a source of ideas, not a part of SUL, until a measurement says otherwise.

### D-198 — kimi-k3-in-c, a C engine that runs a 2.8-trillion-parameter model from disk on a small PC, is added to the references and a backlog of eleven ways to use its ideas is written (2026-12-26)

- **Status**: the owner added the project `FareedKhan-dev/kimi-k3-in-c` to his standing request on 2026-12-24, in the same message edit as lutcore (D-197), re-sent unchanged on 2026-12-26, and Claude applied the same instruction: add it and backlog ways it could be used. Research and backlog only: the project was cloned read-only (its last 50 commits) and its README, licence and NOTICE files, security policy, roadmap, changelog head, build and CI files, the Windows I/O shim header and the third-party file headers were read (commit b26ee82, version 2.0.0); the kernel source, the Python tools, the technical report and the weights' licence text were not read. Nothing was built or run (a request to run its weightless test suite in the cloud sandbox was refused by the session's permission check and no other way was tried), so every speed is the author's. No question was asked of the owner and no task card was written. The full record is decision note 0039; this entry is the short form.
- **Decision**: (1) The project is listed in `docs/references.md` section 14. (2) Licence class (D-174): its own code is Apache-2.0, permissive, so a trial is allowed and shipping is allowed later with the notice; four vendored files (a JSON reader, a tokenizer, two Unicode tables) have no traced origin or licence and are never copied; the weights are under the "Kimi K3 usage license" (custom terms; a trade article summarises it, the text was not read). (3) Running Kimi K3 itself is not planned for any SUL job: it needs about 1.7 TB of free disk against his 500 GB drive, and the author's figure of 19.8 s a token at 64 GB means a 100-token answer takes about 33 minutes and a million tokens about 229 days. (4) A backlog of eleven ways to use its ideas is in note 0039 section 6: K-1 keep it listed and watch it; K-2 run its weightless test suite (needs his OK for the cloud sandbox, or his PC); K-3 plan memory from available memory with a 95 percent margin (T-026, picker); K-4 count disk time as a cost (T-025, T-026); K-5 harder model-file checks and hashes (T-030, T-027); K-6 two Windows checks, a write-flush-rename test and a same-token-numbers test; K-7 fast paths must match the plain path bit for bit; K-8 its measuring rules for the trial harness; K-9 rehearse weaker PCs with a memory cap; K-10 a question for the own model's shape; K-11 its C code as the "code it came from" version if SUL ever streams weights.
- **Found** (read 2026-12-25 and checked again 2026-12-26; the author's figures, not measured here): 2.78 trillion parameters, 93 layers, 16 of 896 experts used per token, about 104 billion parameters in use per token; the checkpoint is 1.56 TB, of which 93 percent is experts that sleep for any one token; peak memory 8.24 GB measured; 26.5 s a token at 8 GB, 24.2 at 32 GB, 19.8 at 64 GB and 5.6 at 128 GB and up; the author measured a 33 percent noise floor and marks most figures as single runs; 41 to 61 percent of the time is spent waiting for the disk; the plain, multi-thread and AVX2 paths give identical bits; it has no quality benchmark and no GPU support; builds on Linux, macOS and Windows (MSYS2) with CI on all three; version 2.0.0 released 2026-11-15 with many outside contributors. The model page's stored copy (2026-12-22) names the weights' licence and does not state its terms; a trade article (VentureBeat, 2026-07-27) says it is not a standard open-source licence and limits two kinds of large commercial use (details in note 0039 section 3).
- **Claude's calls** (the owner can overrule each): permissive class with the vendored files excluded; nothing built, run or carded now; Kimi K3 itself not planned for any job; the backlog order (cheap checks and rules for existing cards first, code adoption last); K-3 and K-5 leave T-026, T-030 and T-027 unchanged until he agrees; its speeds count as unverified; the author is not contacted before he decides.
- **Open**: his OK for K-2 in the cloud sandbox or a run on his PC; whether K-3 and K-5 go into T-026, T-030 and T-027; whether K-10 becomes a question when the model-architecture trial is planned; the weights' licence text (only if he ever wants the weights); where the four vendored files come from.
- **Rationale**: D-195 already says a model part may move to RAM for speed and accuracy is never lowered silently; this project is the extreme case, so its value to SUL is in its rules and checks (available-memory margin, disk time as a cost, bit-identical fast paths, noise-first measuring, strict file parsers), not in running its model, which no machine of his can do at a usable speed.

### D-199 — One reference list for all of the owner's projects, kept in the shared handoff repository (2026-12-28)

- **Status**: the owner asked on 2026-12-28 for "one spot for all my projects to get references from that GitHub repo and update it accordingly rather than having multiple copies of that reference file".
- **Decision**: (1) `REFERENCES.md` in the shared repository `AI-Information-Handoff-Repository` is the only list of links and sources. (2) `docs/references.md` here is a short pointer; its former text (commit 719de0a) is now that file, with the same section numbers. (3) The link check (`crates/sul-core/tests/references.rs`) reads the list from a clone beside this repository, and a new test fails if a second copy grows back here.
- **Claude's calls** (the owner can overrule each): CI clones the shared repository on every push; where there is no clone, or the fetch fails, the link check is skipped with a visible note instead of failing; the path `docs/references.md` is kept so older notes still lead somewhere.
- **Open**: if the shared repository is made private, CI needs a read token or the link check no longer runs there.
- **Rationale**: two copies drift apart, and a link found for one project is often useful to another.

### D-200 — Helium (Gemini) joins as planner and light coder; its skills and handoff live in the shared handoff repository (2026-12-29)

- **Status**: the owner's standing message of 2026-12-26 asked that, before Claude is finished with a file, it goes into a handoff he sends to Helium on Gemini, and that Claude gives Helium skills "to update or create or edits based on edits". His answers that day: Helium "plans and codes small, Claude reviews" (Flint 1.1 and Inkling 2 Mini keep the big code cards); the handoff is "one file I upload each time"; skills come as files and as a short block for a Gemini Gem; and the same method serves his other project too. On 2026-12-28 he set one shared place for handoffs and links of all his projects (D-199). Documents and one small Python tool; no launcher code.
- **Decision**: (1) Everything for Helium is in the shared repository `AI-Information-Handoff-Repository`, one copy: `helium/` (guide, Gem text, a project file per project, and `MANIFEST.md`: what changed, what did not, Helium's job) and eight general skills in `.agents/skills/`, the folder Google Antigravity reads. (2) In the Gemini app Helium sees only an uploaded bundle, built by `tools/helium_bundle.py`, and answers with a return packet. (3) For SUL Helium never commits: in the app or in Antigravity it hands back a packet; Claude checks it, runs the checks, applies it and commits with `Agent: Helium (Gemini), applied by Claude`. (4) A manifest row is written for each finished piece of work. (5) Card 13a names Helium.
- **Claude's calls** (the owner can overrule each): one copy instead of a master here and a copy elsewhere (that draft was never pushed); bundle cap 150,000 characters, although his plan allows far more, because a short upload is read better; Helium proposes deletions and never deletes; private project details stay out of this public repository.
- **Open**: Helium's first job (each project file lists three to pick from); whether the skills load in his Antigravity has not been tried.
- **Rationale**: the models share nothing but files, so an exact list of what changed and what did not keeps them consistent, and one copy cannot drift. Full text: decision note 0040.

### D-201 — The repository recheck: nothing was redundant at file level; stale paths and sizes were fixed (2026-12-29)

- **Status**: the owner asked on 2026-12-26 for the repository to be rechecked "and make sure things are proper and built correctly (this includes deleting and merging redundant files and optimizing them respectively without cutting out core details or features)". Checked on 2026-12-26 and again on 2026-12-29 after other sessions' changes.
- **Decision**: (1) Formatting, clippy, all tests outside the Tauri shell, the four xtask gates and the guard tests pass (numbers in note 0041). (2) No file was deleted or merged: the only files with the same content are two empty `.gitkeep` files and one image used by both the Tauri bundle and the UI. (3) `docs/steam-and-updates.md`, named nowhere, is now indexed in card 09 with two other loose notes. (4) Four code paths that still said `sul-core` (two in `docs/steam-and-updates.md`, two in the shared link list) now name `sul-launcher` and `sul-mod`. (5) Stale sizes in card 09 were corrected; files that grow now show rounded sizes.
- **Found**: 24 long lines each appear in two files, all quotations in this append-only log (left); no `todo!`, `unimplemented!`, TODO or FIXME in code; 30 crate names appear in more than one version in the Windows dependency graph, almost all from Tauri's tree; one is ours, `toml` 0.8.
- **Claude's calls** (the owner can overrule each): dated paths in task cards, investigations, notes and journals stay; `toml` stays because the newer line reads config files a little differently.
- **Open**: whether he wants `toml` moved to 1.x; whether he wants quoted pairs in the architecture trimmed (it would change plan text).
- **Rationale**: checking first and changing only what was wrong keeps every detail and feature. Full text: decision note 0041.

### D-202 — Claude programs SUL alone, to the finished app; a build order replaces "nothing is queued"; the 35 waiting cards are built and SUL opens in a real window (2026-12-29)

- **Status**: the owner on 2026-12-29: "For now, I would like you to just solely focus on programming this yourself, but I would like to set this up as a project in Claude itself, so you have more continuity and can work on this for years. Because I would like to use you to see this project to full fruition."
- **Decision**: (1) Claude writes all of SUL's code. Flint 1.1, Inkling 2 Mini and Helium are paused, not removed: their cards, skills and notes stay for the day he wants them (changes the roles in D-186 and D-200). (2) `docs/BUILD-ORDER.md` is the queue: eleven steps from today to an installer. This ends "nothing is queued" and "do nothing unasked" for the steps listed there, and the order of D-180 (finish the plan rewrite first): each chapter is brought up to date when its step is built. (3) `docs/CLAUDE-PROJECT.md` holds the text for the Claude Project. (4) Cards T-001 to T-036 (without T-010, replaced) are built: new crates `sul-clip-fs`, `sul-overlay`, `sul-voice`, `sul-post`, `sul-stats`, `sul-govern`, `sul-pack` and `sul-save`; new modules in `sul-trust` and `sul-clip`; a log rule in `sul-core`. They are rules with tests: nothing in the app calls them yet. (5) Every push starts the app on GitHub's Windows machine: the window must open, the interface must reach the Rust side, and it must close cleanly.
- **Found**: until this day the CI only compiled the app and never started it. The full app also builds and runs in Claude's Linux workspace (`tools/cloud-window.sh`), so its pages can be looked at there. The crash-report cleaner let a Steam key inside a web address through, because plain hex text is kept on purpose; the value of `key=` in an address is now taken out there and in the logs.
- **Claude's calls** (the owner can overrule each): the order of the steps; T-019's error is `sul_core::Error` like the webhook address; the check of T-020 against a second program is left out, so no test-only library is added; `blake2` and `base64` join the libraries, as T-020 planned; a build profile `try` for his PC (near release speed, much shorter build).
- **Open**: his first run on his own PC; the design talk for Helldivers 2 (step 4).
- **Rationale**: one programmer needs one queue and one place that says how things stand. Rules that were tested but kept out of the app only for another model to write are of more use inside it.

### D-203 — The whole reference list is read for SUL; the first improvements are built, the rest is tied to the steps of the build order (2026-12-29)

- **Status**: the owner on 2026-12-29 asked Claude to go through the shared reference list thoroughly for "improvements, expansions, fixes, or optimizations", to add ideas of its own and from online research, to implement them, and then to set up the Claude Project. The full record is decision note 0042; this entry is the short form.
- **Decision**: (1) Built: a game's files are checked up to four at a time on a drive Windows reports as having no moving parts, and one at a time otherwise; play time ends when the program closes, not when a page asks; opening SUL a second time for the same data folder shows the window that is open; SUL rests while minimised; the test runs keep compiled libraries, name every building block by its commit, hold a key that can only read, and report start-up time, memory and file check speed. (2) Each other find that fits is written beside the build step it belongs to (note 0042, section 3) and its current documentation is read again when that step is built. (3) Six questions are his (section 4) and are asked one at a time; nothing waits for them now.
- **Found**: two faults no test had caught: a session could gain hours of play time while SUL showed another page, and two open copies of SUL could save over each other's library. Tauri's own add-on against the second one turns on a networking library in SUL, so a small rule of SUL's own replaces it.
- **Claude's calls** (the owner can overrule each): at most four readers; an unknown drive counts as a hard disk; a portable copy of SUL may run beside the installed one, because its data is its own; the Rust promise stays 1.88, so newer Tauri add-ons wait.
- **Open**: the six choices; the gain on his own PC, where nothing of this was measured.
- **Rationale**: an improvement that belongs to an unbuilt feature is cheapest when that feature is built, and most useful if it is not forgotten until then. What makes the existing program safer or faster is worth doing at once, with a figure before and after.

### D-204 — SUL's first run on the owner's PC: what counts as a game, and when Steam is running (2026-12-29)

- **Status**: step 1 of the build order, done. With the owner's yes, Claude opened SUL on the owner's Windows PC, scanned, and started a Steam game from it. The owner then started one too and said it played perfectly. What the run showed was fixed the same day.
- **Decision**: (1) An installer's entry, or a folder found on a drive, is a game only if there is a program (`.exe`) in it, at most four folders deep. A folder that cannot be opened stays in the list. What Steam or GOG lists is not checked: it is a game even while it is still downloading. (2) A folder that has a `Games` folder of its own and no program beside it belongs to another launcher: SUL looks inside instead of listing it. (3) The shown name loses an ending like `-1234` when a folder or program inside has the same name without it. The id still comes from the whole folder name, so a game that is already listed stays the same game. (4) Steam counts as running only while the program under the number it noted is `steam.exe`. (5) `tools/run-sul.ps1` asks Rust where it builds, and says so while SUL is open instead of failing at the end of the build.
- **Found**: only a PC with real games on it could show these. Folders that uninstallers had left behind were listed as games, and so was another launcher's own folder; some names ended in a number that is not part of them; Steam's note that it is running outlived Steam; and the script looked for the program in a folder this PC does not build in.
- **Claude's calls** (the owner can overrule each): four folders deep, because Unreal games need it; a stray entry is better than a missing game; a game that is gone stays in the library as "Not found on the last scan".
- **Open**: the window has no button yet to take a game out of the list. One PC is not proof for others, so the scan and the Steam start stay "Experimental".
- **Rationale**: a list that shows things that are not games teaches the user not to trust it. The rules look at what is on the drive, not at a list of names, so they also hold for launchers nobody thought of.

### D-205 — Deep research for SUL: it opens a second sooner, builds copy several files at a time, and 25 new features wait in order (2026-12-29)

- **Status**: the owner on 2026-12-29 asked Claude to go through all the references and research "optimizations and performance improvements along with features and functionalities that we haven't thought of before or want to implement". The full record is decision note 0043; this entry is the short form.
- **Decision**: (1) Built: the opening picture lasts 0.8 seconds instead of 1.8 and the games load behind it; the window has the picture's colour from its first moment; the look at every game folder that a start needs runs beside the window, so a drive that is asleep no longer holds it up; a build is copied up to four files at a time when both drives are solid. A workflow started by hand (`Speed`) measures where the start goes, what the window costs and how fast copies are. (2) 25 features nobody had planned are ranked in note 0043, section 3, each with its step of the build order and what to check first. The first two are the warm-up (the next game is read into Windows' own file memory while the PC is idle) and a card that appears when Steam has updated a game. (3) The plan is corrected: "standby memory cleaning" and "SysMain suppression" are not offered as gains, because that memory is Windows' store of game files; step 9 listens with a model made for live speech instead of Whisper; step 10 may use a mixture-of-experts model with its parts in normal memory (D-031 is reopened), while the brain rule of D-195 stays.
- **Found**: on GitHub's Windows machine SUL's own code is about 1% of the start and the page engine nearly all of the rest; an open window holds 336 MB, a minimised one 265 MB, a closed page 38 MB. The usual web advice for long lists made SUL's list slower, and putting mod files in place several at a time was slower too: both are left out. All 637 building blocks were checked against the public list of known holes: nothing open in the program itself that matters.
- **Claude's calls** (the owner can overrule each): 0.8 seconds for the picture; at most four files at a time, and one when a drive turns or is unknown; Strata is a yardstick only, because it is an unsigned program that answers on a local port; the warm-up is built first unless he picks another.
- **Open**: his choices G, H and I (note 0043, section 5) and the six of note 0042; every gain on his own PC.
- **Rationale**: SUL is judged in its first second and while a game runs, so those were measured before anything was changed. An idea counts here only with evidence from somewhere, and it says what still has to be proven.

### D-206 — Warm-up: SUL reads a game into free memory before it is played (2026-12-29)

- **Status**: the owner picked it on 2026-12-29 as the first of the 25 new features (note 0043, choice G). Built and tested the same day. Experimental until it has been tried with real games on the owner's PC.
- **Decision**: (1) A game that is not on a solid drive has a "Warm up" button beside Play. SUL then reads the game's files into memory that no program uses, and Windows keeps them there until programs need the room. (2) A quarter of all memory always stays free. Small files are read first, then the big ones that still fit. (3) The reading goes behind every other program's and changes nothing. It ends when the owner presses Stop or Play, or when Steam starts a game. (4) The card shows how far it is. At the end it says how much is in memory, what did not fit, and how fast the files came the first time and how fast they come now: proof on the owner's own PC, every time.
- **Found**: on GitHub's Windows machine 273 files of 0.89 GB, read in a mixed order the way a loading game does, took 28.5 s from the drive and 0.3 s after a warm-up. That drive has a memory of its own and is quicker the second time too, so the warm-up itself took only 1.3 s there; a real hard disk needs minutes for a large game.
- **Claude's calls** (the owner can overrule each): the owner starts it, because SUL does not know yet which game comes next and a hard disk that works by itself can be heard (idea 14, "Ready at eight", can do that later); there is no button for solid drives, where a published test found no gain; files are opened plainly, never with the "sequential" hint, because Windows forgets those pages first; Steam's note of the running game (`RunningAppID`) counts only while Steam itself runs.
- **Open**: the gain for each real game. A game that is started outside Steam and outside SUL is not noticed; the reading then only gives way to it.
- **Rationale**: a hard disk loses most of its time going from one small file to the next. Memory that no program uses costs nothing, and Windows gives it back the moment a program asks.

### D-207 — Folders of the owner's own: SUL searches them, the library has a button for each kind of games, and games marked 18+ stay hidden until asked for (2026-12-29)

- **Status**: the owner asked on 2026-12-29 for games in folders that no launcher made, and for filters by type of game. Built, tested and tried in SUL's window the same day. Experimental.
- **Decision**: (1) The library has a form, "Is a game missing? Add the folder it is in": the path, the kind of games in the owner's words, and a box for adults (18+). SUL remembers the folder and searches it at every scan, up to six folders deep. The folder that holds the program is the game. A folder that only sorts games into groups is not a game, and neither is one with nothing but an installer. (2) A game's name is its folder's name without version, system and maker: "SomeGame-1.0-pc" is shown as "Some Game". (3) Above the games stands one button for each kind: Steam and the other places, then the owner's own kinds. The Mods page has the same buttons. (4) Games marked 18+ are left out of "All games", of the search and of every message until the button of their kind is pressed. That choice is not remembered, so SUL never opens with them. (5) Later steps keep to this: such a game is never named outside SUL, not on Discord, in a shared clip or in the yearly recap.
- **Found**: the search of the drives takes every folder inside a "Games" folder for one game, so a group of games was listed as a single one. Inside a folder the owner added, only the closer search decides. A game that a store or an installer registered stays that game and only takes on the kind.
- **Claude's calls** (the owner can overrule each): hidden until pressed, instead of shown with a mark; the path is typed or pasted ("Copy as path" in Windows), because a window for choosing folders needs a new permission, which is the owner's decision; folders on other computers are refused, because Windows signs in to whatever computer such a path names; taking a folder out of SUL also forgets its games and their Compatibility ticks, and touches nothing on the drive.
- **Open**: SUL cannot start these games yet, because Play works for Steam games only. A game whose folder gets a new name with an update is listed as a new game. There is no button yet to take a single game out of the list.
- **Rationale**: a launcher that cannot be told where the games are is of little use for games without a store. And others can see a library too, on a stream, in a picture or from the next chair, so what is meant for adults appears only when it is asked for.

### D-208 — Warm-up list: one button warms up the games the owner ticked, and it never starts by itself (2026-12-29)

- **Status**: the owner on 2026-12-29, about the warm-up of D-206: not automatic, but with "a preset option to warm up a group of games". Built, tested and tried in the window the same day. Experimental, like the warm-up itself.
- **Decision**: (1) The library has a warm-up list. The owner ticks games once; then one button reads them all into free memory. Nothing starts without that press, so idea 14 of note 0043 ("Ready at eight") loses its warm-up by the clock. (2) The small files of every game are read first. Then each game gets the same share of the room, and what a small game does not need goes to the others. (3) SUL says for each game how much is in memory and what did not fit. (4) The ticks are kept as one of the owner's categories, so no new file stores them. A game marked 18+ is in the list only while the button of its kind is pressed.
- **Claude's calls** (the owner can overrule each): one list, not several; the same share for every game, because SUL does not know which one is played first.
- **Open**: the gain with real games on the owner's PC.
- **Rationale**: a hard disk is slowest at small files, so those of every game come first.

### D-209 — Tauri 2.12 and Rust 1.90: the window has its colour from the first moment, and no page can use the camera, the microphone or the location (2026-12-29)

- **Status**: Claude's technical choice for the white picture that showed at some starts (found with D-205). Built; the Windows CI is green. The gain itself is not proven yet.
- **Decision**: (1) Tauri 2.12.7. Its window library knows the colour before it shows the window; the older one showed the window first. The oldest Rust that SUL builds with is now 1.90 (was 1.88). (2) SUL refuses every question a page can put to the PC (camera, microphone, location, clipboard, screen and the rest) without showing it, because no page of SUL needs them. The voice (step 9) will listen in SUL's own program, not in a page. (3) `.github/scripts/first-frames.ps1` starts SUL ten times and looks at the window about 30 times in its first second.
- **Found**: GitHub's Windows machine shows no white in ten starts, with the old version and with the new one, so it cannot tell them apart. On the owner's PC white showed in 4 of 10 starts with the old version.
- **Open**: ten starts filmed on the owner's PC.
- **Rationale**: the first moment is what a person sees of SUL's quality. And a page that can ask for nothing cannot be tricked into asking.

### D-210 — The owner's hours: read from Steam's own files, written down day by day, shown on a page and on every game (2026-12-29)

- **Status**: the first part of step 2, as designed in D-193 (note 0034). Built, tested and looked at in the window with a made-up Steam folder. Experimental until it has read the owner's real files.
- **Decision**: (1) SUL only reads two of Steam's files on this PC, `localconfig.vdf` and `loginusers.vdf`. No key, no web, nothing is sent. (2) It takes the account that Steam marks as the last one used; without a mark the newest sign-in, then the one Steam says is active, then the only one there is. If none fits, SUL says so and guesses nothing. (3) Steam keeps only totals. So SUL writes them down on every day that it runs (`play-time.json`, beside the library) and can tell the months apart from then on. Months before are "not known", never zero hours. (4) The page General Playtime Tracker shows the time in all, in two weeks and this month, a column for each of the last twelve months, and all games in a list that can be sorted. Each game's card and its details show its own hours. (5) Games marked 18+ are counted nowhere; the page only says how many are left out. (6) A button empties what SUL wrote down, after a second yes.
- **Found**: Steam writes its file about every quarter of an hour, so a game that was just closed can lag behind. Reading a made-up file of 4.6 MB with 2,000 games takes 16 ms.
- **Claude's calls** (the owner can overrule each): times are rounded down; SUL looks again when its window comes to the front and the numbers are older than half an hour; "delete" empties SUL's file instead of removing it, because only the quarantine may delete files.
- **Open**: names of games that are not installed, covers, achievements, the yearly recap, games that are not from Steam, the overlay panel, J.A.R.V.I.S.'s answers.
- **Rationale**: what Steam already counted is on the PC and costs nothing to read. What it does not keep, the months, is lost for every day that SUL does not write down, so this part comes first.

### D-211 — The hours name every game Steam knows, and keep programs apart from games (2026-12-29)

- **Status**: the second part of step 2. Built, tested, looked at in the window, and read once from the owner's real Steam files: nearly every game got its name, and no warning came up. Experimental.
- **Decision**: (1) Steam keeps the name and the kind of every game on the PC, since the end of 2026 in 256 files (`appcache/appinfo`). SUL looks each played game up there once and writes the answer down beside the hours. (2) The time of a program or a tool from Steam, such as one for the wallpaper, is not in the totals and the months. The page names it in a line of its own. (3) A game that Steam marks for adults only is left out like one that the owner marked 18+ (D-207, D-210).
- **Claude's calls** (the owner can overrule each): the name in SUL's library counts before Steam's; a file that is laid out in another way gives no names, never wrong ones.
- **Open**: Valve does not describe these files, so a new version of Steam can end the names until SUL learns the new layout. The hours themselves do not depend on them.
- **Rationale**: a page of hours with numbers in place of names tells nobody anything, and a wallpaper that ran all day is not play time.

### D-212 — Pictures on the games' cards, from Steam's own folder on the PC, and the fast channel between SUL's two halves (2026-12-29)

- **Status**: the third part of step 2. Built, tested and looked at in the window with a made-up Steam folder. Experimental until it has shown the owner's real pictures.
- **Decision**: (1) A card shows the picture that the owner chose for the game in SUL; else the one chosen for it in Steam; else the upright one that Steam keeps, or the wide one. Without any it shows the first letter of the name. (2) SUL copies none and downloads none. It reads a picture when its card comes near the window, once, four at a time, and hands on only a whole JPEG, PNG or WebP file of 20 MB at most, told by its first bytes. (3) The page asks for the picture of a game and never names a file. So the image that the owner could already choose (note 0008) is now shown, without the asset protocol, a new permission which that note left to the owner.
- **Found**: SUL's own safety rule for the page (`connect-src`) never allowed Tauri's channel to the Rust side. Tauri then quietly sent every question and answer as text; a picture arrived as a list of numbers. The rule now names that channel and nothing else, so the page still cannot reach the internet. In the cloud window a picture now takes a third of the time (1.7 ms, was 4.7 ms); the small answers take as long as before.
- **Claude's calls** (the owner can overrule each): the picture stands left on the card, small, so that the buttons and the hours keep their place; a wide picture is cut to its middle.
- **Open**: covers on the page with the hours; the speed of the channel on Windows; an installed game that Steam marks for adults only is still in the library like any other, now with its picture.
- **Rationale**: people know their games by the picture before they read the name, and Steam already has the pictures on the PC.

### D-213 — The white picture at the start is not gone with Tauri 2.12 (corrects D-209) (2026-12-29)

- **Status**: ten starts were filmed on the owner's PC with the new version. White still shows for a moment before SUL's own colour, at every start.
- **Decision**: the title of D-209 promises too much: the window does not have its colour from the first moment there. The new Tauri version stays, for its other repairs. The cause is looked for on that PC, the only machine that shows it.
- **Found**: `.github/scripts/first-frames.ps1` looks at the screen, so another window in front of SUL makes it report "no white". It must say "could not be told" for such a start. GitHub's "no white in ten starts" may have the same reason and proves nothing until then.

### D-214 — No white picture at the start any more: the window is seen only once it has its colour (closes D-213) (2026-12-29)

- **Status**: Claude's repair. Built, tested, and filmed on the owner's PC, the only machine that showed the white: with the repair no start shows it any more; without it, every start did.
- **Found**: Windows shows a new window first and lets the program paint it afterwards. In between it hands the window the keyboard, and the first time that takes about a hundredth of a second. For so long the window is white. The window library does all of this in one go, before SUL gets a word in, so no setting of Tauri prevents it. Opening the window without the keyboard made the white rarer, not gone.
- **Decision**: (1) SUL asks the part of Windows that puts the screen together to leave its window out from the moment it is made until the page gets its own window inside it (`src-tauri/src/unseen.rs`). By then the window is painted, so SUL's colour comes no later than before. If something goes wrong, the window is shown as soon as Tauri says that it exists. No new building block, no new permission. (2) `first-frames.ps1` says "cannot tell" for a start in which another window covered SUL, and can open SUL on another screen (`-Screen`). (3) `open-window.ps1`, which runs on GitHub's Windows machine after every change, fails if the window is there but left out.
- **Rationale**: the first moment is what a person sees of SUL's quality (D-209).

### D-215 — Achievements from Steam's own files, and SUL keeps what Steam throws away (2026-12-29)

- **Status**: the fourth part of step 2. Built, tested and looked at in the window with a made-up Steam folder. How the files are laid out was looked up in the owner's own; the finished code has not read those yet. Experimental.
- **Decision**: (1) For a game that was played on this PC, Steam keeps two files: which achievements there are, and which of them are unlocked since when. SUL reads both and writes neither. (2) A game's card says "12 of 40 achievements" once there is one. Its details show the newest ones, those still to get, and how far those are when the game counts something for them ("8 of 10"). The list with the hours can begin with the games that are nearest to all. (3) Steam throws old files away. So SUL writes down what it found, in a file of its own beside the library, and that stays known. It reads the files of a game again only when Steam changed them. "Delete what SUL counted" empties this file too.
- **As on Steam**: what is sold apart from a game counts apart from it; a hidden one is only counted until it is unlocked; one that its makers took back counts only for those who have it.
- **Claude's calls** (the owner can overrule each): a file that is laid out in another way gives nothing, never something wrong; the hours are shown first and never wait for the achievements; five of each kind are shown until "Show all" is pressed.
- **Open**: how far one is when the game counts in parts, such as kilometres, is not shown, because how Steam writes such numbers is not proven. A game whose files are gone, or that was never played on this PC, shows nothing until Steam's web service is used, for which the owner wants to register the key (D-193).
- **Rationale**: the owner asked for achievements (D-193). On this way they need no key, no account and no internet, and nobody else learns of them.

### D-216 — Play for the games that no store starts (2026-12-29)

- **Status**: an extra beside step 2. Built, tested, and tried in SUL's window on the owner's PC with small made-up games that show nothing and make no sound. No real game has been started with it yet. Experimental.
- **Decision**: (1) A game that is not from Steam starts as it does with a double-click: the Windows shell opens its program, in the program's own folder and without arguments. So Windows asks what it always asks: about a program from the internet, and about one that wants the rights of an administrator. SUL neither hides nor answers these questions. (2) SUL picks the program by its name and place: the one that is called like the game, or else the only one that does more than help it (as a setup or a crash reporter does), in the first folders that have any. If that leaves a doubt, SUL asks the owner once and remembers the answer. "Choose another program" in the game's details asks again. (3) The button says "Running" until the game has ended, also when the program that was started only opens the real one. A warm-up gives way meanwhile.
- **Limits**: only an `.exe` file inside the game's own folder, also where a link leads out of it. A test lists the only three files of SUL that may start another program. SUL never stops a game, and a game goes on when SUL is closed.
- **Found**: a program can tell the shell to keep its questions to itself. Windows then runs an unknown program from the internet without asking; Firefox had to repair exactly that in 2018 (CVE-2018-5174). SUL does not do it. And Windows names a running program the way it was started, so SUL compares where the files really are, not how their paths are written.
- **Claude's calls** (the owner can overrule each): in doubt SUL asks and never guesses; an answer is only remembered if that program started; what SUL picks by itself is picked anew at each start, because an update may bring another program.
- **Open**: no hours for these games yet. A game that was started before SUL was opened again is not shown as running. A part of the game that lies outside its folder is not noticed.
- **Rationale**: SUL lists the games in the owner's folders (D-207); a library should start what it lists.

### D-217 — The year in games, and pictures on the page with the hours (2026-12-29)

- **Status**: the last part of step 2 that needs nothing from the owner. Built, tested and looked at in the window with a made-up Steam folder. Experimental.
- **Decision**: (1) The page with the hours has a part "Your year". It opens with the newest year in which something was played or unlocked; earlier ones can be chosen. (2) Steam knows the day of every achievement, also from long before SUL counted. So past years have a recap too: how many achievements, month by month, the best day, the games, and which of them were finished to 100%. (3) Hours are shown only as far as SUL counted them. For a year that SUL counted from its first day they are "Played"; for the year in which it began they are "Played since" that day; for an earlier year there is a sentence instead of a number. (4) The games stand in order of hours only when SUL counted the whole year, and otherwise in order of achievements, because the hours of a few days would put them in a wrong order. (5) Pictures stand beside the games on this page, also beside those that are not installed: Steam keeps them. The page asks by Steam's number and still never names a file.
- **Nothing that the page leaves out is in it**: no programs, and no game marked 18+ (D-207). The recap is made from the games the page shows, so a name that is hidden there cannot come back here.
- **Claude's calls** (the owner can overrule each): a best day is named only when it had more than one achievement; five games until "Show all" is pressed; a game is finished when none of its own achievements is left and Steam knows the day of each (what is sold apart does not count, as on Steam).
- **Found**: SUL reads the achievements of a game again only when Steam changed its files (D-215), so what a newer SUL can read more would never arrive. The file now says which form it was written in, and an older one is read anew.
- **Open**: the recap as a picture for Discord, asked each time (note 0034), comes with the clips, step 5. Games that are not from Steam join when SUL counts them itself.
- **Rationale**: the owner asked for a yearly recap (D-193). It is worked out on the PC, from what is there already.

### D-218 — SUL's numbers are the ones that Steam and Windows show (2026-12-29)

- **Status**: corrects "As on Steam" in D-215 and the word "finished" in D-217. Built and tested. The totals were compared on the owner's PC with those in Steam's own page files: nearly all were the same, and the others are why this was changed.
- **Decision**: (1) The total of a game holds every achievement, as in the Steam client: also those of something that is sold apart, whether the owner has it or not, and those that nobody can get any more. (2) The details keep them apart: every set has its own count, and a line says how many are gone. (3) A game is finished to 100% when none of all these is left. (4) A size is written as Windows and Steam write it, 1 KB as 1024 bytes, by one function for the whole page. SUL said 500 GB where the File Explorer says 466.
- **What was wrong**: Valve's guide describes another way to count: what is sold apart counts only for those who have it, and what was taken back only for those who got it in time. SUL followed the guide, but since October 2026 that way is only in the beta of the Steam client. The normal one, which the owner has, counts everything in one list.
- **When Valve's new way reaches the normal client**: count in the new way in `AchievementSet::total` and in `Tally`, and raise `FORM`, so that the files are read anew. No file was found that says for sure who has what is sold apart; one unlocked achievement of it is a sure sign.
- **Rationale**: two numbers for the same thing make the owner doubt both.

### D-219 — The games come first in the library, and an opened game takes the whole width (2026-12-29)

- **Status**: built, tested, and looked at on the owner's PC with the real library. The owner has the last word: a picture of before and after is shown, and the old page is one commit away.
- **Problem**: seven boxes stood above the games. In a window of the usual size the first game began below the lower edge, so an opened library showed no game at all. Panels that were loaded late pushed the buttons away under the mouse. The details of a game were squeezed into its narrow card.
- **Decision**: (1) One box is above the games: the title, a few buttons, one line that says what the search found, and the kinds and categories. (2) What needs room and is used seldom, the warm-up list and the folders, opens from a button of that box (`Drawer`) and is closed at first. The button that warms the ticked games up is always there. (3) Nothing is cut: the welcome, the builds, the adapters and the capability list stand below the games. (4) An opened game has a panel as wide as the page below its row. No other card moves, the opened one comes to the top of the window, and the buttons keep their words, so the card keeps its size. (5) In the details comes first what a player looks for: whether it runs, the hours, the achievements. Then categories, picture and builds side by side. (6) In a large window the games use the whole width.
- **How it is placed**: the `article` of a game takes no room of its own (`display: contents`). Its card and its panel are cells of the same grid, and the panel is a whole row. `grid-auto-flow: dense` lets the cards behind it fill up the row before. Reading order and Tab key still go from a card into its panel.
- **Measured** (made-up games, page engine of the PC): the first game begins at 262 px and began at 947; whole games in view: 4 at 1280 × 800, 12 at 1920 × 1080, 18 at 2560 × 1440. No card beside or above an opened one moved, at three sizes and five places.
- **For new small panels**: a `Drawer` in the box, behind the warm-up list, not a card above the games.
- **Rationale**: a library is opened to find a game. Everything else can wait one press or one turn of the wheel.

### D-220 — SUL says which games are worth the fast drive, and Steam moves them (2026-12-29)

- **Status**: built and tested (note 0043, idea 2). Looked at in the cloud window with a pretended hard disk, because no machine there has one. Only the owner's PC can show the advice for real drives, and whether the address opens the right window of Steam.
- **Decision**: (1) The library has a button "Faster drive" when there is something to say, and no button when there is nothing. (2) It names games that lie on a hard disk, were played in the last 30 days, take at least 1 GB, and all fit on the fast drive together while 50 GB stay free there: at most five, first the one that was played most in the last two weeks. (3) If a game that is played does not fit, SUL names what was not played for 90 days on the fast drive and would make room for it. (4) SUL moves nothing. The files are Steam's, so a button opens the game's properties in Steam, and three short steps say where to press.
- **What it is made of**: the library, the hours, Steam's own list of its libraries with the size of each game, and what Windows says about a drive. No folder of a game is read, so no sleeping hard disk has to start turning for the advice.
- **When SUL is not sure, it is silent**: a drive that Windows does not call solid or turning gives no advice, and neither does one whose free space is not known. A game that the last scan and Steam's list put in different places is left out. Games marked 18+ are never named.
- **Claude's numbers** (the owner can overrule each): 30 days, 90 days, 1 GB, 50 GB, five games.
- **Rationale**: published times for the same game are up to ten times longer from a hard disk (note 0043). Moving the few games that are played now gets nearly all of that, with room for only a few of them.

### D-221 — A game that got a new version since it was last played says so (2026-12-29)

- **Status**: built and tested (note 0043, idea 3), and looked at with made-up games. Where Steam keeps the numbers was compared with the real files on the owner's PC, reading only.
- **Decision**: (1) A card has the tag "New version" with the day, for 30 days, when a version came out after the game was last played. (2) The details say when it came out, when the game was last played, and whether the version is on the PC or Steam still has to load it, and how much. (3) They say what can happen: the first start can take longer, because some games get their graphics ready anew; and if the game does not start, take mods out first, then let Steam check the files. (4) Two buttons ask Steam to show its news about the game and the game's properties.
- **Where it comes from**: Steam's lists of games (D-211) hold the number of the newest version and its day. They are on Steam's own drive, so no hard disk has to start turning for the cards. Steam's note beside a game holds the number of the version that is installed; it is read when the details are opened.
- **Which day**: Steam keeps two. `timebuildupdated` is when the version was made, `timeupdated` when everybody got it: the same version stands in a test branch at once and in the public one days later, with the same first time and another second one. SUL takes the second. Nothing on the owner's PC speaks against it.
- **Here or not** is told by comparing the two numbers. Steam's mark "fully installed" stays when an update fails, and its numbers of bytes are those of the last download until the mark "update required" is set.
- **Limits**: SUL knows only the version that everybody gets. For a game that is set to a test version it does not say whether the newest one is here. Valve does not describe these files and promises nothing about the `steam://` addresses; without an answer SUL leaves the sentence out.
- **Rationale**: after an update a slow first start is normal, and left-over mods are the usual cause of trouble. Whoever does not know about the update looks for the fault elsewhere.

### D-222 — SUL says why a game crashed, from what Windows wrote down (2026-12-29)

- **Status**: built and tested (note 0043, idea 10), and looked at in the cloud window with made-up crashes. On GitHub's Windows machine the workflow Speed lets a made-up game crash for real and checks what SUL says about it. The order of the values in Windows' notes was compared with real ones, reading only.
- **Decision**: (1) The card of a game asks "Crashed today: why?", for 30 days, unless the game was played on a later day. Pressing it opens the answer in the details. (2) The answer is a sentence: which program, when, how long after its start, and in whose part it happened: the game, a mod, the graphics driver, a program that draws over games, another program; or that no memory was left, or that a drive could not be read. When Windows cannot say it, SUL says that. (3) Then how often that happened before, whether at the same place, and a few things to try, one at a time. (4) Below stands what Windows wrote down, and a button copies the newest crash in Windows' own words, to search the web with. It names files, never folders.
- **Where it comes from**: Windows' own log of programs, events 1000 (crashed) and 1002 (did not answer) of the last 90 days. Nobody needs to be an administrator for it. SUL asks when the library opens and whenever its window comes to the front. Nothing is written, and nothing is sent.
- **How the reason is found**: one crash can write many notes, so only the first of each started program counts. Some numbers speak for themselves (no memory, a file that could not be read, DirectX lost the graphics card). After that it is the file in which it happened, by its name and its folder. Windows' own files are where a mistake is noticed, not where it was made, as Microsoft writes itself, so SUL does not blame them.
- **When the PC itself can be the reason**: at least four crashes with the errors that a damaged memory gives, each in a file and each at another place. Then the first things to try are to take back overclocking and to test the memory.
- **Limits**: the place is a clue, no proof. A game that catches its crashes itself may leave Windows nothing to write down, and the notes that Unreal and Unity keep are not read yet.
- **Own code** (D-168): about a hundred lines that ask Windows directly. FrameFault, which gave the idea, is a program and not a library. Nothing of it was copied.
- **Rationale**: after a crash the owner only knows that the game is gone. What Windows knows about it stands in the Event Viewer, behind numbers.

### D-223 — SUL counts the hours of the games that Steam does not count (2026-12-29)

- **Status**: closes what D-210, D-216 and D-217 left open. Built, tested, and tried in SUL's real window, unseen, with made-up games. Experimental until it has counted an evening of the owner's.
- **Decision**: (1) While SUL is open, it counts how long each game that is not from Steam is played. The hours stand on the game's card, in its details, and on the page with the hours, there also in the months and in the year. (2) It counts a game that was started without SUL as well, from its start on, also when SUL is opened only later. The card of such a game says "Running", and Play does not start it a second time. (3) While the PC sleeps, the clock of these hours stands still. (4) A game marked 18+ still counts nowhere on the page with the hours (D-207). Its own card, which shows only when its kind is chosen, now says how long it was played. That goes for games from Steam as well. (5) What SUL counted itself stands in no other file, so the question before the deletion says that these hours are gone for good.
- **How**: every 15 seconds SUL asks Windows which programs show a window, and compares where they lie with the folders of the games. It asks for the file and the start of these programs, as the Task Manager does, and neither reads nor changes anything in them. Programs that only help a game, such as its setup, do not count. A look takes about 2 ms and never waits for a drive that sleeps.
- **What counts**: a game that SUL started, until its last program has ended; a game that was started elsewhere, as long as it shows a window, also a minimised one. A game that has shown a window and shows none any more was only left behind, so that time does not count. Another program from the folder of a game, such as its editor, counts as time with the game. But the card does not say "Running" then, and Play starts the game.
- **When it is written down**: when a game ends, at the latest every five minutes, when the page asks for the hours, and when SUL is closed. A time that goes over midnight is split between the days.
- **Limits**: while SUL is closed nothing is counted, except for a game that still runs when SUL is opened. When SUL itself crashes, up to five minutes are lost. A game that shows no window is noticed only if SUL started it. If an entry of the library is really the folder of another launcher, its time counts like that of a game.
- **Claude's calls** (the owner can overrule each): a game that waits in the background counts, as on Steam. The page asks for the hours anew when it comes to the front and a minute has passed; before, it was half an hour.
- **Found**: Windows names a running program the way it was started, so SUL compares where the files really are. To find that out can wake a drive, so SUL does it once for each folder, in the background, and no page waits for it.
- **Own code** (D-168): the questions to Windows are about a hundred lines, and the rules hold no Windows at all, so they are tested without one. No new library.
- **Rationale**: the owner asked for the hours of the games (D-193), and Steam counts only its own.

### D-224 — The details of a game from Steam say what its store page says (2026-12-30)

- **Status**: the owner asked for it on 2026-12-30: what a game is compatible with and what it can do, as on its page on Steam or Xbox, such as co-op and the number of players. Built, tested, and looked at in the cloud window with made-up games. Where Steam keeps these things was compared with real files, reading only. Experimental.
- **Decision**: (1) The details have a part "About this game": the sentences its makers wrote, Steam's tags, and rows for the ways to play, controllers, what it works with (Windows, HDR screens, virtual reality, the Steam Deck and so on), what else it has, accessibility, languages, who made it, when it came out, and what players and critics think of it. (2) What Steam does not say is left out, because that is not the same as "no". (3) Steam has no field for the number of players. When the game's own description names one, SUL quotes it and says whose words these are. (4) Everything is read from Steam's files on the PC: no internet, no key, and nothing is written.
- **Where it comes from**: Steam's lists of games (D-211) hold nearly all of it, mostly as numbers: 38, for example, is co-op over the internet. What they mean is in open lists on GitHub (`LINKS.md`); a number that SUL does not know is not shown. The names of the tags are in a file of the Steam client, in the client's language. The description is in the folder of the account, and only for games whose page was opened in the Steam library; where it is missing, SUL says that opening it once brings it.
- **For the owner's own tags**: the command `steam_tags` answers with Steam's tags for each game in the library, the best one first.
- **Limits**: only games from Steam have this part. A quote is what the makers wrote, and "up to 4 players" can mean a team or everybody. Valve does not describe these files: if they change, rows go missing until SUL learns the new layout, and nothing else stops working.
- **Where a sure number of players could come from**: PCGamingWiki has it, but its data needs a login since the summer of 2026. IGDB has it and needs an account with a key. Wikidata is open to all and has it for very few games. SUL asks none of them; the internet and an account are the owner's decision.
- **Claude's calls** (the owner can overrule each): all of a game's tags are shown; at most three quotes; "Steam names none" stands beside the controller when Steam lists what the game can do and no controller is among it, because that is a real answer there.
- **Own code** (D-168): the reader of D-211 goes through the lists and the reader of Steam's text files through the names; new are about 200 lines that pick out the values, and the words for the numbers.
- **Rationale**: whether a game can be played with a friend, with a controller or without the internet decides what is played tonight. The answer was on the PC already.

### D-225 — A kind says where a game comes from, a category what kind of game it is, and the favorites have a button at the top (2026-12-30)

- **Status**: the owner asked for it on 2026-12-30: buttons for where a game comes from, categories such as puzzle and co-op, the favorites at the top beside the title, and colors that tell a kind from a category and both from what is pressed. Built, tested, and looked at in SUL's real window, unseen. Experimental. It changes parts of D-207 and D-219.
- **Decision**: (1) Every game has one kind, the place it comes from: a folder of the owner's, Steam, GOG and so on. All games marked for adults (D-207) are one kind, wherever they come from. It is called NSFW now and no longer "18+", and stays hidden until its button is pressed. (2) A category says what kind of game it is. The owner gives it to a game or to a whole folder, and Steam's tags (D-224) are categories too. Several can be pressed, and a game must be in all of them. (3) The favorites are a category with a star on every card and a button beside the title. (4) In its details a game is put in a category with one press; "Edit categories" puts many games in one at once. (5) A kind is filled green, a category is not filled, and what is pressed has the color of the buttons. That holds in every color theme, and a test checks that green and that color can be told apart.
- **The head of the library** has two rows: what is needed to play (favorites, warm-up, faster drive), then what finds games (folders, scan). The kinds and the categories follow.
- **How it behaves**: the row names the eight categories with the most games, the owner's own first, and a button opens all of them by name. The number on a button says how many games are left when it is pressed as well; one that would leave none cannot be pressed. A game whose category was changed stays on the page until the next press, so that nothing vanishes under the mouse. The search finds categories as well.
- **Hidden stays hidden**: a category that only NSFW games are in is named nowhere before their button is pressed, not even as a suggestion while typing.
- **Nothing new is stored**: the owner's categories and the favorites are in `catalogue.json`, as before. What Steam or a folder says is read anew each time and cannot be taken off in SUL. Nothing is written to Steam.
- **Claude's calls** (the owner can overrule each): the 21 categories that every game is offered, spelled as on Steam, so that Steam's and the owner's are one; what the owner says of a folder is a category and no longer a kind; at most five of the owner's categories stand on a card, and Steam's first ones only up to three in all; a game can have 50 (before: 20).
- **Repaired**: when SUL refused a category or a picture, the page showed "invalid argument:" and what was typed. Now it shows only the sentence that says what is wrong.
- **Open, and next**: the games of other launchers have the kind "Found on a drive" or "Installed program", not yet the name of their launcher; and the mark NSFW is for a whole folder, not yet for a single game.
- **Rationale**: where a game comes from and what one feels like playing are two questions. One row of buttons for both answered neither.

### D-226 — NSFW can be said of a single game, and what Steam marks for adults counts as well (2026-12-30)

- **Status**: closes what D-225 left open. Built, tested, and tried in SUL's real window, unseen, with a copy of the owner's library. Experimental. It extends D-207.
- **Decision**: (1) A game is NSFW when its folder is marked, when Steam marks it for adults, or when the owner says so of the game itself. What the owner says of a game counts more than its folder and Steam, in both directions. (2) The box for it is in the details of every game, and "Edit categories" has a button NSFW that gives the mark to many games at once. (3) "NSFW" typed as a category is this mark and never a category, also when it is typed as the category of a folder. (4) A game that was just marked stays on the page until the next press, like one whose category was changed. After that nothing on the page names it before the button NSFW is pressed. (5) The hours follow the same rule.
- **One place to ask**: `LibraryIndex::is_adult` decides, and `adult` of every game that `LibraryService::games()` lists has the answer. Whatever names a game, looks something up about it or tells another program of it asks there first. That holds for a later message to Discord of what is played, too.
- **What is kept**: only a mark that differs from what the folder and Steam say, in `library.json`. A game that is put back follows its folder again. The mark outlives a scan, a restart and a drive that was away. What Steam marks is noted with each scan, which takes about 4 ms longer for it; while Steam's lists cannot be read, the last answer stays, so that a game for adults does not turn up among the others.
- **Also**: the log of Windows is read again for crashes only when other games are listed, and no longer after every tick on a card.
- **Limits**: of Steam's marks the two count that the hours go by since D-211: adults only, and such content often. A game that has it now and then is not marked; the owner can do that.
- **Rationale**: a whole folder was the only thing that could be marked, so a single game from Steam or from another folder stood among all others.

### D-227 — SUL looks games up on the internet, at IGDB and with a key of the owner's own (2026-12-30)

- **Status**: the owner chose it on 2026-12-30: first to learn how many can play a game, then also for tags, details and pictures. Built, tested with a made-up IGDB, and looked at in the cloud window with that. The real IGDB was never asked, because that needs the owner's key. Experimental. It is the first thing in SUL that uses the internet, and it extends D-212, D-224 and D-226.
- **Decision**: (1) SUL asks IGDB, a free list of games that belongs to Twitch, once the owner has given it a key of their own (Settings, Online). Without a key nothing is asked. (2) It finds out how many can play and in which way, what kind of game it is, a few sentences about it, who made it and when it came out. For a game without a picture on this PC it fetches the cover. (3) New games are looked up right after a scan. (4) It does this for every game. Rule (5) of D-207 (a game marked for adults is not named outside SUL) has this one exception, which the owner allowed. A switch leaves those games out, and what SUL had found out about them is gone then. They stay hidden as before. (5) A game that IGDB calls erotic is NSFW. That is the last source of the one mark of D-226: what the owner, a folder or Steam says of a game counts more. (6) Where SUL cannot tell which of IGDB's games it is, the card asks "Which game is it?". The owner picks one, looks for another name, or says that it is not there, and that answer stays.
- **What is sent**: the number that a game has in Steam, or its name, and the key. Twitch can see for which games the key asks, and like every website it sees the address of the internet connection. No hours, no account and no folder is sent. The page "Security & Trust" says all this.
- **The way there**: the web functions of Windows (WinHTTP), used by one file of `sul-net`. So no web package comes into SUL, as note 0006 had expected, and the updates of Windows keep the encryption safe. That file can reach Twitch's sign-in, IGDB and IGDB's pictures and no other place, always encrypted, without cookies, without following to another address, and with a limit for time and size. What comes back is taken as text or as a picture and never run. Tests watch over the one file, the three places, and that no test can go online.
- **The key**: in the Credential Manager of Windows (note 0004), in no file and in no line of the log. Its secret half never comes back to the page. SUL signs in once before it keeps a key, so a wrong one is noticed at once. The pass that Twitch gives for it stays in memory. The key can be removed, on request with everything that was found; the files are emptied then, because only the quarantine may delete files.
- **Which game it is**: by its number in Steam, else by its name: IGDB's game must be called exactly that, capitals and signs aside. Of several, the only main game counts, or else the only main game for a PC. Otherwise the owner is asked.
- **What is kept**: `online.json` and the folder `online-covers`, beside the library. An answer counts for 90 days. SUL asks four times a second at most, as IGDB wants it.
- **On the page**: where Steam says something about a game, its words come first (D-224). IGDB adds how many can play, and speaks alone for games that are not from Steam. Its kinds of games are said in Steam's words, so they are the same categories (D-225).
- **Claude's calls** (the owner can overrule each): new games are looked up without asking each time, once there is a key; a picture on this PC always counts more than a fetched one; 90 days; the picture of an offered game that IGDB calls erotic is not shown unless the game itself is marked.
- **Limits**: IGDB is free as long as SUL earns no money. What IGDB does not know, SUL cannot say. Any program that the owner starts can ask Windows for a key that is kept there. Windows is not asked whether a certificate was taken back. With the switch off, a game that nobody has marked yet has to be asked for once before SUL knows that it is for adults.
- **Not in it**: other pictures than the cover, and fan art. They come with the button that changes a game's picture.
- **Own code** (D-168): the web functions, the store for passwords and the encryption are Windows' own. New are the questions, the choice of the right game, and the memory.
- **Rationale**: Steam's files do not say how many can play (D-224), and about a game from elsewhere this PC says next to nothing.

### D-228 — The owner picks the picture of a game: Steam's, an official one, or one of their own (2026-12-30)

- **Status**: the owner asked for it on 2026-12-30: official art, fan art, or a picture of their own, put in a folder or added with a button in the game's details. Built, tested, and looked at in the cloud window with made-up games and a made-up IGDB. Experimental. Fan art from the internet is still missing (below). It extends D-212 and D-227.
- **Decision**: (1) The details of every game have the button "Change the picture". It opens a window with all the pictures that the game can have, each cut the way the card cuts it. One press gives one of them to the game, and the card shows it at once. (2) They come from four places: "Automatic", which is what the game has as long as nothing is picked (D-212, D-227); the owner's own; what Steam keeps on this PC (upright, wide, background); and, with a key, the official ones from IGDB (cover, artwork, screenshots). (3) A picture of the owner's own comes in with the button "Add a picture…", with Ctrl+V, or as a file in the folder of the game, which another button opens. (4) What is picked at Steam or IGDB is copied into that folder first. So it stays when Steam throws its picture away or IGDB takes one down. SUL never deletes a picture.
- **What is a picture**: a PNG, JPEG or WebP file of up to 20 MB. SUL tells it by the first bytes and not by the name, and says how many files in the folder are none.
- **What is kept**: the folder `pictures`, with one folder for each game, beside the library; and in `catalogue.json`, as before, where the picked one lies. When the folder with everything of SUL moves to another drive, the picture is found again by its name.
- **What the page may do**: it never names a file on this PC. It can ask only for what SUL offered for this very game. The field in which a path could be typed is gone, and its command with it. A picture that an older SUL took from another folder stays until another one is picked.
- **NSFW**: the pictures of such a game are seen only in its own details, which stay hidden like its card. With the switch of D-227 off, SUL asks IGDB for none of them.
- **Very large pictures** are made as small as a card needs them before the page keeps them. Measured in Chromium on the cloud machine with sixty cards and a picture of a 4K screen on each: 2.9 GB of memory before, about 1 GB after, and scrolling was even.
- **Repaired on the way**: questions that reached IGDB at the same moment signed in several times, and one of them could throw away the pass that another had just got. Also, Windows looks only about every four seconds whether a wait was too long, so a limit of two seconds can take six.
- **Claude's calls** (the owner can overrule each): one press picks, without a question before it, because nothing is lost; no picture can be deleted in SUL, only in the folder; at most 200 pictures of a game are listed, the newest first.
- **Limits**: Ctrl+V was tried with Chromium's engine, which Windows uses for SUL's window, but not in SUL on Windows. The real IGDB was never asked (D-227).
- **Not in it yet**: fan art from the internet. The usual place is SteamGridDB, which wants a free key of its own, so the owner was asked first. Until then, fan art comes in like any picture of the owner's own.
- **Own code** (D-168): the browser shrinks the pictures, and Windows shows the folder. New are the lists, the folder and its rules. No new library.
- **Rationale**: a picture is how one finds a game among many, and for some games neither Steam nor IGDB has a good one.

### D-229 — Each of the other launchers is a kind of its own: Epic Games, Xbox, EA, Ubisoft and so on (2026-12-30)

- **Status**: the owner asked for it on 2026-12-30: "other types of launchers" among the kinds. It closes what D-225 left open. Built, tested with made-up lists, entries and folders, and looked at in SUL's real window, unseen, with made-up games. Experimental: most of the signs below were never seen here with a real game of that launcher.
- **Decision**: (1) A game of Amazon Games, Battle.net, EA, Epic Games, itch.io, Riot Games, Rockstar Games, Ubisoft or Xbox has that name as its kind, on its card and on a button. These buttons follow Steam and GOG, by name, and only a launcher with a game to show has one. "Installed program" and "Found on a drive" are left for games of no launcher that SUL knows. All NSFW games are still one kind, wherever they come from. (2) The search finds a game by its launcher. (3) SUL now finds the games of these launchers outside the usual folders as well. (4) In a folder of the owner's, a game that a launcher lists has the kind of that launcher, as one from Steam has.
- **How SUL knows**: by four signs, which it only reads. Epic and Ubisoft keep a list of their games, one as files, the other in the registry. Other launchers are named in the command with which Windows takes a game off the PC, by the folder where they put their games, or by a file that they leave in the folder of a game. No launcher is started, asked or changed. The signs were learnt from open source programs that read them (Playnite's plugins, GameFinder, GameLib.NET); nothing of their code was copied.
- **The same folder is the same game**: a game keeps its id when something else finds it in the same folder, such as the list of its launcher. Before, it was listed a second time and lost its ticks, categories and mark. That could also happen to a program whose entry in Windows gets a new name with every version. Games of Steam and GOG have the id of their store, because Steam's hours need it.
- **Claude's calls** (the owner can overrule each): "EA" and "Ubisoft" without the names of their programs, which change every few years; add-ons and Epic's engine are not listed as games; a game that was bought in one store and starts a second launcher belongs to the store.
- **Repaired on the way**: (1) While SUL asked something, the buttons in its title bar were covered, and the first press on them only closed the question. SUL can be moved, minimised and closed at any time now. (2) In some regions Windows ends a time with a full stop ("02:05 p.m."), and the page put a second one behind it.
- **D-228 on Windows**: what was open there was tried in SUL's window on the owner's PC, unseen and with a clipboard of its own. Ctrl+V takes a copied picture and a copied picture file, and what is no picture is refused in words. The button opens the folder of the game.
- **Limits**: the games of the Xbox app are known by the folder `XboxGames`, not by another one that somebody picked there. A game of itch.io is known only where SUL finds it in a usual folder. Play starts the program of the game itself, as before (D-216), and some of these games want their launcher for it.
- **Own code** (D-168): the signs, the lists and the rule about the folder. No new library.
- **Rationale**: "Found on a drive" says how SUL found a game. The owner wants to see where it comes from.

### D-230 — The picture of a game is a square (2026-12-30)

- **Status**: the owner asked for it on 2026-12-30: "id like to keep the height of the icon pictures and the width will match the height so its a square". Built, tested, and looked at in SUL's real window on the owner's PC, unseen. It changes the shape that D-212 and D-228 gave the pictures, and nothing else of them.
- **Decision**: (1) The picture on a card is 144 pixels high as before, and as wide; it was 96 wide. The tiles of "Change the picture" and the games of the year are the same square. The table with the hours has small ones of 48 pixels. Only the list from which a game on IGDB is chosen keeps upright ones: there the whole cover helps to tell one game from another. (2) An upright picture is cut at the bottom, a wide one at both sides. (3) A card is at least 400 pixels wide; it was 320.
- **Why the bottom**: the ways were compared on real upright pictures from Steam. Cut to the middle, most lose a part of their title; cut at the bottom, only a few do, because most titles stand at the top. Shown whole, between blurred sides, the picture itself would be as narrow as before. The name stands beside the picture in any case, and the owner can pick another picture for a game.
- **Why wider cards**: the wider picture takes 48 pixels from the text beside it. In a window as wide as a common screen (1920) there are three cards in a row now, where there were four. With four, names and hours broke into more lines, and fewer whole games were in view. At 1280 there are two, as before.
- **Repaired on the way**: the small pictures in the table with the hours were strips, more than four times as wide as they are high, since they came (D-217). The rule for the name beside them also took hold of the picture. The tests of the page measure no layout, but with the real style sheet in it the page can be asked which rule wins, and a test now does that.
- **Open**: art that is a square already would fit without a cut. The fan art can ask for that first.
- **Own code** (D-168): a few rules of the style sheet. No new library.

### D-231 — Fan art for the games, from SteamGridDB, with a key of the owner's (2026-12-30)

- **Status**: the owner asked on 2026-12-30 for fan art among the pictures that a game can get, chose SteamGridDB with a free key, and wants it also for games that are not from Steam. Built, tested, and looked at in the cloud window with made-up games and a made-up SteamGridDB. Experimental. The real SteamGridDB gave SUL no fan art yet: that needs the owner's key. It completes D-228 and keeps to the rules of D-227.
- **Decision**: (1) The window "Change the picture" has one more group, "Fan art", below the others. SUL asks SteamGridDB when the owner opens that window, and at no other time. One press gives a picture to the game; SUL fetches it in full size and keeps it in the folder of the game, like an official one. (2) A game from Steam is found by its number there. Any other game, and one whose number SteamGridDB does not know, is found by its name; when IGDB knows a better name than the library, by that one. When several games can be meant, SUL shows them and asks. What the owner says is remembered, and "Not this game?" puts a wrong one right. (3) Squares come first, because the cards are squares (D-230), then upright pictures, then wide ones. SUL stops asking once it has twenty, and the button "More" goes on from there. (4) The key has a card of its own in Settings, Online, with three steps to get one.
- **What is left out**: pictures that SteamGridDB marks as adult or as a joke, and those that move. SUL asks for none of them, and throws away what is marked when it comes all the same. People there set these marks, so a picture without one can slip through.
- **What goes out**: the key, and the number or the name of the one game whose window is open. The place that has the pictures gets no key. For a game marked NSFW nothing goes out when the owner leaves those out (the switch of D-227).
- **What is kept**: the key in the Credential Manager of Windows, under a name of its own; in `fan-art.json`, which game on SteamGridDB the owner chose for which game; and the pictures that a game got. Removing the key forgets the choices, and the pictures stay.
- **What the page may do**: as in D-228, it can ask only for a picture that was offered for this very game since SUL was opened, or that lies in the folder of the game already.
- **Two more places that SUL can ask** (five in all): `place.rs` names them, and the page "Security" and the tripwires name the same five. A question can have details behind a question mark now, and signs written as numbers. Both are checked by a narrow rule before anything is sent, so that no name of a game can change where a question goes.
- **SteamGridDB's terms** (read 2026-12-30): personal use, nothing earned with it, and its API is the way it offers to programs. They say nothing about naming who made a picture; SUL does not show it.
- **Claude's calls** (the owner can overrule each): adult and joke pictures are left out for every game; squares first; twenty at a time; at most five questions before SUL shows what it has; nothing is fetched ahead for the whole library.
- **Own code** (D-168): no new library. New are the questions to SteamGridDB, the list of what was offered, and the group on the page. The question which game it is, and the safe place for a key, serve IGDB and SteamGridDB alike now.
- **Rationale**: for many games neither Steam nor IGDB has a picture that fits a square card, and SteamGridDB has pictures made for exactly that.

### D-232 — The folder of a game stands between its picture and its buttons (2026-12-30)

- **Status**: the owner asked for it on 2026-12-30: "put the path in between the game icon and the buttons, to do this, move the picture up a little and move the buttons down a little on the pannel so the path is tucker right in between the two". Built, tested, and looked at in SUL's real window on the owner's PC, unseen.
- **Decision**: the folder has a row of its own on the card, below the picture and above the buttons. Before, it was one more line of the text beside the picture. The picture stands a little higher and the buttons a little lower: there are 14 pixels above and below them instead of 18, and the lines beside the picture are a little closer together.
- **What it brings besides**: the folder has the whole width of the card now, so fewer are cut off. A pointer that rests on it still shows all of it.
- **Own code** (D-168): one row in another place, and a few rules of the style sheet. No new library.

### D-233 — SUL looks for new games by itself (2026-12-30)

- **Status**: Claude's idea. The owner was shown it on the same day and can overrule it. Built, tested, and looked at in SUL's real window on the owner's PC, unseen, with a copy of a library that lacked one game.
- **Decision**: (1) When SUL opens, the saved list stands there at once, and SUL looks through the PC behind it, in the same places as "Scan for games". It looks again when the owner comes back to SUL's window, at most once a minute. (2) A new game is in the list right away, and the line at the top names it. (3) While a game runs SUL does not look: the drives belong to the game. (4) A box under "Your folders" switches it off.
- **Why**: before, a game that was installed was missing until the owner pressed "Scan for games", and nothing said so.
- **What is said**: a look that takes longer than half a second is announced, because a drive that sleeps needs some seconds to wake up. Nothing is said about new games marked NSFW: they are shown only while their button is pressed. A look that fails is not announced either, because nobody asked for it; the button still says what is wrong.
- **Two scans at once**: the button can be pressed while SUL looks. The scan that began later counts, so an older one cannot take out a game that was installed meanwhile. A scan that changes nothing does not write the list any more.
- **Limits**: SUL does not watch the drives. A game that is installed while SUL's window is in front comes with the next look, or with the button.
- **Own code** (D-168): when to look, and which of two scans counts. No new library.
- **Rationale**: a list of games is worth something only when it is complete.

### D-234 — Every game has a version history, with the update notes from Steam (2026-12-31)

- **Status**: the owner asked for it on 2026-12-30: "maybe allow a version history for each game with update logs, have that as a button in the details button itself". It is read as a list of what changed, not as a way back to an older version. Built, tested, and looked at in SUL's real window on the owner's PC, unseen, with the real answers of Steam and of IGDB.
- **Decision**: (1) The details of a game have the button "Version history". Its window shows, the newest first, what the makers of the game wrote about its updates on Steam, and between these when another version came to this PC. (2) What they wrote after the last day the game was played is marked "New", and one sentence counts it. (3) "All news" shows their other posts, too, and "Show older" goes further back. (4) "What is new" (D-221) opens this window. Before, it opened a page of Steam; that page is behind "Show in Steam" now.
- **Where the notes come from**: Steam gives the news of its games to everyone, without a key or an account. For a game from another launcher or a folder, SUL asks IGDB with the owner's key (D-227) which number it has on Steam. The window then names the game that was found, and says that the owner's edition can get an update on another day. When there is no key, or IGDB knows no page on Steam, the window says so.
- **What counts as an update**: Steam does not say it reliably. Of 1,126 updates in the public news of 25 games, 676 carry its mark for one. With the title SUL finds 966 of them, and takes 143 of the 1,099 other posts for one, too. So it is a guess, and the window is labelled Experimental.
- **Which version was here since when**: nobody else keeps this, so SUL writes it down after every scan. For a game from Steam it is the number of the build, with the time that Steam notes for it; for every other game it is what GOG, Epic, the Xbox app, the installer or the name of the folder says, with the moment SUL saw it first. The last hundred of each game are kept in `library.json`. Of the time before this version of SUL only the last one is known.
- **Privacy**: SUL asks Steam only when the owner opens the window. It sends the number of the game and nothing else, and it keeps nothing of the answer. This is the sixth place that SUL can ask (`api.steampowered.com`); `place.rs`, the page "Security" and the tripwires name the same six. The switch that leaves NSFW games out counts here, too.
- **What a post can do**: only its words reach the page. Pictures, films and links are left out, so nothing else is loaded, and nothing in a post can run. A spoiler stays covered until it is pressed.
- **Steam's terms** (read 2026-12-30): at most 100,000 questions a day, the news as they are, and SUL must not look as if it came from Valve.
- **Repaired on the way**: an add-on from GOG lies in the folder of its game, and could stand in the list instead of it.
- **Claude's calls** (the owner can overrule each): updates first and the other news behind a button; the newest note stands open and the others are closed; for a Steam game the number of the build is not shown, because it means nothing to people; GOG's own notes are not used, because GOG does not describe the way to them.
- **Own code** (D-168): the reader for Steam's marks, the list, and what is written down about versions. No new library.
- **Rationale**: whoever comes back to a game after months wants to know what changed since then. Until now that stood on a page of Steam, without the day they played last.
