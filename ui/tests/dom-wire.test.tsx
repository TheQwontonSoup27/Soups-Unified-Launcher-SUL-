// The contract between the page and the desktop shell, checked from both ends: what the UI really
// sends, against what `src-tauri` really registers, accepts and permits.
import { installTauri, mount, resetBrowser, settle, click, one } from "./dom";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { dirname, join, resolve } from "node:path";
import { afterEach, beforeEach, describe, test } from "node:test";
import { fileURLToPath } from "node:url";
import { TitleBar } from "../src/components/TitleBar";
import { setPresence } from "../src/discord";
import { getAppInfo, getInvoker } from "../src/lib/backend";
import { tauriCoversApi } from "../src/lib/covers";
import { tauriCrashesApi } from "../src/lib/crashes";
import { tauriFastDriveApi } from "../src/lib/fastDrive";
import { tauriFoldersApi } from "../src/lib/folders";
import { tauriHoursApi } from "../src/lib/hours";
import { tauriLibraryApi } from "../src/lib/library";
import { tauriNewGamesApi } from "../src/lib/newGames";
import { tauriNewVersionApi } from "../src/lib/newVersion";
import { tauriOnlineApi } from "../src/lib/online";
import { tauriPicturesApi } from "../src/lib/pictures";
import { tauriVersionsApi } from "../src/lib/versions";
import { tauriWarmApi } from "../src/lib/warm";
import { hit, view as onlineView } from "./online-fake";
import { fanArt, picturesView } from "./pictures-fake";

const ROOT = resolve(dirname(fileURLToPath(import.meta.url)), "..", "..");
const text = (rel: string) => readFileSync(join(ROOT, rel), "utf8");
const rustSources = () => ["lib.rs", "commands.rs", "online.rs", "pictures.rs"].map((file) => text(`src-tauri/src/${file}`)).join("\n");

/** Command names inside `tauri::generate_handler![ ... ]`. */
function registeredCommands(): string[] {
  const body = /generate_handler!\[([\s\S]*?)\]/.exec(text("src-tauri/src/lib.rs"))?.[1];
  assert.ok(body, "no generate_handler! list found in lib.rs");
  return body.split(",").map((s) => s.trim().replace(/^(commands|online|pictures)::/, "")).filter(Boolean);
}

/** Split on commas that are not inside <...> or (...), so `State<'_, AppState>` stays one parameter. */
function topLevelSplit(s: string): string[] {
  const out: string[] = [];
  let depth = 0;
  let cur = "";
  for (const ch of s) {
    if (ch === "<" || ch === "(") depth++;
    if (ch === ">" || ch === ")") depth--;
    if (ch === "," && depth === 0) {
      out.push(cur);
      cur = "";
    } else cur += ch;
  }
  if (cur.trim()) out.push(cur);
  return out.map((p) => p.trim()).filter(Boolean);
}

const camel = (snake: string) => snake.replace(/_([a-z])/g, (_, c: string) => c.toUpperCase());

/**
 * The argument names the webview must send for a Rust command: its parameters, camelCased, minus `State`. A command that takes the whole
 * `Request` reads the body itself, so it has none.
 */
function expectedArgs(command: string): string[] {
  const m = new RegExp(`fn\\s+${command}\\s*\\(([\\s\\S]*?)\\)\\s*(?:->|\\{)`).exec(rustSources());
  assert.ok(m, `no fn ${command} in src-tauri`);
  return topLevelSplit(m[1]!)
    .filter((p) => !/(State|Request)\s*</.test(p))
    .map((p) => camel(p.split(":")[0]!.trim()))
    .sort();
}

