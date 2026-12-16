# Decision 0031: the clipping engine, J.A.R.V.I.S. clips and the in-house editor (the owner's answers of 2026-12-14)

Date: 2026-12-14 (Toronto, about 04:30 to 05:30). Records D-188 (`SUL-DECISIONS.md`). Design only: no code was written for any feature below. The plan was thin here (the wireframe says "Media & Clipping Engine" with Minimal and Full modes but never how a clip starts, what it holds, where it goes or what is posted), so the owner was asked in three rounds. This note replaces the clipping lines of `HANDOFF.md` and decision 0004 where they differ.

## 1. What the owner said

- **How a clip starts: all of them**: hotkey replay buffer, manual record, automatic from game events (the "event log watcher"), controller button. "We want to also allow J.A.R.V.I.S. to clip as well when given parameters": instantly when asked, or by using OCR (or whatever detects it) to clip moments "like an automated event system".
- **Audio**: his microphone, separate audio tracks, other people's voices (off by default), and "a sophisticated multi track editing ability".
- **Length**: the user chooses between 30 seconds, 1 minute, 2 minutes and 5 minutes, and can clip an entire match.
- **Match clips depend on the game.** For Helldivers 2 a match is the mission, and the clip should start "about five seconds or even have a setting of how much time before, up to a minute, at the point the host starts a mission on the terminal, so it captures everything building up to it".
- **J.A.R.V.I.S. and clips**: "full control over clips if I give him permission at that time". Permission varies: (a) a standing task until he says stop (example: record any kills during a game session); (b) an on-the-spot command ("clip something, however long") that is "explicitly from my command and no more inference"; (c) a find mode: when he is looking for something in the game and J.A.R.V.I.S. finds it, he may clip it so the owner can see where it is when words or overlay text do not help.
- **A "made by" tag**: media such as clips and screenshots, "or even other things", should carry a tag that shows an AI made it, such as J.A.R.V.I.S. or the coding AI.
- **Size**: clips should be compressed and optimised, "super compressed and smaller than normal", while keeping quality so they can still be edited. Compressing for Discord should be a feature to try, and if it works and is useful it may become the default.
- **Storage off the machine**: he suggested a GitHub repository, Google Drive or his own server on his laptop. He did not answer the follow-up question on which to plan.
- **The editor**: "my own in-house editing software, it will be able to edit just about anything". No outside editor.
- **The clip library**: "basically the UI of Medal minus the colors, we want the normal UI's colors".
- Not answered (assumptions in section 3): which editor features are must-haves; which storage options to plan.

## 2. The design that follows

