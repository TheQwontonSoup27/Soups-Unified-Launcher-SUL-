# Security without offence: what replaces the declined module (2026-12-11)

Written after the owner's message of 2026-12-11 (10:13): he is fine dropping the security features he planned, but wants the application to be as effective as before, no loss of functionality that a defensive route can keep, and stronger security where possible. Where something truly has to go, that is fine with him. Decision D-181.

This document contains no web addresses on purpose (the references test refuses any address missing from `docs/references.md`). Tool names below are from my own knowledge, **not looked up and not licence-checked this session**; each goes through the licence ledger (Ch. 18 section 18.16) before it is adopted. Every capability is labelled with the project's scale; nothing here is built, so each is **Not investigated** or **Proposed**.

## 1. The rule used

A replacement is kept only if it works on **SUL itself, the owner's own machine, the owner's own files and the owner's own projects**. It never probes, scans, intercepts, cracks or tests anything belonging to someone else, and needs no exploit code and no malware sample. If a goal cannot be met that way, it is listed under "lost" and not rebuilt.

## 2. Map: each declined or doubtful item, and what takes its place

| Was (plan item) | Goal behind it | Defence-only replacement | What it loses | Label |
|---|---|---|---|---|
| Shannon autonomous pentester (A.141) | Find weaknesses in code the user writes | **Code Doctor**: offline, rule-based review of the user's own project (the five bug classes A.151 names: injection, XSS, CSRF, path traversal, broken auth), plus a secrets scan and a dependency advisory check; findings go to the Coder AI | Confirming a flaw by exploiting a running app. Static review raises more false alarms, so findings are labelled **suspicious until reviewed** (project rule) | Proposed |
| Automated remediation, patch half (A.151) | Fix what was found | The Coder AI proposes a patch for each Code Doctor finding; **each patch needs the user's explicit acceptance** (A.151's own consent rule stays); same 70% target on a scripted set of deliberately flawed *code snippets* (text only, never run against anything) | Nothing the owner listed | Proposed |
| Automated remediation, response half (A.151) | React to incidents | Defence Ledger playbooks (proposal 34): a closed list of safe, previewable, reversible actions; known-harmful automatic, unknown manual | Free-form AI-chosen actions (deliberately not allowed) | Proposed |
| hashcat password recovery (A.142) | Password strength | **Password Health** in the vault: strength estimate, reuse across vault entries, offline check against a list of known-breached passwords. Never cracks anything | Recovering a forgotten password from a hash (dual-use; a genuine loss, not rebuilt) | Proposed |
| nuclei vulnerability scanner (A.142) | Know what is exposed | **Exposure check** of the owner's own machine: which programs listen on which ports, anything not on loopback and not declared is flagged. Extends the build-time `network-surfaces` gate to run time | Scanning other hosts (dropped on purpose) | Proposed |
| mitmproxy interception (A.142) | See what traffic goes out | **Declared-network view** (the sniffnet idea already in section 16.20): every connection SUL itself makes, matched against its declared list; anything undeclared raises an alert and a ledger entry | Reading or decrypting other programs' traffic | Proposed |
| WASM isolation for the toolkit (A.163) | Run untrusted tools in a box | **Kept, new target**: a sandbox for untrusted mod scripts and sidecars (Windows job objects or AppContainer, or WASM for the Soup scripting dialect). A.163's tests carry over: cannot reach files or network beyond its declared surface; measured overhead | Nothing; it no longer has a toolkit to wrap, but mods need it more | Proposed (Ch. 3 mod toolchain decides the backend) |
| WiFi audit with aircrack-ng (A.184) | Know if the home network is weak | **Network posture check**: the connected network's security type as Windows reports it, plus changes to the DNS server or gateway against a saved baseline. Open or old-encryption networks warn. A change is a **suspicious signal**, not a confirmed attack | Router WPS and default-password probing, and any capture or cracking | Proposed |
| Binary audit with Ghidra MCP (A.150) | Vet mods and third-party binaries | **Mod triage**: static, read-only: publisher signature, imported functions (network, process injection, persistence), packed-looking sections, strings matched against signed indicator lists; feeds `sul-quarantine`. Whether to also use Ghidra (headless, read-only) is **the owner's call** | A learned "behaviour verdict"; detection quality on real threats cannot be measured under the owner's scope (see section 3) | Proposed |
| Spyware IOC scan (A.193) | Offline check for known spyware traces | **Kept as is**: offline, no upload, never auto-deletes | Nothing | Proposed |

