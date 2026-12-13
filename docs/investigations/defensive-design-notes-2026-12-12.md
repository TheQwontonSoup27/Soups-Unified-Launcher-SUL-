# SUL defensive design notes (public edition)

Written 2026-12-11 and 2026-12-12 for the owner, as a Claude Doc, and added to the repository on 2026-12-12 so a model that cannot open the Doc still has it. **Design only: nothing in this file is built.** "You" is the owner. This is a public edition: the household-care design (section 1.3) and the legal note (Part 2) are held in the owner's private copy and are summarised here only by the rules that bind every version. Where this file disagrees with `SUL-DECISIONS.md` or `docs/decisions/0030-owner-answers-2026-12-12-fixes-agents-and-own-coding-ai.md`, those win.
## Read this first

Every design below stays on your own machine and your own code, and I kept to your repo's recorded decisions where this handoff and the repo differ.

**What I checked.** You asked me to check the log you assign me, so I read `docs/SESSION_STATE.md` on the `rebuild/r0-bootstrap` branch (latest commit `4199a71`, 11 Dec 2026, 15:50). Its newest entry is D-181, your 10:13 direction: drop security features if needed, keep effectiveness, improve security. You answered those five questions on 12 December, and the repo now holds D-182 and D-183 (commit 1879c04). `main` is untouched by design.

**The ground-up rebuild.** Your addendum and your later clarification set the direction for this document. SUL is built now in Rust (core) with Tauri and React/TypeScript, and Soup Code stays: where it is unclear whether to write or adopt, each module is built three ways (D-173). Version A is in Soup Code, B is in the code the feature came from, and C, if one exists, is in a language likely to run faster or better for that job. They are benchmarked on your rig when the whole app is compiled, and the best one wins module by module. A compatibility layer lets the Rust and alternate versions imitate what your own compiler will do, so the trials also show what the compiler will need. The custom compiler, OS and own base AI model wait in a separate "Infinite Phase". This changes the repo's 2026-12-05 direction in part: Rust is no longer "stage 0 only" (D-164), the freeze on new Rust crates (D-166) lifts, D-173 stands, and the own-AI-from-scratch plan (D-165) is deferred. The log still shows the old direction until you record a new decision. Everything below is written for the Rust, Tauri and React stack, and none of it is built.

**Where this handoff differs from your recorded decisions**

- Malware-sample sandbox. D-179 (10 Dec) dropped malware samples from the plan, and D-181 flags gates A.150 and A.176 for using them as test data. I designed the sandbox for SUL's own untrusted components and tested it with harmless markers. Running real samples is not designed (section 1.5).
- "Pen-testing our own code." Kept in the form already in your Ch. 16 §16.20: audits, fuzzing and static checks, with no attack tooling (section 1.6).
- Monitoring a person. Ch. 15 describes WiFi sensing "through walls". The household-care feature is scoped to one consenting person, with consent controls (section 1.3).

**Not verified.** Tool names and Windows API behaviour below come from my general knowledge, not from a lookup today. Each is marked "confirm" where it matters. Legal points say which I fetched and which I did not.

## 1.1 Password health: built-in check vs hashcat

The built-in check is the better audit because your vault stores secrets, not crackable hashes, so hashcat would first need you to export a hash of every password, which is the exposure you are trying to avoid.

**Background.** A vault keeps each password encrypted under a key made from your master password. The master password is run through a deliberately slow function (a KDF, such as Argon2id), so every guess costs an attacker time and memory. Hashcat tries millions of guesses against a hash and reports which ones match.

|  | Built-in check | Offline cracking (hashcat) |
| --- | --- | --- |
| What it needs | The unlocked entries, in memory | A hash of every password, exported to a file |
| What it leaves behind | A score per entry, no passwords | Hash files and a results file holding cracked passwords in plain text |
| Finds reuse across entries | Yes, by comparing keyed fingerprints held only in memory | No |
| Finds weak patterns (dates, keyboard runs, names) | Yes, and names the pattern | Only if the guess list happens to contain it |
| What the result means | Same input, same score | "Not cracked in N hours" is not proof of strength; it depends on the guess list and the graphics card |
| Fix advice | Per entry, in plain words | None |
| Time | Milliseconds per entry | Minutes to days |

