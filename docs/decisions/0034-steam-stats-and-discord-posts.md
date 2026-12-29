# Decision 0034: Steam stats and Discord posts (the owner's answers of 2026-12-17)

Date: 2026-12-17 (Toronto), two rounds of questions. Records D-193 (`SUL-DECISIONS.md`). Steam's own files are read and shown since 2026-12-29 (D-210 to D-212, achievements D-215 and D-218, the yearly recap D-217); the web service and the Discord posts are design only. What already exists is the webhook-address check (`crates/sul-trust/src/webhook.rs`, decision 0004/0011), the log rule that hides webhook addresses (`crates/sul-core/src/logging.rs`), the Steam launch and attach code (decision 0003) and the empty network crate `sul-net` with both network surfaces declared (D-149). Earlier rules that bind this note: D-188 (clips post only on his OK), D-190 (overlay costs nothing it cannot afford), D-191 (voice lock; the emergency set).

## 1. What the owner said

- Steam numbers to use (he ticked all four): playtime and last played; achievements; everything he owns; recent play and a yearly recap. The question said "only your own account" and he did not object.
- Where to show them (all four): library and game pages; J.A.R.V.I.S. answers from them; an in-game overlay panel; one stats page.
- Source: "Local files first, Steam web service for the rest". The key: "I'll register one when we get there".
- Discord posts (he ticked all four and wrote "everything"): clips, asking each time; recap and stat cards; private alerts to him; the emergency message to his trusted contact.
- Channels: "One channel per job". A clip too big for Discord: "Squeeze it, else just tell me". Recap cards: "Picture card in SUL's colours, ask each time".

## 2. The design that follows