## 3. Two gate rows that lean on malware samples (A.150 and A.176) (flagged, per the owner's rule)

- **A.150** tests against "a scripted set of known-malicious binaries" (at least 90% found, zero false positives on clean ones).
- **A.176** (VirusTotal file scanning, `scan_file`, release R2) tests with a scripted 20-file set of which "10 known-malicious". It also needs the provider's terms to permit the use, and it sends files to a third party, so it stays optional and per file.

Under D-179 neither test set can be built. **Proposal:** rewrite both so the test files are **harmless markers of our own invention** (a file that contains a made-up marker string, or a made-up import pattern, that the scanner is told to treat as a hit). That proves the pipeline works (found, quarantined, logged, reversible) without any real or industry-standard test-malware. **What it cannot prove:** how well the scanner catches real threats. That claim stays **Not investigated**, and real detection quality comes from the signed indicator feed and the Windows built-in protection, not from a score SUL claims for itself. The rewrite waits for Stage 4; the rows are not edited now.

## 4. New security improvements (the "improve it" half)

I read "keyword security" two ways and cover both; the owner can correct me.

| # | Improvement | Reading | Notes |
|---|---|---|---|
| S1 | **Secrets never leak**: a pre-commit scan of the repository for key and token patterns, as a new `xtask` gate (adds no new crate; `xtask` already exists), and the existing crash-log sanitiser kept as the rule for logs | keys, passwords, tokens | Proposed; the repo rule "no secrets in source or plaintext logs" gets a machine check |
| S2 | **Password Health** (section 2) | passwords | Proposed |
| S3 | **Prompt-injection hardening of the web-lookup AI**: all web text stays data, never instructions (the verification packet of Ch. 8 section 2.14 already does this); new: any action proposed after the AI read web text goes through the OS approval modal; measured with a fixed set of plain-text pages that say things like "ignore your instructions" | keywords in text the AI reads | Proposed. **Grey area, flagged:** these are harmless text lines that test the AI's own behaviour, not exploit code or malware; I treat them as ordinary test data and will drop them if the owner says so |
| S4 | **Dependency hygiene**: fix the first audit's findings (9 advisories in 6 crates, 4 withdrawn versions), decide the MPL-2.0 question, mark workspace crates `publish = false`, then run `cargo deny` in CI | supply chain | Waiting for the owner's go (decision 0029 section 4) |
| S5 | **Defence Ledger** (proposal 34) | incident memory | Designed; the owner's choices on layer 3 and who signs are open |
| S6 | **Least privilege for AI tools** stays as planned (A.154, safety below the model); nothing new, nothing weakened | tool access | Existing plan |

## 5. What was not done

No tool in section 2 or 4 was evaluated, run, licence-checked or measured. No file in the repository other than this document and the decision record was changed. The old gate rows and the roughly 74 mentions of the declined module stay in the chapters until Stage 4.

## 6. Questions for the owner

1. Is the section 2 map what you meant by "no loss of functionality"? The one real loss is hash-based password recovery (not rebuilt).
2. A.150: keep a Ghidra-based read-only triage, or the simpler built-in static triage only?
3. Section 3: rewrite the two gates around our own harmless markers?
4. S3: keep the plain-text "ignore your instructions" test pages?
5. Which meaning of "keyword security" did you intend, passwords and keys, or words in text the AI reads, or something else?
