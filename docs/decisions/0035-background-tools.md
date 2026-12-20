# Decision 0035: Background tools (the owner's answers of 2026-12-18 and -19)

Date: 2026-12-19 (Toronto), four rounds of questions. Records D-194 (`SUL-DECISIONS.md`). Design only: no app code was written. What already exists: the file watcher `sul-watchdog` (84 tests; it reports and never acts; decision 0014, D-157), live-code attestation with three keys per purpose (decision 0015, D-159), the strict Ed25519 check `sul_trust::verify_ed25519`, sealed quarantine copies (decision 0012, D-155) and the declared network surfaces (D-149). Earlier rules that bind this note: D-179 (the sandbox and agents are for SUL's own code only), D-188 (the AI never signs), D-191 (deleting anything needs the voice lock), D-193 (the gate rules for anything sent over the network).

## 1. What the owner said

- **Round 1.** On an unexpected change to SUL's own files: tell him and let him decide, "but also if its a known threat ive given perms for before to remove it or whatnot, allow the bot to quarantine it", depending on its severity in the recorded hive-mind databases. The watcher guards all four groups: SUL's own program and settings; AI models and packs; his mods and managed builds; game install files (look only). The update signing key lives "In GitHub's secret store". The label ("watermark"): "a label on files that was made by me or the ai in the sul itself so we can easily tell when an amateur break is attempted due to lack of api key".
- **Round 2.** "Severe threats act alone, even core files." The threat list comes from "a signed list from your hive-mind repo". The label goes on SUL's program and AI-written code, packs and saved settings, clips, screenshots and exports, and mods and builds, and in his words "basically every piece of code within the sul and everything it produces so i can even verify if a clip is mine". Game first: "the game always wins".
- **Round 3.** The last job to give way is screen-text reading (OCR). Packs: his own signed packs load automatically; new ones ask (never in a game). His personal packs (including the learned user packet): encrypted backup automatically. Clip meter: show the live cost against the prediction, nothing else.
- **Round 4.** Updates: an ordinary update is shown to him and waits for his go; "unless the update is a high priority security update, then it will wait for the user to have their game closed or an important module closed, such as an editing module or conversation with ai", and he must be warned at the time. The coding AI may run in all three ways offered: only when he starts it and never during a game; whenever he starts it under the game-first rules; and overnight on jobs he approved. Checking a file: all three ways (right-click, ask J.A.R.V.I.S., a drop box on the Security page).

## 2. The design that follows

**2.1 What the watcher guards (matrix row 45).** Four groups, each with its own switch: SUL's own program and settings; AI models and packs; his mods and managed builds; game install files. The game files stay off until he turns them on per game, and are look-only; nobody has tested the watcher next to a game's anti-cheat. Unchanged from D-157: signed baseline, hash-chained log, the watcher only reports.

**2.2 What SUL does about a change (T-022).** One function decides, so no screen can differ.
1. A change that is not in his signed threat list: ask him. Always.
2. A known threat marked Severe: set aside at once, with no earlier approval needed, even a core file. A core file that was set aside gets its saved good copy put back so SUL keeps working.
3. A known threat below Severe: set aside only if he approved that kind before, and never a core file (those ask).
4. "Set aside" is the quarantine: a verified copy moved to the safe store and restorable. Nothing here deletes; deleting needs the voice lock (D-191).
5. Telling him: now, or after the game when one is running. A High one he approved is still told; an approved Low or Medium goes quietly to the log and the Security page.
The list gives each entry a kind (1 to 32 of `a-z`, `0-9`, `-`) and a severity (Low, Medium, High, Severe). "Approved before" means his earlier "always set this kind aside".

**2.3 The signed threat list.** It comes from his hive-mind repository as a read-only signed file, downloaded about once a day (cached, as Ch. 11 section 2.21 already designs), and checked against his signature with the Minisign check (T-020). Nothing about his PC goes up. The file's exact layout follows the pack and manifest designs in Ch. 11 sections 2.20 and 2.21 and has no card yet.

**2.4 The "made by" label (T-021).** A signed line on SUL's program and AI-written code, packs and settings, clips, screenshots and exports, and mods and builds. It says who made it (owner, J.A.R.V.I.S., the coding AI or SUL itself), which agent and build, when, the file's SHA-256 and which key signed. Which key signs for whom: the release key signs for the owner and SUL; the device key signs for SUL, J.A.R.V.I.S. and the coding AI (SUL's own code writes the label, never the AI, D-188); the personal key signs for the owner. Checking gives five answers: made by us (and whether it is a recorded copy), edited since, not ours, cannot read, no label. He can check a file three ways: right-click ("Verify it's mine"), ask J.A.R.V.I.S. by voice, or drop it on the Security page. **What it is not:** a lock. Whoever holds a key can forge a label, and a label can be stripped; a stripped one reads "no label", never "forged". It is for catching casual tampering. A copy SUL itself makes from a labelled original (a clip squeezed for Discord) is accepted when SUL's sealed record lists its SHA-256. Where each kind of file keeps its label (a header, a side file) is decided when each maker is built. An invisible in-picture mark that survives re-encoding is a later, researched item, not built.

**2.5 Updates and the release key.** The update key is made once by him on his PC with Tauri's own signer, the private half stored as a GitHub secret (with a separate password secret) and an encrypted offline backup kept by him. Claude never makes or sees it. Releases are signed only when he creates a tag; Claude never creates release tags, and tags should be protected in GitHub. The public half goes into the app's config. An update is shown to him and waits for his go. A high-priority security update (the flag is in the signed update manifest) installs by itself once the game and every important module are closed; until then he is warned, naming what to close, and reminded every 30 minutes. Important modules: the game, the editor with a project open, a conversation with an AI, recording, a mod install. An unverified update never installs, and "not now" does not stop a security update. (T-024.)

**2.6 The game-first ladder (T-023).** The game's frame times are compared with a limit he sets. When more than 1% of the last window of frames are slow, one background job gives way; each further whole percent takes one more, in this fixed order: J.A.R.V.I.S.'s learning, clip squeezing, network jobs, checks (these wait until the game ends), then answers, the replay buffer, the wake word (these run smaller), and screen-text reading last. A job comes back one at a time, only after a whole calm window. The emergency message and the voice lock are never governed. This replaces the learning-only governor (T-010).

**2.7 Packs and the personal-pack backup.** Packs (`.sulpack`, Ch. 11 section 2.20) signed by his own key load by themselves; a new pack asks him, and never in a game. His personal packs, including the learned user packet, are backed up automatically, encrypted on the PC with a key that stays in his vault (he keeps an offline recovery copy). The destination is his choice (a private repository or his own server); a public destination is refused; no backup runs during a game, at most one a day; clips are never part of it. Three network surfaces are new and must be added to the declared list (Ch. 16 section 16.15.14) when the code is written: the threat-list download (read only), the backup upload (write to his place only) and the release update check.

**2.8 The clip cost meter (T-025).** The clip screen shows the recorder's live cost (the plain average of the last 10 seconds, CPU and GPU) next to the predicted cost and the difference. Nothing lowers quality because of it, nothing warns, and no per-game history is kept in version 1 (parked, not cut).

**2.9 When the coding AI may run.** Only when he starts it, never during a game; or overnight on jobs he approved beforehand. It still has no write authority over `sul-trust`, the quarantine, the watcher, signing keys or the update manifest (Ch. 14 section 14.13.4), and everything it makes is labelled.

## 3. What the research found (sources named, no links; read 2026-12-18 and -19)

- Tauri v2 updater documentation: the updater always requires a signature and cannot be switched off; the public key is in `tauri.conf.json`; the private key is supplied by the `TAURI_SIGNING_PRIVATE_KEY` environment variable (text or a path; `.env` files do not work); `tauri signer generate` makes the pair; losing the private key means installed copies can no longer update.
- The `minisign-verify` crate (version 0.3.2, 2026-12-10, no dependencies): handles the legacy and prehashed forms. Not used: the format is small, and the existing strict check plus `blake2` (the one new package; `base64` is already in the lockfile) keeps one verifier. My version was compared with that crate on a table of changes and with a signature made by the separate `minisign` signing crate (the vector in section 7); in my scratch copy only, not in the repository.
- Microsoft's documentation of `SetPriorityClass`: the priority classes affect CPU scheduling only; for background file, network and data work `PROCESS_MODE_BACKGROUND_BEGIN` lowers resource scheduling priorities, applies to the current process only, is inherited by new threads and is not for interactive processes. Windows code, not written; for a later card.
- Not verified: that GitHub keeps secrets from pull requests made from forks (as far as I know it does); that his account's plan allows protected tags.

## 4. Claude's calls (the owner can overrule each)

1. A severe known match acts alone with no earlier approval (his round-2 choice); lower kinds need his earlier approval; a core file asks unless severe.
2. Set aside never deletes. A core file set aside gets its good copy put back.
3. During a game the notice waits for the game's end. A High one he approved is told; Low and Medium approvals are quiet. An unknown change always asks.
4. Kind and severity come only from his signed list.
5. The label is signed by SUL's own code; the roles are as in 2.4. Missing label means "no label". It catches casual tampering; it is not a lock.
6. The release key is made only by him; signing only on a tag he creates; a separate password secret; an offline encrypted backup.
7. Minisign: my own parser over the existing strict check; both `Ed` and `ED` accepted; the trusted comment is at most 1,024 bytes with no control characters; the untrusted comment is never returned.
8. The ladder: a fixed order, a job's rung per whole percent of slow frames (clamped at 8), judged only on a full window, one job back per full window and only while no kept frame is above 80% of the limit.
9. The emergency message and the voice lock are never governed.
10. Updates: "or" read as any open important module blocks; security updates ignore "not now"; reminders every 1,800 seconds.
11. The meter is a plain 10-second average (the wireframe said "EMA"), in tenths of a percent, rounded half up, shown with one decimal.
12. Backup: destination his choice, a public one refused, not in a game, at most daily, only encrypted personal packs.
13. **A contradiction to settle:** under game-first the replay buffer is eased (lowered quality) before OCR, yet the meter has no automatic lowering. The ladder reduces the buffer itself; the meter only shows. Say so if he wants the buffer exempt.
14. T-010 is replaced by the ladder so there are not two governors.
15. Game install files stay unwatched until he turns each game on.

## 5. Needs the owner's PC or GitHub account, and still open

- Make the release signing key on his PC, add it and its password as GitHub secrets, keep the offline backup, and give me the public half for the config. Turn on tag protection and check that secrets stay out of fork pull requests.
- Create or confirm the hive-mind repository and its signing key; the threat list's file layout (no card yet).
- Which files are "core" (the set that asks unless severe).
- The frame-time limit and window; the watcher's 25 percent hollow-file rule (`HOLLOW_PERCENT`) and its re-scan interval measured on real games; test game-file watching near anti-cheat.
- The backup destination and where the recovery copy of the backup key is kept.
- Not yet designed: llama.cpp hosting and model choice, what a `.sulpack` holds, a source-code provenance list built from commit trailers, the invisible in-picture mark.

## 6. Task cards (written 2026-12-19; each built once in a scratch copy and broken on purpose)

| Card | What | Scratch result |
|---|---|---|
| T-020 | `sul-trust` `minisign.rs`: read and check a Minisign key and signature | with T-021, T-022: 39 tests, 68 breaks caught, one harmless survivor |
| T-021 | `sul-trust` `label.rs`: the signed "made by" label | see T-020 |
| T-022 | `sul-trust` `response.rs`: what SUL does about a changed file | see T-020 |
| T-023 | new crate `sul-govern`, `ladder.rs`: the game-first ladder (replaces T-010) | with T-024, T-025: 27 tests, 54 breaks caught |
| T-024 | `sul-govern` `update_gate.rs`: when an update may install (after T-023) | see T-023 |
| T-025 | `sul-clip` `meter.rs`: live cost against the prediction | see T-023 |

The code was also put into the repository checkout once, without committing it, and then removed: formatting, clippy with warnings as errors, all tests, the guard tests and the xtask gates passed. Found while building: the first ladder judged half-filled windows (a hitch while a game loaded sent it to the last rung), so it now waits for a full window; several checks that a later check already made were removed. The one survivor is the nine-piece bound in the label parser, which only limits list size.

## 7. The real Minisign vector for T-020

Made by the separate `minisign` signing crate (the prehashed form, `ED`), checked in my scratch copy against the `minisign-verify` crate. Message: `hello world` (11 bytes, no newline). Key file text:

```
untrusted comment: minisign public key: CB8568A1C47F1049
RWRJEH/EoWiFy1NVexsKjg5UY2GxjSuGK+iGZPQK/2y/oComGNP/toLi
```
Signature file text (trusted comment: `trusted one`):

```
untrusted comment: untrusted one
RURJEH/EoWiFy61mVVPAjSPTRB9pIgiLb+gTceX9Gr4rnzdMaN1YYmOPEH6FCpLPlNKu1E+ckdDOyKWjNChuLnQ3AiOZ5hPWlwQ=
trusted comment: trusted one
Z0E1NfIL9SsRiGR/rg5LC55PpzCnFUa6Bo5Ddsv8A2/+6re0d/0q2MMt1A/k3nfYSJKxX+Vp0MweIb41nUswCA==
```
