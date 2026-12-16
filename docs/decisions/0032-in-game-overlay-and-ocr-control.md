# Decision 0032: the in-game overlay, J.A.R.V.I.S. and OCR control (the owner's answers of 2026-12-15)

Date: 2026-12-15 (Toronto, about 16:00 to 17:30). Records D-190 (`SUL-DECISIONS.md`). Design only: no overlay code exists. The plan (Ch. 07) already says what the overlay is: an external transparent window drawn over the game, no injection. It did not say what the owner wants on it, how he uses it, how OCR is controlled, or what happens in each screen mode. Those are below.

## 1. What the owner said

- On OCR: "i want jarvis to have full control over ocr when asked, perhaps we have default templates for games that we make over time aswell".
- On behaviour: "the overlay should always be on if it can work that wayt, we will weigh what the best performant options are with the best functionality".
- On use: "there will be a keybind i can use to activate it but itll by default be something jarvis can control mostly for ease while i play".
- On screen modes: "it varies but im not opposed to changing for the overlay to work, just depends and id prefer to put ample effort and research in our limitations there".
- Round 2: layout by drag-and-drop edit mode, a saved layout per game, and J.A.R.V.I.S. rearranging on command; templates made by him drawing boxes on a screenshot and by J.A.R.V.I.S. proposing boxes; J.A.R.V.I.S. may read "Any window, when asked"; and for clips: "allow the user to turn it off or on when in editing or also allow jarvis to do it when commanded".
- He did not choose from the optional elements I offered (pointing, clip notices, performance stats, music mini-player). The elements already in the plan stay; nothing is cut.

## 2. The design that follows

- **Base.** An external transparent window over the game, no injection, always on where it can be, small. How much it shows is set by measured cost, not guessed: the plan's target (p99 frame time under 1 ms) stands.
- **Use.** Look-only by default: clicks and keys pass to the game. A keybind switches on a click mode, then back. J.A.R.V.I.S. drives it mostly by voice.
- **Layout.** A drag-and-drop edit mode, a saved layout per game, and J.A.R.V.I.S. can show, hide and move elements on command.
- **OCR.** J.A.R.V.I.S. can read the screen when asked, any window, under the same three permission kinds as clips (standing, on-the-spot, find; D-188). A "reading light" shows on the overlay whenever OCR runs. Per-game default templates (named boxes on the window) are built up over time: the owner draws the boxes, or J.A.R.V.I.S. proposes them and the owner confirms. A template is a plain file kept per game.
- **In clips.** The overlay is a layer the owner can switch on or off in the editor, and J.A.R.V.I.S. can do it on command.

## 3. What the research found (sources named, no links; stored copies read on the dates shown)

- **Microsoft DirectX blog, "DXGI flip model" (2026-12-14).** Windowed or borderless flip-model play can be as good as exclusive fullscreen or better. Content drawn on top can push a game from "independent flip" back to composed mode; the page does not say what that costs. So: measure frame time and latency with the overlay on and off, on the owner's PC.
- **Microsoft Xbox Game Bar pages (known issues 2026-11-05; overview, copy dated 2020-03-25; click-through 2026-12-06).** A widget is a UWP XAML app that Game Bar draws, with no injection; click-through exists for pinned widgets; WebView is not supported in widgets. Game Bar cannot show over some Vulkan or OpenGL fullscreen games, nor over any fullscreen game that renders without the desktop compositor. So Game Bar is no way round true exclusive fullscreen. It stays an optional extra path (a native widget), not the base.
- **Helldivers 2 changed anti-cheat.** GamingOnLinux (2026-10-20) and other outlets report that patch 7.2.0 moved the game from nProtect GameGuard to Easy Anti-Cheat on 2026-10-20. The sources read do not say whether the new one is kernel-level; Arrowhead's own post was not read. One third-party mod guide says injector tools such as ReShade and OptiScaler should be removed if the game crashes, and that UI and Lua mods broke on 2026-10-20; neither page names Arsenal. The injection-free overlay is the right default either way. The spec's one example naming GameGuard was corrected in place; `kernel_level: true` stays as the safe assumption until checked.
- **Not tested.** Whether our own window shows over true exclusive fullscreen is expected to match Game Bar (it cannot); this is an inference to test, not a result.

## 4. Claude's calls (the owner can overrule each)

1. The pure rules live in a crate `sul-overlay` that keeps `#![forbid(unsafe_code)]`; the Windows drawing code will live in a later `sul-overlay-win`, the same split as `sul-ipc` and `sul-ipc-win` (D-163). The OCR template file and OCR permission rules sit in `sul-overlay` until a `sul-ocr` crate exists.
2. Three safety lights (recording, reading, permissions) can be moved by the owner but never hidden, and J.A.R.V.I.S. can neither move nor hide them. Enforced in SUL's Rust code (A.154), not by the AI.
3. A standing OCR permission names the windows it covers; on-the-spot covers one window once; find covers any window until found. Text read from a window other than the game is kept in memory to answer, not saved to disk; the log records that a read happened, which window, and under which of the owner's words.
4. The overlay in clips is stored as a small event track and drawn again at export, so it can be switched on or off afterwards. Off by default (it may show private things).
5. The injection route (flip-model hook) stays refused for Helldivers 2 and any kernel-level title, and is not in the first version.

## 5. Needs the owner's PC, and still open

- Measure frame time and latency, overlay on and off, per game, on the RTX 3060 Ti. I cannot do this from the cloud.
- Which games run only in exclusive fullscreen; whether to change them to borderless (he is open to it).
- Keybind and controller combo defaults (Claude will propose); HDR and several monitors; which optional elements he wants beyond the plan's.
- Whether the Helldivers 2 anti-cheat change affects his mods (Arsenal): a question for the mod manager, outside the overlay.

Next: other incomplete features, in the order the owner picks (see `docs/handoff/BATON.md`).