1. **Ways to start**: a rolling buffer saved on a hotkey or a controller button (the user picks 30 s, 1 min, 2 min or 5 min); manual record; automatic from game events; match capture (below); and J.A.R.V.I.S. (section 4). Minimal mode is the hotkey buffer. Full mode adds automatic and J.A.R.V.I.S. triggers.
2. **Match capture** uses a per-game profile that says what starts and ends a match. Helldivers 2: the start is the host launching the mission at the terminal; the lead-up is 5 seconds by default and a setting up to 60 seconds. A lead-up needs the rolling buffer already running, so while the game runs the buffer is armed (small rolling files on the NVMe, not RAM). Before and during a match recording SUL checks free space and refuses to start, with a plain message, if the drive is too full (a 30-minute match at 1080p60 is roughly 4.5 GB). A hotkey can start and stop a match clip in every game. The end of a match is not yet decided (section 5).
3. **Audio**: mic and four named tracks (game, mic, music, chat) saved separately. Other people's voices are off by default; switching them on shows an on-screen recording light and a reminder to tell the people in the call; a clip that holds other people's voices is never posted or uploaded without the owner's OK on that clip.
4. **Compression, in three tiers** (to be measured, no numbers promised): capture (hardware encoder, fast, small on the rig); compact (a slower background re-encode when the rig is idle, replacing the original only after a measured quality check and a verified copy); edit proxies (small stand-ins so the editor is smooth). Compress-for-Discord is an export preset, tried first and made the default only if its size limit and quality prove out.
5. **Encoders**: the plan's encoder list includes AV1, but the owner's RTX 3060 Ti can encode only H.264 and HEVC (NVIDIA's NVENC support matrix, read 2026-12-14: AV1 encode starts with RTX 40). So SUL probes the hardware, offers AV1 only where it exists, and keeps H.264 as the default with HEVC for smaller files.
6. **Storage off the machine, in this order**: (1) the clip folder can be any folder, including one that Google Drive's desktop app, Syncthing or a shared folder on his laptop already syncs; SUL needs no new network code. (2) A built-in upload to his own server using a standard method (WebDAV, S3-compatible or SFTP; chosen later), opt-in, a declared network destination. A copy to a network share counts as a declared destination too. (3) Google Drive directly, after Google's current rules are checked. A removal of a local clip happens only after a verified copy exists, journaled and recoverable (the quarantine pattern).
7. **The in-house editor** replaces the "Companion Editor Handshake", which is parked. "Auto-transfer to editor" becomes "send to SUL's own editor". It is built as three trial versions under the three-version rule (D-173).
8. **The clip library** ("Capture & Clips"): SUL's own library with a layout in the style of Medal (thumbnail grid, filter by game, hover preview, quick trim, share), in SUL's own colours, with none of Medal's name, logo or artwork.
9. **Discord**: unchanged from decision 0004 (off by default, webhook URL in Windows Credential Manager, never logged); what is posted is in section 3.

## 3. Claude's calls and assumptions (the owner can overrule each)

- **Grants.** (a) A standing grant ends when he says stop or when the game closes, whichever is first. (b) An on-the-spot grant covers exactly his words and nothing inferred. (c) A find-mode grant is for one named target and ends when it is found or cancelled. Each is shown on screen while active, logged with the words that caused it, and has an undo. Anything J.A.R.V.I.S. deletes goes to a recoverable place first (I propose 30 days). Uploads go only to a destination he already set up. Caps on clips per hour, a minimum gap and a disk quota are enforced by SUL's Rust code, never by the AI (A.154), and apply to all three kinds. Card 07's tiers apply: a grant is Tier 1 inside its scope; anything beyond it is Tier 2 and stops and asks.
- **The tag** is written by SUL's own code, never by the AI, into the file's metadata and into a sealed library record: agent, model build, the instruction. It is for honesty, not security: someone can strip a tag from a copy. The same tag applies to screenshots, exports, patches and reports, like the `Agent:` line on commits.
- **Discord posts** stay "ask me each time" until the Discord compressor has proved out.
- **Editor scope** (he skipped the question): timeline basics; multi-track audio (volume, mute, pan, fades, noise cleanup, EQ, loudness); multi-track video (layers, picture-in-picture, overlays, text, transitions, zoom); export presets (MP4, WebM, GIF, share-size).
- **Storage** (he skipped the question): the order in section 2.6. GitHub is parked: possible later only as a private repository with Git LFS for small exports, never public, never without asking before spending. GitHub's own documentation (stored copies of 2026-11-26 and 2026-12-07): a warning above 50 MiB per file, a block above 100 MiB, repositories ideally under 1 GB and strongly under 5 GB, 10 GiB of large-file storage and 10 GiB of bandwidth free on a free account, then metered billing. A 1-minute 1080p60 clip is roughly 150 MB.
- **Library import**: reading a folder Medal already saved on the drive is an optional extra (it needs no account or network).
- **Not placed yet** in the release ladder; the clipping chapter is folded into the plan rewrite (D-180) at Stage 4 (Ch. 06).

## 4. J.A.R.V.I.S. and the rules that still hold

Capture uses the window-capture route already in the plan, with no injection into a game and no reading of a game's memory, so it never needs to bypass an anti-cheat. J.A.R.V.I.S. sees only the owner's own screen on the owner's own PC, locally. D-179 (the agents and the sandbox are for SUL's own code only) is not touched: a clip is SUL's own output, and no agent reaches anything outside SUL. The consent anchor stands: local only, no covert surveillance of third parties.

## 5. Still open (answered 2026-12-16: see section 7)

1. Helldivers 2: how does SUL tell a mission has ended, and how much to keep after it?
2. "Edit just about anything": which kinds of file (video, audio, pictures, GIFs; also mod assets or other things)?
3. Which Medal screens and features does he use most, so the library copies the useful layout?
4. In find mode, what kinds of things will he ask J.A.R.V.I.S. to look for, and how does he ask (voice, typing)?
5. Hotkeys and the controller button (a settings detail; Claude will propose defaults).

## 6. Round 4 (2026-12-14, about 06:00): what the owner approved, and the first building blocks

Records D-189.

1. **Four clip ideas, all approved.**
   - *Crash-safe clips*: the rolling buffer is small files on the drive, so a crash loses at most the unfinished last one; at the next start SUL offers the newest unbroken run back.
   - *Markers on the timeline*: a hotkey or J.A.R.V.I.S. drops a labelled marker while recording; the library and the editor show them.
   - *Search clips by what was said or shown*: speech-to-text on the audio tracks and reading on-screen text, both local; the index stays on the PC.
   - *Blur private details before sharing*, with the owner's addition: "allow the user to edit that aswell fully". Claude's call: blur is a layer in the editor project (move, resize, retime, change strength or style, undo), applied on export and never burned into the original.