let tauri: ReturnType<typeof installTauri>;
/** An answer of the right shape for each command. */
function answer(cmd: string): unknown {
  if (cmd === "discord_set_enabled") return "on";
  if (["fast_drive", "newest_version"].includes(cmd)) return null;
  if (/^warm_(view|start|stop)$/.test(cmd)) return { state: "idle" };
  if (/^online_(view|save_key|remove_key|adult_too|look_up|stop)$/.test(cmd)) return onlineView();
  if (/^online_(of|choose)$/.test(cmd)) return { state: "unknown" };
  if (cmd === "online_cards") return { kinds: {}, unclear: [] };
  if (/^picture(s_of|_use|_add)$/.test(cmd)) return picturesView();
  if (/^fan_art_(save|remove)_key$/.test(cmd)) return onlineView();
  if (/^fan_art_(of|choose)$/.test(cmd)) return fanArt([3]);
  if (cmd === "online_news") return { state: "nowhere", why: "no_key" };
  return [];
}
beforeEach(() => {
  resetBrowser();
  tauri = installTauri(answer);
});
afterEach(() => tauri.remove());

describe("commands the UI sends", () => {
  /** Drive every part of the UI that talks to the backend, and return what it sent. */
  async function everythingTheUiSends() {
    const lib = tauriLibraryApi()!;
    await lib.list();
    await lib.scan();
    await lib.markAdult("g", true);
    await lib.matrix("g");
    await lib.tick("g", "mods", true);
    await lib.play(480);
    await lib.start("g", null);
    await lib.programs("g");
    await lib.running();
    await tauriNewGamesApi()!.look();
    const warm = tauriWarmApi()!;
    await warm.games();
    await warm.view();
    await warm.start(["g"]);
    await warm.stop();
    const folders = tauriFoldersApi()!;
    await folders.view();
    await folders.add("E:\\Mine", "Puzzle games", false);
    await folders.remove("folder-1");
    const hours = tauriHoursApi()!;
    await hours.view(-300);
    await hours.forget();
    await hours.tallies();
    await hours.achievements("g");
    await tauriCoversApi()!.cover("g");
    const fast = tauriFastDriveApi()!;
    await fast.advice(-300);
    await fast.show(480);
    const version = tauriNewVersionApi()!;
    await version.here("g");
    await version.show(480, "news");
    const crashes = tauriCrashesApi()!;
    await crashes.view();
    await crashes.show(480);
    const online = tauriOnlineApi()!;
    await online.view();
    await online.saveKey("id", "proof");
    await online.removeKey(false);
    await online.adultToo(true);
    await online.lookUp(false);
    await online.stop();
    await online.of("g");
    await online.search("Soup");
    await online.smallCover("co1");
    await online.choose("g", null);
    await online.cards();
    await online.saveFanKey("key");
    await online.removeFanKey();
    const pictures = tauriPicturesApi()!;
    await pictures.of("g");
    await pictures.small("g", null);
    await pictures.use("g", { from: "igdb", id: "co1" });
    await pictures.add("g", new ArrayBuffer(3));
    await pictures.openFolder("g");
    await pictures.fanArt("g", false);
    await pictures.fanGames("Soup");
    await pictures.chooseFanGame("g", null);
    const versions = tauriVersionsApi()!;
    await versions.seen("g");
    await versions.news("g", null);
    await versions.showInSteam(480);
    await getAppInfo();
    await setPresence(true, getInvoker(), "corner");
    const { host, unmount } = await mount(<TitleBar />);
    await click(one(host, "[aria-label=Minimize]"));
    await click(one(host, "[aria-label='Maximize or restore']"));
    await click(one(host, "[aria-label=Close]"));
    unmount();
    await settle();
    return tauri.calls;
  }

  test("every app command the UI sends is registered in src-tauri", async () => {
    const registered = new Set(registeredCommands());
    const sent = (await everythingTheUiSends()).map((c) => c.cmd).filter((c) => !c.startsWith("plugin:"));
    assert.deepEqual([...new Set(sent)].sort(), ["achievements_of", "achievements_view", "app_info", "crashes_view", "discord_set_enabled", "fan_art_choose", "fan_art_of", "fan_art_remove_key", "fan_art_save_key", "fan_art_search", "fast_drive", "folders_add", "folders_remove", "folders_view", "game_cover", "game_versions", "get_game_matrix", "hours_forget", "hours_view", "launch_game_command", "library_mark_adult", "list_games", "look_for_games", "newest_version", "online_adult_too", "online_cards", "online_choose", "online_look_up", "online_news", "online_of", "online_remove_key", "online_save_key", "online_search", "online_small_cover", "online_stop", "online_view", "picture_add", "picture_small", "picture_use", "pictures_of", "pictures_open_folder", "play_game", "play_now", "play_programs", "scan_games_command", "show_in_steam", "update_feature_tick", "warm_games", "warm_start", "warm_stop", "warm_view"]);
    for (const cmd of new Set(sent)) assert.ok(registered.has(cmd), `${cmd} is sent by the UI but not registered`);
  });

  test("the argument names it sends are exactly the Rust parameters, camelCased", async () => {
    const calls = await everythingTheUiSends();
    for (const call of calls.filter((c) => !c.cmd.startsWith("plugin:"))) {
      assert.deepEqual(Object.keys(call.args).sort(), expectedArgs(call.cmd), call.cmd);
    }
  });

  test("Steam is asked for the page that a button names, in the words the Rust side knows", async () => {
    await tauriFastDriveApi()!.show(480);
    await tauriNewVersionApi()!.show(480, "news");
    await tauriNewVersionApi()!.show(480, "properties");
    await tauriCrashesApi()!.show(480);
    await tauriVersionsApi()!.showInSteam(480);
    assert.deepEqual(tauri.calls.map((c) => c.args.page), ["properties", "news", "properties", "properties", "news"]);
  });

  test("a picture goes over as it is, with the game in a header, and what comes back is looked at first", async () => {
    const pictures = tauriPicturesApi()!;
    const picture = new ArrayBuffer(3);
    await pictures.add("gog-1", picture);
    assert.deepEqual(tauri.calls, [{ cmd: "picture_add", args: picture, options: { headers: { "game-id": "gog-1" } } }]);
    assert.ok((tauri.calls[0]!.args as unknown) === picture);
    const view = picturesView();
    const without = Object.keys(view).map((gone) => Object.fromEntries(Object.entries(view).filter(([name]) => name !== gone)));
    for (const junk of [null, "text", ...without, { ...view, tiles: 3 }, { ...view, tiles: [{ which: null, shows: null }] }]) {
      tauri.remove();
      tauri = installTauri(() => junk);
      const api = tauriPicturesApi()!;
      for (const answer of [api.of("g"), api.use("g", null), api.add("g", picture)]) await assert.rejects(answer, /does not understand/);
    }
    tauri.remove();
    assert.equal(tauriPicturesApi(), null, "in a plain browser there is no backend");
  });

  test("fan art that comes in another shape is not used", async () => {
    const known = fanArt([3]);
    const several = { state: "several", hits: [hit(1)] };
    const broken = [
      null,
      {},
      { ...known, pictures: null },
      { ...known, pictures: [{ id: 3 }] },
      { ...known, game: undefined },
      { ...known, game: { id: 3 } },
      { ...several, hits: [{ id: 1 }] },
    ];
    let said: unknown;
    tauri.remove();
    tauri = installTauri(() => said);
    const api = tauriPicturesApi()!;
    for (said of broken) for (const answer of [api.fanArt("g", false), api.chooseFanGame("g", 3)]) await assert.rejects(answer, /does not understand/, JSON.stringify(said));
    for (said of [known, fanArt([], { game: null }), several, { state: "unknown" }, { state: "not_asked", why: "no_key" }]) assert.deepEqual(await api.fanArt("g", true), said);
    said = [{ id: 1 }];
    await assert.rejects(api.fanGames("Soup"), /does not understand/);
  });

  test("the parser really reads the Rust signatures (guards this test against going blind)", () => {
    assert.deepEqual(expectedArgs("get_game_matrix"), ["gameId"]);
    assert.deepEqual(expectedArgs("update_feature_tick"), ["enabled", "feature", "gameId"]);
    assert.deepEqual(expectedArgs("launch_game_command"), ["appId"]);
    assert.deepEqual(expectedArgs("discord_set_enabled"), ["enabled", "smallImage"]);
    assert.deepEqual(expectedArgs("list_games"), []);
    assert.deepEqual(expectedArgs("app_info"), []);
    assert.deepEqual(expectedArgs("online_choose"), ["gameId", "igdbId"]);
  });

  test("every window command the title bar sends is allowed by the capability file, and dragging is too", async () => {
    const perms = (JSON.parse(text("src-tauri/capabilities/default.json")) as { permissions: string[] }).permissions;
    const windowCalls = (await everythingTheUiSends()).filter((c) => c.cmd.startsWith("plugin:window|"));
    assert.equal(windowCalls.length, 3);
    for (const { cmd } of windowCalls) {
      const permission = "core:window:allow-" + cmd.slice("plugin:window|".length).replace(/_/g, "-");
      assert.ok(perms.includes(permission), `${cmd} needs ${permission}`);
    }
    assert.ok(perms.includes("core:window:allow-start-dragging"), "the bar is a drag region (data-tauri-drag-region)");
  });
});

