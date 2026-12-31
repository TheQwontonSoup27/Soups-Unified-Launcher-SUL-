//! The commands, called the way the webview calls them: through Tauri's IPC, with JSON arguments.
//!
//! This is the other half of `ui/tests/dom-wire.test.tsx`. That test checks what the page sends; this
//! one checks that the shell accepts exactly that, answers with the shapes the page reads, and that
//! a refused request reaches the page as plain text. The mock runtime opens no window.

use std::collections::VecDeque;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Sender, channel};
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime};

use serde_json::{Value, json};
use sul_launcher::pictures::SteamPictures;
use sul_launcher::play::{Computer, End, Player, Running, Shown};
use sul_launcher::registry::{
    GameScanner, GameSource, InstalledGame, NoHours, SteamAchievements, SteamApps, SteamHours,
    SteamLibrary, SteamStore,
};
use sul_launcher::service::LibraryService;
use sul_launcher::steam::{ClientProbe, SteamAppInfo, SteamManager, UrlOpener};
use tauri::http::HeaderMap;
use tauri::ipc::{CallbackFn, InvokeBody, InvokeResponseBody};
use tauri::test::{
    INVOKE_KEY, MockRuntime, get_ipc_response, mock_builder, mock_context, noop_assets,
};
use tauri::webview::InvokeRequest;

use sul_builds::adapters::{AdapterRegistry, GameAdapter, LaunchPlan, ModLayout, Recognition};
use sul_builds::process::{Child, ExitInfo, ProcessLauncher, ProcessSpec};
use sul_builds::roots::DiskSpace;
use sul_core::drive::Kind;
use sul_launcher::capability::CapabilityEntry;
use sul_net::testkit::{FAN_KEY, ID, MadeUp, MadeUpVault, PROOF, grid};
use sul_net::{Online, Place};
use sul_stats::LocalGame;

use crate::commands::{AppState, Drives};
use crate::{DiscordState, handlers};

/// What SUL writes into its log while the tests run.
static LOG: Mutex<Vec<u8>> = Mutex::new(Vec::new());

struct Log;

