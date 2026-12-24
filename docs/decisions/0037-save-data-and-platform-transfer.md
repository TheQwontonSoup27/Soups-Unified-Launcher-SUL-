# Decision 0037: Save data and platform transfer (the owner's answers of 2026-12-21 and -22)

Date: 2026-12-23 (Toronto), three rounds of questions. Records D-196 (`SUL-DECISIONS.md`). Design only: no app code was written. This takes the matrix row "Save data and platform transfer (spec 1.6)", which the old spec marked "Low priority, investigate per game and per platform, backup first, do not promise universal Steam save conversion", from "Deferred by the spec" to a designed feature. Earlier rules that bind this note: D-174 (the licence ledger), D-179 (the sandbox and agents are for SUL's own code only), D-188 (the AI never signs; the "made by" tag), D-191 (deleting anything needs the voice lock), D-194 (the game-first ladder, packs and backup, nothing in the background during a game), D-195 (model files and packs). The plan already has a short section on this, Ch. 12 section 2.5 "Save shadowing"; section 2 below says where his answers differ from it.

## 1. What the owner said

- **Round 1 (2026-12-21).** Finding a game's saves: "My own list first (Recommended)", the community save-location list, and SUL learning it by watching; in his words, "possibly create our own repo for save storage and backup". When to copy: after each game closes, before any mod, build, update or AI patch, and before each launch (not the four-hour timer the plan had). Where copies go: SUL's own folder always, plus a second drive or folder he chooses, plus his private encrypted place. Moving a save: only "between game versions or builds" (not PC to PC, not between stores, not Windows to Linux).
- **Round 2 (2026-12-21).** The own repo is "Encrypted save copies, private repo" (not a list-only repo). A save from another game version: "Copy first, warn, I choose". Keeping: "Last 10, plus one a day for 2 weeks"; he approved the rule once, so SUL thins older copies in its own copy folders without asking each time, and tells him. A folder SUL learns by watching: "Confirm each one first".
- **Round 3 (2026-12-22).** What is copied: saves, game settings, mod lists and mod settings, and the screenshots a game saves. Who may restore: he does, in SUL, after a confirmation; J.A.R.V.I.S. when he asks by voice (after the voice lock); the coding AI, only to undo its own patch. Extras he wants: "Undo my last session", a corruption warning, and "Peek inside a copy, read-only".

## 2. The design that follows

**2.1 SUL copies whole files and never edits inside a save.** A copy is a folder of the game's files plus a manifest. SUL does not open, rewrite or convert a save file. The plan's snapshot method stays as written in Ch. 12 section 2.5: block cloning on a ReFS drive, a plain sparse copy otherwise, an optional Windows shadow copy; never hard links (a hard link would change when the live file changes).

**2.2 What a copy holds (T-035).** Four kinds of file: `saves`, `settings`, `modlist` and `screenshots`. The manifest is a plain text list: the game's id, the build, the save version if known, the time, and one line per file with its SHA-256, its size, its kind and its path (strictly sorted, no repeats, no `..`, no backslash). Nothing secret goes in it. The signed "made by" label (T-021) is attached by the caller, never by this code. A restore first reads the manifest and checks every file of the copy against it: any missing, changed or extra file means the copy is not whole and the restore does not start.

**2.3 Finding a game's saves.** Three sources, in this order: his own list (a per-game entry in SUL's game list), the community list of save locations (optional, switched on by him, and held back until its licence is checked, section 3), and learning by watching. Learning (T-036): while a game runs SUL notes which files it wrote, and at the end proposes up to five folders. A proposal is never used until he confirms it. Folders inside the game's install folder are never proposed, folders called cache, logs, temp, crashes and the like are ignored, and so are files ending in log, tmp, dmp, etl, cache or lock.

**2.4 When SUL copies (T-032).** After each game closes; before a launch; before a mod install, a build switch, an update or an AI patch; and whenever he asks. There is no timer. SUL never copies while the game runs (the copy waits for the game to end, even if he asked), skips a copy when nothing changed since the last one, and does not copy a game he switched off (when he asks for a copy by hand, both of those are ignored). If the drive has less than the copy's size plus 512 MiB free, the copy stops, and when the copy was the step before a change, the change does not start; SUL tells him. Each game has its own switch, on by default once a save folder is known.

**2.5 Where copies go.** SUL's own folder always (`%APPDATA%\SUL\saves\{game_id}\{snapshot_id}\`, as the plan says). Then, if he set them up, a second drive or folder, and his private encrypted place. The private place is a private repository he owns, holding only encrypted copies (section 5 says what that needs). Copies to it are never made while a game runs (D-194), and the encryption key stays his; no key or token is ever written into the repository.