**Design**

1. The check runs inside the vault component only (`sul-vault-core` in the current plan), never in the UI process. Output is entry ID, score and reasons. Passwords never leave the vault.
2. Checks per entry: strength estimate with a pattern-aware estimator in the style of zxcvbn (confirm the library and its licence against the plan's licence ledger, Ch. 16 §16.2.11), reuse, age, a length floor, and a "no second factor" flag where the entry type supports one.
3. Breach check, optional and off by default. Option A checks against a downloaded list entirely offline. Option B sends only the first five characters of a password's SHA-1 hash to the Have I Been Pwned range service (confirm the current API before building). Option B adds a network surface, so it must be declared in §16.15.14.
4. Master password: this is the one place the cracking question is real, and it can be answered without cracking. Estimated guesses needed (from the estimator) times time per guess (from your KDF settings) gives an estimated time on a given graphics card. Also check that the KDF settings meet current OWASP minimums (confirm the numbers at build time).
5. Hygiene: memory is wiped after use, scores are stored encrypted in the vault, and the diagnostic-bundle sanitiser treats the report as sensitive.

**Tests.** A list of known-weak passwords must score weak. The same input must give the same score. A test must fail the build if any password, hash or reversible form of one reaches a log, a file or an IPC message.

**Cost accepted.** Recovering a password from a hash file someone else made stays out. On 12 December you asked that no feature be cut, so recovery is re-aimed at SUL's own vault: an own-vault recovery assistant (design only), using hints you supply and the normal unlock path.

## 1.2 Network posture checks

The posture checks read your own PC's network settings and compare them with a saved baseline, so they scan no other device and add no new declared network surface. Working name: `sul-posture`. It replaces the Wi-Fi audit (A.184) and the exposure-check half of A.142 in your plan.

| Area | What is read (this PC only) | What raises a flag |
| --- | --- | --- |
| Wi-Fi security type | Authentication and cipher of the network you are connected to, through the Windows WLAN interface (confirm that it reports this the way I assume; your log lists it as not yet verified) | Open, WEP or WPA with TKIP: red. WPA2 with AES: amber. WPA3: good. Security type changed on a network name you already know: alert |
| DNS | DNS servers on each adapter (IPv4 and IPv6), whether encrypted DNS is set, the hosts file, proxy and automatic proxy (WPAD) settings | DNS server that is neither your router nor a resolver you chose: alert. New hosts-file entries for well-known sites: alert. Automatic proxy detection on when you did not set it: amber |
| Gateway | Default gateway address and its hardware (MAC) address from the PC's own ARP table, plus the number of default routes | Gateway address outside private ranges: alert. Gateway MAC changed since baseline: alert (ARP spoofing, or just a new router). Two default routes: amber |
| Router settings | Cannot be read without logging in to the router, so SUL shows a checklist you tick: firmware current, default admin password changed, remote administration off, UPnP off, WPS off, guest network isolated | Unticked or older than the review date you set |
| This PC's exposure | Ports this PC is listening on, read from Windows with no probing | Listener not on your approved list: amber, with the program that owns it |

**Baseline.** On first run SUL records the current settings as the known-good state for your home network, and you confirm it. After that it alerts once per change and writes each alert to the Defence Ledger (proposal 34 in your log).

**Optional, off by default.** Resolve a few names through your DNS and through a second resolver you choose, and compare. This sends DNS queries off the machine, so it counts as a new network surface and must be declared in §16.15.14. Only use names with fixed answers, because content delivery networks give different answers legitimately.

**Limits.** A compromised router can lie to the PC, so the checks catch changes and bad settings, not proof of a clean network.

**Out of bounds.** No scanning of the gateway or any other device, no traffic capture, no password or key recovery for any network.

**Tests.** Recorded adapter settings (saved as plain data files) are fed to the classifier, table-driven, in the existing Windows CI job. No live network is needed.

## 1.3 Household-care monitoring (consent-first; design paused)

This feature is paused until there is a concrete design to show the person it involves, and specific consent is asked of that person then. The detailed design is held in the owner's private copy of these notes. What is fixed in public, because it binds every version:

- Consent is part of the software. A written consent record, made with the person and stored in the owner's vault, says what is measured, where, what is kept and for how long, who receives alerts, and a review date. Consent expires and must be renewed.
- The monitored person holds the pause control. After a pause or withdrawal the layer cannot be switched back on without their own PIN or switch.
- They can see everything stored and delete it at any time. A visible indicator shows whenever a sensor is active. There is no hidden mode.
- Local only. A separate process with no network permission, and the declared-surface gate (Ch. 16 §16.15.14) fails the build if the `sul-care` crate depends on any network library. Nothing leaves the home network.
- Least invasive sensor first. No face recognition, no audio, no sensor in private rooms, and none of the plan's through-walls WiFi sensing. The layer produces a short list of events, never footage.
- An assistive aid, not a medical device. Its accuracy is unmeasured and no accuracy number is claimed until it is measured. Working name `sul-care`. Nothing is built.

## 1.4 Defensive agent for SUL (design only)

The defensive agent should be a thin coordinator over protections your plan already has, not a new antivirus, and it guards SUL's own files, processes, mods and update chain and nothing else. Working name: `SUL Guard`. Nothing is built until the architecture is stable.

**Already in your plan (checked against your log).** Signed manifests and integrity checks (`sul-trust`), tamper and injection checks (`sul-watchdog`, including live-code attestation and failure codes for foreign threads and hollowed images), encrypted quarantine (`sul-quarantine`), the vault, the prompt-injection verification packet (Ch. 8 §2.14) and the proposed Defence Ledger (proposal 34).

| Stage | What the Guard does | Built on |
| --- | --- | --- |
| Build | Checks dependencies and file hashes, produces a bill of materials, blocks a release when an audit fails | `cargo deny`, the manifest |
| Update | Verifies the Ed25519 signature before anything is replaced and keeps the previous version for rollback | The updater (§16.15.14) |
| Start | Checks every SUL file against the signed manifest, refuses to start on a mismatch and offers safe mode | `sul-trust` |
| Running | Watches SUL's data folder for unexpected changes, checks loaded modules and new threads, runs mods in the sandbox | `sul-watchdog`, section 1.5 |
| Response | Neutralises a bad file instead of deleting it, writes a Defence Ledger entry with a plain-language next step, and asks before anything that cannot be undone | `sul-quarantine`, Defence Ledger |

**Design rules**

- User mode only, no kernel driver.
- A small separate process with its own signing key. The app and the Guard watch each other's heartbeat, so stopping either one is noticed.
- Event-driven, no polling. CPU and memory budgets are set by measuring on your rig (Ryzen 5 5600X, 64 GB), not guessed here.
- Every action is reversible and logged.
- Written in Rust like the rest of the core, as your addendum sets. A Soup Code version can be a trial later, under the three-version rule.

**Start building only when** (my proposal): the crate boundaries in Ch. 14 are settled, the `sul-ipc-types` message formats and the signed-manifest format are frozen, the frozen Rust trust crates are unfrozen and pass their tests, and your five D-181 questions are answered.

**How agents ask before acting (your answer, 12 December).** Agents run on instruction without prompting you, and you can audit them quickly. Tier 0 reads and diagnoses SUL's own files, logs and tests, logged. Tier 1 does what you instructed, inside that instruction's scope, logged with the instruction behind it. Tier 2 covers anything beyond the instruction, a budget or a sensitive target, such as a network call, a delete, a security setting or a patch to the trust, vault or watchdog crates: the agent stops and asks. You also get an audit view with an undo for each change, a per-agent allow-list and budget, a global pause, and a scope lock that keeps every agent on SUL only. Design only.

**Protecting the text the AI reads (your answer, 12 December).** Text from outside is turned into inert data in SUL's own notation (SDN) with a label for where it came from, so it cannot act as an instruction. Local files the AI reads are sealed with authenticated encryption and a signed manifest, so a changed file is refused. Tool actions go through the tiers whatever the text says, so an injected instruction cannot make an agent do what it is not allowed to. The own notation adds separation on top of the encryption; it does not replace it. Plain-text "ignore your instructions" test pages stay in the tests.

## 1.5 Isolated sandbox for SUL's untrusted code

This sandbox contains the code SUL runs that did not come from you (mods, scripts, sidecar programs, downloaded packs), and it is tested with harmless stand-ins, not real malware.

I am leaving out the part of your request that runs publicly available malware samples to watch what they do to SUL and write signatures from them. A sandbox on a home PC cannot be proven escape-proof: virtual machines have been escaped, shared folders and clipboards leak, and network rules get misconfigured. If it failed, the damage would land on your own machine and anything that machine can reach. It is also the item your own D-179 dropped on 10 December. What SUL needs from this work is proof that its own defences fire, and the tests below give you that. If you ever want real malware research, it belongs on a separate, disconnected machine with an established analysis setup, apart from SUL.

**What goes inside the sandbox.** Mod scripts, native sidecar programs, MCP servers, downloaded `.sulpack` archives, and any AI-written code you choose to run.

| Tier | Used for | How |
| --- | --- | --- |
| 1. WASM runtime (your gate A.163) | Scripts and small tools | No file, network or clock access unless granted, plus memory and time limits |
| 2. Restricted process | Native sidecars | A Windows AppContainer (low-privilege identity with no network capability) inside a Job object (caps memory and CPU, stops child programs escaping, ends everything when the parent closes). Files are reachable only through a scratch folder SUL hands in. Confirm the exact Windows behaviour at build time |
| 3. Virtual machine | The riskiest case, such as an unknown mod's native installer | Windows Sandbox or a Hyper-V machine with networking off and no shared folders or clipboard, thrown away after each run. Only a text report comes out, through one narrow channel. Windows Sandbox is not on Windows Home, so confirm your edition |

**Rules.** Deny by default. Each component's allowed actions are listed in its signed manifest. Every denied attempt is written to the Defence Ledger. SUL never calls the sandbox "hard-locked"; it is one layer next to the signed manifest, the quarantine and the watchdog.

**Tests with harmless stand-ins**

- A test mod of our own that tries each forbidden thing: connect to a local canary port, write outside its scratch folder, read the vault folder, start a child program, open another process's memory, load an unsigned module. It passes only if every attempt is denied and logged.
- The EICAR test string, a standard harmless file made to check that scanners react, to confirm the scanning path is wired.
- Tamper tests: change one byte in a copy of a SUL file and confirm the manifest check and the watchdog both catch it.

This matches the harmless-marker rewrite D-181 proposes for gates A.150 and A.176. Your A.163 criterion currently refers to the security toolkit's tools, so it needs rewriting to point at mods and sidecars. The log says gate rows are not edited before Stage 4.

## 1.6 Self-testing in CI/CD

Self-testing already has a home in your Ch. 16 §16.20, and its first real run on 11 December found dependency problems, so the next step is wiring the checks into CI, starting in report-only mode. Everything runs against SUL's own repository and build output.

| Check | What it finds | When |
| --- | --- | --- |
| `cargo deny` and `cargo audit` | Known-vulnerable, yanked or badly licensed dependencies | Every push, report-only first |
| Secrets scan as an `xtask` gate (S1 in the D-181 map) | Keys or passwords committed by mistake | Every push |
| `cargo clippy` | Risky code patterns | Every push |
| Your existing `xtask` gates and Kani proofs | Rule breaks, undeclared network use, broken contracts | Every push |
| Deliberate-bug checks (your existing method) | Tests that still pass when the code is wrong | Each new crate |
| `cargo fuzz` on SUL's own parsers: save files, IPC messages, config, mod manifests, `.sulpack` | Crashes and hangs on malformed input | Nightly on a Linux job (the fuzzer needs it), plus a short run on any push that changes a parser |
| `cargo geiger` | Amount of unsafe code | Nightly |
| Sandbox canary tests and tamper tests (section 1.5) | A sandbox or watchdog that fails to fire | Windows CI job, every push once built |
| Declared-network view with sniffnet (§16.20) | Connections missing from the declared list | Before each release, by hand on your PC |
| Bill of materials and signature check | A tampered release | Release only |

**Three stages.** Push gate: fast and must pass. Nightly: fuzzing and unsafe-code counts. Release gate: everything above plus the manual network view.

**What the first run found.** Your log records `cargo-deny` 0.22.3 on 11 December, exit code 7 (fail): 9 advisories in 6 crates (`time`, `quick-xml`, `url`, `cookie`, `curve25519-dalek`, `serde_json`), 4 yanked crates (three `serde` 1.0.229 crates and `pin-project-lite` 0.2.17), 5 MPL-2.0 crates pulled in by Tauri (rejected by policy until you decide), 5 wildcard-version errors and 16 duplicate versions. The log says nobody has assessed whether SUL's code reaches any advisory's vulnerable path, and the check is not wired into CI because it would be red. My recommendation: wire it as report-only now, triage the findings, then make it blocking.

**Handling findings.** Each finding gets a Defence Ledger entry with severity, fix and a regression test. A fuzzer crash becomes a permanent test input.

**Boundary.** No exploit code and no scanning of other hosts, as §16.20 already says. A real penetration test of the finished app, if you want one, is run by hand by you with separately maintained tools on your own machine, or by a professional tester.

**Fixed on 12 December.** `cargo deny` now passes: exit code 7 before, 0 after. Fourteen dependencies were updated, which cleared 8 of the 9 advisories and the 4 yanked crates. The ninth (curve25519-dalek, RUSTSEC-2026-0620) is accepted with a written reason: it needs nightly Rust plus AVX-512, and SUL builds on stable. A new check in `cargo xtask config-check` fails the build if AVX-512, `target-cpu=native` or the dalek backend flag ever appears. The minimum Rust version moved from 1.85 to 1.88 because the fixed `time` and `plist` versions need it; that was my call, open to overrule. Only five Tauri crates may use MPL-2.0, as you decided. The CI audit job is report-only. Local tests went from 1,256 to 1,261 passing, none failing; the Windows run is the real check.

## Part 2: Legal and ethical note on home monitoring (kept private)

This note depends on the owner's jurisdiction and on a household situation, so it is held in the owner's private copy and is not kept in this public repository. Its design consequences are in section 1.3: written consent that can be withdrawn at any time, no audio, no private rooms, a visible indicator, no hidden mode, and no sensing of anyone who has not agreed.

## Part 3: Preserved vs Removed

Everything that defends SUL or your own machine stays, in some cases re-aimed; what is dropped is anything that acts on other people's devices, traffic or identities, plus handling of real malware. Gate IDs (A.nnn) and chapters are from your architecture file. No plan text is deleted: your log says gate rows are marked superseded, not edited, before Stage 4.

| Original capability | Status | Where it goes |
| --- | --- | --- |
| Vault and encrypted secret storage | Preserved | Gains Password Health (1.1) |
| Signed manifests and integrity checks (`sul-trust`) | Preserved | Base of the Guard (1.4) |
| Tamper and injection checks (`sul-watchdog`) | Preserved | Unchanged |
| Encrypted quarantine (`sul-quarantine`) | Preserved | Used for the Guard's response |
| Offline spyware indicator scan (A.193) | Preserved | Unchanged; your log says it stays |
| Prompt-injection verification packet (Ch. 8 §2.14) | Preserved | Unchanged |
| Self-testing: audit, deny, fuzz, clippy, geiger, sniffnet (§16.20) | Preserved | To be wired into CI (1.6) |
| Declared network-surface list and gate (§16.15.14) | Preserved | The toolkit's "target declared at scan time" line goes. Sections 1.1 to 1.5 add none by default; two optional ones are the breach range lookup and the DNS comparison |
| WiFi CSI sensing and vitals (A.136, Ch. 15 §2.1) | Preserved, scoped | For you and consenting people only; not used for the household-care feature |
| Face-video heart rate (rPPG, A.138) | Preserved, scoped | Your own camera only, as written; not used for the household-care feature |
| HealthDashboard (Ch. 7 §2.6) | Preserved, scoped | May show a monitored person's profile only while a valid consent record exists |
| WASM isolation (A.163) | Preserved, re-aimed | From the security toolkit's tools to mods and sidecars (1.5) |
| Code review and binary audit (A.150) | Preserved, changed | Read-only triage of your own code and mods; the gate is rewritten around harmless markers. Whether Ghidra is used read-only or only built-in tools is your open question |
| Detection gate A.176 | Preserved, changed | Same rewrite: harmless markers and the EICAR test string. Real-threat detection quality stays "not investigated" |
| hashcat (A.142) | Replaced | Password Health (1.1) |
| nuclei (A.142) | Replaced | Exposure check of this PC's own listening ports (1.2) |
| mitmproxy (A.142) | Replaced | Declared-network view of SUL's own connections with sniffnet (1.6) |
| Wi-Fi audit with aircrack-ng (A.184) | Replaced | Network posture checks (1.2) |
| Shannon autonomous pentester (A.141) | Replaced | "Code Doctor": offline review of your own code, fixes applied only after you accept, plus fuzzing and audits. Proposed in D-181, not built |
| Automated remediation (A.151) | Replaced | Patch half goes to Code Doctor; response half goes to Defence Ledger playbooks |
| `pentest_app` tool, `security:enable_*` events and `security.*` toggles | Removed | Declined with the toolkit (D-180 item 5) |
| Red-team frameworks and Wi-Fi attack tools (PentAGI, Decepticon, Deep Eye, RedTeam-Tools and similar) | Removed | Links stay in the references, marked declined |
| Person-finding tools (name, username, phone number or IP lookup) | Removed | Dropped under D-179 |
| Scanning external hosts or networks | Removed | Only this PC's own settings are read |
| Intercepting other programs' traffic | Removed | Only SUL's own connections are shown |
| Recovering a forgotten password from a hash | Preserved, re-aimed | Own-vault recovery assistant (design only); foreign hash files stay out |
| Lab that runs real malware samples against SUL | Not designed | Replaced by sandbox canary tests (1.5) |
| Network posture (1.2), consented care monitoring (1.3), SUL Guard (1.4) | New | Designs in this document; nothing built |

**No feature is cut.** You asked that nothing be dropped and that hard parts be overcome. Everything marked Preserved or Replaced stays as designed. The rows still marked Removed or Not designed stay out under D-179, which you reconfirmed, and the three harms you named stay out: scanning other people's hosts, intercepting other programs' traffic and finding people by name. Recovering a forgotten password from a hash moves from Removed to Preserved, re-aimed at SUL's own vault: it works only through the normal unlock path, from candidates and hints you supply, and cannot read a hash file from anywhere else.

## Part 4: Roadmap and the AI plan

Your addendum fixes the order of work: build SUL with proven tools first, add a local AI in stages, and leave a custom compiler and base model for a later, separate project. Each AI stage carries the conditions from this document that keep it safe.

**Two AIs, not one.** J.A.R.V.I.S. is the combat AI: the local model for the sandbox, diagnostics, SUL's own detection telemetry and home monitoring. The coding AI that helps write and patch the code is a separate AI with its own name, not chosen yet. My reading, to correct if it is wrong: phase 1 is the coding AI, phase 2 is J.A.R.V.I.S., and phase 3 tunes each on its own material (code and documents for the coding AI, SUL's detection telemetry for J.A.R.V.I.S.). The conditions in the table apply to both.