impl std::io::Write for Log {
    fn write(&mut self, line: &[u8]) -> std::io::Result<usize> {
        LOG.lock().unwrap().write(line)
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

/// A disk with 500 GB free, because the real free-space reader needs Windows.
struct Plenty;

impl DiskSpace for Plenty {
    fn free_bytes(&self, _path: &std::path::Path) -> sul_core::Result<u64> {
        Ok(500_000_000_000)
    }
}

#[derive(Clone, Default)]
struct Opened(Arc<Mutex<Vec<String>>>);

impl UrlOpener for Opened {
    fn open(&self, url: &str) -> sul_core::Result<()> {
        self.0.lock().unwrap().push(url.to_owned());
        Ok(())
    }
}

struct SteamClosed;

impl ClientProbe for SteamClosed {
    fn client_running(&self) -> bool {
        false
    }
}

/// A scan result fixed in advance, so the library has games without reading this machine.
struct Found(Vec<InstalledGame>);

impl GameScanner for Found {
    fn scan(&self) -> sul_core::Result<Vec<InstalledGame>> {
        Ok(self.0.clone())
    }
}

fn game(id: &str, name: &str, source: GameSource, store_id: Option<&str>) -> InstalledGame {
    InstalledGame {
        store_id: store_id.map(Into::into),
        ..InstalledGame::new(id, name, format!(r"D:\Games\{name}"), source)
    }
}

/// A launcher that starts nothing: it remembers what it was asked to start, and the "program" it pretends to start
/// finishes after the number of polls queued in `scripts` (none queued: at once, with code 0).
#[derive(Clone, Default)]
struct Launched {
    started: Arc<Mutex<Vec<ProcessSpec>>>,
    /// (polls before the program exits, its exit code)
    scripts: Arc<Mutex<VecDeque<(usize, i32)>>>,
}

struct PretendChild {
    polls: usize,
    exits_after: usize,
    code: i32,
}

impl Child for PretendChild {
    fn pid(&self) -> u32 {
        7777
    }
    fn poll(&mut self) -> sul_core::Result<Option<ExitInfo>> {
        if self.polls >= self.exits_after {
            return Ok(Some(ExitInfo {
                code: Some(self.code),
                success: self.code == 0,
            }));
        }
        self.polls += 1;
        Ok(None)
    }
    fn captured(&self) -> Option<sul_builds::process::Captured> {
        None
    }
}

impl ProcessLauncher for Launched {
    fn start(&self, spec: &ProcessSpec) -> sul_core::Result<Box<dyn Child>> {
        self.started.lock().unwrap().push(spec.clone());
        let (exits_after, code) = self.scripts.lock().unwrap().pop_front().unwrap_or((0, 0));
        Ok(Box::new(PretendChild {
            polls: 0,
            exits_after,
            code,
        }))
    }
}

/// A program that Play started, and what it runs on.
type Started = (PathBuf, Sender<()>);

/// A computer that starts no game: it remembers what it was asked to start, and that "runs" until the test lets go of it.
#[derive(Clone, Default)]
struct Pretends {
    started: Arc<Mutex<Vec<Started>>>,
    /// The programs that show a window.
    shows: Arc<Mutex<Vec<Shown>>>,
    awake: Arc<Mutex<Duration>>,
    /// The folders it was asked to show.
    folders: Arc<Mutex<Vec<PathBuf>>>,
}

impl Pretends {
    /// From now on, this program shows a window.
    fn shows(&self, program: PathBuf, runs_for: Duration) {
        *self.shows.lock().unwrap() = vec![Shown { program, runs_for }];
    }

    fn has_been_awake_for(&self, time: Duration) {
        *self.awake.lock().unwrap() = time;
    }
}

fn minutes(minutes: u64) -> Duration {
    Duration::from_secs(minutes * 60)
}

impl Computer for Pretends {
    fn start(&self, program: &Path) -> sul_core::Result<End> {
        let (hold, let_go) = channel();
        let started = (program.to_owned(), hold);
        self.started.lock().unwrap().push(started);
        Ok(Box::new(move || {
            let _ = let_go.recv();
        }))
    }
    fn show_folder(&self, folder: &Path) -> sul_core::Result<()> {
        self.folders.lock().unwrap().push(folder.to_owned());
        Ok(())
    }
    fn running(&self, _dir: &Path, _since: SystemTime) -> Vec<Running> {
        Vec::new()
    }
    fn shown(&self) -> Vec<Shown> {
        self.shows.lock().unwrap().clone()
    }
    fn awake(&self) -> Duration {
        *self.awake.lock().unwrap()
    }
}

struct Shell {
    webview: tauri::WebviewWindow<MockRuntime>,
    opened: Opened,
    /// What the Tools tab was asked to start. No test in this file starts a real program.
    launched: Launched,
    /// What Play was asked to start.
    computer: Pretends,
    /// Every question that would have gone on the internet.
    internet: Arc<MadeUp>,
    // Keep the app and the folder alive as long as the webview is used.
    _app: tauri::App<MockRuntime>,
    _dir: tempfile::TempDir,
}

/// The app with the real command list, a library holding `games`, and a Steam that records what it is asked to start.
fn shell(games: Vec<InstalledGame>) -> Shell {
    shell_in(tempfile::tempdir().unwrap(), games)
}

/// As [`shell`], with the library kept in `dir` (so a test can make real folders beside it first).
fn shell_in(dir: tempfile::TempDir, games: Vec<InstalledGame>) -> Shell {
    shell_with(dir, games, AdapterRegistry::new())
}

/// As [`shell_in`], with game adapters registered. The real app registers none.
fn shell_with(
    dir: tempfile::TempDir,
    games: Vec<InstalledGame>,
    adapters: AdapterRegistry,
) -> Shell {
    let file = dir.path().join("library.json");
    if !games.is_empty() {
        LibraryService::open(&file)
            .unwrap()
            .scan(&Found(games))
            .unwrap();
    }
    let opened = Opened::default();
    let launched = Launched::default();
    let steam = SteamManager::with_parts(Box::new(SteamClosed), Box::new(opened.clone()));
    let state = AppState::with_parts_and_launcher(
        &file,
        steam,
        Box::new(Plenty),
        adapters,
        Box::new(launched.clone()),
    );
    let steam = dir.path().join("Steam");
    let computer = Pretends::default();
    let internet = Arc::new(MadeUp::new([
        json!({ "id": 7, "name": "Alpha", "genres": [{ "id": 1, "name": "Puzzle" }], "cover": { "id": 1, "image_id": "co7" } }),
        json!({ "id": 8, "name": "Alpha Zero", "cover": { "id": 2, "image_id": "co8" } }),
        json!({ "id": 9, "name": "Grown Up", "themes": [{ "id": 42, "name": "Erotic" }], "cover": { "id": 3, "image_id": "co9" } }),
    ]).with_posts(553_850, vec![
        json!({ "title": "Patch 1.1", "date": 2000, "contents": "[list][*]Soup[/list]", "feedname": "steam_community_announcements" }),
        json!({ "title": "Hello", "date": 1000, "contents": "Soon", "feedname": "steam_community_announcements" }),
    ]));
    let vault = Arc::new(MadeUpVault::default());
    let state = state
        .with_hours_of({
            let steam = steam.clone();
            move || steam_counted(&steam)
        })
        .with_pictures(SteamPictures::new(&steam, None))
        .with_achievements(SteamAchievements::new(&steam, 1001))
        .with_store(SteamStore::new(&steam, Some(1001)))
        .with_player(Player::new(computer.clone(), [Duration::ZERO; 2]))
        .with_drives(Drives {
            libraries: Box::new(Vec::new),
            kind_of: Box::new(|_| Kind::Unknown),
            free: Box::new(|_| None),
        })
        .with_crash_notes(|| Ok(Vec::new()))
        .with_online(
            Online::open(
                dir.path(),
                internet.clone(),
                Box::new(vault.clone()),
                Box::new(vault),
            )
            .unwrap(),
        );
    let (app, webview) = window(state);
    Shell {
        webview,
        opened,
        launched,
        computer,
        internet,
        _app: app,
        _dir: dir,
    }
}

/// What Steam counted, so that no test reads the Steam of the PC it runs on. Its lists are in the folder `steam`, if there are any.
fn steam_counted(steam: &Path) -> Result<SteamHours, NoHours> {
    let game = |appid, minutes, two_weeks| LocalGame {
        appid,
        minutes_total: Some(minutes),
        minutes_2w: two_weeks,
        last_played: Some(1_760_000_000), // 9 October 2025, 08:53 UTC
    };
    Ok(SteamHours {
        account: 1001,
        name: Some("One".into()),
        games: vec![game(480, 30, None), game(553_850, 6000, Some(120))],
        apps: SteamApps::new(steam),
    })
}

/// Steam's list with the game 480, whose newest version has the number `build`. It is played with friends and has the tag 122.
fn steam_list(build: u32) -> Vec<u8> {
    let bytes =
        |numbers: &[u32]| -> Vec<u8> { numbers.iter().flat_map(|n| n.to_le_bytes()).collect() };
    let words = b"appinfo\0depots\0branches\0public\0buildid\0timeupdated\0common\0category\0category_38\0store_tags\0";
    let block = |word| [vec![0], bytes(&[word])].concat();
    let number = |word, n| [vec![2], bytes(&[word, n])].concat();
    let blocks = [block(0), block(1), block(2), block(3)].concat();
    let version = [number(4, build), number(5, 1_770_000_000), vec![8; 3]].concat();
    let category = [block(7), number(8, 1), vec![8]].concat();
    let tags = [block(9), number(0, 122), vec![8]].concat();
    let common = [block(6), category, tags, vec![8]].concat();
    let about = [vec![0; 20], blocks, version, common, vec![8; 2]].concat();
    let size = about.len() as u32;
    let index = [
        bytes(&[480, 0, size, 0, 1, 1]),
        vec![0; 29],
        bytes(&[1]),
        vec![0; 23],
    ]
    .concat();
    let (indexed, spelled) = (index.len() as u32, words.len() as u32);
    let header = bytes(&[
        0x0756_442A,
        1,
        0xA9,
        256,
        1,
        indexed,
        10,
        spelled,
        size,
        0,
        0,
    ]);
    [header, index, words.to_vec(), about].concat()
}

/// The app with the real command list and a window that asks `state`.
fn window(state: AppState) -> (tauri::App<MockRuntime>, tauri::WebviewWindow<MockRuntime>) {
    let app = mock_builder()
        .manage(DiscordState::default())
        .manage(state)
        .invoke_handler(handlers())
        .build(mock_context(noop_assets()))
        .expect("the mock app builds");
    let webview = tauri::WebviewWindowBuilder::new(&app, "main", Default::default())
        .build()
        .unwrap();
    (app, webview)
}

impl Shell {
    fn call(&self, cmd: &str, args: Value) -> Result<Value, Value> {
        call(&self.webview, cmd, args)
    }

    fn hours(&self) -> Value {
        let clock = json!({ "utcOffsetMinutes": 0 });
        self.call("hours_view", clock).unwrap()
    }

    /// The picture of a game, as text. It is empty when there is none.
    fn cover(&self, id: &str) -> String {
        match ask(&self.webview, "game_cover", json!({ "gameId": id })) {
            Ok(InvokeResponseBody::Raw(bytes)) => String::from_utf8_lossy(&bytes).into_owned(),
            other => panic!("{id}: {other:?}"),
        }
    }

    /// The owner adds a picture of their own to a game.
    fn add_picture(&self, id: &str, bytes: &[u8]) -> Result<Value, Value> {
        let body = InvokeBody::Raw(bytes.to_vec());
        let headers = [("game-id", id.parse().unwrap())];
        let headers = headers.map(|(name, value)| (name.parse().unwrap(), value));
        ask_with(
            &self.webview,
            "picture_add",
            body,
            headers.into_iter().collect(),
        )
        .map(|body| body.deserialize().unwrap())
    }

    /// The owner picks one of the pictures of a game, or with null none.
    fn use_picture(&self, id: &str, which: Value) -> Result<Value, Value> {
        self.call("picture_use", json!({ "gameId": id, "which": which }))
    }

    /// One of the pictures of a game in the list to choose from, as text.
    fn small_picture(&self, id: &str, which: Value) -> Result<String, Value> {
        let args = json!({ "gameId": id, "which": which });
        match ask(&self.webview, "picture_small", args)? {
            InvokeResponseBody::Raw(bytes) => Ok(String::from_utf8_lossy(&bytes).into_owned()),
            other => panic!("{id}: {other:?}"),
        }
    }

    fn pictures(&self, id: &str) -> Value {
        self.call("pictures_of", json!({ "gameId": id })).unwrap()
    }

    /// Give SUL the owner's key, and wait until all games are looked up with it.
    fn take_the_key(&self) {
        let key = json!({ "id": ID, "proof": PROOF });
        assert_eq!(self.call("online_save_key", key).unwrap()["key"], true);
        self.wait_for_the_look_up("ended");
    }

    /// Give SUL the owner's key for SteamGridDB, which has these games then.
    fn take_the_fan_key(&self, games: impl IntoIterator<Item = Value>) {
        self.internet.has_fan_art(games);
        let view = self.call("fan_art_save_key", json!({ "key": FAN_KEY }));
        assert_eq!(view.unwrap()["fan_key"], true);
        self.internet.heard();
    }

    fn fan_art(&self, id: &str, more: bool) -> Value {
        self.call("fan_art_of", json!({ "gameId": id, "more": more }))
            .unwrap()
    }

    /// Wait while games are looked up. `end` is the state after that.
    fn wait_for_the_look_up(&self, end: &str) {
        let state = || self.call("online_view", json!({})).unwrap()["progress"]["state"].clone();
        for _ in 0..1000 {
            if state() != "looking" {
                break;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        assert_eq!(state(), end);
    }
}

/// `Ok` is what the page's `invoke` resolves with; `Err` is what it rejects with.
fn call(
    webview: &tauri::WebviewWindow<MockRuntime>,
    cmd: &str,
    args: Value,
) -> Result<Value, Value> {
    ask(webview, cmd, args).map(|body| body.deserialize().unwrap())
}

fn ask(
    webview: &tauri::WebviewWindow<MockRuntime>,
    cmd: &str,
    args: Value,
) -> Result<InvokeResponseBody, Value> {
    ask_with(webview, cmd, InvokeBody::Json(args), HeaderMap::new())
}

fn ask_with(
    webview: &tauri::WebviewWindow<MockRuntime>,
    cmd: &str,
    body: InvokeBody,
    headers: HeaderMap,
) -> Result<InvokeResponseBody, Value> {
    let request = InvokeRequest {
        cmd: cmd.into(),
        callback: CallbackFn(0),
        error: CallbackFn(1),
        url: if cfg!(windows) {
            "http://tauri.localhost"
        } else {
            "tauri://localhost"
        }
        .parse()
        .unwrap(),
        body,
        headers,
        invoke_key: INVOKE_KEY.to_string(),
    };
    get_ipc_response(webview, request)
}

fn keys(value: &Value) -> Vec<&str> {
    let mut keys: Vec<&str> = value
        .as_object()
        .unwrap()
        .keys()
        .map(String::as_str)
        .collect();
    keys.sort_unstable();
    keys
}

fn steam_and_gog() -> Vec<InstalledGame> {
    vec![
        game(
            "steam-553850",
            "Helldivers 2",
            GameSource::Steam,
            Some("553850"),
        ),
        game("gog-1", "Alpha", GameSource::Gog, Some("1")),
    ]
}

#[test]
fn every_command_the_page_knows_is_reachable_and_its_refusals_are_in_the_log() {
    let log = tracing_subscriber::fmt().with_ansi(false);
    log.with_writer(|| Log).init();
    let mut refusals = 0;
    let shell = shell(vec![]);
    for (cmd, args) in [
        ("app_info", json!({})),
        ("list_games", json!({})),
        ("get_game_matrix", json!({ "gameId": "x" })),
        (
            "update_feature_tick",
            json!({ "gameId": "x", "feature": "mods", "enabled": true }),
        ),
        (
            "library_mark_adult",
            json!({ "gameId": "x", "adult": true }),
        ),
        ("launch_game_command", json!({ "appId": 480 })),
        ("play_game", json!({ "gameId": "x", "program": null })),
        ("play_programs", json!({ "gameId": "x" })),
        ("play_now", json!({})),
        ("warm_games", json!({})),
        ("warm_view", json!({})),
        ("warm_start", json!({ "gameIds": ["x"] })),
        ("warm_stop", json!({})),
        ("fast_drive", json!({ "utcOffsetMinutes": 0 })),
        ("show_in_steam", json!({ "appId": 480, "page": "news" })),
        ("newest_version", json!({ "gameId": "x" })),
        ("game_versions", json!({ "gameId": "x" })),
        ("crashes_view", json!({})),
        ("hours_view", json!({ "utcOffsetMinutes": 0 })),
        ("hours_forget", json!({})),
        ("achievements_view", json!({})),
        ("achievements_of", json!({ "gameId": "x" })),
        ("store_page", json!({ "gameId": "x" })),
        ("steam_tags", json!({})),
        ("game_cover", json!({ "gameId": "x" })),
        ("online_view", json!({})),
        ("online_save_key", json!({ "id": "x", "proof": "y" })),
        ("online_remove_key", json!({ "forget": false })),
        ("online_adult_too", json!({ "too": true })),
        ("online_look_up", json!({ "again": false })),
        ("online_stop", json!({})),
        ("online_of", json!({ "gameId": "x" })),
        ("online_search", json!({ "name": "x" })),
        ("online_small_cover", json!({ "cover": "x" })),
        ("online_choose", json!({ "gameId": "x", "igdbId": null })),
        ("online_cards", json!({})),
        ("fan_art_save_key", json!({ "key": "x" })),
        ("fan_art_remove_key", json!({})),
        ("fan_art_of", json!({ "gameId": "x", "more": false })),
        ("fan_art_search", json!({ "name": "x" })),
        ("fan_art_choose", json!({ "gameId": "x", "fanId": null })),
        ("online_news", json!({ "gameId": "x", "until": null })),
        ("folders_view", json!({})),
        (
            "folders_add",
            json!({ "path": "/nope", "kind": "x", "adult": false }),
        ),
        ("folders_remove", json!({ "id": "x" })),
        ("discord_set_enabled", json!({ "enabled": false })),
        ("manager_view", json!({})),
        (
            "manager_add_root",
            json!({ "id": "x", "label": "X", "path": "/nope", "kind": "builds" }),
        ),
        ("manager_relink_root", json!({ "id": "x", "path": "/nope" })),
        ("manager_forget_root", json!({ "id": "x" })),
        (
            "manager_import_build",
            json!({ "gameId": "x", "variant": "original", "baseVersion": "1", "sourceDescription": "d", "rootId": "x" }),
        ),
        (
            "manager_register_in_place",
            json!({ "gameId": "x", "variant": "original", "baseVersion": "1", "sourceDescription": "d" }),
        ),
        ("manager_verify_build", json!({ "buildId": "x" })),
        ("manager_activate_build", json!({ "buildId": "x" })),
        (
            "manager_rollback_slot",
            json!({ "gameId": "x", "slot": "original" }),
        ),
        ("mods_view", json!({})),
        (
            "mods_import",
            json!({ "source": { "game_id": "x", "mod_id": "m", "name": "M", "version": "1", "path": "/nope" }, "rootId": "x" }),
        ),
        (
            "mods_verify",
            json!({ "gameId": "x", "modId": "m", "version": "1" }),
        ),
        (
            "mods_create_profile",
            json!({ "id": "p", "name": "P", "gameId": "x", "buildId": "b" }),
        ),
        (
            "mods_edit_profile",
            json!({ "profileId": "p", "edit": { "action": "rename", "name": "Q" } }),
        ),
        ("mods_plan_deploy", json!({ "profileId": "p" })),
        ("mods_deploy", json!({ "profileId": "p" })),
        ("mods_plan_purge", json!({ "buildId": "b" })),
        ("mods_purge", json!({ "buildId": "b" })),
        ("mods_undo_purge", json!({ "buildId": "b", "purgeId": "x" })),
        ("mods_purge_and_deploy", json!({ "profileId": "p" })),
        ("builder_view", json!({})),
        (
            "builder_save_recipe",
            json!({ "recipe": { "schema": 1, "id": "r", "name": "R", "game_id": "x", "description": "", "steps": [] }, "replaces": null }),
        ),
        ("builder_plan_recipe", json!({ "recipeId": "r" })),
        (
            "builder_run_recipe",
            json!({ "recipeId": "r", "rootId": "x" }),
        ),
        (
            "builder_read_run",
            json!({ "recipeId": "r", "rootId": "x", "runId": "run" }),
        ),
        (
            "builder_verify_run",
            json!({ "recipeId": "r", "rootId": "x", "runId": "run" }),
        ),
        (
            "builder_mod_files",
            json!({ "gameId": "x", "modId": "m", "version": "1", "filter": "" }),
        ),
        ("tools_view", json!({})),
        (
            "tools_register",
            json!({ "request": { "id": "t", "display_name": "T", "version": "1", "exe_path": "/nope",
                                 "redistribution": "unknown", "license_note": "", "source_note": "" } }),
        ),
        ("tools_check", json!({ "id": "t" })),
        (
            "tools_accept_change",
            json!({ "id": "t", "newVersion": "2", "seenSha256": "x" }),
        ),
        (
            "tools_plan_run",
            json!({ "request": { "tool_id": "t", "args": [], "settings": {},
                                 "workspace": { "recipe_id": "r", "root_id": "x", "run_id": "run" } } }),
        ),
        (
            "tools_start_run",
            json!({ "request": { "tool_id": "t", "args": [], "settings": {},
                                 "workspace": { "recipe_id": "r", "root_id": "x", "run_id": "run" } } }),
        ),
        ("tools_poll_run", json!({ "run": 1 })),
        (
            "tools_run_records",
            json!({ "workspace": { "recipe_id": "r", "root_id": "x", "run_id": "run" } }),
        ),
        ("launch_view", json!({})),
        (
            "launch_start",
            json!({ "buildId": "x", "captureOutput": false }),
        ),
        ("launch_refresh", json!({})),
        ("catalogue_view", json!({})),
        ("game_detail", json!({ "gameId": "x" })),
        (
            "catalogue_set_categories",
            json!({ "gameId": "x", "categories": [] }),
        ),
        ("pictures_of", json!({ "gameId": "x" })),
        ("picture_small", json!({ "gameId": "x", "which": null })),
        ("picture_use", json!({ "gameId": "x", "which": null })),
        ("picture_add", json!({})),
        ("pictures_open_folder", json!({ "gameId": "x" })),
    ] {
        // Whatever the answer is, it must not be Tauri's "not registered" refusal.
        let Err(refusal) = shell.call(cmd, args) else {
            continue;
        };
        let refusal = refusal.as_str().unwrap();
        assert!(
            !refusal.contains(&format!("Command {cmd} not found")),
            "{cmd}: {refusal}"
        );
        refusals += 1;
        let log = String::from_utf8_lossy(&LOG.lock().unwrap()).into_owned();
        assert!(
            log.contains(&format!("the page was told: {refusal}")),
            "{cmd}: {refusal}"
        );
    }
    assert!(refusals > 20, "{refusals}");
}

#[test]
fn an_unknown_command_is_refused() {
    let shell = shell(vec![]);
    let refusal = shell.call("format_disk", json!({})).unwrap_err();
    assert!(
        refusal.as_str().unwrap().contains("format_disk"),
        "{refusal}"
    );
}

#[test]
fn app_info_has_the_fields_and_vocabulary_the_page_reads() {
    let info = shell(vec![]).call("app_info", json!({})).unwrap();
    assert_eq!(keys(&info), ["app_root", "install_mode", "name", "version"]);
    assert_eq!(info["name"], "Soups Unified Launcher");
    assert_eq!(info["version"], env!("CARGO_PKG_VERSION"));
    assert!(["standard", "portable"].contains(&info["install_mode"].as_str().unwrap()));
    assert!(!info["app_root"].as_str().unwrap().is_empty());
}

/// At the start, and while a long job runs, the pages that show builds, mods and tools have to wait. Everything else must not.
#[test]
fn questions_that_wait_for_the_manager_do_not_hold_up_the_list_of_games() {
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::time::Duration;

    let dir = tempfile::tempdir().unwrap();
    let (go, wait) = std::sync::mpsc::channel::<()>();
    let opening = Arc::new(AtomicBool::new(true));
    let (_app, webview) = window(AppState::assemble(
        &dir.path().join("library.json"),
        SteamManager::with_parts(Box::new(SteamClosed), Box::new(Opened::default())),
        {
            let opening = opening.clone();
            move |dir: &std::path::Path| {
                let _ = wait.recv_timeout(Duration::from_secs(5));
                opening.store(false, Ordering::SeqCst);
                sul_app::manager::ManagerService::open(dir)
            }
        },
    ));
    // Each question more often than the app has threads for quick answers, so that one kind alone would use them all up.
    let threads = std::thread::available_parallelism().map_or(4, usize::from);
    let mut asked = Vec::new();
    for cmd in [
        "manager_view",
        "mods_view",
        "builder_view",
        "tools_view",
        "launch_view",
    ] {
        for _ in 0..=threads {
            let webview = webview.clone();
            asked.push(std::thread::spawn(move || {
                call(&webview, cmd, json!({})).unwrap()
            }));
        }
    }
    std::thread::sleep(Duration::from_millis(300));
    assert_eq!(call(&webview, "list_games", json!({})).unwrap(), json!([]));
    assert!(
        opening.load(Ordering::SeqCst),
        "the games had to wait for the manager"
    );
    go.send(()).unwrap();
    for question in asked {
        question.join().unwrap();
    }
}

#[test]
fn a_fresh_library_lists_nothing() {
    assert_eq!(shell(vec![]).call("list_games", json!({})), Ok(json!([])));
}

#[test]
fn listed_games_have_exactly_the_fields_the_page_reads() {
    let list = shell(steam_and_gog())
        .call("list_games", json!({}))
        .unwrap();
    let games = list.as_array().unwrap();
    assert_eq!(games.len(), 2);
    for g in games {
        assert_eq!(
            keys(g),
            [
                "adult",
                "adult_by_owner",
                "headline",
                "id",
                "install_dir",
                "kind",
                "launcher",
                "name",
                "present",
                "publisher",
                "source",
                "steam_app_id",
                "store_id"
            ]
        );
    }
    let steam = games.iter().find(|g| g["id"] == "steam-553850").unwrap();
    assert_eq!(steam["source"], "steam");
    assert_eq!(
        steam["steam_app_id"], 553850,
        "a number, not text: the Play button hands it to Steam"
    );
    assert_eq!(steam["present"], true);
    assert_eq!(steam["headline"], "not_investigated");
    let gog = games.iter().find(|g| g["id"] == "gog-1").unwrap();
    assert_eq!(gog["steam_app_id"], Value::Null);
    assert_eq!((&gog["kind"], &gog["adult"]), (&Value::Null, &json!(false)));
}

#[test]
fn one_game_is_marked_for_adults() {
    let shell = shell(steam_and_gog());
    let mark = |id: &str, adult: bool| {
        shell.call(
            "library_mark_adult",
            json!({ "gameId": id, "adult": adult }),
        )
    };
    let marked = mark("gog-1", true).unwrap();
    assert_eq!(marked["id"], "gog-1");
    let whose = |game: &Value| (game["adult"].clone(), game["adult_by_owner"].clone());
    assert_eq!(whose(&marked), (json!(true), json!(true)));
    let games = shell.call("list_games", json!({})).unwrap();
    assert!(games.as_array().unwrap().contains(&marked));
    let back = mark("gog-1", false).unwrap();
    assert_eq!(whose(&back), (json!(false), json!(false)));
    let unknown = json!("no game with id \"nope\" in the library");
    assert_eq!(mark("nope", true), Err(unknown));
}

/// A library that searches `D:\Games`, where [`game`] puts its games. It is made without the command, because the made-up
/// folder is on no drive.
fn shell_with_a_folder(adult: bool) -> Shell {
    let dir = tempfile::tempdir().unwrap();
    let service = LibraryService::open(dir.path().join("library.json")).unwrap();
    service
        .add_folder(&EveryFolder, r"D:\Games", "Puzzle games", adult)
        .unwrap();
    service
        .scan(&Found(vec![game("lib-1", "One", GameSource::Folder, None)]))
        .unwrap();
    shell_in(dir, vec![])
}

/// A disk that has every folder anyone asks for.
struct EveryFolder;

impl sul_launcher::fsys::FileSystem for EveryFolder {
    fn is_dir(&self, _: &std::path::Path) -> bool {
        true
    }
    fn is_file(&self, _: &std::path::Path) -> bool {
        false
    }
    fn read_to_string(&self, _: &std::path::Path) -> std::io::Result<String> {
        Err(std::io::ErrorKind::NotFound.into())
    }
    fn list_dir(
        &self,
        _: &std::path::Path,
    ) -> std::io::Result<Vec<sul_launcher::fsys::DirEntryInfo>> {
        Ok(Vec::new())
    }
}

#[test]
fn added_folders_are_listed_and_their_games_carry_the_kind() {
    let shell = shell_with_a_folder(true);
    let folders = shell.call("folders_view", json!({})).unwrap();
    let folder = &folders.as_array().unwrap()[0];
    assert_eq!(keys(folder), ["adult", "games", "id", "kind", "path"]);
    assert_eq!(folder["path"], r"D:\Games");
    assert_eq!(folder["kind"], "Puzzle games");
    assert_eq!(folder["adult"], true);
    assert_eq!(folder["games"], 1);

    let games = shell.call("list_games", json!({})).unwrap();
    assert_eq!(games[0]["source"], "folder");
    assert_eq!(games[0]["kind"], "Puzzle games");
    assert_eq!(games[0]["adult"], true);
}

#[test]
fn a_folder_is_taken_out_with_its_games() {
    let shell = shell_with_a_folder(false);
    let folders = shell.call("folders_view", json!({})).unwrap();
    let left = shell.call("folders_remove", json!({ "id": folders[0]["id"] }));
    assert_eq!(left, Ok(json!([])));
    assert_eq!(shell.call("list_games", json!({})), Ok(json!([])));
    assert_eq!(
        shell.call("folders_remove", json!({ "id": folders[0]["id"] })),
        Err(json!("SUL does not search this folder"))
    );
}

#[test]
fn a_folder_that_cannot_be_searched_is_refused_in_plain_words() {
    let shell = shell(vec![]);
    for (path, kind, why) in [
        (
            r"D:\",
            "Puzzle games",
            "choose the folder the games are in, not the whole drive",
        ),
        (
            r"D:\SUL surely has no such folder",
            "Puzzle games",
            r"there is no folder D:\SUL surely has no such folder",
        ),
        (
            r"D:\Games",
            " ",
            "say what kind of games are in the folder, in 1 to 40 characters",
        ),
    ] {
        assert_eq!(
            shell.call(
                "folders_add",
                json!({ "path": path, "kind": kind, "adult": false })
            ),
            Err(json!(why))
        );
    }
    assert_eq!(shell.call("folders_view", json!({})), Ok(json!([])));
}

/// Only Windows has folders with a drive letter.
#[cfg(windows)]
#[test]
fn a_real_folder_can_be_added_and_is_searched() {
    let games = tempfile::tempdir().unwrap();
    // GitHub's Windows machines keep the temporary folder on a drive with a letter as well.
    let path = games.path().to_str().unwrap();
    std::fs::create_dir_all(games.path().join("SomeGame-1.0-pc")).unwrap();
    std::fs::write(games.path().join("SomeGame-1.0-pc").join("some.exe"), "").unwrap();

    let shell = shell(vec![]);
    let folders = shell
        .call(
            "folders_add",
            json!({ "path": path, "kind": "Puzzle games", "adult": true }),
        )
        .unwrap();
    assert_eq!(folders[0]["path"], path);
    assert_eq!(folders[0]["adult"], true);
    assert_eq!(folders[0]["games"], 0, "the next scan finds them");

    let scan = shell.call("scan_games_command", json!({})).unwrap();
    let found: Vec<&Value> = scan["games"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|g| g["source"] == "folder")
        .collect();
    assert_eq!(found.len(), 1, "{found:?}");
    assert_eq!(found[0]["name"], "Some Game");
    assert_eq!(found[0]["kind"], "Puzzle games");
    assert_eq!(found[0]["adult"], true);
}

#[test]
fn a_matrix_has_eight_features_in_order_with_the_fields_the_page_reads() {
    let matrix = shell(steam_and_gog())
        .call("get_game_matrix", json!({ "gameId": "steam-553850" }))
        .unwrap();
    assert_eq!(keys(&matrix), ["game_id", "game_name", "headline", "rows"]);
    let rows = matrix["rows"].as_array().unwrap();
    let order: Vec<&str> = rows
        .iter()
        .map(|r| r["feature"].as_str().unwrap())
        .collect();
    assert_eq!(
        order,
        [
            "save_isolation",
            "config_override",
            "steam_headless",
            "controller_remap",
            "overlay",
            "discord_rpc",
            "mods",
            "diagnostics"
        ]
    );
    for row in rows {
        assert_eq!(
            keys(row),
            [
                "can_enable",
                "compatibility",
                "enabled",
                "feature",
                "label",
                "note",
                "status"
            ]
        );
        assert_eq!(row["enabled"], false, "nothing is ticked on a new game");
    }
}

#[test]
fn ticking_is_saved_and_the_answer_is_the_saved_matrix() {
    let shell = shell(steam_and_gog());
    let args =
        |enabled: bool| json!({ "gameId": "steam-553850", "feature": "mods", "enabled": enabled });
    let on = shell.call("update_feature_tick", args(true)).unwrap();
    let mods = |m: &Value| {
        m["rows"]
            .as_array()
            .unwrap()
            .iter()
            .find(|r| r["feature"] == "mods")
            .unwrap()["enabled"]
            .clone()
    };
    assert_eq!(mods(&on), true);
    let read_back = shell
        .call("get_game_matrix", json!({ "gameId": "steam-553850" }))
        .unwrap();
    assert_eq!(mods(&read_back), true, "it was saved, not just echoed");
    let off = shell.call("update_feature_tick", args(false)).unwrap();
    assert_eq!(mods(&off), false);
}

#[test]
fn the_rules_refuse_steam_headless_on_a_game_that_is_not_from_steam() {
    let shell = shell(steam_and_gog());
    let refused = shell
        .call(
            "update_feature_tick",
            json!({ "gameId": "gog-1", "feature": "steam_headless", "enabled": true }),
        )
        .unwrap_err();
    assert!(
        refused.is_string(),
        "errors reach the page as plain text: {refused}"
    );
    let matrix = shell
        .call("get_game_matrix", json!({ "gameId": "gog-1" }))
        .unwrap();
    let row = matrix["rows"]
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["feature"] == "steam_headless")
        .unwrap()
        .clone();
    assert_eq!(row["enabled"], false, "nothing changed");
    assert_eq!(row["compatibility"], "not_applicable");
    assert_eq!(row["can_enable"], false);
}

#[test]
fn unknown_games_and_features_come_back_as_text_that_names_them() {
    let shell = shell(steam_and_gog());
    let e = shell
        .call("get_game_matrix", json!({ "gameId": "nope" }))
        .unwrap_err();
    assert!(e.as_str().unwrap().contains("nope"), "{e}");
    let e = shell
        .call(
            "update_feature_tick",
            json!({ "gameId": "steam-553850", "feature": "teleport", "enabled": true }),
        )
        .unwrap_err();
    assert!(e.as_str().unwrap().contains("teleport"), "{e}");
}

#[test]
fn arguments_must_be_camel_case_and_of_the_right_type() {
    let shell = shell(steam_and_gog());
    // The page sends `gameId`; a snake_case key is not accepted, so a typo cannot silently work.
    assert!(
        shell
            .call("get_game_matrix", json!({ "game_id": "steam-553850" }))
            .is_err()
    );
    assert!(shell.call("get_game_matrix", json!({})).is_err());
    assert!(
        shell
            .call("launch_game_command", json!({ "appId": "480" }))
            .is_err(),
        "text is not a number"
    );
    assert!(
        shell
            .call("launch_game_command", json!({ "appId": -1 }))
            .is_err()
    );
    assert!(
        shell
            .call("launch_game_command", json!({ "appId": 4_294_967_296_u64 }))
            .is_err(),
        "bigger than u32"
    );
    assert!(
        shell.opened.0.lock().unwrap().is_empty(),
        "nothing was started by a malformed request"
    );
}

#[test]
fn play_asks_steam_for_that_app_and_only_that() {
    let shell = shell(vec![]);
    assert_eq!(
        shell.call("launch_game_command", json!({ "appId": 553850 })),
        Ok(Value::Null)
    );
    assert_eq!(*shell.opened.0.lock().unwrap(), ["steam://run/553850"]);
    assert!(
        shell
            .call("launch_game_command", json!({ "appId": 0 }))
            .is_err()
    );
    assert_eq!(shell.opened.0.lock().unwrap().len(), 1);
}

#[cfg(not(windows))]
#[test]
fn scanning_off_windows_says_so_instead_of_returning_an_empty_library() {
    let shell = shell(vec![]);
    for cmd in ["scan_games_command", "look_for_games"] {
        let e = shell.call(cmd, json!({})).unwrap_err();
        assert!(
            e.as_str().unwrap().to_lowercase().contains("windows"),
            "{e}"
        );
    }
}

/// On the Windows runner this scans the real machine through the real command.
#[cfg(windows)]
#[test]
fn scanning_on_windows_answers_with_the_summary_the_page_reads() {
    let shell = shell(vec![]);
    let scan = shell.call("scan_games_command", json!({})).unwrap();
    assert_eq!(
        keys(&scan),
        ["added", "games", "missing", "returned", "updated"]
    );
    let listed = shell.call("list_games", json!({})).unwrap();
    assert_eq!(
        listed, scan["games"],
        "the scan was saved: listing afterwards gives the same games"
    );
    let found = shell.call("look_for_games", json!({}));
    assert_eq!(found, Ok(Value::Null), "nothing is new a moment later");
}

#[test]
fn presence_is_off_until_asked_and_switching_it_off_needs_no_discord() {
    let shell = shell(vec![]);
    assert_eq!(
        shell.call("discord_set_enabled", json!({ "enabled": false })),
        Ok(json!("off"))
    );
    assert_eq!(
        shell.call(
            "discord_set_enabled",
            json!({ "enabled": false, "smallImage": "corner" })
        ),
        Ok(json!("off"))
    );
}

#[test]
fn presence_without_an_application_id_explains_what_is_missing_and_connects_to_nothing() {
    if std::env::var_os("SUL_DISCORD_CLIENT_ID").is_some() {
        return; // On a machine set up for Discord this would really try to connect: not a unit test.
    }
    let e = shell(vec![])
        .call("discord_set_enabled", json!({ "enabled": true }))
        .unwrap_err();
    let text = e.as_str().unwrap();
    assert!(
        text.contains("SUL_DISCORD_CLIENT_ID") && text.contains("docs/discord.md"),
        "{text}"
    );
}

// ---------------------------------------------------------------------------------------------
// Library folders and managed builds
// ---------------------------------------------------------------------------------------------

/// A library whose one game lives in a real folder under `dir`, scanned once so the library lists it.
fn real_game_shell(also_missing: bool) -> (Shell, PathBuf, PathBuf) {
    real_game_shell_with(also_missing, AdapterRegistry::new())
}

fn real_game_shell_with(
    also_missing: bool,
    adapters: AdapterRegistry,
) -> (Shell, PathBuf, PathBuf) {
    let dir = tempfile::tempdir().unwrap();
    let base = dir.path().canonicalize().unwrap();
    let install = base.join("Games").join("Made-up Game");
    std::fs::create_dir_all(install.join("data")).unwrap();
    std::fs::write(install.join("game.exe"), "exe").unwrap();
    std::fs::write(install.join("data/a.bin"), "AAAA").unwrap();
    let store = base.join("store");
    std::fs::create_dir_all(&store).unwrap();
    let mut here = game("gog-1", "Made-up Game", GameSource::Gog, Some("1"));
    here.install_dir = install.clone();
    let mut lost = game("gog-2", "Gone Game", GameSource::Gog, Some("2"));
    lost.install_dir = base.join("Games").join("Gone Game");
    let file = dir.path().join("library.json");
    let service = LibraryService::open(&file).unwrap();
    if also_missing {
        service
            .scan(&Found(vec![here.clone(), lost.clone()]))
            .unwrap();
    }
    service.scan(&Found(vec![here])).unwrap();
    (shell_with(dir, vec![], adapters), install, store)
}

/// How it reads and when it stops is tested where that is written (`sul_launcher::warm`). Here: that the page's questions get there.
#[test]
fn the_page_can_warm_up_games_and_stop() {
    let (shell, ..) = real_game_shell(true);
    let idle = json!({"state": "idle"});
    assert_eq!(shell.call("warm_view", json!({})).unwrap(), idle);
    // A solid drive needs no warm-up, and what a test runs on is not known. The game that is gone is never offered.
    let helped = shell.call("warm_games", json!({})).unwrap();
    assert!([json!([]), json!(["gog-1"])].contains(&helped), "{helped}");

    for (ids, why) in [
        (json!(["gog-1", "gog-2"]), "did not find Gone Game"),
        (json!(["gog-3"]), "no game"),
        (json!([]), "pick a game first"),
    ] {
        let refusal = shell.call("warm_start", json!({ "gameIds": ids }));
        let refusal = refusal.unwrap_err();
        assert!(refusal.as_str().unwrap().contains(why), "{refusal}");
    }
    assert_eq!(shell.call("warm_view", json!({})).unwrap(), idle);

    let view = shell.call("warm_start", json!({ "gameIds": ["gog-1"] }));
    assert_eq!(view.unwrap()["games"][0]["game_id"], "gog-1");
    let view = shell.call("warm_stop", json!({}));
    assert_eq!(view.unwrap()["games"][0]["game_id"], "gog-1");
}

/// How a game is started, and when it has ended, is tested where that is written (`sul_launcher::play`).
#[test]
fn the_page_can_play_a_game_that_no_store_starts() {
    let (shell, install, _) = real_game_shell(true);
    let play = |id: &str, program: Value| {
        shell.call("play_game", json!({ "gameId": id, "program": program }))
    };
    let now = || shell.call("play_now", json!({})).unwrap();
    let ends = || {
        let (program, hold) = shell.computer.started.lock().unwrap().pop().unwrap();
        assert_eq!(now(), json!(["gog-1"]));
        drop(hold);
        while now() != json!([]) {
            std::thread::sleep(Duration::from_millis(5));
        }
        program
    };
    let started = |with| Ok(json!({ "state": "started", "program": with }));

    assert_eq!(now(), json!([]));
    assert_eq!(play("gog-1", json!(null)), started("game.exe"));
    let again = play("gog-1", json!(null));
    assert_eq!(again, Err(json!("Made-up Game is running already")));
    assert_eq!(ends(), install.join("game.exe"));

    std::fs::write(install.join("other.exe"), "exe").unwrap();
    let programs = json!(["game.exe", "other.exe"]);
    assert_eq!(
        play("gog-1", json!(null)),
        Ok(json!({ "state": "unclear", "programs": programs }))
    );
    let all = || shell.call("play_programs", json!({ "gameId": "gog-1" }));
    let with = |now| Ok(json!({ "programs": programs, "now": now }));
    assert_eq!(all(), with(json!(null)));
    assert_eq!(play("gog-1", json!("other.exe")), started("other.exe"));
    assert_eq!(ends(), install.join("other.exe"));
    assert_eq!(all(), with(json!("other.exe")), "it was remembered");
    assert_eq!(play("gog-1", json!(null)), started("other.exe"));
    assert_eq!(ends(), install.join("other.exe"));

    for (id, why) in [("gog-2", "did not find Gone Game"), ("gog-3", "no game")] {
        let refusal = play(id, json!(null)).unwrap_err();
        assert!(refusal.as_str().unwrap().contains(why), "{refusal}");
        let refusal = shell.call("play_programs", json!({ "gameId": id }));
        let refusal = refusal.unwrap_err();
        assert!(refusal.as_str().unwrap().contains(why), "{refusal}");
    }
    let snake = shell.call("play_game", json!({ "game_id": "gog-1", "program": null }));
    assert!(snake.is_err());
}

/// Which games are worth it is tested where that is written (`sul_launcher::fast_drive`). Here: that the page gets the advice about
/// the games of the library, and that Steam opens the one the page asks for.
#[test]
fn the_page_learns_which_games_are_worth_the_fast_drive() {
    const GB: u64 = 1024 * 1024 * 1024;
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("library.json");
    let mut played = game("steam-480", "Played", GameSource::Steam, Some("480"));
    played.install_dir = r"F:\SteamLibrary\steamapps\common\Played".into();
    let library = LibraryService::open(&file).unwrap();
    library.scan(&Found(vec![played])).unwrap();

    let opened = Opened::default();
    let steam = SteamManager::with_parts(Box::new(SteamClosed), Box::new(opened.clone()));
    let state = |apart: bool| {
        AppState::with_steam(&file, steam.clone())
            .with_hours_of(|| {
                let now = std::time::UNIX_EPOCH.elapsed().unwrap().as_secs();
                let mut steam = steam_counted(Path::new("not there"))?;
                steam.games[0].last_played = Some(now);
                Ok(steam)
            })
            .with_drives(Drives {
                libraries: Box::new(|| {
                    let library = |folder: &str, games: &[(u32, u64)]| SteamLibrary {
                        folder: folder.into(),
                        games: games.iter().copied().collect(),
                    };
                    let slow = library(r"F:\SteamLibrary", &[(480, 20 * GB)]);
                    vec![library(r"C:\Steam", &[]), slow]
                }),
                kind_of: Box::new(move |folder| match folder.starts_with(r"C:\Steam") {
                    true => Kind::Solid,
                    false if apart => Kind::Spinning,
                    false => Kind::Unknown,
                }),
                free: Box::new(|_| Some(80 * GB)),
            })
    };
    let ask = |webview: &_| call(webview, "fast_drive", json!({ "utcOffsetMinutes": 0 }));

    let (_app, webview) = window(state(true));
    let advice = ask(&webview).unwrap();
    assert_eq!(
        keys(&advice),
        [
            "drive",
            "fits",
            "free",
            "kept_free",
            "makes_room",
            "too_big"
        ]
    );
    assert_eq!(advice["drive"], "C:");
    let game = &advice["fits"][0];
    assert_eq!(
        (&game["name"], &game["app_id"]),
        (&json!("Played"), &json!(480))
    );

    let show = |app: u32, page: &str| {
        let arguments = json!({ "appId": app, "page": page });
        call(&webview, "show_in_steam", arguments)
    };
    assert_eq!(show(480, "properties"), Ok(Value::Null));
    assert_eq!(show(480, "news"), Ok(Value::Null));
    assert!(show(0, "news").is_err());
    assert!(show(480, "uninstall").is_err());
    let asked = ["steam://gameproperties/480", "steam://updatenews/480"];
    assert_eq!(*opened.0.lock().unwrap(), asked);

    let (_app, webview) = window(state(false));
    assert_eq!(ask(&webview), Ok(Value::Null), "nothing to do");
}

/// How Steam's files are read is tested where that is written (`sul_launcher::registry`).
#[test]
fn the_page_learns_whether_the_newest_version_of_a_game_is_here() {
    let dir = tempfile::tempdir().unwrap();
    let steamapps = dir.path().join("steamapps");
    std::fs::create_dir(&steamapps).unwrap();
    let mut soup = game("steam-480", "Soup", GameSource::Steam, Some("480"));
    soup.install_dir = steamapps.join("common").join("Soup");
    let other = game("gog-1", "Alpha", GameSource::Gog, Some("1"));
    let shell = shell_in(dir, vec![soup, other]);
    let here = |id: &str| shell.call("newest_version", json!({ "gameId": id }));
    assert_eq!(here("steam-480"), Ok(json!(null)));

    // Steam's list says which version is the newest one, and its note beside the game which one is here.
    let lists = shell._dir.path().join("Steam/appcache/appinfo");
    std::fs::create_dir_all(&lists).unwrap();
    std::fs::write(lists.join("appinfo_a9.vdf"), steam_list(9)).unwrap();
    let with = |note: &str| {
        let note = format!(r#""AppState" {{ {note} }}"#);
        std::fs::write(steamapps.join("appmanifest_480.acf"), note).unwrap();
        here("steam-480")
    };
    let old = r#""StateFlags" "4" "buildid" "8""#;
    assert_eq!(with(old), Ok(json!({ "waiting": null })));
    let new = r#""StateFlags" "4" "buildid" "9""#;
    assert_eq!(with(new), Ok(json!("installed")));
    let part = r#""StateFlags" "6" "BytesToDownload" "3000" "BytesDownloaded" "1000""#;
    assert_eq!(with(part), Ok(json!({ "waiting": 2000 })));
    assert_eq!(here("gog-1"), Ok(json!(null)));
}

/// When one is written down is tested where that is written (`sul_launcher::versions`).
#[test]
fn the_page_learns_which_versions_of_a_game_were_here() {
    let mut games = steam_and_gog();
    games[0].steam = Some(SteamAppInfo {
        build_id: Some("9".into()),
        updated: Some(1_760_000_000),
        ..SteamAppInfo::default()
    });
    let shell = shell(games);
    let versions = |id: &str| shell.call("game_versions", json!({ "gameId": id }));
    assert_eq!(
        versions("steam-553850"),
        Ok(json!([{ "name": "9", "since": 1_760_000_000 }]))
    );
    assert_eq!(versions("gog-1"), Ok(json!([])));
}

/// How the reason is found is tested where that is written (`sul_launcher::crashes`).
#[test]
fn the_page_learns_why_the_games_crashed() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("library.json");
    let library = LibraryService::open(&file).unwrap();
    library.scan(&Found(steam_and_gog())).unwrap();
    let state = AppState::with_steam(&file, SteamManager::system());
    let ask = |state: AppState| {
        let (_app, webview) = window(state);
        call(&webview, "crashes_view", json!({}))
    };

    let program = Path::new(&library.games()[0].install_dir).join("Soup.exe");
    let note = format!(
        "<Event><System><EventID>1002</EventID><TimeCreated SystemTime='1970-01-02T00:00:03Z'/></System><EventData><Data>Soup.exe</Data>\
         <Data>1.0</Data><Data>1f</Data><Data>0</Data><Data>5</Data><Data>{}</Data></EventData></Event>",
        program.display()
    );
    let crash = json!({ "at": 86_403, "ran": null, "program": "Soup.exe", "version": "1.0", "why": "stuck", "fault": null });
    let of_game = json!({ "game_id": library.games()[0].id, "crashes": [crash], "same_place": 1, "scattered": false });
    let notes = move || Ok(vec![note.clone()]);
    assert_eq!(
        ask(state.clone().with_crash_notes(notes)),
        Ok(json!([of_game]))
    );

    let locked = || Err(std::io::Error::other("locked"));
    let refused = ask(state.with_crash_notes(locked)).unwrap_err();
    assert!(refused.to_string().contains("locked"), "{refused}");
}

/// What is counted is tested where that is written (`sul_launcher::hours`). Here: that the page gets it, in the shape it reads.
#[test]
fn the_page_gets_the_hours_and_can_delete_them() {
    let shell = shell(steam_and_gog());
    let at = |offset| shell.call("hours_view", json!({ "utcOffsetMinutes": offset }));
    let view = at(0).unwrap();
    assert_eq!(
        keys(&view),
        [
            "account", "games", "marked", "months", "problem", "programs", "since", "years"
        ]
    );
    assert_eq!(
        (&view["problem"], &view["account"]),
        (&json!(null), &json!("One"))
    );
    assert_eq!(view["months"].as_array().unwrap().len(), 12);
    assert_eq!(keys(&view["months"][11]), ["minutes", "month", "year"]);
    assert_eq!(keys(&view["years"][0]), ["games", "year"]);
    assert_eq!(
        view["games"],
        json!([
            {
                "id": "steam-553850", "name": "Helldivers 2", "minutes": 6000, "two_weeks": 120,
                "this_month": 0, "this_year": 0, "last_day": "2025-10-09", "new_version": null,
            },
            {
                "id": "steam-480", "name": null, "minutes": 30, "two_weeks": 0,
                "this_month": 0, "this_year": 0, "last_day": "2025-10-09", "new_version": null,
            },
        ])
    );
    assert_eq!([&view["programs"], &view["marked"]], [&json!([]); 2]);
    let kept = || std::fs::read_to_string(shell._dir.path().join("play-time.json")).unwrap();
    assert!(kept().contains("steam-480"));
    assert_eq!(shell.call("hours_forget", json!({})).unwrap(), json!(null));
    assert!(!kept().contains("steam-480"));

    // Nine hours further west it was still the evening before.
    assert_eq!(at(-540).unwrap()["games"][0]["last_day"], "2025-10-08");
}

/// Which time counts is tested where that is written (`sul_launcher::runs`).
#[test]
fn the_page_gets_the_hours_of_a_game_that_was_started_without_sul() {
    let (shell, install, _) = real_game_shell(true);
    let awake = |n| shell.computer.has_been_awake_for(minutes(n));
    let now = || shell.call("play_now", json!({})).unwrap();
    let played = || {
        let games = shell.hours()["games"].take();
        let games: Vec<Value> = serde_json::from_value(games).unwrap();
        let game = games.into_iter().find(|game| game["id"] == "gog-1");
        game.map(|game| (game["name"].clone(), game["minutes"].clone()))
    };
    let made_up = |minutes: u32| Some((json!("Made-up Game"), json!(minutes)));

    assert_eq!((now(), played()), (json!([]), None));
    shell.computer.shows(install.join("game.exe"), minutes(30));
    awake(100);
    assert_eq!((now(), played()), (json!(["gog-1"]), made_up(30)));
    awake(102);
    assert_eq!(played(), made_up(32), "nothing is held back from the page");

    awake(103);
    shell.call("hours_forget", json!({})).unwrap();
    assert_eq!(played(), None, "the last minute is forgotten as well");
    awake(107);
    assert_eq!(played(), made_up(4), "it still runs");
}

#[test]
fn the_page_is_told_when_the_hours_cannot_be_saved() {
    let (shell, install, _) = real_game_shell(true);
    shell.call("play_now", json!({})).unwrap(); // SUL finds the folders of the games.
    assert_eq!(shell.hours()["problem"], json!(null));
    // From now on a folder has the name of the file, so it cannot be written.
    let file = shell._dir.path().join("play-time.json");
    std::fs::rename(&file, file.with_extension("old")).unwrap();
    std::fs::create_dir(&file).unwrap();
    shell.computer.shows(install.join("game.exe"), minutes(30));
    shell.computer.has_been_awake_for(minutes(30));
    let problem = shell.hours()["problem"].to_string();
    assert!(problem.contains("could not be saved"), "{problem}");
}

/// How Steam's files are read is tested where that is written (`sul_launcher::registry`).
#[test]
fn the_page_gets_the_achievements_and_can_delete_them() {
    let dir = tempfile::tempdir().unwrap();
    let stats = dir.path().join("Steam/appcache/stats");
    std::fs::create_dir_all(&stats).unwrap();
    // Two achievements, SPOON and BOWL, and only the first is unlocked.
    let schema = b"\x00480\0\x00stats\0\x001\0\x00bits\0\x000\0\x01name\0SPOON\0\x08\x001\0\x01name\0BOWL\0\x08\x08\x08\x08\x08\x08";
    let own = b"\x00cache\0\x001\0\x02data\0\x01\0\0\0\x00AchievementTimes\0\x020\0\x05\0\0\0\x08\x08\x08\x08";
    std::fs::write(stats.join("UserGameStatsSchema_480.bin"), schema).unwrap();
    std::fs::write(stats.join("UserGameStats_1001_480.bin"), own).unwrap();

    let shell = shell_in(dir, steam_and_gog());
    let expected = json!({
        "steam-480": { "total": 2, "unlocked": 1, "finished": null, "list": [{ "name": "SPOON", "when": 5 }] },
    });
    let view = || shell.call("achievements_view", json!({})).unwrap();
    assert_eq!(view(), expected);

    let of = |id: &str| {
        let args = json!({ "gameId": id });
        shell.call("achievements_of", args).unwrap()
    };
    let one = |name: &str, when: Option<u32>| json!({ "name": name, "about": null, "when": when, "progress": null });
    let sets = json!([{
        "name": null, "dlc": false, "total": 2, "hidden": 0, "gone": 0,
        "unlocked": [one("SPOON", Some(5))],
        "open": [one("BOWL", None)],
    }]);
    assert_eq!(of("steam-480"), sets);
    for none in ["steam-553850", "gog-1", "steam-../480"] {
        assert_eq!(of(none), json!([]), "{none}");
    }

    let kept = || std::fs::read_to_string(shell._dir.path().join("achievements.json")).unwrap();
    assert!(kept().contains("SPOON"));
    // What SUL counted is deleted all at once.
    shell.call("hours_forget", json!({})).unwrap();
    assert!(!kept().contains("SPOON"));
}

/// How Steam's files are read is tested where that is written (`sul_launcher::registry`).
#[test]
fn the_page_gets_what_steams_store_says_about_a_game() {
    let dir = tempfile::tempdir().unwrap();
    let put = |name: &str, content: &[u8]| {
        let path = dir.path().join("Steam").join(name);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, content).unwrap();
    };
    put("appcache/appinfo/appinfo_a9.vdf", &steam_list(9));
    let names = br#""localization" { "english" { "store_tags" { "122" "RPG" } } }"#;
    put("appcache/localization.vdf", names);
    let about = br#"[["descriptions", { "data": { "strSnippet": "Eat soup.", "strFullDescription": "Eat [b]more[/b]." } }]]"#;
    put("userdata/1001/config/librarycache/480.json", about);
    let soup = game("steam-480", "Soup", GameSource::Steam, Some("480"));
    let shell = shell_in(dir, [steam_and_gog(), vec![soup]].concat());

    let of = |id: &str| shell.call("store_page", json!({ "gameId": id })).unwrap();
    let page = json!({
        "about": "Eat soup.", "text": "Eat [b]more[/b].", "tags": ["RPG"], "features": [38], "controller": null, "systems": [],
        "deck": null, "machine": null, "frame": null, "needs_internet": false, "languages": [],
        "developers": [], "publishers": [], "out": null, "reviews": null, "critics": null,
    });
    assert_eq!(of("steam-480"), page);
    for none in ["steam-553850", "gog-1", "steam-../480"] {
        assert_eq!(of(none), json!(null), "{none}");
    }
    assert_eq!(
        shell.call("steam_tags", json!({})),
        Ok(json!({ "steam-480": ["RPG"] }))
    );
}

/// A picture that the owner adds.
const BY_THE_OWNER: &[u8] = b"\x89PNG\r\n\x1a\n by the owner";

/// Which picture Steam has is tested where that is written (`sul_launcher::pictures`).
#[test]
fn the_page_gets_the_picture_of_a_game_as_it_is() {
    let dir = tempfile::tempdir().unwrap();
    for app in ["553850", "480"] {
        let kept = dir.path().join("Steam/appcache/librarycache").join(app);
        std::fs::create_dir_all(&kept).unwrap();
        std::fs::write(kept.join("header.jpg"), b"\xFF\xD8\xFF by Steam").unwrap();
    }

    let shell = shell_in(dir, steam_and_gog());
    let cover = |id: &str| shell.cover(id);
    assert!(cover("steam-553850").ends_with("by Steam"));
    assert_eq!(cover("gog-1"), "", "there is none");
    for id in ["steam-553850", "gog-1"] {
        shell.add_picture(id, BY_THE_OWNER).unwrap();
        assert!(cover(id).ends_with("by the owner"));
        // The owner moves everything out of the folder.
        let folder = shell._dir.path().join("pictures").join(id);
        std::fs::rename(&folder, folder.with_file_name(format!("moved-{id}"))).unwrap();
        assert!(!cover(id).ends_with("by the owner"));
    }
    assert!(cover("steam-553850").ends_with("by Steam"));
    assert_eq!(cover("gog-1"), "");

    // The pages about the hours show games too that are not installed.
    assert!(cover("steam-480").ends_with("by Steam"));
    assert_eq!(cover("steam-20"), "");
    for id in ["480", "steam-../480", "gog-2"] {
        let unknown = shell.call("game_cover", json!({ "gameId": id }));
        let why = format!("the library has no game {id:?}");
        assert_eq!(unknown, Err(json!(why)));
    }
}

/// How a post is read, and which games there are posts about, is tested where that is written (`sul_net`).
#[test]
fn the_page_reads_what_is_written_on_steam_about_a_game() {
    let shell = shell(steam_and_gog());
    let news = |id: &str, until: Option<u64>| {
        shell.call("online_news", json!({ "gameId": id, "until": until }))
    };
    let line = |kind: &str, text: &str| json!([{ "kind": kind, "depth": 0, "spoiler": false, "text": text }]);
    let patch =
        json!({ "at": 2000, "title": "Patch 1.1", "update": true, "lines": line("point", "Soup") });
    let hello =
        json!({ "at": 1000, "title": "Hello", "update": false, "lines": line("text", "Soon") });
    let with = |posts: Value| {
        Ok(json!({ "state": "here", "app": 553_850, "found": null, "posts": posts, "older": null }))
    };
    assert_eq!(news("steam-553850", None), with(json!([patch, hello])));
    assert_eq!(news("steam-553850", Some(1500)), with(json!([hello])));
    assert_eq!(
        news("gog-1", None),
        Ok(json!({ "state": "nowhere", "why": "no_key" }))
    );
    let heard = shell.internet.heard();
    assert_eq!(heard.len(), 2);
    assert!(heard.iter().all(|heard| heard.to == Place::SteamNews));
}

/// Which game is which, and what can go wrong, is tested where that is written (`sul_net`).
#[test]
fn games_are_looked_up_online_once_the_owner_gave_a_key() {
    let shell = shell(steam_and_gog());
    let call = |cmd: &str, args: Value| shell.call(cmd, args);
    let nothing_yet = json!({
        "key": false, "fan_key": false, "adult_too": true, "known": 0, "unclear": 0, "unknown": 0, "progress": { "state": "idle" }, "problem": null,
    });
    assert_eq!(
        call("online_look_up", json!({ "again": true })),
        Ok(nothing_yet)
    );
    let alpha = json!({ "gameId": "gog-1" });
    let not_asked = json!({ "state": "not_asked", "why": "no_key" });
    assert_eq!(call("online_of", alpha.clone()), Ok(not_asked));
    for (cmd, args) in [
        ("online_search", json!({ "name": "Alpha" })),
        ("online_small_cover", json!({ "cover": "co7" })),
    ] {
        assert_eq!(call(cmd, args), Err(json!("SUL has no key for IGDB")));
    }
    assert_eq!(
        shell.internet.heard().len(),
        0,
        "nothing is asked without a key"
    );

    shell.take_the_key();
    let known = call("online_of", alpha.clone()).unwrap();
    assert_eq!(
        (&known["state"], &known["page"]["name"]),
        (&json!("known"), &json!("Alpha"))
    );
    assert_eq!(
        call("online_cards", json!({})),
        Ok(json!({ "kinds": { "gog-1": ["Puzzle"] }, "unclear": [] }))
    );
    assert!(shell.cover("gog-1").ends_with("/co7.jpg"));

    let hits = call("online_search", json!({ "name": "alpha" })).unwrap();
    assert_eq!(hits.as_array().unwrap().len(), 2);
    let small = ask(
        &shell.webview,
        "online_small_cover",
        json!({ "cover": "co8" }),
    );
    assert!(matches!(small, Ok(InvokeResponseBody::Raw(_))));
    let chosen = call("online_choose", json!({ "gameId": "gog-1", "igdbId": 8 })).unwrap();
    assert_eq!(
        (&chosen["chosen"], &chosen["page"]["id"]),
        (&json!(true), &json!(8))
    );
    assert!(shell.cover("gog-1").ends_with("/co8.jpg"));

    let gone = call("online_remove_key", json!({ "forget": true })).unwrap();
    assert_eq!((&gone["key"], &gone["known"]), (&json!(false), &json!(0)));
    assert_eq!(shell.cover("gog-1"), "");
    assert!(
        shell
            .internet
            .heard()
            .iter()
            .any(|heard| heard.to == Place::IgdbPictures)
    );
}

#[test]
fn a_picture_that_is_here_already_is_not_fetched() {
    let shell = shell(steam_and_gog());
    shell.add_picture("gog-1", BY_THE_OWNER).unwrap();
    shell.take_the_key();
    let heard = shell.internet.heard();
    assert!(heard.len() > 1);
    assert!(heard.iter().all(|heard| heard.to != Place::IgdbPictures));
}

#[test]
fn the_picture_that_the_owner_chooses_counts_more_than_the_one_that_was_fetched() {
    let shell = shell(steam_and_gog());
    shell.take_the_key();
    assert!(shell.cover("gog-1").ends_with("/co7.jpg"));
    shell.add_picture("gog-1", BY_THE_OWNER).unwrap();
    assert!(shell.cover("gog-1").ends_with("by the owner"));
}

/// What makes a picture, and which ones Steam and IGDB have, is tested where that is written (`sul_launcher`, `sul_net`).
#[test]
fn the_owner_chooses_among_official_pictures_and_their_own() {
    let dir = tempfile::tempdir().unwrap();
    let kept = dir.path().join("Steam/appcache/librarycache/553850");
    std::fs::create_dir_all(&kept).unwrap();
    for name in ["library_600x900.jpg", "header.jpg"] {
        let bytes = [b"\xFF\xD8\xFF ", name.as_bytes()].concat();
        std::fs::write(kept.join(name), bytes).unwrap();
    }
    let shell = shell_in(dir, steam_and_gog());
    let id = "steam-553850";
    let upright = json!({ "from": "steam", "file": "library_600x900.jpg" });
    let wide = json!({ "from": "steam", "file": "header.jpg" });
    let mut view = json!({
        "chosen": null, "automatic": "steam", "others": 0, "online": "no_key",
        "tiles": [{ "which": upright, "shows": "upright" }, { "which": wide, "shows": "wide" }],
    });
    assert_eq!(shell.pictures(id), view);
    assert!(
        shell
            .small_picture(id, Value::Null)
            .unwrap()
            .ends_with("library_600x900.jpg")
    );
    assert!(
        shell
            .small_picture(id, wide.clone())
            .unwrap()
            .ends_with("header.jpg")
    );

    view["chosen"] = wide.clone();
    assert_eq!(shell.use_picture(id, wide).unwrap(), view);
    assert!(shell.cover(id).ends_with("header.jpg"));
    // SUL has its own copy, so it stays when Steam throws the picture away.
    std::fs::rename(kept.join("header.jpg"), kept.join("logo.png")).unwrap();
    assert!(shell.cover(id).ends_with("header.jpg"));
    let copy = json!({ "from": "own", "file": "steam-header.jpg" });
    assert_eq!(shell.pictures(id)["chosen"], copy);

    let added = shell.add_picture(id, BY_THE_OWNER).unwrap();
    assert!(shell.cover(id).ends_with("by the owner"));
    let own = added["chosen"].clone();
    assert_eq!(own["from"], "own");
    let tiles = json!([
        { "which": own, "shows": null },
        { "which": copy, "shows": null },
        { "which": upright, "shows": "upright" },
    ]);
    assert_eq!(added["tiles"], tiles);
    assert!(
        shell
            .small_picture(id, own)
            .unwrap()
            .ends_with("by the owner")
    );

    let none = shell.use_picture(id, Value::Null).unwrap();
    assert_eq!((&none["chosen"], &none["tiles"]), (&Value::Null, &tiles));
    assert!(shell.cover(id).ends_with("library_600x900.jpg"));
    // Of another game nothing changed.
    assert_eq!(shell.pictures("gog-1")["tiles"], json!([]));
}

#[test]
fn a_picture_from_igdb_is_fetched_when_the_owner_picks_it() {
    let shell = shell(steam_and_gog());
    let art = json!([{ "id": 1, "image_id": "ar7" }]);
    let alpha = json!({ "id": 7, "name": "Alpha", "cover": { "id": 1, "image_id": "co7" }, "artworks": art });
    shell.internet.has([alpha]);
    shell.take_the_key();
    let (cover, art) = (
        json!({ "from": "igdb", "id": "co7" }),
        json!({ "from": "igdb", "id": "ar7" }),
    );
    let mut view = json!({
        "chosen": null, "automatic": "igdb", "others": 0, "online": "here",
        "tiles": [{ "which": cover, "shows": "cover" }, { "which": art, "shows": "artwork" }],
    });
    assert_eq!(shell.pictures("gog-1"), view);
    shell.internet.heard();
    assert!(
        shell
            .small_picture("gog-1", art.clone())
            .unwrap()
            .contains("screenshot_med/ar7")
    );

    view["chosen"] = art.clone();
    assert_eq!(shell.use_picture("gog-1", art.clone()).unwrap(), view);
    assert!(shell.cover("gog-1").contains("1080p/ar7"));
    assert_eq!(shell.internet.heard().len(), 2);
    // The next time it is here already.
    shell.use_picture("gog-1", Value::Null).unwrap();
    assert!(shell.cover("gog-1").contains("cover_big_2x/co7"));
    shell.use_picture("gog-1", art).unwrap();
    assert!(shell.cover("gog-1").contains("1080p/ar7"));
    assert_eq!(shell.internet.heard().len(), 0);

    // What the owner picked stays theirs, also when SUL is to forget what it found.
    shell
        .call("online_remove_key", json!({ "forget": true }))
        .unwrap();
    let view = shell.pictures("gog-1");
    let kept = json!({ "from": "own", "file": "igdb-ar7.jpg" });
    assert_eq!(
        (&view["chosen"], &view["online"]),
        (&kept, &json!("no_key"))
    );
    assert_eq!(view["automatic"], Value::Null);
}

/// A game as SteamGridDB has it.
fn on_steamgriddb(id: u64, name: &str, pictures: std::ops::RangeInclusive<u64>) -> Value {
    let grids: Vec<Value> = pictures.map(|id| grid(id, 512, 512)).collect();
    json!({ "id": id, "name": name, "types": [], "verified": true, "release_date": 1_600_000_000, "grids": grids })
}

fn fan_art(id: u64) -> Value {
    json!({ "from": "fan_art", "id": id })
}

/// Which game there is which, and what can go wrong, is tested where that is written (`sul_net`).
#[test]
fn fan_art_is_fetched_when_the_owner_picks_it() {
    let shell = shell(steam_and_gog());
    let not_asked = json!({ "state": "not_asked", "why": "no_key" });
    assert_eq!(shell.fan_art("gog-1", false), not_asked);
    assert_eq!(shell.internet.heard().len(), 0);

    shell.take_the_fan_key([on_steamgriddb(5, "Alpha", 1..=60)]);
    let known = shell.fan_art("gog-1", false);
    let game = json!({ "id": 5, "name": "Alpha", "out": 1_600_000_000 });
    assert_eq!(
        (
            &known["state"],
            &known["game"],
            &known["chosen"],
            &known["more"]
        ),
        (&json!("known"), &game, &json!(false), &json!(true))
    );
    assert_eq!(known["pictures"].as_array().unwrap().len(), 50);
    assert_eq!(known["pictures"][6], json!({ "id": 7, "shows": "square" }));
    let more = shell.fan_art("gog-1", true);
    assert_eq!(
        (&more["pictures"][9]["id"], &more["more"]),
        (&json!(60), &json!(false))
    );
    // Nothing of it is a picture that the game has already.
    assert_eq!(shell.pictures("gog-1")["tiles"], json!([]));

    shell.internet.heard();
    let small = shell.small_picture("gog-1", fan_art(60)).unwrap();
    assert!(small.contains(&format!("/thumb/{:032x}.jpg", 60)));
    let view = shell.use_picture("gog-1", fan_art(60)).unwrap();
    let tiles = json!([{ "which": fan_art(60), "shows": null }]);
    assert_eq!((&view["chosen"], &view["tiles"]), (&fan_art(60), &tiles));
    let large = |id: u64| format!("/grid/{id:032x}.png");
    assert!(shell.cover("gog-1").ends_with(&large(60)));
    assert_eq!(shell.internet.heard().len(), 2);
    shell.use_picture("gog-1", fan_art(7)).unwrap();
    assert!(shell.cover("gog-1").ends_with(&large(7)));
    // The owner can see in the folder which is which, and open them: the ending says what is in them.
    let folder = shell._dir.path().join("pictures").join("gog-1");
    for name in ["steamgriddb-60.jpg", "steamgriddb-7.jpg"] {
        assert!(folder.join(name).is_file(), "{name}");
    }

    // Both stay theirs, also without the key, and nothing is fetched for them again.
    shell.use_picture("gog-1", Value::Null).unwrap();
    assert_eq!(shell.cover("gog-1"), "");
    let view = shell.call("fan_art_remove_key", json!({})).unwrap();
    assert_eq!(view["fan_key"], false);
    assert_eq!(shell.fan_art("gog-1", false), not_asked);
    let view = shell.pictures("gog-1");
    assert_eq!(view["tiles"].as_array().unwrap().len(), 2);
    shell.internet.heard();
    for id in [60, 7] {
        let tile = json!({ "which": fan_art(id), "shows": null });
        assert!(view["tiles"].as_array().unwrap().contains(&tile));
        let small = shell.small_picture("gog-1", fan_art(id)).unwrap();
        assert!(small.ends_with(&large(id)));
        shell.use_picture("gog-1", fan_art(id)).unwrap();
        assert!(shell.cover("gog-1").ends_with(&large(id)));
    }
    assert_eq!(shell.internet.heard().len(), 0);
}

#[test]
fn the_fan_art_that_is_here_already_is_told_from_the_owners_own_pictures() {
    let shell = shell(steam_and_gog());
    let folder = shell._dir.path().join("pictures").join("gog-1");
    std::fs::create_dir_all(&folder).unwrap();
    for name in [
        "steamgriddb-7.webp",
        "steamgriddb-7.png",
        "steamgriddb-.png",
        "steamgriddb-7 (2).png",
        "steamgriddb-+7.png",
        "steamgriddb-7.old.png",
    ] {
        std::fs::write(folder.join(name), BY_THE_OWNER).unwrap();
    }
    let view = shell.pictures("gog-1");
    let tiles = view["tiles"].as_array().unwrap();
    let of = |from: &str| {
        tiles
            .iter()
            .filter(|tile| tile["which"]["from"] == from)
            .count()
    };
    assert_eq!((of("own"), of("fan_art"), tiles.len()), (4, 1, 5));
    assert!(tiles.contains(&json!({ "which": fan_art(7), "shows": null })));
}

#[test]
fn the_owner_says_which_game_the_fan_art_is_for() {
    let shell = shell(steam_and_gog());
    let call = |cmd: &str, args: Value| shell.call(cmd, args);
    for (cmd, args) in [
        ("fan_art_search", json!({ "name": "Alpha" })),
        ("fan_art_choose", json!({ "gameId": "gog-1", "fanId": 5 })),
    ] {
        assert_eq!(
            call(cmd, args),
            Err(json!("SUL has no key for SteamGridDB"))
        );
    }
    let refused = call("fan_art_save_key", json!({ "key": ID })).unwrap_err();
    assert!(
        text_of(&refused).starts_with("SteamGridDB does not accept this key."),
        "{refused}"
    );
    let half = call("fan_art_save_key", json!({ "key": "half" })).unwrap_err();
    assert!(
        text_of(&half).starts_with("This is not the whole key"),
        "{half}"
    );

    shell.take_the_fan_key([
        on_steamgriddb(5, "Alpha One", 1..=2),
        on_steamgriddb(6, "Alpha Two", 3..=4),
    ]);
    let several = shell.fan_art("gog-1", false);
    assert_eq!(several["state"], "several");
    assert_eq!(several["hits"][1]["name"], "Alpha Two");
    let hits = call("fan_art_search", json!({ "name": "two" })).unwrap();
    assert_eq!(
        (&hits[0]["id"], hits.as_array().unwrap().len()),
        (&json!(6), 1)
    );

    let chosen = call("fan_art_choose", json!({ "gameId": "gog-1", "fanId": 6 })).unwrap();
    assert_eq!(
        (&chosen["chosen"], &chosen["game"]["id"]),
        (&json!(true), &json!(6))
    );
    assert_eq!(shell.fan_art("gog-1", false), chosen);
    let by_itself = call(
        "fan_art_choose",
        json!({ "gameId": "gog-1", "fanId": null }),
    );
    assert_eq!(by_itself.unwrap(), several);
}

#[test]
fn the_page_learns_why_there_are_no_pictures_from_igdb() {
    let shell = shell(steam_and_gog());
    let online = |id: &str| shell.pictures(id)["online"].clone();
    shell
        .internet
        .has([json!({ "id": 8, "name": "Alpha Zero" })]);
    shell.take_the_key();
    assert_eq!(
        (online("steam-553850"), online("gog-1")),
        (json!("nothing"), json!("unclear"))
    );
    // SUL still knows what it found, but without a key it does not go there.
    shell
        .call("online_choose", json!({ "gameId": "gog-1", "igdbId": 8 }))
        .unwrap();
    assert_eq!(online("gog-1"), "nothing");
    shell
        .call("online_remove_key", json!({ "forget": false }))
        .unwrap();
    assert_eq!(online("gog-1"), "no_key");
}

#[test]
fn a_game_that_is_left_out_online_shows_nothing_from_there() {
    let shell = shell(steam_and_gog());
    shell.take_the_key();
    assert_eq!(shell.pictures("steam-553850")["online"], "nothing");
    assert_eq!(shell.pictures("gog-1")["online"], "here");
    shell.take_the_fan_key([on_steamgriddb(5, "Alpha", 1..=2)]);
    assert_eq!(shell.fan_art("gog-1", false)["state"], "known");
    let adult = json!({ "gameId": "gog-1", "adult": true });
    shell.call("library_mark_adult", adult).unwrap();
    shell
        .call("online_adult_too", json!({ "too": false }))
        .unwrap();
    shell.internet.heard();
    let view = shell.pictures("gog-1");
    assert_eq!(
        (&view["online"], &view["tiles"]),
        (&json!("left_out"), &json!([]))
    );
    let left_out = json!({ "state": "not_asked", "why": "left_out" });
    assert_eq!(shell.fan_art("gog-1", false), left_out);
    for one in [json!({ "from": "igdb", "id": "co7" }), fan_art(1)] {
        for said in [
            shell.small_picture("gog-1", one.clone()).map(Value::from),
            shell.use_picture("gog-1", one),
        ] {
            assert_eq!(said, Err(json!("SUL leaves games for adults out")));
        }
    }
    let choose = json!({ "gameId": "gog-1", "fanId": 5 });
    let said = shell.call("fan_art_choose", choose);
    assert_eq!(said, Err(json!("SUL leaves games for adults out")));
    assert_eq!(shell.internet.heard().len(), 0);
}

#[test]
fn the_page_can_ask_only_for_pictures_that_sul_offered() {
    let shell = shell(steam_and_gog());
    shell.take_the_key();
    shell.take_the_fan_key([on_steamgriddb(5, "Alpha", 1..=2)]);
    shell.fan_art("gog-1", false);
    shell.add_picture("steam-553850", BY_THE_OWNER).unwrap();
    std::fs::write(shell._dir.path().join("secret.png"), BY_THE_OWNER).unwrap();
    for which in [
        json!({ "from": "own", "file": "../../secret.png" }),
        json!({ "from": "own", "file": "gone.png" }),
        json!({ "from": "steam", "file": "header.jpg" }),
        json!({ "from": "steam", "file": "../../../../secret.png" }),
        json!({ "from": "igdb", "id": "co8" }),
        fan_art(3),
        json!({ "from": "elsewhere" }),
    ] {
        for said in [
            shell.small_picture("gog-1", which.clone()).map(Value::from),
            shell.use_picture("gog-1", which.clone()),
        ] {
            let why = said.unwrap_err();
            assert!(text_of(&why).contains("picture"), "{which}: {why}");
        }
    }
    assert!(
        shell
            .use_picture("gog-1", json!({ "from": "nowhere" }))
            .is_err()
    );
    assert_eq!(shell.pictures("gog-1")["chosen"], Value::Null);
}

#[test]
fn only_a_picture_can_be_added_and_only_to_a_game_of_the_library() {
    let shell = shell(steam_and_gog());
    for (id, bytes, word) in [
        ("gog-1", &b"GIF89a"[..], "PNG"),
        ("gog-1", b"", "PNG"),
        ("gog-2", BY_THE_OWNER, "the library has no game"),
        ("../gog-1", BY_THE_OWNER, "the library has no game"),
    ] {
        let why = shell.add_picture(id, bytes).unwrap_err();
        assert!(text_of(&why).contains(word), "{id}: {why}");
    }
    assert!(!shell._dir.path().join("pictures").exists());
    // Without the picture, or without the game.
    let raw = InvokeBody::Raw(BY_THE_OWNER.to_vec());
    let no_game = ask_with(&shell.webview, "picture_add", raw, HeaderMap::new());
    assert!(no_game.is_err());
    assert!(
        shell
            .call("picture_add", json!({ "gameId": "gog-1" }))
            .is_err()
    );
}

/// The folder is named after the game, so an error that names it would put the game into SUL's log.
#[test]
fn an_error_of_the_disk_does_not_say_which_game_it_was() {
    let shell = shell(steam_and_gog());
    // A file lies where the folder belongs.
    std::fs::write(shell._dir.path().join("pictures"), "").unwrap();
    let folder = shell.call("pictures_open_folder", json!({ "gameId": "gog-1" }));
    for said in [folder, shell.add_picture("gog-1", BY_THE_OWNER)] {
        let why = said.unwrap_err();
        let why = text_of(&why);
        assert!(why.starts_with("SUL cannot get at the pictures of this game: "));
        assert!(!why.contains("gog-1"), "{why}");
    }
}

#[test]
fn the_folder_for_the_pictures_of_a_game_is_shown() {
    let shell = shell(steam_and_gog());
    let folder = shell._dir.path().join("pictures").join("gog-1");
    let show = |id: &str| shell.call("pictures_open_folder", json!({ "gameId": id }));
    assert_eq!(show("gog-1"), Ok(Value::Null));
    assert!(folder.is_dir());
    assert!(show("gog-2").is_err());
    assert_eq!(
        *shell.computer.folders.lock().unwrap(),
        std::slice::from_ref(&folder)
    );

    // What the owner puts there can be chosen, and what is no picture is counted.
    std::fs::write(folder.join("fan art.png"), BY_THE_OWNER).unwrap();
    std::fs::write(folder.join("moving.gif"), b"GIF89a").unwrap();
    let fan_art = json!({ "from": "own", "file": "fan art.png" });
    let view = shell.pictures("gog-1");
    assert_eq!(view["tiles"], json!([{ "which": fan_art, "shows": null }]));
    assert_eq!(
        (&view["chosen"], &view["others"]),
        (&Value::Null, &json!(1))
    );
    shell.use_picture("gog-1", fan_art.clone()).unwrap();
    assert!(shell.cover("gog-1").ends_with("by the owner"));
    assert_eq!(shell.pictures("gog-1")["chosen"], fan_art);

    // It counts for as long as it lies there.
    std::fs::rename(folder.join("fan art.png"), folder.join("other.png")).unwrap();
    assert_eq!(shell.pictures("gog-1")["chosen"], Value::Null);
    assert_eq!(shell.cover("gog-1"), "");
}

/// Older versions of SUL took the path of any file.
#[test]
fn a_picture_that_lies_elsewhere_stays_until_the_owner_picks_another() {
    let dir = tempfile::tempdir().unwrap();
    let own = dir.path().join("own.png");
    std::fs::write(&own, BY_THE_OWNER).unwrap();
    let state = dir.path().join("managed");
    let manager = sul_app::manager::ManagerService::open(&state).unwrap();
    manager.set_artwork("gog-1", Some(&own)).unwrap();
    drop(manager);
    let shell = shell_in(dir, steam_and_gog());
    let elsewhere = json!({ "from": "elsewhere" });
    let view = shell.pictures("gog-1");
    assert_eq!(view["chosen"], elsewhere);
    assert_eq!(
        view["tiles"],
        json!([{ "which": elsewhere, "shows": null }])
    );
    assert!(
        shell
            .small_picture("gog-1", elsewhere.clone())
            .unwrap()
            .ends_with("by the owner")
    );
    assert_eq!(shell.use_picture("gog-1", elsewhere).unwrap(), view);

    let none = shell.use_picture("gog-1", Value::Null).unwrap();
    assert_eq!(
        (&none["chosen"], &none["tiles"]),
        (&Value::Null, &json!([]))
    );
    assert!(own.is_file(), "the owner's file is never touched");
}

/// SUL remembers where a picture lies, and the folder with everything of SUL can go to another drive.
#[test]
fn a_picture_is_still_the_one_that_was_picked_when_the_folder_of_sul_moved() {
    let dir = tempfile::tempdir().unwrap();
    let before = dir.path().join("before").join("pictures");
    std::fs::create_dir_all(before.join("gog-1")).unwrap();
    let own = before.join("gog-1").join("own.png");
    std::fs::write(&own, BY_THE_OWNER).unwrap();
    let state = dir.path().join("managed");
    let manager = sul_app::manager::ManagerService::open(&state).unwrap();
    manager.set_artwork("gog-1", Some(&own)).unwrap();
    drop(manager);
    std::fs::rename(before, dir.path().join("pictures")).unwrap();

    let shell = shell_in(dir, steam_and_gog());
    let own = json!({ "from": "own", "file": "own.png" });
    assert_eq!(shell.pictures("gog-1")["chosen"], own);
    assert!(shell.cover("gog-1").ends_with("by the owner"));
}

#[test]
fn all_games_can_be_looked_up_again_and_a_new_picture_comes_then() {
    let shell = shell(steam_and_gog());
    shell.take_the_key();
    let alpha = json!({ "id": 7, "name": "Alpha", "cover": { "id": 4, "image_id": "co70" } });
    shell.internet.has([alpha]);
    let look_up = |again: bool| {
        let view = shell.call("online_look_up", json!({ "again": again }));
        view.unwrap()["progress"]["state"].clone()
    };
    assert_eq!(look_up(false), "idle", "SUL knows them already");
    assert_eq!(look_up(true), "looking");
    shell.wait_for_the_look_up("ended");
    assert!(shell.cover("gog-1").ends_with("/co70.jpg"));
}

#[test]
fn a_look_up_can_be_stopped() {
    let shell = shell(steam_and_gog());
    let (asked, was_asked) = channel::<()>();
    let (go_on, may_go_on) = channel::<()>();
    let (asked, may_go_on) = (Mutex::new(asked), Mutex::new(may_go_on));
    shell.internet.watched(move |heard| {
        if heard.to == Place::Igdb {
            asked.lock().unwrap().send(()).unwrap();
            let _ = may_go_on
                .lock()
                .unwrap()
                .recv_timeout(Duration::from_secs(5));
        }
    });
    let key = json!({ "id": ID, "proof": PROOF });
    shell.call("online_save_key", key).unwrap();
    was_asked.recv_timeout(Duration::from_secs(5)).unwrap();
    shell.call("online_stop", json!({})).unwrap();
    go_on.send(()).unwrap();
    shell.wait_for_the_look_up("idle");
    let heard = shell.internet.heard();
    let questions = heard.iter().filter(|heard| heard.to == Place::Igdb);
    assert_eq!(questions.count(), 1);
}

#[test]
fn games_for_adults_are_left_out_when_the_owner_wants_that() {
    let shell = shell(steam_and_gog());
    let call = |cmd: &str, args: Value| shell.call(cmd, args).unwrap();
    shell.take_the_key();
    call(
        "library_mark_adult",
        json!({ "gameId": "gog-1", "adult": true }),
    );
    assert!(shell.cover("gog-1").ends_with("/co7.jpg"));

    let view = call("online_adult_too", json!({ "too": false }));
    assert_eq!(
        (&view["adult_too"], &view["known"]),
        (&json!(false), &json!(0))
    );
    assert_eq!(shell.cover("gog-1"), "");
    let left_out = json!({ "state": "not_asked", "why": "left_out" });
    let alpha = json!({ "gameId": "gog-1" });
    assert_eq!(call("online_of", alpha), left_out);

    let view = call("online_adult_too", json!({ "too": true }));
    assert_eq!(
        (&view["adult_too"], &view["progress"]["state"]),
        (&json!(true), &json!("looking"))
    );
    shell.wait_for_the_look_up("ended");
    assert!(shell.cover("gog-1").ends_with("/co7.jpg"));
}

#[test]
fn the_owner_is_told_when_a_picture_cannot_be_emptied() {
    let shell = shell(steam_and_gog());
    shell.take_the_key();
    let adult = json!({ "gameId": "gog-1", "adult": true });
    shell.call("library_mark_adult", adult).unwrap();
    // A folder in the place of the file, so it cannot be written.
    let cover = shell._dir.path().join("online-covers").join("gog-1.jpg");
    std::fs::rename(&cover, cover.with_file_name("moved")).unwrap();
    std::fs::create_dir_all(cover.join("in the way")).unwrap();
    let said = shell.call("online_adult_too", json!({ "too": false }));
    let said = said.unwrap_err().as_str().unwrap().to_owned();
    let begins = "SUL could not write down what it found: ";
    assert!(said.starts_with(begins), "{said}");
    assert!(!said.contains("gog-1"), "{said}");
}

#[test]
fn a_game_whose_mark_cannot_be_kept_gets_no_picture() {
    let dir = tempfile::tempdir().unwrap();
    let library = dir.path().join("library.json");
    let grown_up = game("gog-9", "Grown Up", GameSource::Gog, Some("9"));
    let shell = shell_in(dir, [steam_and_gog(), vec![grown_up]].concat());
    shell.call("list_games", json!({})).unwrap();
    // A folder in the place of the file, so it cannot be written.
    std::fs::rename(&library, library.with_file_name("moved.json")).unwrap();
    std::fs::create_dir_all(library.join("in the way")).unwrap();
    shell.take_the_key();
    assert!(shell.cover("gog-1").ends_with("/co7.jpg"));
    assert_eq!(shell.cover("gog-9"), "");
}

#[test]
fn a_game_that_igdb_calls_erotic_is_listed_among_those_for_adults() {
    let shell = shell(steam_and_gog());
    shell.take_the_key();
    let adult = || {
        let games = shell.call("list_games", json!({})).unwrap();
        let games = games.as_array().unwrap();
        let alpha = games.iter().find(|g| g["id"] == "gog-1").unwrap();
        (alpha["adult"].clone(), alpha["adult_by_owner"].clone())
    };
    assert_eq!(adult(), (json!(false), json!(false)));
    let grown_up = json!({ "gameId": "gog-1", "igdbId": 9 });
    shell.call("online_choose", grown_up).unwrap();
    assert_eq!(adult(), (json!(true), json!(false)));
    assert_eq!(shell.cover("gog-1"), "");
    let view = shell.call("online_look_up", json!({ "again": false }));
    assert_eq!(view.unwrap()["progress"]["state"], "looking");
    shell.wait_for_the_look_up("idle");
    assert!(shell.cover("gog-1").ends_with("/co9.jpg"));
}

#[test]
fn the_manager_view_has_exactly_the_fields_the_page_reads() {
    let view = shell(vec![]).call("manager_view", json!({})).unwrap();
    assert_eq!(
        keys(&view),
        ["builds", "interrupted", "retired", "roots", "slots"]
    );
    for k in ["builds", "interrupted", "retired", "roots", "slots"] {
        assert_eq!(view[k], json!([]), "{k}");
    }
}

#[test]
fn a_folder_is_added_listed_with_the_fields_the_page_reads_and_forgotten() {
    let (shell, _install, store) = real_game_shell(false);
    let view = shell
        .call(
            "manager_add_root",
            json!({ "id": "ssd", "label": "Fast drive", "path": store.to_str().unwrap(), "kind": "builds" }),
        )
        .unwrap();
    let roots = view["roots"].as_array().unwrap();
    assert_eq!(roots.len(), 1);
    assert_eq!(
        keys(&roots[0]),
        [
            "free_bytes",
            "id",
            "kind",
            "label",
            "marker_ok",
            "path",
            "present"
        ]
    );
    assert_eq!(roots[0]["kind"], "builds");
    assert_eq!(roots[0]["present"], true);
    assert_eq!(roots[0]["marker_ok"], true);
    assert_eq!(roots[0]["free_bytes"], 500_000_000_000u64);
    assert!(store.join(".sul-root.json").is_file());

    let view = shell
        .call("manager_forget_root", json!({ "id": "ssd" }))
        .unwrap();
    assert_eq!(view["roots"], json!([]));
    assert!(
        store.join(".sul-root.json").is_file(),
        "the folder is left alone"
    );
}

#[test]
fn a_game_is_imported_from_the_library_activated_and_checked_and_the_original_is_never_changed() {
    let (shell, install, store) = real_game_shell(false);
    shell
        .call(
            "manager_add_root",
            json!({ "id": "ssd", "label": "Fast drive", "path": store.to_str().unwrap(), "kind": "builds" }),
        )
        .unwrap();
    let before: Vec<_> = std::fs::read_dir(&install)
        .unwrap()
        .map(|e| e.unwrap().file_name())
        .collect();

    let built = shell
        .call(
            "manager_import_build",
            json!({ "gameId": "gog-1", "variant": "original", "baseVersion": "1.0.0",
                    "sourceDescription": "my own install", "rootId": "ssd" }),
        )
        .unwrap();
    assert_eq!(keys(&built), ["build_id", "view"]);
    let id = built["build_id"].as_str().unwrap().to_owned();
    let record = &built["view"]["builds"][0];
    assert_eq!(
        keys(record),
        [
            "active", "game_id", "id", "location", "slot", "state", "variant"
        ]
    );
    assert_eq!(record["state"], "ready");
    assert_eq!(record["active"], false);
    assert_eq!(record["location"]["kind"], "managed");

    let view = shell
        .call("manager_activate_build", json!({ "buildId": id }))
        .unwrap();
    assert_eq!(view["builds"][0]["active"], true);
    assert_eq!(view["slots"].as_array().unwrap().len(), 1);

    let checked = shell
        .call("manager_verify_build", json!({ "buildId": id }))
        .unwrap();
    assert_eq!(keys(&checked), ["check", "view"]);
    assert_eq!(checked["check"]["state"], "ready");
    assert_eq!(
        keys(&checked["check"]["report"]),
        ["extra", "missing", "modified"]
    );

    let after: Vec<_> = std::fs::read_dir(&install)
        .unwrap()
        .map(|e| e.unwrap().file_name())
        .collect();
    assert_eq!(
        before, after,
        "nothing was added to or removed from the original"
    );
    assert_eq!(
        std::fs::read_to_string(install.join("data/a.bin")).unwrap(),
        "AAAA"
    );
}

#[test]
fn a_named_variant_and_a_register_in_place_use_the_shapes_the_page_sends() {
    let (shell, _install, store) = real_game_shell(false);
    shell
        .call(
            "manager_add_root",
            json!({ "id": "ssd", "label": "Fast drive", "path": store.to_str().unwrap(), "kind": "builds" }),
        )
        .unwrap();
    let built = shell
        .call(
            "manager_import_build",
            json!({ "gameId": "gog-1", "variant": { "custom": "tuned" }, "baseVersion": "1.0.0",
                    "sourceDescription": "d", "rootId": "ssd" }),
        )
        .unwrap();
    assert_eq!(built["view"]["builds"][0]["slot"], "tuned");

    let placed = shell
        .call(
            "manager_register_in_place",
            json!({ "gameId": "gog-1", "variant": "legacy", "baseVersion": "1.0.0", "sourceDescription": "d" }),
        )
        .unwrap();
    let in_place = placed["view"]["builds"]
        .as_array()
        .unwrap()
        .iter()
        .find(|b| b["id"] == placed["build_id"])
        .unwrap();
    assert_eq!(in_place["location"]["kind"], "external_install");
    assert_eq!(
        in_place["slot"], "legacy",
        "the slot the page chose is the slot recorded"
    );
}

#[test]
fn a_game_the_library_does_not_have_or_did_not_find_is_refused_and_nothing_is_copied() {
    let (shell, _install, store) = real_game_shell(true);
    shell
        .call(
            "manager_add_root",
            json!({ "id": "ssd", "label": "Fast drive", "path": store.to_str().unwrap(), "kind": "builds" }),
        )
        .unwrap();
    for (game_id, expect) in [("nope", "no game"), ("gog-2", "did not find")] {
        let refusal = shell
            .call(
                "manager_import_build",
                json!({ "gameId": game_id, "variant": "original", "baseVersion": "1",
                        "sourceDescription": "d", "rootId": "ssd" }),
            )
            .unwrap_err();
        assert!(refusal.as_str().unwrap().contains(expect), "{refusal}");
        let refusal = shell
            .call(
                "manager_register_in_place",
                json!({ "gameId": game_id, "variant": "original", "baseVersion": "1", "sourceDescription": "d" }),
            )
            .unwrap_err();
        assert!(refusal.as_str().unwrap().contains(expect), "{refusal}");
    }
    let view = shell.call("manager_view", json!({})).unwrap();
    assert_eq!(view["builds"], json!([]));
    let files: Vec<_> = std::fs::read_dir(&store)
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    assert_eq!(
        files,
        [".sul-root.json"],
        "only the marker is in the folder"
    );
}

#[test]
fn the_librarys_install_folders_are_protected_so_a_root_inside_one_is_refused() {
    let (shell, install, _store) = real_game_shell(false);
    let refusal = shell
        .call(
            "manager_add_root",
            json!({ "id": "bad", "label": "Bad", "path": install.join("data").to_str().unwrap(), "kind": "builds" }),
        )
        .unwrap_err();
    assert!(
        refusal.as_str().unwrap().to_lowercase().contains("protect"),
        "{refusal}"
    );
    assert!(!install.join("data/.sul-root.json").exists());
}

#[test]
fn a_refusal_reaches_the_page_as_plain_text_and_the_arguments_must_be_camel_case() {
    let shell = shell(vec![]);
    let refusal = shell
        .call(
            "manager_add_root",
            json!({ "id": "x", "label": "X", "path": "/this/is/not/there", "kind": "builds" }),
        )
        .unwrap_err();
    assert!(refusal.is_string(), "{refusal}");

    let bad = shell
        .call(
            "manager_import_build",
            json!({ "game_id": "x", "variant": "original", "base_version": "1",
                    "source_description": "d", "root_id": "x" }),
        )
        .unwrap_err();
    assert!(bad.as_str().unwrap().contains("gameId"), "{bad}");
    let bad_kind = shell
        .call(
            "manager_add_root",
            json!({ "id": "x", "label": "X", "path": "/p", "kind": "everything" }),
        )
        .unwrap_err();
    assert!(bad_kind.is_string(), "{bad_kind}");
}

#[test]
fn a_moved_folder_is_found_again_through_the_relink_command() {
    let (shell, _install, store) = real_game_shell(false);
    shell
        .call(
            "manager_add_root",
            json!({ "id": "ssd", "label": "Fast drive", "path": store.to_str().unwrap(), "kind": "builds" }),
        )
        .unwrap();
    let moved = store.with_file_name("store-moved");
    std::fs::rename(&store, &moved).unwrap();
    let view = shell.call("manager_view", json!({})).unwrap();
    assert_eq!(view["roots"][0]["present"], false);

    // A folder that is not it is refused, and the list is as it was.
    let other = store.with_file_name("some-other-folder");
    std::fs::create_dir(&other).unwrap();
    let refusal = shell
        .call(
            "manager_relink_root",
            json!({ "id": "ssd", "path": other.to_str().unwrap() }),
        )
        .unwrap_err();
    assert!(refusal.is_string(), "{refusal}");
    assert!(
        !other.join(".sul-root.json").exists(),
        "nothing is written there"
    );

    let view = shell
        .call(
            "manager_relink_root",
            json!({ "id": "ssd", "path": moved.to_str().unwrap() }),
        )
        .unwrap();
    assert_eq!(view["roots"][0]["present"], true);
    assert_eq!(view["roots"][0]["marker_ok"], true);
    assert_eq!(view["roots"][0]["path"], moved.to_str().unwrap());
}

#[test]
fn a_slot_is_rolled_back_through_the_command_to_the_build_that_was_active_before() {
    let (shell, _install, store) = real_game_shell(false);
    shell
        .call(
            "manager_add_root",
            json!({ "id": "ssd", "label": "Fast drive", "path": store.to_str().unwrap(), "kind": "builds" }),
        )
        .unwrap();
    let mut ids = Vec::new();
    for version in ["1.0.0", "1.0.1"] {
        let built = shell
            .call(
                "manager_import_build",
                json!({ "gameId": "gog-1", "variant": "original", "baseVersion": version,
                        "sourceDescription": "d", "rootId": "ssd" }),
            )
            .unwrap();
        let id = built["build_id"].as_str().unwrap().to_owned();
        shell
            .call("manager_activate_build", json!({ "buildId": id }))
            .unwrap();
        ids.push(id);
    }
    let active_of = |view: &Value| -> Vec<String> {
        view["builds"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|b| b["active"] == true)
            .map(|b| b["id"].as_str().unwrap().to_owned())
            .collect()
    };
    let now = shell.call("manager_view", json!({})).unwrap();
    assert_eq!(active_of(&now), [ids[1].clone()]);
    assert_eq!(now["slots"][0]["history"].as_array().unwrap().len(), 1);

    let view = shell
        .call(
            "manager_rollback_slot",
            json!({ "gameId": "gog-1", "slot": "original" }),
        )
        .unwrap();
    assert_eq!(active_of(&view), [ids[0].clone()]);

    // Nothing earlier is left to go back to: refused as text.
    let refusal = shell
        .call(
            "manager_rollback_slot",
            json!({ "gameId": "gog-1", "slot": "original" }),
        )
        .unwrap_err();
    assert!(refusal.is_string(), "{refusal}");
}

#[test]
fn a_game_found_by_a_scan_is_protected_at_once_so_a_root_inside_it_is_refused() {
    use tauri::Manager;
    for by_itself in [false, true] {
        // The library starts empty, so only the protection after the scan can know this folder.
        let shell = shell(vec![]);
        let base = shell._dir.path().canonicalize().unwrap();
        let install = base.join("Games").join("Found Later");
        std::fs::create_dir_all(install.join("data")).unwrap();
        let mut found = game("gog-9", "Found Later", GameSource::Gog, Some("9"));
        found.install_dir = install.clone();
        let (state, scanner) = (shell._app.state::<AppState>(), Found(vec![found]));
        if by_itself {
            state.look_with(&scanner).unwrap().unwrap();
        } else {
            state.scan_with(&scanner).unwrap();
        }

        let refusal = shell
            .call(
                "manager_add_root",
                json!({ "id": "bad", "label": "Bad", "path": install.join("data").to_str().unwrap(), "kind": "builds" }),
            )
            .unwrap_err();
        assert!(
            refusal.as_str().unwrap().to_lowercase().contains("protect"),
            "{refusal}"
        );
        assert!(!install.join("data/.sul-root.json").exists());
    }
}

// ---- Mods (old spec 2.1) ----

/// A made-up adapter for the made-up game of `real_game_shell`. It is not a real game's adapter.
struct TinyAdapter;

impl GameAdapter for TinyAdapter {
    fn id(&self) -> &str {
        "gog-1"
    }
    fn display_name(&self) -> &str {
        "Made-up Game"
    }
    fn version(&self) -> &str {
        "0.0-test"
    }
    fn recognise(&self, _folder: &std::path::Path) -> sul_core::Result<Recognition> {
        Ok(Recognition::not_this_game(
            "a test adapter recognises nothing",
        ))
    }
    fn launch_plan(&self, _dir: &std::path::Path, _v: &str) -> sul_core::Result<LaunchPlan> {
        Err(sul_core::Error::Invalid(
            "a test adapter does not launch".into(),
        ))
    }
    fn mod_layout(&self) -> ModLayout {
        ModLayout {
            allowed_prefixes: vec!["data".into(), "mods".into()],
            forbidden_prefixes: vec!["data/anticheat".into()],
            case_insensitive: true,
        }
    }
    fn capabilities(&self) -> Vec<CapabilityEntry> {
        vec![]
    }
}

fn tiny_adapters() -> AdapterRegistry {
    let mut a = AdapterRegistry::new();
    a.register(Box::new(TinyAdapter)).unwrap();
    a
}

/// A shell with a build folder, a mod folder, an experimental build of the made-up game and a mod folder on disk.
/// Returns the shell, the original install, the build's id and the folder the mod came from.
fn mods_shell(adapters: AdapterRegistry) -> (Shell, PathBuf, String, PathBuf) {
    let (shell, install, store) = real_game_shell_with(false, adapters);
    let base = store.parent().unwrap().to_path_buf();
    let modlib = base.join("modlib");
    std::fs::create_dir_all(&modlib).unwrap();
    for (id, label, path, kind) in [
        ("ssd", "Fast drive", &store, "builds"),
        ("modlib", "Mod library", &modlib, "mods"),
    ] {
        shell
            .call(
                "manager_add_root",
                json!({ "id": id, "label": label, "path": path.to_str().unwrap(), "kind": kind }),
            )
            .unwrap();
    }
    let built = shell
        .call(
            "manager_import_build",
            json!({ "gameId": "gog-1", "variant": "experimental", "baseVersion": "1.0.0",
                    "sourceDescription": "my own install", "rootId": "ssd" }),
        )
        .unwrap();
    let build = built["build_id"].as_str().unwrap().to_owned();
    let src = base.join("mod_src");
    std::fs::create_dir_all(src.join("data")).unwrap();
    std::fs::create_dir_all(src.join("mods")).unwrap();
    std::fs::write(src.join("data/a.bin"), "NEW-A").unwrap();
    std::fs::write(src.join("mods/ui.txt"), "ui").unwrap();
    (shell, install, build, src)
}

fn import_mod_and_make_profile(shell: &Shell, build: &str, src: &std::path::Path) -> Value {
    shell
        .call(
            "mods_import",
            json!({ "source": { "game_id": "gog-1", "mod_id": "ui", "name": "UI mod", "version": "1.0",
                                "requires": [], "compatible_versions": ["1.0.0"],
                                "source": "made by hand", "license_note": "mine",
                                "path": src.to_str().unwrap() },
                    "rootId": "modlib" }),
        )
        .unwrap();
    shell
        .call(
            "mods_create_profile",
            json!({ "id": "main", "name": "Main", "gameId": "gog-1", "buildId": build }),
        )
        .unwrap();
    shell
        .call(
            "mods_edit_profile",
            json!({ "profileId": "main",
                    "edit": { "action": "add_mod", "mod_id": "ui", "version": "1.0", "position": null } }),
        )
        .unwrap()
}

fn managed_file(shell: &Shell, build: &str, rel: &str) -> PathBuf {
    // The build's folder is the one inside the build library that holds the made-up game's executable.
    let view = shell.call("manager_view", json!({})).unwrap();
    let rec = view["builds"]
        .as_array()
        .unwrap()
        .iter()
        .find(|b| b["id"] == build)
        .unwrap();
    let root = &rec["location"]["root_id"];
    let roots = view["roots"].as_array().unwrap();
    let root_path = roots.iter().find(|r| &r["id"] == root).unwrap()["path"]
        .as_str()
        .unwrap()
        .to_owned();
    PathBuf::from(root_path)
        .join(rec["location"]["dir"].as_str().unwrap())
        .join(rel)
}

#[test]
fn the_mods_view_has_exactly_the_fields_the_page_reads() {
    let view = shell(vec![]).call("mods_view", json!({})).unwrap();
    assert_eq!(
        keys(&view),
        [
            "builds",
            "deployable_games",
            "mod_roots",
            "mods",
            "profiles"
        ]
    );
    for k in [
        "builds",
        "deployable_games",
        "mod_roots",
        "mods",
        "profiles",
    ] {
        assert_eq!(view[k], json!([]), "{k}");
    }
}

#[test]
fn a_mod_is_imported_put_in_a_profile_deployed_purged_and_undone_through_the_commands() {
    let (shell, install, build, src) = mods_shell(tiny_adapters());
    let view = import_mod_and_make_profile(&shell, &build, &src);

    assert_eq!(view["deployable_games"], json!(["gog-1"]));
    let m = &view["mods"][0];
    assert_eq!(
        keys(m),
        [
            "compatible_versions",
            "file_count",
            "game_id",
            "imported_unix",
            "license_note",
            "mod_id",
            "name",
            "requires",
            "root_id",
            "source",
            "total_bytes",
            "version"
        ]
    );
    assert_eq!(
        (m["file_count"].as_u64(), m["total_bytes"].as_u64()),
        (Some(2), Some(7))
    );
    let p = &view["profiles"][0];
    assert_eq!(
        keys(p),
        [
            "build_id",
            "config",
            "created_unix",
            "game_id",
            "id",
            "mods",
            "name",
            "notes",
            "problems",
            "updated_unix"
        ]
    );
    assert_eq!(keys(&p["mods"][0]), ["enabled", "mod_id", "version"]);
    assert_eq!(
        keys(&view["mod_roots"][0]),
        [
            "free_bytes",
            "id",
            "kind",
            "label",
            "marker_ok",
            "path",
            "present"
        ]
    );
    assert_eq!(
        keys(&view["builds"][0]),
        [
            "build_id",
            "deployment",
            "error",
            "game_id",
            "history",
            "slot",
            "undoable_purge"
        ]
    );
    assert_eq!(
        view["builds"][0]["slot"], "experimental",
        "the page names a build by its slot"
    );

    let a_bin = managed_file(&shell, &build, "data/a.bin");
    let checked = shell
        .call(
            "mods_verify",
            json!({ "gameId": "gog-1", "modId": "ui", "version": "1.0" }),
        )
        .unwrap();
    assert_eq!(keys(&checked), ["report", "view"]);
    assert_eq!(keys(&checked["report"]), ["extra", "missing", "modified"]);

    // The preview.
    let plan = shell
        .call("mods_plan_deploy", json!({ "profileId": "main" }))
        .unwrap();
    assert_eq!(
        keys(&plan),
        ["build_id", "files", "problems", "profile_id", "total_bytes"]
    );
    assert_eq!(plan["problems"], json!([]));
    assert_eq!(
        keys(&plan["files"][0]),
        [
            "action",
            "mod_id",
            "mod_version",
            "overrides",
            "path",
            "replaces",
            "sha256",
            "size"
        ]
    );
    assert_eq!(
        std::fs::read_to_string(&a_bin).unwrap(),
        "AAAA",
        "a preview changes nothing"
    );

    // The deploy.
    let deployed = shell
        .call("mods_deploy", json!({ "profileId": "main" }))
        .unwrap();
    assert_eq!(keys(&deployed), ["report", "view"]);
    assert_eq!(
        keys(&deployed["report"]),
        ["added", "deployment_id", "kept", "replaced", "warnings"]
    );
    assert_eq!(deployed["report"]["replaced"], json!(["data/a.bin"]));
    assert_eq!(std::fs::read_to_string(&a_bin).unwrap(), "NEW-A");
    let dep = &deployed["view"]["builds"][0]["deployment"];
    assert_eq!(
        keys(dep),
        [
            "files",
            "finished_unix",
            "id",
            "profile_id",
            "profile_name",
            "started_unix",
            "status"
        ]
    );
    assert_eq!(dep["status"], "deployed");

    // The purge preview, then the purge.
    let pp = shell
        .call("mods_plan_purge", json!({ "buildId": build }))
        .unwrap();
    assert_eq!(keys(&pp), ["build_id", "deployment", "items"]);
    assert_eq!(
        keys(&pp["items"][0]),
        ["action", "detail", "mod_id", "path"]
    );
    assert_eq!(std::fs::read_to_string(&a_bin).unwrap(), "NEW-A");
    let purged = shell
        .call("mods_purge", json!({ "buildId": build }))
        .unwrap();
    assert_eq!(
        keys(&purged["report"]),
        [
            "forgotten",
            "left",
            "purge_id",
            "recovery_dir",
            "removed",
            "restored"
        ]
    );
    assert_eq!(std::fs::read_to_string(&a_bin).unwrap(), "AAAA");
    let undoable = &purged["view"]["builds"][0]["undoable_purge"];
    assert_eq!(keys(undoable), ["files", "id", "profile_name", "unix"]);

    // The undo.
    let purge_id = purged["report"]["purge_id"].as_str().unwrap().to_owned();
    let undone = shell
        .call(
            "mods_undo_purge",
            json!({ "buildId": build, "purgeId": purge_id }),
        )
        .unwrap();
    assert_eq!(
        keys(&undone["report"]),
        ["originals_moved_aside_again", "put_back"]
    );
    assert_eq!(std::fs::read_to_string(&a_bin).unwrap(), "NEW-A");

    // Purge & Deploy.
    let both = shell
        .call("mods_purge_and_deploy", json!({ "profileId": "main" }))
        .unwrap();
    assert_eq!(keys(&both["report"]), ["deploy", "purge"]);
    assert_eq!(std::fs::read_to_string(&a_bin).unwrap(), "NEW-A");

    assert_eq!(
        std::fs::read_to_string(install.join("data/a.bin")).unwrap(),
        "AAAA",
        "the original install is never changed"
    );
}

#[test]
fn with_no_adapter_nothing_is_deployed_and_the_refusal_says_why() {
    let (shell, _install, build, src) = mods_shell(AdapterRegistry::new());
    let view = import_mod_and_make_profile(&shell, &build, &src);
    assert_eq!(view["deployable_games"], json!([]));
    for cmd in ["mods_plan_deploy", "mods_deploy", "mods_purge_and_deploy"] {
        let e = shell.call(cmd, json!({ "profileId": "main" })).unwrap_err();
        assert!(e.as_str().unwrap().contains("no adapter"), "{cmd}: {e}");
    }
    let a_bin = managed_file(&shell, &build, "data/a.bin");
    assert_eq!(std::fs::read_to_string(a_bin).unwrap(), "AAAA");
}

#[test]
fn profile_edits_use_a_tagged_object_and_refusals_reach_the_page_as_text() {
    let (shell, _install, build, src) = mods_shell(tiny_adapters());
    import_mod_and_make_profile(&shell, &build, &src);
    for (edit, expect) in [
        (
            json!({ "action": "set_enabled", "mod_id": "ui", "enabled": false }),
            None,
        ),
        (
            json!({ "action": "move", "mod_id": "ui", "to_index": 0 }),
            None,
        ),
        (
            json!({ "action": "set_config", "key": "volume", "value": "3" }),
            None,
        ),
        (
            json!({ "action": "set_config", "key": "volume", "value": null }),
            None,
        ),
        (json!({ "action": "notes", "notes": "hello" }), None),
        (
            json!({ "action": "remove_mod", "mod_id": "ghost" }),
            Some("not in this profile"),
        ),
    ] {
        let r = shell.call(
            "mods_edit_profile",
            json!({ "profileId": "main", "edit": edit }),
        );
        match expect {
            None => {
                r.unwrap();
            }
            Some(text) => assert!(r.unwrap_err().as_str().unwrap().contains(text)),
        }
    }
    // An unknown action, and arguments spelled in snake case, are refused.
    assert!(
        shell
            .call(
                "mods_edit_profile",
                json!({ "profileId": "main", "edit": { "action": "explode" } })
            )
            .is_err()
    );
    assert!(
        shell
            .call("mods_deploy", json!({ "profile_id": "main" }))
            .is_err()
    );
    let e = shell
        .call(
            "mods_import",
            json!({ "source": { "game_id": "gog-1" }, "rootId": "modlib" }),
        )
        .unwrap_err();
    assert!(e.is_string(), "{e}");
}

#[test]
fn a_mod_import_from_a_folder_that_is_not_there_is_refused_as_text_and_adds_nothing() {
    let (shell, _install, _build, src) = mods_shell(tiny_adapters());
    let e = shell
        .call(
            "mods_import",
            json!({ "source": { "game_id": "gog-1", "mod_id": "ui", "name": "UI", "version": "1.0",
                                "path": src.join("nope").to_str().unwrap() },
                    "rootId": "modlib" }),
        )
        .unwrap_err();
    assert!(e.is_string(), "{e}");
    assert_eq!(
        shell.call("mods_view", json!({})).unwrap()["mods"],
        json!([])
    );
}

/// A recipe that layers the mod `ui` and changes the first byte of `data/a.bin` ("NEW-A") from N to O.
fn a_recipe(sha: &str) -> Value {
    json!({
        "schema": 1, "id": "brighter", "name": "Brighter UI", "game_id": "gog-1",
        "description": "the ui mod with one byte changed",
        "steps": [
            { "op": "layer_mod", "mod_id": "ui", "version": "1.0", "into": "" },
            { "op": "patch_file", "path": "data/a.bin", "patch": {
                "id": "n-to-o", "description": "N becomes O", "expect_sha256": sha,
                "hunks": [ { "offset": 0, "old_hex": "4e", "new_hex": "4f" } ] } }
        ]
    })
}

const BUILDER_VIEW_KEYS: [&str; 5] = [
    "deployable_games",
    "mod_roots",
    "mods",
    "recipes",
    "run_errors",
];

#[test]
fn the_builder_view_has_exactly_the_fields_the_page_reads() {
    let view = shell(vec![]).call("builder_view", json!({})).unwrap();
    assert_eq!(keys(&view), BUILDER_VIEW_KEYS);
    for k in BUILDER_VIEW_KEYS {
        assert_eq!(view[k], json!([]), "{k}");
    }
}

#[test]
fn a_recipe_is_saved_changed_planned_run_read_and_checked_through_the_commands() {
    let (shell, _install, build, src) = mods_shell(tiny_adapters());
    import_mod_and_make_profile(&shell, &build, &src);
    let modlib = src.parent().unwrap().join("modlib");

    // The hash a patch needs comes from the command made for that.
    let files = shell
        .call(
            "builder_mod_files",
            json!({ "gameId": "gog-1", "modId": "ui", "version": "1.0", "filter": "A.BIN" }),
        )
        .unwrap();
    assert_eq!(keys(&files), ["files", "matching", "total"]);
    assert_eq!(
        (files["matching"].as_u64(), files["total"].as_u64()),
        (Some(1), Some(2))
    );
    assert_eq!(keys(&files["files"][0]), ["path", "sha256", "size"]);
    assert_eq!(files["files"][0]["path"], "data/a.bin");
    let sha = files["files"][0]["sha256"].as_str().unwrap().to_owned();

    // Saving reads no mod and writes only the list.
    let view = shell
        .call(
            "builder_save_recipe",
            json!({ "recipe": a_recipe(&sha), "replaces": null }),
        )
        .unwrap();
    assert_eq!(keys(&view), BUILDER_VIEW_KEYS);
    assert_eq!(view["deployable_games"], json!(["gog-1"]));
    assert_eq!(view["mods"].as_array().unwrap().len(), 1);
    let saved = &view["recipes"][0];
    assert_eq!(
        keys(saved),
        ["has_runtime_code", "recipe", "runs", "sha256"]
    );
    assert_eq!(saved["has_runtime_code"], false);
    assert_eq!(saved["runs"], json!([]));
    let first_sha = saved["sha256"].as_str().unwrap().to_owned();
    assert!(
        !modlib.join(".workspaces").exists(),
        "saving made no workspace"
    );

    // The preview writes nothing.
    let plan = shell
        .call("builder_plan_recipe", json!({ "recipeId": "brighter" }))
        .unwrap();
    assert_eq!(
        keys(&plan),
        [
            "files",
            "inputs",
            "output_sha256",
            "patches",
            "problems",
            "recipe_sha256",
            "total_bytes",
            "warnings"
        ]
    );
    assert_eq!(plan["problems"], json!([]));
    assert_eq!(plan["files"].as_array().unwrap().len(), 2);
    assert_eq!(plan["recipe_sha256"], first_sha.as_str());
    assert!(
        !modlib.join(".workspaces").exists(),
        "a preview wrote nothing"
    );

    // The run builds a new folder in the mod library's workspace.
    let ran = shell
        .call(
            "builder_run_recipe",
            json!({ "recipeId": "brighter", "rootId": "modlib" }),
        )
        .unwrap();
    assert_eq!(keys(&ran), ["record", "view"]);
    let record = &ran["record"];
    assert_eq!(
        keys(record),
        [
            "files",
            "inputs",
            "output_sha256",
            "patches",
            "recipe",
            "recipe_sha256",
            "run_id",
            "schema",
            "started_unix",
            "warnings"
        ]
    );
    assert_eq!(
        record["output_sha256"], plan["output_sha256"],
        "the run built what the preview said"
    );
    let run_id = record["run_id"].as_str().unwrap().to_owned();
    assert_eq!(
        ran["view"]["recipes"][0]["runs"],
        json!([{ "root_id": "modlib", "run_id": run_id }])
    );
    let run_files = modlib
        .join(".workspaces")
        .join("brighter")
        .join(&run_id)
        .join("files");
    assert_eq!(
        std::fs::read_to_string(run_files.join("data/a.bin")).unwrap(),
        "OEW-A"
    );
    assert_eq!(
        std::fs::read_to_string(run_files.join("mods/ui.txt")).unwrap(),
        "ui"
    );
    assert_eq!(
        std::fs::read_to_string(src.join("data/a.bin")).unwrap(),
        "NEW-A",
        "the folder the mod came from was not touched"
    );

    // Reading the record and checking the files.
    let args = json!({ "recipeId": "brighter", "rootId": "modlib", "runId": run_id });
    assert_eq!(
        shell.call("builder_read_run", args.clone()).unwrap(),
        *record
    );
    let clean = shell.call("builder_verify_run", args.clone()).unwrap();
    assert_eq!(keys(&clean), ["extra", "missing", "modified"]);
    assert_eq!(
        (&clean["extra"], &clean["missing"], &clean["modified"]),
        (&json!([]), &json!([]), &json!([]))
    );
    std::fs::write(run_files.join("data/a.bin"), "changed by hand").unwrap();
    let dirty = shell.call("builder_verify_run", args).unwrap();
    assert_eq!(dirty["modified"], json!(["data/a.bin"]));

    // A change must name the recipe it started from; a stale window is refused and nothing changes.
    let mut renamed = a_recipe(&sha);
    renamed["name"] = json!("Brighter UI, v2");
    let stale = shell
        .call(
            "builder_save_recipe",
            json!({ "recipe": renamed, "replaces": "0".repeat(64) }),
        )
        .unwrap_err();
    assert!(
        stale
            .as_str()
            .unwrap()
            .contains("changed since it was opened"),
        "{stale}"
    );
    let changed = shell
        .call(
            "builder_save_recipe",
            json!({ "recipe": renamed, "replaces": first_sha }),
        )
        .unwrap();
    assert_eq!(changed["recipes"][0]["recipe"]["name"], "Brighter UI, v2");
    assert_ne!(changed["recipes"][0]["sha256"], first_sha.as_str());
    assert_eq!(
        changed["recipes"][0]["runs"].as_array().unwrap().len(),
        1,
        "the earlier run is still listed"
    );
}

#[test]
fn with_no_adapter_a_recipe_can_be_saved_but_not_previewed_or_run() {
    let (shell, _install, build, src) = mods_shell(AdapterRegistry::new());
    import_mod_and_make_profile(&shell, &build, &src);
    let modlib = src.parent().unwrap().join("modlib");
    let sha = "a".repeat(64);
    let view = shell
        .call(
            "builder_save_recipe",
            json!({ "recipe": a_recipe(&sha), "replaces": null }),
        )
        .unwrap();
    assert_eq!(view["deployable_games"], json!([]));
    assert_eq!(view["recipes"].as_array().unwrap().len(), 1);
    let plan = shell
        .call("builder_plan_recipe", json!({ "recipeId": "brighter" }))
        .unwrap_err();
    assert!(plan.as_str().unwrap().contains("no adapter"), "{plan}");
    let run = shell
        .call(
            "builder_run_recipe",
            json!({ "recipeId": "brighter", "rootId": "modlib" }),
        )
        .unwrap_err();
    assert!(run.as_str().unwrap().contains("no adapter"), "{run}");
    assert!(!modlib.join(".workspaces").exists(), "nothing was written");
}

#[test]
fn a_recipe_that_changes_game_code_is_saved_and_flagged_but_never_planned_or_run() {
    let (shell, _install, build, src) = mods_shell(tiny_adapters());
    import_mod_and_make_profile(&shell, &build, &src);
    let recipe = json!({
        "schema": 1, "id": "hook", "name": "Hook", "game_id": "gog-1", "description": "",
        "steps": [ { "op": "runtime_code", "description": "inject a library" } ]
    });
    let view = shell
        .call(
            "builder_save_recipe",
            json!({ "recipe": recipe, "replaces": null }),
        )
        .unwrap();
    assert_eq!(view["recipes"][0]["has_runtime_code"], true);
    for (cmd, args) in [
        ("builder_plan_recipe", json!({ "recipeId": "hook" })),
        (
            "builder_run_recipe",
            json!({ "recipeId": "hook", "rootId": "modlib" }),
        ),
    ] {
        let e = shell.call(cmd, args).unwrap_err();
        assert!(
            e.as_str()
                .unwrap()
                .contains("changes code that runs inside the game"),
            "{cmd}: {e}"
        );
    }
}

#[test]
fn builder_refusals_reach_the_page_as_text_and_the_arguments_must_be_camel_case() {
    let (shell, _install, build, src) = mods_shell(tiny_adapters());
    import_mod_and_make_profile(&shell, &build, &src);
    let sha = "b".repeat(64);
    shell
        .call(
            "builder_save_recipe",
            json!({ "recipe": a_recipe(&sha), "replaces": null }),
        )
        .unwrap();

    let refused = |cmd: &str, args: Value, needle: &str| {
        let e = shell.call(cmd, args).unwrap_err();
        assert!(e.as_str().unwrap().contains(needle), "{cmd}: {e}");
    };
    refused(
        "builder_save_recipe",
        json!({ "recipe": a_recipe(&sha), "replaces": null }),
        "already exists",
    );
    let mut empty = a_recipe(&sha);
    empty["id"] = json!("empty");
    empty["steps"] = json!([]);
    refused(
        "builder_save_recipe",
        json!({ "recipe": empty, "replaces": null }),
        "1 to",
    );
    let mut ghost = a_recipe(&sha);
    ghost["id"] = json!("ghost");
    refused(
        "builder_save_recipe",
        json!({ "recipe": ghost, "replaces": sha }),
        "no saved recipe",
    );
    refused(
        "builder_plan_recipe",
        json!({ "recipeId": "nope" }),
        "no saved recipe",
    );
    refused(
        "builder_run_recipe",
        json!({ "recipeId": "brighter", "rootId": "nope" }),
        "no library root",
    );
    refused(
        "builder_run_recipe",
        json!({ "recipeId": "brighter", "rootId": "ssd" }),
        "not a mod library",
    );
    refused(
        "builder_mod_files",
        json!({ "gameId": "gog-1", "modId": "ghost", "version": "1.0", "filter": "" }),
        "not in the mod store",
    );
    // A run id is a name, never a path.
    refused(
        "builder_read_run",
        json!({ "recipeId": "brighter", "rootId": "modlib", "runId": "../../x" }),
        "run id",
    );
    // The recipe that failed the plan (the patch's hash is made up) was refused and wrote nothing.
    let plan = shell
        .call("builder_plan_recipe", json!({ "recipeId": "brighter" }))
        .unwrap();
    assert!(!plan["problems"].as_array().unwrap().is_empty(), "{plan}");
    refused(
        "builder_run_recipe",
        json!({ "recipeId": "brighter", "rootId": "modlib" }),
        "cannot run",
    );
    assert!(
        !src.parent()
            .unwrap()
            .join("modlib")
            .join(".workspaces")
            .join("brighter")
            .exists()
    );

    let bad = shell
        .call("builder_plan_recipe", json!({ "recipe_id": "brighter" }))
        .unwrap_err();
    assert!(bad.as_str().unwrap().contains("recipeId"), "{bad}");
}

// ---------------------------------------------------------------------------
// Tools (slice C2)
// ---------------------------------------------------------------------------

const TOOLS_VIEW_KEYS: [&str; 6] = [
    "known",
    "mod_roots",
    "run_errors",
    "running",
    "tools",
    "workspaces",
];

const TOOL_RECORD_KEYS: [&str; 11] = [
    "display_name",
    "exe_path",
    "exe_sha256",
    "exe_size",
    "history",
    "id",
    "license_note",
    "redistribution",
    "registered_unix",
    "source_note",
    "version",
];

const TOOL_RUN_RECORD_KEYS: [&str; 15] = [
    "added",
    "args",
    "changed",
    "comparison_error",
    "env_names",
    "exit_code",
    "finished_unix",
    "limits",
    "removed",
    "settings",
    "started_unix",
    "success",
    "tool_id",
    "tool_sha256",
    "tool_version",
];

/// A shell with a mod library, a stored mod, a finished run of a recipe (the place a tool works) and a program on
/// disk that is not yet recorded. Returns the shell, the program's path and the run as the page names it.
fn tools_shell() -> (Shell, PathBuf, Value) {
    let (shell, _install, build, src) = mods_shell(tiny_adapters());
    import_mod_and_make_profile(&shell, &build, &src);
    let base = src.parent().unwrap().to_path_buf();
    shell
        .call(
            "builder_save_recipe",
            json!({ "recipe": {
                "schema": 1, "id": "plain", "name": "Plain", "game_id": "gog-1", "description": "",
                "steps": [ { "op": "layer_mod", "mod_id": "ui", "version": "1.0", "into": "" } ] },
                "replaces": null }),
        )
        .unwrap();
    let ran = shell
        .call(
            "builder_run_recipe",
            json!({ "recipeId": "plain", "rootId": "modlib" }),
        )
        .unwrap();
    let run_id = ran["record"]["run_id"].as_str().unwrap().to_owned();
    let exe = base.join("tools").join("audio.exe");
    std::fs::create_dir_all(exe.parent().unwrap()).unwrap();
    std::fs::write(&exe, "pretend program").unwrap();
    (
        shell,
        exe,
        json!({ "recipe_id": "plain", "root_id": "modlib", "run_id": run_id }),
    )
}

fn tool_registration(exe: &std::path::Path) -> Value {
    json!({ "request": { "id": "audio", "display_name": "Audio tool", "version": "1.0",
                         "exe_path": exe.to_str().unwrap(), "redistribution": "unknown",
                         "license_note": "", "source_note": "installed by me" } })
}

fn tool_run(workspace: &Value) -> Value {
    json!({ "request": { "tool_id": "audio", "args": ["--in", "a.bin"],
                         "settings": { "bank": "music" }, "workspace": workspace } })
}

#[test]
fn the_tools_view_has_exactly_the_fields_the_page_reads() {
    let view = shell(vec![]).call("tools_view", json!({})).unwrap();
    assert_eq!(keys(&view), TOOLS_VIEW_KEYS);
    for k in [
        "known",
        "mod_roots",
        "run_errors",
        "running",
        "tools",
        "workspaces",
    ] {
        assert!(view[k].is_array(), "{k}");
    }
    assert_eq!(view["known"].as_array().unwrap().len(), 2);
    let known = &view["known"][0];
    assert_eq!(
        keys(known),
        ["finding", "id", "name", "not_established", "status"]
    );
    assert_eq!(known["id"], "hd2-audio-modder");
    assert_eq!(known["status"], "not_investigated");
    assert_eq!(view["known"][1]["id"], "wwise");
}

#[test]
fn a_tool_is_recorded_checked_changed_accepted_run_polled_and_its_records_read_through_the_commands()
 {
    let (shell, exe, workspace) = tools_shell();

    // The finished recipe run is listed as a place a tool can work.
    let view = shell.call("tools_view", json!({})).unwrap();
    assert_eq!(
        keys(&view["workspaces"][0]),
        ["recipe_id", "recipe_name", "root_id", "run_id"]
    );
    assert_eq!(view["workspaces"][0]["run_id"], workspace["run_id"]);
    assert_eq!(view["mod_roots"][0]["id"], "modlib");

    // Recording reads and hashes the file and starts nothing.
    let view = shell
        .call("tools_register", tool_registration(&exe))
        .unwrap();
    assert_eq!(keys(&view), TOOLS_VIEW_KEYS);
    let tool = &view["tools"][0];
    assert_eq!(keys(tool), TOOL_RECORD_KEYS);
    assert_eq!(tool["exe_size"], 15);
    assert_eq!(tool["redistribution"], "unknown");
    assert_eq!(tool["history"], json!([]));
    assert!(shell.launched.started.lock().unwrap().is_empty());

    let checked = shell.call("tools_check", json!({ "id": "audio" })).unwrap();
    assert_eq!(keys(&checked), ["id", "status"]);
    assert_eq!(checked["status"], json!({ "state": "matches" }));

    // The file changes: the check says so, and the tool is neither planned as runnable nor started.
    std::fs::write(&exe, "version two").unwrap();
    let checked = shell.call("tools_check", json!({ "id": "audio" })).unwrap();
    assert_eq!(
        keys(&checked["status"]),
        ["exe_sha256", "exe_size", "state"]
    );
    assert_eq!(checked["status"]["state"], "changed");
    let seen = checked["status"]["exe_sha256"].as_str().unwrap().to_owned();
    let blocked = shell.call("tools_plan_run", tool_run(&workspace)).unwrap();
    assert!(
        !blocked["problems"].as_array().unwrap().is_empty(),
        "{blocked}"
    );
    let refused = shell
        .call("tools_start_run", tool_run(&workspace))
        .unwrap_err();
    assert!(
        refused.as_str().unwrap().contains("cannot be run"),
        "{refused}"
    );
    assert!(shell.launched.started.lock().unwrap().is_empty());

    // Accepting names the hash the check showed.
    let view = shell
        .call(
            "tools_accept_change",
            json!({ "id": "audio", "newVersion": "2.0", "seenSha256": seen }),
        )
        .unwrap();
    assert_eq!(view["tools"][0]["version"], "2.0");
    assert_eq!(view["tools"][0]["history"].as_array().unwrap().len(), 1);
    assert_eq!(
        keys(&view["tools"][0]["history"][0]),
        ["exe_sha256", "exe_size", "recorded_unix", "version"]
    );

    // The plan shows what would start, in the run's files folder, and starts nothing.
    let plan = shell.call("tools_plan_run", tool_run(&workspace)).unwrap();
    assert_eq!(
        keys(&plan),
        [
            "args",
            "cwd",
            "exe",
            "problems",
            "tool_sha256",
            "tool_version"
        ]
    );
    assert_eq!(plan["problems"], json!([]));
    assert_eq!(plan["args"], json!(["--in", "a.bin"]));
    assert_eq!(plan["tool_version"], "2.0");
    let cwd = PathBuf::from(plan["cwd"].as_str().unwrap());
    assert!(cwd.ends_with("files") && cwd.is_dir(), "{cwd:?}");
    assert!(shell.launched.started.lock().unwrap().is_empty());

    // Start (the program stays "running" for one poll), poll twice, read the record.
    shell.launched.scripts.lock().unwrap().push_back((1, 0));
    let started = shell.call("tools_start_run", tool_run(&workspace)).unwrap();
    assert_eq!(keys(&started), ["run", "view"]);
    assert_eq!(
        keys(&started["run"]),
        ["args", "pid", "run", "started_unix", "tool_id", "workspace"]
    );
    assert_eq!(started["run"]["pid"], 7777);
    assert_eq!(started["view"]["running"][0]["run"], started["run"]["run"]);
    {
        let launched = shell.launched.started.lock().unwrap();
        assert_eq!(launched.len(), 1);
        assert_eq!(launched[0].exe, exe);
        assert_eq!(launched[0].args, ["--in", "a.bin"]);
        assert_eq!(launched[0].cwd, cwd);
        assert!(launched[0].env.is_empty());
    }
    std::fs::write(cwd.join("data").join("from-tool.bin"), "made by the tool").unwrap();

    let run = started["run"]["run"].clone();
    let first = shell.call("tools_poll_run", json!({ "run": run })).unwrap();
    assert_eq!(first, json!({ "state": "running", "pid": 7777 }));
    let done = shell.call("tools_poll_run", json!({ "run": run })).unwrap();
    assert_eq!(
        keys(&done),
        ["record", "save_error", "saved_as", "state", "view"]
    );
    assert_eq!(done["state"], "finished");
    assert_eq!(keys(&done["record"]), TOOL_RUN_RECORD_KEYS);
    assert_eq!(done["record"]["success"], true);
    assert_eq!(done["record"]["tool_version"], "2.0");
    assert_eq!(done["record"]["settings"], json!({ "bank": "music" }));
    assert_eq!(done["record"]["env_names"], json!([]));
    assert_eq!(done["record"]["added"][0]["path"], "data/from-tool.bin");
    assert_eq!(done["save_error"], Value::Null);
    assert_eq!(done["view"]["running"], json!([]));
    let kept = cwd
        .parent()
        .unwrap()
        .join(".sul-tool-runs")
        .join(done["saved_as"].as_str().unwrap());
    assert!(
        kept.is_file(),
        "the record is kept beside run.json: {kept:?}"
    );

    let records = shell
        .call("tools_run_records", json!({ "workspace": workspace }))
        .unwrap();
    assert_eq!(keys(&records), ["records", "total", "unreadable"]);
    assert_eq!(records["total"], 1);
    assert_eq!(keys(&records["records"][0]), ["name", "record"]);
    assert_eq!(records["records"][0]["record"], done["record"]);

    // The run is no longer followed.
    let gone = shell
        .call("tools_poll_run", json!({ "run": run }))
        .unwrap_err();
    assert!(gone.as_str().unwrap().contains("no tool run"), "{gone}");
}

#[test]
fn tool_refusals_reach_the_page_as_text_and_the_arguments_must_be_camel_case() {
    let (shell, exe, workspace) = tools_shell();
    shell
        .call("tools_register", tool_registration(&exe))
        .unwrap();
    let refused = |cmd: &str, args: Value, needle: &str| {
        let e = shell.call(cmd, args).unwrap_err();
        assert!(e.as_str().unwrap().contains(needle), "{cmd}: {e}");
    };

    refused(
        "tools_register",
        tool_registration(&exe),
        "already recorded",
    );
    let mut relative = tool_registration(&exe);
    relative["request"]["id"] = json!("other");
    relative["request"]["exe_path"] = json!("relative/tool.exe");
    refused("tools_register", relative, "full path");
    let mut permitted = tool_registration(&exe);
    permitted["request"]["id"] = json!("other");
    permitted["request"]["redistribution"] = json!("permitted");
    refused("tools_register", permitted, "licence");
    refused("tools_check", json!({ "id": "ghost" }), "no tool");
    refused(
        "tools_accept_change",
        json!({ "id": "audio", "newVersion": "2.0", "seenSha256": "ab" }),
        "nothing to accept",
    );

    // A place that is not a finished run of a recipe is refused, and so is a name that is a path.
    let mut elsewhere = workspace.clone();
    elsewhere["run_id"] = json!("../../x");
    refused("tools_plan_run", tool_run(&elsewhere), "run id");
    refused("tools_start_run", tool_run(&elsewhere), "run id");
    refused(
        "tools_run_records",
        json!({ "workspace": elsewhere }),
        "run id",
    );
    let mut builds_root = workspace.clone();
    builds_root["root_id"] = json!("ssd");
    refused(
        "tools_start_run",
        tool_run(&builds_root),
        "not a mod library",
    );
    let mut ghost = tool_run(&workspace);
    ghost["request"]["tool_id"] = json!("ghost");
    refused("tools_start_run", ghost, "no tool");
    refused("tools_poll_run", json!({ "run": 99 }), "no tool run");
    assert!(shell.launched.started.lock().unwrap().is_empty());

    // The page cannot send an environment: whatever it sends is ignored, and nothing starts with one.
    let mut with_env = tool_run(&workspace);
    with_env["request"]["env"] = json!([["SECRET_TOKEN", "s3cret"]]);
    shell.call("tools_start_run", with_env).unwrap();
    assert!(shell.launched.started.lock().unwrap()[0].env.is_empty());

    // Top-level arguments are camelCase; a request object is snake_case and must be whole.
    let bad = shell
        .call(
            "tools_accept_change",
            json!({ "id": "audio", "new_version": "2.0", "seen_sha256": "ab" }),
        )
        .unwrap_err();
    assert!(bad.as_str().unwrap().contains("newVersion"), "{bad}");
    let bad = shell
        .call(
            "tools_start_run",
            json!({ "request": { "tool_id": "audio", "args": [] } }),
        )
        .unwrap_err();
    assert!(bad.as_str().unwrap().contains("settings"), "{bad}");
}

// ---- Slice D1: the Play panel's commands (launch_view, launch_start, launch_refresh) ----

/// As `TinyAdapter`, but it can say how to start the game: its program is `game.exe` in the build folder.
struct PlayableAdapter;

impl GameAdapter for PlayableAdapter {
    fn id(&self) -> &str {
        "gog-1"
    }
    fn display_name(&self) -> &str {
        "Made-up Game"
    }
    fn version(&self) -> &str {
        "0.0-test"
    }
    fn recognise(&self, _folder: &std::path::Path) -> sul_core::Result<Recognition> {
        Ok(Recognition::not_this_game(
            "a test adapter recognises nothing",
        ))
    }
    fn launch_plan(&self, _dir: &std::path::Path, _v: &str) -> sul_core::Result<LaunchPlan> {
        Ok(LaunchPlan {
            exe: "game.exe".into(),
            args: vec!["--list".into()],
            working_dir: String::new(),
            env: vec![],
            explanation: "--list asks the test program to print its tests and stop.".into(),
        })
    }
    fn mod_layout(&self) -> ModLayout {
        ModLayout {
            allowed_prefixes: vec!["data".into(), "mods".into()],
            forbidden_prefixes: vec![],
            case_insensitive: true,
        }
    }
    fn capabilities(&self) -> Vec<CapabilityEntry> {
        vec![]
    }
}

fn playable_adapters() -> AdapterRegistry {
    let mut a = AdapterRegistry::new();
    a.register(Box::new(PlayableAdapter)).unwrap();
    a
}

const LAUNCH_VIEW_KEYS: [&str; 3] = ["builds", "games", "history"];

#[test]
fn the_launch_view_has_exactly_the_fields_the_page_reads() {
    let empty = shell(vec![]).call("launch_view", json!({})).unwrap();
    assert_eq!(keys(&empty), LAUNCH_VIEW_KEYS);
    for k in LAUNCH_VIEW_KEYS {
        assert_eq!(empty[k], json!([]), "{k}");
    }

    let (shell, _install, build, _src) = mods_shell(playable_adapters());
    let view = shell.call("launch_view", json!({})).unwrap();
    assert_eq!(keys(&view), LAUNCH_VIEW_KEYS);
    let b = &view["builds"][0];
    assert_eq!(
        keys(b),
        [
            "active",
            "build_id",
            "game_id",
            "has_adapter",
            "managed",
            "slot",
            "state"
        ]
    );
    assert_eq!(b["build_id"], json!(build));
    assert_eq!(b["game_id"], json!("gog-1"));
    assert_eq!(b["state"], json!("ready"));
    assert_eq!(b["managed"], json!(true));
    assert_eq!(b["has_adapter"], json!(true));
    assert_eq!(keys(&view["games"][0]), ["game_id", "state"]);
    assert_eq!(view["games"][0]["state"], json!({ "state": "not_running" }));
    assert_eq!(view["history"], json!([]));
}

#[test]
fn with_no_adapter_a_build_is_refused_through_the_command_and_nothing_is_started() {
    // The real app registers no adapter, so this is what Play does for every real game today.
    let (shell, _install, build, _src) = mods_shell(AdapterRegistry::new());
    assert_eq!(
        shell.call("launch_view", json!({})).unwrap()["builds"][0]["has_adapter"],
        json!(false)
    );
    let answer = shell
        .call(
            "launch_start",
            json!({ "buildId": build, "captureOutput": false }),
        )
        .unwrap();
    assert_eq!(keys(&answer), ["record", "view"]);
    let record = &answer["record"];
    assert_eq!(
        keys(record),
        [
            "build_id",
            "ended_unix",
            "game_id",
            "launch_id",
            "log_file",
            "outcome",
            "started_unix",
            "warnings"
        ]
    );
    assert_eq!(record["outcome"]["kind"], json!("not_started"));
    assert_eq!(record["outcome"]["why"], json!({ "reason": "no_adapter" }));
    assert!(
        record["outcome"]["explanation"]
            .as_str()
            .unwrap()
            .contains("no adapter registered")
    );
    assert!(shell.launched.started.lock().unwrap().is_empty());
    assert_eq!(answer["view"]["history"].as_array().unwrap().len(), 1);
    assert_eq!(
        answer["view"]["games"][0]["state"]["state"],
        json!("last_not_started")
    );
}

#[test]
fn a_build_is_started_followed_and_reported_when_it_ends_through_the_commands() {
    let (shell, install, build, _src) = mods_shell(playable_adapters());
    shell.launched.scripts.lock().unwrap().push_back((1, 0));
    let started = shell
        .call(
            "launch_start",
            json!({ "buildId": build, "captureOutput": false }),
        )
        .unwrap();
    assert_eq!(started["record"]["outcome"]["kind"], json!("running"));
    assert_eq!(started["record"]["outcome"]["pid"], json!(7777));
    assert_eq!(
        started["view"]["games"][0]["state"]["state"],
        json!("running")
    );
    assert_eq!(
        started["view"]["games"][0]["state"]["build_id"],
        json!(build)
    );
    {
        let spec = shell.launched.started.lock().unwrap();
        assert_eq!(spec.len(), 1);
        assert!(spec[0].exe.ends_with("game.exe"));
        assert!(
            !spec[0].exe.starts_with(&install),
            "the managed copy's program, never the original install's"
        );
        assert_eq!(spec[0].capture_bytes, None);
    }

    // Reading does not poll, however often it is read.
    for _ in 0..3 {
        let v = shell.call("launch_view", json!({})).unwrap();
        assert_eq!(v["games"][0]["state"]["state"], json!("running"));
    }
    let first = shell.call("launch_refresh", json!({})).unwrap();
    assert_eq!(keys(&first), ["finished", "view"]);
    assert_eq!(first["finished"], json!([]));
    let second = shell.call("launch_refresh", json!({})).unwrap();
    assert_eq!(second["finished"].as_array().unwrap().len(), 1);
    let done = &second["finished"][0];
    assert_eq!(done["outcome"]["kind"], json!("exited"));
    assert_eq!(done["outcome"]["code"], json!(0));
    assert_eq!(done["outcome"]["success"], json!(true));
    assert_eq!(
        second["view"]["games"][0]["state"]["state"],
        json!("last_exited")
    );
    assert_eq!(second["view"]["history"].as_array().unwrap().len(), 1);
}

#[test]
fn a_second_start_of_a_running_game_is_refused_with_the_running_builds_name() {
    let (shell, _install, build, _src) = mods_shell(playable_adapters());
    shell.launched.scripts.lock().unwrap().push_back((100, 0));
    let args = json!({ "buildId": build, "captureOutput": false });
    shell.call("launch_start", args.clone()).unwrap();
    let again = shell.call("launch_start", args).unwrap();
    let why = &again["record"]["outcome"];
    assert_eq!(why["kind"], json!("not_started"));
    assert_eq!(
        why["why"],
        json!({ "reason": "already_running", "build_id": build })
    );
    assert_eq!(shell.launched.started.lock().unwrap().len(), 1);
}

#[test]
fn asking_for_output_sets_a_cap_on_what_the_program_may_leave_and_not_asking_sets_none() {
    let (shell, _install, build, _src) = mods_shell(playable_adapters());
    shell
        .call(
            "launch_start",
            json!({ "buildId": build, "captureOutput": true }),
        )
        .unwrap();
    assert!(
        shell.launched.started.lock().unwrap()[0]
            .capture_bytes
            .is_some()
    );
}

#[test]
fn launch_refusals_reach_the_page_as_text_and_the_arguments_must_be_camel_case() {
    let (shell, _install, build, _src) = mods_shell(playable_adapters());
    let refused = |cmd: &str, args: Value, needle: &str| {
        let e = shell.call(cmd, args).unwrap_err();
        assert!(e.as_str().unwrap().contains(needle), "{cmd}: {e}");
    };
    refused(
        "launch_start",
        json!({ "buildId": "  ", "captureOutput": false }),
        "pick a build",
    );
    // snake_case arguments are not read: the command names what is missing.
    refused(
        "launch_start",
        json!({ "build_id": build, "capture_output": false }),
        "buildId",
    );
    refused("launch_start", json!({ "buildId": build }), "captureOutput");
    assert!(shell.launched.started.lock().unwrap().is_empty());

    // An unknown build is an answer, not an error: the record says there is no such build.
    let ghost = shell
        .call(
            "launch_start",
            json!({ "buildId": "ghost-1", "captureOutput": false }),
        )
        .unwrap();
    assert_eq!(
        ghost["record"]["outcome"]["why"],
        json!({ "reason": "no_such_build" })
    );
}

// ---- Slice D2: the catalogue and the game detail (catalogue_view, game_detail, catalogue_set_categories) ----

const DETAIL_KEYS: [&str; 9] = [
    "adapter",
    "builds",
    "capability",
    "capability_label",
    "categories",
    "display_name",
    "game_id",
    "launch",
    "notes",
];

fn text_of(e: &Value) -> &str {
    e.as_str().unwrap_or_else(|| panic!("not text: {e}"))
}

#[test]
fn the_catalogue_view_and_the_detail_have_exactly_the_fields_the_page_reads() {
    let empty = shell(vec![]).call("catalogue_view", json!({})).unwrap();
    assert_eq!(keys(&empty), ["categories", "entries"]);
    assert_eq!(empty["categories"], json!([]));
    assert_eq!(empty["entries"], json!([]));

    let shell = shell(steam_and_gog());
    let d = shell
        .call("game_detail", json!({ "gameId": "gog-1" }))
        .unwrap();
    assert_eq!(keys(&d), DETAIL_KEYS);
    // The name is the library's, and a game with no adapter and no build says so in words.
    assert_eq!(d["game_id"], json!("gog-1"));
    assert_eq!(d["display_name"], json!("Alpha"));
    assert_eq!(d["categories"], json!([]));
    assert_eq!(d["adapter"], Value::Null);
    assert_eq!(d["builds"], json!([]));
    assert_eq!(d["capability"], json!("not_investigated"));
    assert_eq!(d["capability_label"], json!("Not investigated"));
    assert_eq!(d["launch"], json!({ "state": "not_running" }));
    let notes: Vec<&str> = d["notes"].as_array().unwrap().iter().map(text_of).collect();
    assert!(notes.iter().any(|n| n.contains("No adapter")), "{notes:?}");
    assert!(notes.iter().any(|n| n.contains("no build")), "{notes:?}");
}

#[test]
fn a_game_with_a_build_and_an_adapter_shows_both_in_its_detail() {
    let (shell, _install, build, _src) = mods_shell(playable_adapters());
    let d = shell
        .call("game_detail", json!({ "gameId": "gog-1" }))
        .unwrap();
    assert_eq!(keys(&d), DETAIL_KEYS);
    assert_eq!(keys(&d["adapter"]), ["id", "version"]);
    assert_eq!(d["adapter"]["id"], json!("gog-1"));
    let b = &d["builds"][0];
    assert_eq!(keys(b), ["active", "build_id", "managed", "slot", "state"]);
    assert_eq!(b["build_id"], json!(build));
    assert_eq!(b["state"], json!("ready"));
    assert_eq!(b["managed"], json!(true));
    // Importing does not make the build active; the detail says so until it is.
    assert_eq!(b["active"], json!(false));
    assert!(
        d["notes"]
            .as_array()
            .unwrap()
            .iter()
            .any(|n| text_of(n).contains("None of this game's builds is active"))
    );
    shell
        .call("manager_activate_build", json!({ "buildId": build }))
        .unwrap();
    let d = shell
        .call("game_detail", json!({ "gameId": "gog-1" }))
        .unwrap();
    assert_eq!(d["builds"][0]["active"], json!(true));
}

#[test]
fn categories_set_through_the_command_come_back_with_the_detail_and_the_view() {
    let shell = shell(steam_and_gog());
    let e = shell
        .call(
            "catalogue_set_categories",
            json!({ "gameId": "gog-1", "categories": ["RPG", " co-op ", "rpg"] }),
        )
        .unwrap();
    assert_eq!(keys(&e), ["detail", "view"]);
    assert_eq!(keys(&e["detail"]), DETAIL_KEYS);
    assert_eq!(e["detail"]["categories"], json!(["RPG", "co-op"]));
    let view = &e["view"];
    assert_eq!(keys(view), ["categories", "entries"]);
    assert_eq!(keys(&view["categories"][0]), ["count", "game_ids", "name"]);
    assert_eq!(keys(&view["entries"][0]), ["categories", "game_id"]);
    assert_eq!(view["categories"][0]["name"], json!("co-op"));
    assert_eq!(view["categories"][1]["name"], json!("RPG"));
    assert_eq!(view["categories"][1]["game_ids"], json!(["gog-1"]));
    assert_eq!(&shell.call("catalogue_view", json!({})).unwrap(), view);
    // Another game takes the same category; the library's order (Helldivers 2 first) decides the order of the ids.
    let both = shell
        .call(
            "catalogue_set_categories",
            json!({ "gameId": "steam-553850", "categories": ["rpg"] }),
        )
        .unwrap();
    let rpg = both["view"]["categories"]
        .as_array()
        .unwrap()
        .iter()
        .find(|c| c["name"] == json!("RPG"))
        .unwrap();
    assert_eq!(rpg["count"], json!(2));
    assert_eq!(rpg["game_ids"].as_array().unwrap().len(), 2);
    // A bad name is refused in words and nothing changes.
    let refused = shell
        .call(
            "catalogue_set_categories",
            json!({ "gameId": "gog-1", "categories": ["fine", "  "] }),
        )
        .unwrap_err();
    assert_eq!(
        text_of(&refused),
        "a category must be 1 to 40 characters with no control characters"
    );
    assert_eq!(
        shell.call("catalogue_view", json!({})).unwrap(),
        both["view"]
    );
}

#[test]
fn a_game_the_library_does_not_list_is_refused_by_every_command_that_names_one() {
    let shell = shell(steam_and_gog());
    for (cmd, args) in [
        ("game_detail", json!({ "gameId": "ghost" })),
        (
            "catalogue_set_categories",
            json!({ "gameId": "ghost", "categories": ["x"] }),
        ),
        ("pictures_of", json!({ "gameId": "ghost" })),
        ("picture_small", json!({ "gameId": "ghost", "which": null })),
        ("picture_use", json!({ "gameId": "ghost", "which": null })),
        ("pictures_open_folder", json!({ "gameId": "ghost" })),
        ("newest_version", json!({ "gameId": "ghost" })),
        ("game_versions", json!({ "gameId": "ghost" })),
        ("online_of", json!({ "gameId": "ghost" })),
        ("online_news", json!({ "gameId": "ghost", "until": null })),
        (
            "online_choose",
            json!({ "gameId": "ghost", "igdbId": null }),
        ),
        ("fan_art_of", json!({ "gameId": "ghost", "more": false })),
        (
            "fan_art_choose",
            json!({ "gameId": "ghost", "fanId": null }),
        ),
    ] {
        let e = shell.call(cmd, args).unwrap_err();
        assert!(
            text_of(&e).contains("the library has no game"),
            "{cmd}: {e}"
        );
    }
    // No entry was made for a name nobody has seen.
    assert_eq!(
        shell.call("catalogue_view", json!({})).unwrap()["entries"],
        json!([])
    );
}

#[test]
fn a_game_the_last_scan_did_not_find_can_still_be_labelled() {
    let (shell, _install, _store) = real_game_shell_with(true, AdapterRegistry::new());
    let e = shell
        .call(
            "catalogue_set_categories",
            json!({ "gameId": "gog-2", "categories": ["Gone"] }),
        )
        .unwrap();
    assert_eq!(e["detail"]["display_name"], json!("Gone Game"));
    assert_eq!(e["detail"]["categories"], json!(["Gone"]));
}

#[test]
fn the_catalogue_arguments_must_be_camel_case_and_the_refusals_are_text() {
    let shell = shell(steam_and_gog());
    let refused = |cmd: &str, args: Value, needle: &str| {
        let e = shell.call(cmd, args).unwrap_err();
        assert!(text_of(&e).contains(needle), "{cmd}: {e}");
    };
    refused("game_detail", json!({ "game_id": "gog-1" }), "gameId");
    refused(
        "catalogue_set_categories",
        json!({ "game_id": "gog-1", "categories": [] }),
        "gameId",
    );
    refused(
        "catalogue_set_categories",
        json!({ "gameId": "gog-1" }),
        "categories",
    );
    refused(
        "picture_use",
        json!({ "game_id": "gog-1", "which": null }),
        "gameId",
    );
    assert_eq!(
        shell.call("catalogue_view", json!({})).unwrap()["entries"],
        json!([])
    );
}