**2.6 Keeping copies (T-031).** The newest 10 copies, plus the newest copy of each of the last 14 days (counting today), plus any copy he pinned. Everything else in SUL's own copy folders is thinned, and SUL tells him how many it thinned. "A day" is his local calendar day. Thinning happens only in copy folders SUL itself made; it never touches the live save or a folder SUL did not create. How thinning works inside the private repository is open (section 5).

**2.7 Restoring (T-033).** Always the same order. (1) Same game. (2) The copy must verify whole. (3) The game must not be running. Then by who asks. He asks in SUL: a confirmation, and a stronger warning when the save version differs. J.A.R.V.I.S.: only when he asked by voice, after the voice lock, and with the same version warning. The coding AI: only if the copy is the one made just before its own patch and the patch broke the save; never across save versions; and SUL tells him it happened. Before any restore SUL makes a fresh copy of the save as it is now, so a restore can itself be undone (this step is the caller's, not the rule's).

**2.8 Another game version or build.** If the copy's save version and the game's differ, SUL says so in plain words and he chooses (the plan said "refused"; his answer changes that to a warning). If either version is not known, nothing blocks. Moving a save between versions or builds is a copy with these checks and the warning, nothing more: no format conversion in version 1, no promise of universal save conversion (the old spec's own rule). Terraria is the worked example: modded saves live in a separate tModLoader folder from vanilla; copying between them works but modded items and tiles are lost in vanilla, which SUL says before it copies.

**2.9 Steam Cloud.** SUL cannot switch Steam's per-game cloud setting. It walks him through it: Steam syncs at launch and at exit, so a copy "before launch" captures the local state before Steam changes it, and a restored save can be overwritten by Steam at the next sync unless he turns cloud off for that game first. SUL says this on the restore screen for any game that uses Steam Cloud.

**2.10 The three extras.** "Undo my last session" (T-033, `undo_target`): restore the newest copy taken at or before the moment the last play session began (same checks as any restore). The corruption warning (T-034): after a session SUL compares the files with the copy from before it; a file that vanished, is empty, or is less than half its size warns him, but only for files that were at least 1 KiB, and the warning never changes a file. Peek inside a copy: a read-only view of a copy's file list and sizes from its manifest.

## 3. What the research found (sources named, no links; read 2026-12-21; stored copies dated where known)

- **Ludusavi manifest** (a YAML list of where games keep saves): per game, files tagged save or config, conditions by operating system and store, registry entries, the Steam id and the install folder name. It is compiled from PCGamingWiki data and the Steam API. The page labels the manifest MIT (page copy of 2026-11-20). **Licence flag:** PCGamingWiki's own content is licensed CC BY-NC-SA 3.0 (per the infobox in the Wikipedia article, stored copy of 2026-12-07; the wiki's copyright page itself could not be fetched). "NC" is non-commercial and "SA" is share-alike, which may not fit the licence the owner picks later (D-172), so the community list goes through the licence ledger (D-174) before it ships and stays an optional, separable data source.
- **The Ludusavi tool** (readme copy of 2026-12-14): backs up Steam, GOG, Epic, Heroic and Lutris saves and registry saves, handles Proton saves, and has redirect and operating-system transfer topics. The licence of the tool itself was not stated on the page read. SUL uses none of this tool's code; it is only a reference for what a save manager covers.
- **Steam Cloud** (Steamworks documentation, stored copy of unknown date): Auto-Cloud roots on Windows are My Documents, AppData Local, LocalLow and Roaming, Saved Games and the install folder; Steam syncs at launch and exit; a player can disable it per game or globally; the space per game is set by the developer; at most 100 MB per write call. The conflict policy is not described on that page.
- **Terraria and tModLoader** (tModLoader usage FAQ, stored copy of 2026-11-08): saves in `Documents\My Games\Terraria\tModLoader` (players, worlds, `config.json`, the enabled-mods list), separate from the vanilla folder; copying works but modded items and tiles are lost in vanilla; tModLoader shares about 950 MB of Steam Cloud with Terraria; cloud files may not exist locally (a "Move off cloud" button exists).
- **Helldivers 2** (a MiniTool page and GamesRadar of 2025-11-10): saves under `AppData\Roaming\Arrowhead\Helldivers2\Saves`, settings in the folder above; the page says Steam Cloud "should" hold them. Whether the progression itself lives on the game's servers is **not confirmed**; GamesRadar reports no plans for cross progression, with no storage detail. Treat Helldivers 2 as "local files are only part of the story" until checked.
- **Xbox and Microsoft Store PC games** (a Microsoft support answer): saves under `%LocalAppData%\Packages\<id>\SystemAppData\wgs`; there is no official way to move a Game Pass save to Steam and the unofficial trick is called risky and unsupported. This is why moving between stores is not in version 1.
- **Epic** (an Epic help page): launcher saves under `%localappdata%\EpicGamesLauncher\Saved\Saves\<AccountID>\<game>`. The cloud-save conflict article was not read.
- **GitHub's repository limits** (GitHub documentation, read 2026-12-21): a push with a file over 100 MiB is blocked, over 50 MiB warns; a repository should ideally stay under 1 GB and strongly under 5 GB.
- **Not reached:** Xbox Connected Storage documentation (redirected), Steam Support's cloud page (empty), Epic's cloud-enable page (failed).