**Who writes the patches.** The coding AI writes patches, not J.A.R.V.I.S. J.A.R.V.I.S. is the former combat AI: OCR, many modules that each switch on or off to save resources, and built from the ground up for performance (compression, Medusa-style speculative decoding, quantization), with time no object.

**Our own coding AI.** You want a coding AI inside SUL's own code, weak at first and trained with the sandbox as its judge. The "infinite monkeys" idea works only with a reliable checker. SUL's tests, the sandbox and the fuzzers play that part: the AI proposes a change, they say pass or fail, and what passes becomes training data. The limits are data and compute, not luck, because SUL's own code and tests are a small set. So the first versions fine-tune a small open model, and a model trained from scratch stays the long-term goal for the Infinite Phase. Until it is useful, a cloud AI helps write the code. A patch is applied by the tier rules in section 1.4.

| Phase | What happens | Conditions from this document |
| --- | --- | --- |
| 1. MVP | Rust core, Tauri shell, React/TypeScript front end. A cloud AI such as Claude helps write the code | AI-written code goes through the same gates as any other (section 1.6). No vault contents, keys or health data are pasted into a cloud AI |
| 2. Integration | A local open-source model, run through Rust `candle` or `burn`, serves the sandbox and diagnostic modules | Starts as a read-only advisor with no network permission. Model files are checked against the signed manifest. Logs and mod text can contain planted instructions, so the existing prompt-injection packet (Ch. 8 §2.14) applies. Confirm the library and the chosen model's licence against the licence ledger (§16.2.11) |
| 3. Fine-tuning | The local model is tuned on SUL's code, documents and security telemetry. Your addendum lists patch writing, telemetry analysis and home monitoring in this one phase; with two AIs, which of them does which is still open (see the note above the table) | Patches are proposed and applied only after you accept (the Code Doctor rule, D-181). Training data is scrubbed of passwords, keys and personal data, and excludes the roommate's care data unless their consent record allows it. "Malware telemetry" means SUL's own detection events and harmless-marker tests (D-179). For home monitoring the assistant may summarise and alert, but it cannot change the roommate's pause, retention or consent settings |
| Infinite Phase | A custom compiler and base model | Deferred until SUL is operational and stable, as a separate research project |