describe("the shell's configuration the UI depends on", () => {
  const conf = () => JSON.parse(text("src-tauri/tauri.conf.json")) as {
    identifier: string;
    app: { windows: Array<{ label: string; decorations: boolean; minWidth: number }>; security: { csp: string } };
  };

  test("the window is borderless (the UI draws its own title bar) and the capability targets that window", () => {
    const win = conf().app.windows[0]!;
    assert.equal(win.decorations, false);
    const cap = JSON.parse(text("src-tauri/capabilities/default.json")) as { windows: string[] };
    assert.deepEqual(cap.windows, [win.label]);
  });

  test("the capability grants no file, shell, network or other plugin access", () => {
    const perms = (JSON.parse(text("src-tauri/capabilities/default.json")) as { permissions: string[] }).permissions;
    for (const p of perms) assert.match(p, /^core:(default|window:allow-(minimize|toggle-maximize|close|start-dragging))$/, p);
  });

  const csp = () => conf().app.security.csp;
  const directive = (name: string) => new RegExp(`(?:^|;)\\s*${name}\\s+([^;]*)`).exec(csp())?.[1]?.split(/\s+/) ?? [];
  /** How the page reaches SUL's own Rust side: Tauri's own channel, by its name on Windows and by its name elsewhere. */
  const CHANNEL = ["ipc:", "http://ipc.localhost"];

  test("the content security policy allows the app's own files and blob: pictures/videos, and nothing remote or eval", () => {
    assert.deepEqual(directive("default-src"), ["'self'"]);
    for (const name of ["img-src", "media-src"]) assert.ok(directive(name).includes("blob:"), `${name} needs blob: for the custom background`);
    const others = csp().split(";").filter((part) => !part.trim().startsWith("connect-src")).join(";");
    assert.ok(!/https?:|\*|unsafe-eval/.test(others), `CSP is too open: ${others}`);
    assert.ok(!directive("script-src").includes("'unsafe-inline'"));
  });

  // Without this, WebView2 refuses the channel, and Tauri quietly sends every question and every answer as text instead:
  // a picture then arrives as a list of numbers, and SUL shows none.
  test("the page may use the channel to SUL's own Rust side, and connect to nothing else", () => {
    assert.deepEqual(directive("connect-src"), CHANNEL);
  });

  test("the app identifier is the one the owner chose to keep", () => {
    assert.equal(conf().identifier, "app.soups.unifiedlauncher");
  });
});
