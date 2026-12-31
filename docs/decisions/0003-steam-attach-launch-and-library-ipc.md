# 0003 — Steam: no credentials, attach only on request, launch by `steam://run`; library IPC commands
Date: 2026-10-27 · Status: accepted by owner (architecture rules given in the request); implementation choices below are reversible

## Owner's rules (this settles the Step 1 spec's "persistent credentials" item)
1. SUL does not store or manage Steam passwords, tokens or any other credential.
2. `steamworks-rs` is used only to attach to the local Steam client that is already running.
3. Public player data (playtime, achievements, owned games) is meant to come from standard public HTTP requests keyed by the user's
   SteamID64 (Steam OpenID / Steam Web API model). **Not built.** Open question for when it is: the Web API needs a key, and a key is a
   secret, so it must be supplied by the user and kept out of source control and logs (`CLAUDE.md`).
4. Launching: use the client if it is up; if it is not, `cmd /C start steam://run/<AppID>` on Windows, which makes the system start Steam.

## What the `steamworks` crate really offers (read from steamworks 0.13.1 source, 2026-10-27)
- `Client::init()` fails if Steam is not running, if no app id can be determined (`steam_appid.txt` or `Client::init_app`), or if the
  user does not own that app. `init_app` sets `SteamAppId` / `SteamGameId` for the whole process.
- While attached, Steam shows the user as playing that app.
- There is **no call that starts another game**. The only related items are `launch_command_line` / `launch_query_param` (read this
  process's own launch data) and `restart_app_if_necessary`, which relaunches *the calling app* through Steam and tells it to exit.

So rule 4's "launch through the client pipe" cannot be done with the crate. Both routes end in the same `steam://run/<id>` request,
which the operating system hands to the running Steam client or uses to start Steam first.

## Implementation (`crates/sul-launcher/src/steam.rs`)
- `SteamManager`: thread-safe, cheap to clone, one shared state. `launch_steam_game(app_id) -> Result<(), String>` as requested;
  `launch(app_id) -> Result<LaunchRoute>` also says which situation it found (`RunningClient` / `StartedSteam`). One launch at a time.
  App id 0 is refused. A poisoned lock is recovered rather than wedging the manager.
- "Is a client up?" is answered without side effects: a connected `steamworks` session, or the `pid` under
  `HKCU\SOFTWARE\Valve\Steam\ActiveProcess` (Windows), if the program that runs under that number is `steam.exe` (D-204). Attaching on
  every launch would have shown the user as playing a test game each time.
- `connect()` / `disconnect()`: the explicit, opt-in `steamworks` attachment (feature `steam`), as Valve's public test app 480, reporting
  SteamID64 (as text) and persona name. Nothing calls it yet; the UI does not offer it.
- The real URL opener passes on only the exact strings `steam://run/<digits>`, `steam://gameproperties/<digits>` (D-220) and
  `steam://updatenews/<digits>` (D-221), checked by parsing and re-formatting, so it cannot be made to run an arbitrary command line. It uses `CREATE_NO_WINDOW` so no console flashes.
- The `steam` feature stays **off by default**: on Windows the executable then links `steam_api64.dll` and will not start without it.
  CI compiles the feature (clippy) but does not run its tests.

## Library IPC (`crates/sul-launcher/src/service.rs`, `src-tauri/src/commands.rs`)
- Commands: `scan_games_command`, `get_game_matrix`, `update_feature_tick`, `launch_game_command` as requested, plus `list_games`
  (the saved library without a scan, so the page opens instantly and keeps its ticks when a scan cannot run). For the folders the owner
  adds (D-207): `folders_view`, `folders_add`, `folders_remove`; each answers with the folders as they are now.
  For the hours (D-210, D-223): `hours_view`, which also writes today's totals down, and `hours_forget`.
  For the pictures (D-212): `game_cover`, which answers with the bytes of one picture, or none. A game from Steam need not be installed for it (D-217).
  For changing it (D-228): `pictures_of`, the pictures that a game can have and the one it has; `picture_small`, one of them for the list; `picture_use`, which gives one to the game;
  `picture_add`, which takes the bytes of a new one; `pictures_open_folder`. The page names a picture only the way `pictures_of` did, never as a path.
  For fan art (D-231): `fan_art_of`, what SteamGridDB has for one game, the first pictures or more of them; `fan_art_search` and `fan_art_choose`, for the question which game there it is;
  `fan_art_save_key` and `fan_art_remove_key`, which answer like `online_view`. The page gives such a picture to a game with `picture_use`, by its number.
  For the achievements (D-215): `achievements_view`, how far the owner is with every game, which also writes down what is new, and `achievements_of`, those of one game.
  For Play (D-216): `play_game` starts a game that is not from Steam, or answers with the programs it cannot choose between; `play_programs`,
  all programs the game can be started with; `play_now`, the games that run now, also those that were started without SUL (D-223). The page names a game by its id,
  and a program only as a path below the folder of that game.
  For the version history (D-234): `game_versions`, which versions of a game were on this PC and since when; `online_news`, what its makers wrote about it on Steam, the newest first,
  or with a time only what is not newer than that.
  For the fast drive (D-220): `fast_drive`, which games are worth it, or nothing. For new versions (D-221): `newest_version`, whether the
  newest one is on this PC. `show_in_steam` asks Steam for the properties of a game or for its news, and for no other page.
  For crashes (D-222): `crashes_view`, which games crashed lately and why.
  For what Steam's store says (D-224): `store_page`, all about one game, or nothing; `steam_tags`, Steam's tags for every game in the library, the best one first.
  For looking games up on the internet (D-227): `online_view`, whether there is a key, what was found and how far it is; `online_save_key`, `online_remove_key`; `online_adult_too`,
  whether games for adults are looked up; `online_look_up`, `online_stop`; `online_of`, what is known of one game; `online_cards`, what the cards need of all;
  `online_search`, `online_small_cover` and `online_choose`, for the question which game it is. The page hands the secret half of the key in and never gets it back.
- All rules live in `sul-launcher`: the matrix refuses a tick it does not allow (Steam headless on a non-Steam game), unknown games and
  feature ids are refused, and a change is saved atomically before it becomes the live state. The UI only explains the rules.
- The library file lives in the data folder: next to the app in portable mode, the per-user app data folder otherwise.
  A library file that cannot be parsed is renamed to `library.json.corrupt-<unix time>` before an empty one starts.
- The commands are registered in the Tauri builder in `src-tauri/src/lib.rs` (`main.rs` only calls `run()`), as the existing commands are.

## Not done / still unknown
- Public player metrics over HTTP (rule 3).
- `-silent` is not used when Steam has to be started, so a closed Steam shows its window. Starting Steam with `-silent` first is a possible
  refinement, untested.
- Run against a real Steam client for the first time on 2026-12-29, on the owner's PC (D-204): Play started a closed Steam and then the
  game, and the owner started another game the same way. Whether Steam starts a game still depends on Steam (ownership, installation, updates).
- That run also showed that the number under `ActiveProcess\pid` can outlive Steam, and Windows hands numbers out again. So the number alone
  no longer counts. Only the reported route was ever wrong, not the launch.