**Three versions per module (D-173, still in force).** A module where the choice is unclear is built three ways: A in Soup Code, B in the code the feature came from, and C, if one exists, in a language that could run faster or better for the job. Nothing is chosen up front. When the whole app is compiled and tested, benchmarks on your rig pick the winner for each module, and the winner can be Rust, Soup Code or the alternate. The compatibility layer is written so the Rust and alternate versions can imitate what the Soup Code compiler will do, and what the trials need from that layer becomes the list of what the compiler must support. One timing question remains: Soup Code versions cannot run until some compiler exists, and the addendum puts the compiler in the Infinite Phase (see the open questions).

**What this changes in the repo.** Your log still records the 2026-12-05 direction. Your addendum and clarification change it in part: Rust is no longer "stage 0 only" (D-164), the freeze on new Rust product crates (D-166) lifts so the Rust crates become the live build again, and Soup Code stays as version A under D-173. Ch. 18 stays live rather than parked, and Ch. 19 (own AI from scratch) waits for the Infinite Phase. All of this is now recorded in the repo as D-182 and D-183 (commit 1879c04 on rebuild/r0-bootstrap, pushed 12 December).

**Self-testing aims at logic.** Rust prevents a class of memory bugs, not wrong decisions, so the tests in sections 1.5 and 1.6 should check rules that must always hold. Examples: the camera never runs without a valid, unexpired consent record; a denied sandbox request is never granted by retrying; a file that fails the manifest check never loads; a paused care layer cannot be re-enabled without the monitored person's PIN. Property tests and state-machine tests suit these.