**Steam numbers**
1. SUL reads two sources and joins them (T-017): Steam's own files on his PC (instant, no key, no internet) and Steam's web service (owned games with playtime and last-played time in one call, the two-week figure in the same call, achievements one game at a time). The larger total wins because playtime only grows and the files can be a few minutes ahead of the web.
2. The key is the owner's own, registered once on his Steam account, pasted once into the vault. It is checked as 32 hexadecimal characters and wrapped so it never prints itself (T-019). Steam takes the key inside the web address, so a failed request's message may quote it; the log rule gets a new part that hides the value of `key=`, `access_token=` and similar (T-019).
3. SUL keeps a small saved copy: the latest numbers and one total-playtime snapshot per game per day. The recap works hours per game and per month from the snapshots (T-018). Months before the first snapshot are "not recorded", never "zero hours". Settings shows what SUL keeps from Steam and has a delete button (Steam's terms ask that the user be told).
4. Refresh: the web part at most once a day while SUL runs, and on demand at most once every 15 minutes; never while a game runs; never from the overlay. Offline, the last saved numbers show with their date.
5. Where it shows: game pages and the grid (hours, last played, achievement percent); a stats page (hours per game and per month, achievements, the yearly recap); J.A.R.V.I.S. answers "how long have I played X?" through a read-only tool on the saved numbers (Data-tier action `ReadStats`, D-191); the overlay panel is a box like any other (D-190), off by default, draws saved numbers only and makes no request in a game.
6. If Steam returns nothing, SUL says "Steam sent no games; your profile's game details may be private" and how to check. Valve's wiki says a key linked to a Steam id sees that account's private data; this is untested, see section 5.

**Discord posts**
1. Four jobs, four channels, four webhook addresses (clips, recaps, alerts, emergency). Each is off until the owner pastes its address into the settings box. It goes to the vault (decision 0004: Windows Credential Manager or the vault), shows masked, is checked by the existing address check, and has Test and Remove. Only a person pasting into that box can add, change or remove one.
2. Clips: ask each time, as D-188 says; a clip with other people's voices is never posted without his OK on that clip. Recaps: a picture card (title, game, time, a few numbers; a text line goes with it), shown on screen for his OK; an automatic setting per channel may come later once it has proved out. Alerts: a short fixed list, each off until he switches it on. Emergency: only through the emergency set (T-009): fixed text, one per 10 minutes, logged.
3. Every post goes through one gate in `sul-net` (the declared surface): build the message (T-013), check the address, ask the send rules whether the channel may be tried now (T-014), send, record what Discord answered. All Rust code, never the AI (A.154).
4. J.A.R.V.I.S. may prepare a post. Sending it needs the voice lock (D-191: sending anything off the PC); his own click on the on-screen card is his OK.
5. Size: a file limit setting, 8 MiB until a test on his server proves more. A clip over it is re-encoded with the Discord preset (note 0031 section 2, item 4) down to a quality floor; if it cannot fit, nothing is posted and he is told, and the clip stays local.
6. Text: a kind line, the game and the length, and "Clipped by J.A.R.V.I.S." where he made the clip (the tag, note 0031 section 6, item 5). No file paths, PC or user names, or window titles. Nobody is pinged: `allowed_mentions` is always set; the one exception is the emergency message, which notifies exactly one user id that he sets. Clips and recaps arrive without a notification sound; alerts and the emergency message do not.
7. When Discord says no: wait as long as it asks; a deleted address marks the channel dead and tells him; three failures in a row pause a channel for 10 minutes; 50 refused requests in an hour stop everything except the emergency channel. Alerts that could not be sent are dropped after 24 hours with a log line; nothing else is queued.
8. One way only. SUL never reads Discord and has no bot or buttons: those would be a new network surface needing its own declaration. The local Discord connection that D-191 uses for speaking events is separate.

## 3. What the research found (sources named, no links; stored copies read 2026-12-16 or -17)

- Steam Web API Terms of Use (page dated July 2010): 100,000 calls a day; "keep your Steam Web API key confidential, and not to share it with any third party"; the licence is personal to the key holder and specific to the application; the end user must be told what Steam data is stored and where; data about a user is fetched "as requested by the end user"; no suggestion of Valve's endorsement; Valve may change, suspend or end the service without notice. It does not say whether a key a user supplies himself to a distributed program is fine; it does say a shared key inside the program is not.
- Key guide (IONOS, stored copy): a Steam account is enough, free since August 2023, the domain box takes a placeholder, 32 characters, and a revoke button exists. Not checked by me (needs his sign-in).
- Valve developer wiki (stored copy): `GetOwnedGames` (Steam id, `include_appinfo`, `include_played_free_games`), `GetRecentlyPlayedGames` (two weeks), `GetPlayerSummaries`, `GetPlayerAchievements` and `GetUserStatsForGame` (Steam id, app id, language); private profiles are not supported unless the key is linked to that Steam id.
- Steam's files: a Rust Steam reader (2026-12-07 copy) reads `libraryfolders.vdf` and `appmanifest_<id>.acf` (app id, name, folder, size, build id, last-updated time) and no playtime. Whether Steam's per-user files hold playtime and last-played per game was not verified: it needs his PC.
- Discord (docs): execute-webhook body of up to 2,000 characters and up to 10 embeds; files by multipart upload with the JSON in `payload_json`; `SUPPRESS_NOTIFICATIONS` is 4096; webhooks parse only user mentions by default, and `allowed_mentions` with `parse` cannot be mixed with a `users` list. Rate limits: do not hard-code; read the answer; a 429 carries `retry_after`; scopes user, global and shared (shared ones do not count); 10,000 invalid requests (401, 403, 429) in 10 minutes restrict the sender; a 404 webhook must not be used again.
- Upload size: Discord's help page (updated 2026-09-30) says the free limit is 20 MB since August 2026 and that limits are being experimented with. A GitHub issue thread (stored copy 2026-09-27) says webhooks and bots stayed at 8 MiB and a 413 comes back above it. Discord's docs give no webhook number. Plan for 8 MiB (about 67 megabits: a 30-second clip gets about 2.2 megabits per second including sound) until a test says otherwise.

## 4. Claude's calls (the owner can overrule each)

1. Only his own Steam account; no friends, rivals or look-ups of other people (Steam's terms and the person-finding rule, D-179).
2. The Steam id comes from Steam's own files if they show the signed-in account (he confirms it), otherwise he types it once. It is not a secret and not in the repository.
3. The key goes in the vault, never in the settings file, log, clip, post or repository; replacing or revoking it is one click.
4. Achievements are fetched per game, on demand and for games played recently; all games only if he asks (one call per game, far under 100,000 a day).
5. Steam numbers may join the user packet (D-191) as a third kind of line, "Measured", next to Stated and Inferred; they stay on his PC.
6. Neutral wording ("Steam numbers"), no Steam logo and no claim of being affiliated until Valve's brand rules are read.
7. If Valve changes or ends the service, the files part keeps working and SUL says which numbers are missing.
8. Webhook addresses are pasted only into the settings box: never by voice, never read from the screen or a clip, never from a guest or from J.A.R.V.I.S.
9. File limit 8 MiB; allowed files: clips mp4, webm, gif; recaps png, jpg, jpeg, gif; alerts and the emergency message are text only.
10. Quiet posts for clips and recaps; sound for alerts and the emergency message; pings only for the emergency contact.
11. The first alerts: a SUL update was found; a game's build changed; disk space for clips is low; a task J.A.R.V.I.S. is running needs him. Each is off until he switches it on. J.A.R.V.I.S. may not create or change an alert rule without the voice lock.
12. The emergency message is a fixed template he writes and keeps on his PC (never in the repository), sent to a channel his trusted contact is in. Discord messages can be missed, so the on-screen steps always show too. A second route (text or email) is not built.
13. A failure never loops: waits obeyed, three failures pause 10 minutes, 50 refusals an hour stops all but the emergency channel, a deleted address is never tried again.
14. The picture card is drawn by SUL, in its own colours; no Valve or Discord artwork.

## 5. Needs the owner's PC, and still open

- What Steam's own files hold on his PC (playtime, last played) and whether they name the signed-in account.
- Registering a key today (the account requirement, the domain box) and whether his own key sees his own games with the profile private.
- The real shape of Steam's answers: the test files in the task cards were written from the documented field names and from memory, so they must be checked against a real answer before the code is trusted.
- The webhook upload limit on his server (8 MiB or 20 MB), whether an mp4 sent by webhook plays inside Discord, and a real 429 answer.
- How a clip looks at the Discord preset's quality floor.
- Whether his trusted contact uses Discord with notifications on; the wording of the emergency message (his, off the repository).
- Valve's terms and brand rules, which he should read (the terms page is dated 2010).

## 6. Task cards (written 2026-12-17; each built once in a scratch copy and broken on purpose)

| Card | What | Scratch result |
|---|---|---|
| T-013 | `sul-post` (new crate): the message for one Discord post | with T-014: 29 tests, 46 breaks caught |
| T-014 | `sul-post` `gate.rs`: when a channel may be tried (after T-013) | see T-013 |
| T-015 | `sul-stats` (new crate): read Steam's owned-games answer | with T-016 to T-018: 27 tests, 45 breaks caught |
| T-016 | `sul-stats` `steam.rs`: read the achievements answer (after T-015) | see T-015 |
| T-017 | `sul-stats` `merge.rs`: files plus web (after T-015) | see T-015 |
| T-018 | `sul-stats` `recap.rs`: days, hours per game and per month (after T-015) | see T-015 |
| T-019 | `SteamKey` in `sul-trust` and the key-hiding log rule in `sul-core` | 14 tests, 17 breaks caught |

Found while building the scratch copies: the key-hiding rule first hid an already hidden key a second time (the marker contains a bracket, which ends an address run), so an empty value is now left alone; checks that a later check already made were removed rather than kept. Nothing is queued for local coders: only the owner moves a card to Now.