## 4. Claude's calls (the owner can overrule each)

1. SUL copies and restores whole files and never edits inside a save; no format conversion in version 1.
2. A restore always makes a fresh copy of the current save first, and is refused while the game runs.
3. Steam Cloud is handled by warning and walking him through it, not by switching Steam's setting.
4. Every copy has a manifest with a SHA-256 per file, checked before a restore; the manifest holds no secret.
5. A per-game on/off switch, on by default once a save folder is known.
6. A pinned copy is never thinned (his rule had no pins; this is an addition).
7. "One a day" means the newest copy of each of his local days, counting today, for 14 days.
8. A learned folder is never taken from the install folder; the throw-away folder and file-ending lists are mine.
9. The private repository is a new network surface: it is declared when code is written, used only for encrypted copies, never during a game.
10. The community list waits for the licence check and is optional and separable.
11. The room check: size of the copy plus 512 MiB; limits of 10,000 copies per game, 100,000 files per copy and 8 MiB of manifest text.
12. The corruption warning's two numbers (files of at least 1 KiB, less than half their size) are my starting values.
13. An unknown save version never blocks; only two known, different versions warn.
14. The coding AI may never restore across save versions, even for its own patch.
15. Up to five proposed folders per game when learning.

## 5. Needs the owner's PC or accounts, and still open

- The private repository: his GitHub account, creating it as private, and where the encryption key lives (D-194's encrypted backup already has a key arrangement; reusing it is the natural choice, not decided). Whether thinning may delete old encrypted files from the repository, or only stop adding new ones, is also his call. GitHub blocks files over 100 MiB, so a save copy bigger than that must be split or skipped; real save sizes are not known yet and are measured on his PC. The repository's address is added to the declared network addresses only when code is written.
- The licence check of the community list (Ludusavi manifest, PCGamingWiki data) in the ledger before it ships.
- Helldivers 2: whether progression is on the game's servers (then a local copy cannot roll it back), and where Arsenal keeps its mod settings; neither is verified.
- Whether his drives are ReFS (block cloning) and how fast a copy is on them.
- The mod-settings folder for each game he plays (for Terraria: the enabled-mods list inside the tModLoader folder).
- How "made by" (T-021) is attached to manifests, and how the day number of "his local day" is supplied: both belong to the code that calls these rules.
- A question for later: copying a save between two builds of one game when the file layout itself changed. Version 1 only warns.

## 6. Task cards (written 2026-12-23; each rule set was built once in a scratch copy and broken on purpose)

| Card | What | Notes |
|---|---|---|
| T-031 | new crate `sul-save`, `retention.rs`: how many copies to keep | new crate recipe in the card |
| T-032 | `when.rs`: when SUL copies | after T-031 |
| T-033 | `restore.rs`: who may restore, version check, undo target | after T-031 |
| T-034 | `health.rs`: the corruption warning | after T-031 |
| T-035 | `manifest.rs`: the manifest of a copy | uses `sha2`, `hex` |
| T-036 | `learn.rs`: proposing a save folder | after T-031 |

Scratch result: 90 tests in six modules, clippy with warnings as errors clean. First round of deliberate breaks: 189, of which 163 were caught by tests, 25 got through and 1 was refused by the compiler. The 25 were mostly limits and spelling tokens that the tests only checked by name, not by value; fifteen tests were added. The learned-folder code also turned out to be slow (it compared each file with every earlier one: 37 seconds for 100,000 different files); it now takes 1.5 seconds including all the other tests. One check in the manifest reader that the strict-order check already covered was removed. Second round: 188 breaks, 186 caught by tests, 1 refused by the compiler (tried by hand: caught) and 1 harmless (a repeated-path check that the final check also makes, giving the same answer). The crate was then put into the repository checkout once as `crates/sul-save` with the new-crate recipe and passed format, clippy, its 90 tests, the xtask tests (113), the unsafe-code check (now 13 crates) and the network-surface scan, and was removed again.