## Recorded in the repo

D-182 and D-183 are now in the repo log (commit `1879c04` on `rebuild/r0-bootstrap`, pushed 12 December), with the detail in decision note 0030. D-182 records the direction: Rust, Tauri and React now, Soup Code stays as version A, and the compiler, operating system and own base AI wait in the Infinite Phase. D-183 records your answers and the dependency fixes. The draft entry that stood here is replaced by the real ones.

## Answered on 12 December

- D-179 stands. The sandbox and the agents are for SUL's own code only, and nothing is used on anything outside it.
- No feature is cut. Hard parts are overcome, however much programming it takes.
- Code review (A.150) uses the built-in static triage. Ghidra read-only triage stays parked as a later add-on. This was my call, for performance and nothing extra to ship.
- Gates A.150 and A.176 are rewritten around harmless markers of SUL's own invention.
- Agents run on instruction without prompting you, and you can audit them quickly and set limits (section 1.4).
- The text the AI reads is protected by inert data in SUL's own notation, sealed local files and the tiers (section 1.4).
- Only five Tauri crates may use MPL-2.0.
- The coding AI writes patches, not J.A.R.V.I.S. It is to be SUL's own, weak at first, trained with the sandbox as judge (Part 4).
- The care feature waits until there is a concrete design to show the person it involves; specific consent is asked then.
- WiFi "through walls" sensing is limited to you and consenting people, on your own property.

## Still open

- [ ] How should Soup Code versions be tested before your own compiler exists: written now and compared later, or a small first compiler built early so they can be benchmarked sooner?
- [ ] What should the coding AI be called?
- [ ] Should J.A.R.V.I.S. start from open-source weights or from scratch?
- [ ] Is my split of the phases between the two AIs right (Part 4)?
- [ ] When should the CI dependency audit become blocking instead of report-only?

## For the next model

Read `HANDOFF.md` section 7, after `docs/SESSION_STATE.md`. Nothing is queued: the next model waits for the owner's go and asks which piece to take up.