2. **Three waiting proposals approved as trials (D-173):** #9 auto-clip with SUL's own small scoring model (Ch. 06, Ch. 19); #26 declared-network view, covering SUL's own process only, never other programs' traffic (Ch. 15, 16); #24 hardware-tailored model picker (Ch. 13). Not approved: #16 context compression.
3. **Next feature to hash out:** the in-game overlay.
4. **"All of this":** the plan, tested building blocks and task cards for Flint and Inkling. The cards wait under "Next" until the owner moves one to Now.
5. **Correction to section 3.** The tag that travels inside a clip holds the agent, its build, the time and an instruction number, not the owner's words. His words stay in the sealed local library record under that number, because a shared clip carries its tag with it.
6. **What was written** (`crates/sul-clip`, plain logic, no recording): the caps (clips per hour, minimum gap, drive quota); the three permission kinds and what each covers; the tag, strict to read back and required on AI output; the cut from the rolling buffer (lead-up 5 s by default, 60 s at most) and the crash-recovery pick; the free-space check. Local tests pass; the Windows CI result is in the capability matrix.

## 7. Round 5 (2026-12-16, straight after the voice round): the last open questions answered

Records D-192.

1. **What the owner said.** Mission start and end: he chose "Read the screen text" (my option: OCR watches for the deploy and mission-complete screens, his hotkey or voice as backup). The editor: he ticked audio on its own, pictures and screenshots, GIFs and short loops, game assets for mods, and typed "any file". Medal features: he ticked all four (games grouped with search and tags; quick trim and share; automatic highlight clips; montage or highlight reel). Find mode: he ticked all four (things on screen in the game, text on screen, moments in old clips, a place in a menu or UI) and added "anything, depends on the context i give and the data packets hjarvis has".
2. **The design that follows.**
   - *Match capture* reads the screen. A per-game profile file names the boxes (from the OCR template, D-190) and the words that start and end a match. His hotkey or voice starts or stops it by hand; the game closing ends it too. Lead-up 5 s by default, up to 60 s (D-188); time kept after the end 10 s by default, 0 to 60 s; a longest match of 90 minutes by default, up to 240, so a missed end text cannot fill the drive; the free-space check of D-188 stays.
   - *The editor* has three levels: full editors for video, audio, pictures and GIFs; text and data files opened and saved as copies; any other file as a read-only view (a hex view), with editing only on a copy and only after he confirms.
   - *Game assets* (mod textures, sound banks) are added one format at a time, as the capability matrix gets evidence for each. They are only ever edited as copies, never over an original game file (the standing rule that original installations are preserved), never redistributed, and never inside an install protected by anti-cheat.
   - *The library* groups clips by game with search and tags, trims and shares quickly, and shows automatic highlight clips. The *reel maker* picks clips by length and score (the approved scoring trial, #9) and opens the result as an editable timeline; no second engine.
   - *Find mode* takes any target he describes, by voice mostly with a typed box as an option, guided by the context he gives and what J.A.R.V.I.S. knows of him (D-191). A grant still covers one named target and ends when it is found or cancelled (D-188). It searches only the screen, menus and his own clips: never the web, never looking people up, never matching faces. Reading a name tag on screen is reading text.
3. **Default keys and controller combo (my proposal; all can be rebound).** Ctrl+Shift+F9 saves the replay buffer; F10 starts or stops recording; F11 drops a marker; F12 switches the overlay click mode; Ctrl+Shift+V is hold-to-talk. Controller: hold LB, RB and Y for half a second to save a clip; LB, RB and X drops a marker. SUL warns when another program already holds a key. Keys are registered as global hotkeys and the controller is read by polling, so nothing is injected. The controller's Guide button is avoided because, as far as I know, Windows can open Game Bar from it; untested.
4. **What was written.** Task cards T-011 (the match profile file) and T-012 (the match tracker), in `sul-overlay` after T-005 and T-006. The real Helldivers 2 screen texts were not looked up and are not in any card.
5. **Needs the owner's PC, and still open.** The real start and end screens of a Helldivers 2 mission (a screenshot or a short capture); the cost of reading the boxes while the game runs; key conflicts with his games; which game-asset formats come first; the reel maker's limits.

Next: other incomplete features, in the order the owner picks (see `docs/handoff/BATON.md`).
