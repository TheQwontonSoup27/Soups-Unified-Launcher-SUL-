import { absent, act, click, installTauri, key, mount, one, pass, resetBrowser, settle, withText } from "./dom";
import assert from "node:assert/strict";
import { afterEach, beforeEach, describe, test } from "node:test";
import { LOOK_MS, PLAY_POLL_MS, tauriLibraryApi, type FeatureId, type GameView, type LibraryApi, type MatrixView, type ScanView } from "../src/lib/library";
import { HoursController } from "../src/lib/hours";
import GameLibrary from "../src/views/GameLibrary";
import { fakeCatalogue } from "./catalogue-fake";
import { aLibrary, gogGame, matrixFor, steamGame } from "./fixtures";
import { fakeHours, hoursView, played } from "./hours-fake";

beforeEach(() => resetBrowser());

/**
 * A backend in memory that follows the core's rules: Steam headless launch is for Steam games only. A game that is started runs
 * until the test empties `running`. Of the programs in `unclear`, it cannot tell which one is the game.
 */
function fakeBackend(saved: GameView[] = [], unclear: string[] = []) {
  const calls: string[] = [];
  const running: string[] = [];
  let games = saved;
  const ticked: Record<string, FeatureId[]> = {};
  const matrix = (id: string): MatrixView => matrixFor(games.find((g) => g.id === id)!, ticked[id] ?? []);
  const api: LibraryApi = {
    ...aLibrary(saved),
    async list() {
      calls.push("list");
      return games;
    },
    async scan(): Promise<ScanView> {
      calls.push("scan");
      games = [steamGame, gogGame];
      return { games, added: 2, updated: 0, returned: 0, missing: 0 };
    },
    async matrix(id) {
      calls.push(`matrix ${id}`);
      return matrix(id);
    },
    async tick(id, feature, enabled) {
      calls.push(`tick ${id} ${feature} ${enabled}`);
      if (feature === "steam_headless" && enabled && games.find((g) => g.id === id)?.source !== "steam") {
        throw "Steam headless launch is for Steam games only.";
      }
      ticked[id] = enabled ? [...(ticked[id] ?? []), feature] : (ticked[id] ?? []).filter((f) => f !== feature);
      return matrix(id);
    },
    async play(appId) {
      calls.push(`play ${appId}`);
    },
    async start(id, program) {
      calls.push(`start ${id} ${program}`);
      if (program === null && unclear.length > 0) return { state: "unclear", programs: unclear };
      running.push(id);
      return { state: "started", program: program ?? "bin/Alpha.exe" };
    },
    async programs(id) {
      calls.push(`programs ${id}`);
      return { programs: ["bin/Alpha.exe", "tools/other.exe"], now: "bin/Alpha.exe" };
    },
    async running() {
      calls.push("running");
      return [...running];
    },
  };
  return { api, calls, running };
}

/** A game's own card in the grid (the "Planned game adapters" cards below it are not these). */
const card = (host: HTMLElement, name: string) =>
  withText(one(host, "[aria-label='Your games']"), "article h3", name).closest("article") as HTMLElement;

describe("the Game Library page, clicked through", () => {
  test("saved games are listed at start without scanning", async () => {
    const { api, calls } = fakeBackend([steamGame]);
    const { host, unmount } = await mount(<GameLibrary api={api} />);
    await settle();
    assert.deepEqual(calls, ["list", "running"]);
    assert.equal(host.querySelectorAll(".game-card").length, 1);
    assert.match(one(host, ".page-header > p[role=status]").textContent ?? "", /Scans only read/);
    unmount();
  });

  test("the folder of a game has a row of its own, between the picture and the buttons", async () => {
    const { host, unmount } = await mount(<GameLibrary api={fakeBackend([steamGame]).api} />);
    await settle();
    const folder = withText(card(host, steamGame.name), "p", steamGame.install_dir);
    assert.ok(folder.previousElementSibling!.matches(".game-card-top"), "above it: the picture, and what is beside it");
    assert.ok(folder.nextElementSibling!.matches(".game-actions"));
    await unmount();
  });

  test("an empty library invites a scan; Scan finds the games and says how many", async () => {
    const { api, calls } = fakeBackend();
    const { host, unmount } = await mount(<GameLibrary api={api} />);
    await settle();
    assert.match(one(host, ".page-header > p[role=status]").textContent ?? "", /No games yet/);
    absent(host.querySelector("[aria-label='Your games']"));

    await click(withText(host, "button", "Scan for games"));
    assert.deepEqual(calls, ["list", "running", "scan"]);
    assert.equal(host.querySelectorAll(".game-card").length, 2);
    assert.equal(one(host, ".page-header > p[role=status]").textContent, "Found 2 games (2 new).");
    unmount();
  });

  test("Compatibility opens a game's matrix inside its own card; ticking shows only what the backend saved", async () => {
    const { api, calls } = fakeBackend([steamGame, gogGame]);
    const { host, unmount } = await mount(<GameLibrary api={api} />);
    await settle();

    await click(withText(card(host, "Helldivers 2"), "button", "Compatibility"));
    assert.ok(card(host, "Helldivers 2").querySelector(".matrix"));
    absent(card(host, "Alpha").querySelector(".matrix"), "the other card stays closed");
    assert.equal(card(host, "Helldivers 2").querySelectorAll("input[type=checkbox]").length, 8);
    assert.ok(calls.includes("matrix steam-553850"));

    const mods = withText(card(host, "Helldivers 2"), "label span", "Mods").parentElement!.querySelector("input")!;
    assert.equal(mods.checked, false);
    await click(mods);
    assert.ok(calls.includes("tick steam-553850 mods true"));
    assert.equal(withText(card(host, "Helldivers 2"), "label span", "Mods").parentElement!.querySelector("input")!.checked, true);

    await click(withText(card(host, "Helldivers 2"), "button", "Compatibility"));
    absent(card(host, "Helldivers 2").querySelector(".matrix"));
    unmount();
  });

  test("a feature that cannot apply is locked, and its card says why", async () => {
    const { api } = fakeBackend([steamGame, gogGame]);
    const { host, unmount } = await mount(<GameLibrary api={api} />);
    await settle();
    await click(withText(card(host, "Alpha"), "button", "Compatibility"));
    const headless = withText(card(host, "Alpha"), "label span", "Steam headless launch").parentElement!.querySelector("input")!;
    assert.equal(headless.disabled, true, "the checkbox is locked for a non-Steam game");
    assert.match(card(host, "Alpha").textContent ?? "", /Steam titles only/);
    absent(card(host, "Helldivers 2").querySelector("[role=alert]"));
    unmount();
  });

  test("a tick the backend refuses bounces back, and the reason is shown on that card only", async () => {
    const api: LibraryApi = { ...fakeBackend([steamGame, gogGame]).api, tick: async () => Promise.reject("Mods cannot be enabled yet.") };
    const { host, unmount } = await mount(<GameLibrary api={api} />);
    await settle();
    await click(withText(card(host, "Helldivers 2"), "button", "Compatibility"));
    const mods = () => withText(card(host, "Helldivers 2"), "label span", "Mods").parentElement!.querySelector("input")!;
    await click(mods());
    assert.equal(mods().checked, false, "the box shows what was saved, not what was clicked");
    assert.equal(one(card(host, "Helldivers 2"), "[role=alert]").textContent, "Mods cannot be enabled yet.");
    absent(card(host, "Alpha").querySelector("[role=alert]"));
    unmount();
  });

  test("Play on a Steam game asks Steam with its app id and confirms on that card", async () => {
    const { api, calls } = fakeBackend([steamGame, gogGame]);
    const { host, unmount } = await mount(<GameLibrary api={api} />);
    await settle();
    await click(withText(card(host, "Helldivers 2"), "button", "Play"));
    assert.ok(calls.includes("play 553850"));
    assert.equal(one(card(host, "Helldivers 2"), "[role=status]").textContent, "Asked Steam to start Helldivers 2.");
    absent(card(host, "Alpha").querySelector(".game-notice"));
    unmount();
  });

  test("Play starts a game that is not from Steam, and its card shows that it runs until it has ended", async () => {
    const { api, calls, running } = fakeBackend([steamGame, gogGame]);
    const { host, unmount } = await mount(<GameLibrary api={api} />);
    await settle();
    await click(withText(card(host, "Alpha"), "button", "Play"));
    assert.ok(calls.includes("start gog-1 null"));
    assert.match(one(card(host, "Alpha"), "[role=status]").textContent ?? "", /^Started Alpha with bin\/Alpha\.exe\./);
    assert.equal(withText<HTMLButtonElement>(card(host, "Alpha"), "button", "Running").disabled, true);
    assert.equal(withText<HTMLButtonElement>(card(host, "Helldivers 2"), "button", "Play").disabled, false);

    await pass(PLAY_POLL_MS);
    withText(card(host, "Alpha"), "button", "Running");
    running.length = 0;
    await pass(PLAY_POLL_MS);
    assert.equal(withText<HTMLButtonElement>(card(host, "Alpha"), "button", "Play").disabled, false);

    calls.length = 0;
    await pass(3 * PLAY_POLL_MS);
    assert.deepEqual(calls, [], "nothing runs, so there is no hurry");
    unmount();
  });

  test("a game that was started without SUL is noticed, and its hours are there when it has ended", async () => {
    const { api, calls, running } = fakeBackend([steamGame, gogGame]);
    const fake = fakeHours();
    const { host, unmount } = await mount(<GameLibrary api={api} hours={new HoursController(fake.api)} />);
    await settle();
    running.push(gogGame.id);
    await pass(LOOK_MS);
    assert.equal(withText<HTMLButtonElement>(card(host, "Alpha"), "button", "Running").disabled, true);
    const asked = fake.calls.length;
    await pass(PLAY_POLL_MS);
    assert.equal(fake.calls.length, asked, "it still runs, so there is nothing new");

    running.length = 0;
    fake.now = hoursView({ games: [played(gogGame.id, 90)] });
    await pass(PLAY_POLL_MS);
    withText(card(host, "Alpha"), "button", "Play");
    assert.match(card(host, "Alpha").textContent ?? "", /1 h 30 min played/);
    unmount();
    calls.length = 0;
    await pass(LOOK_MS);
    assert.deepEqual(calls, [], "the page is gone");
  });

  test("whoever comes back to SUL sees at once which games run", async () => {
    const { api, calls, running } = fakeBackend([gogGame]);
    const { host, unmount } = await mount(<GameLibrary api={api} />);
    await settle();
    running.push(gogGame.id);
    const back = () => act(async () => void window.dispatchEvent(new Event("focus")));
    await back();
    withText(card(host, "Alpha"), "button", "Running");
    unmount();
    calls.length = 0;
    await back();
    assert.deepEqual(calls, [], "the page is gone");
  });

  const dialog = (host: HTMLElement) => one(host, "[role=dialog]");

  test("when SUL cannot tell which program is the game, it asks once and starts the answer", async () => {
    const { api, calls } = fakeBackend([gogGame], ["one.exe", "bin/two.exe"]);
    const { host, unmount } = await mount(<GameLibrary api={api} />);
    await settle();
    await click(withText(card(host, "Alpha"), "button", "Play"));
    assert.equal(dialog(host).getAttribute("aria-label"), "Which program starts Alpha?");
    assert.deepEqual([...dialog(host).querySelectorAll("li button")].map((b) => b.textContent), ["one.exe", "bin/two.exe"]);
    assert.equal(document.activeElement?.textContent, "one.exe", "the likeliest one is one key press away");
    assert.match(dialog(host).textContent ?? "", /SUL cannot tell which one is the game/);

    await key("Escape");
    absent(host.querySelector("[role=dialog]"));
    assert.ok(!calls.some((c) => c.startsWith("start gog-1 one")), "nothing was started");

    await click(withText(card(host, "Alpha"), "button", "Play"));
    await click(withText(dialog(host), "button", "bin/two.exe"));
    absent(host.querySelector("[role=dialog]"));
    assert.ok(calls.includes("start gog-1 bin/two.exe"));
    withText(card(host, "Alpha"), "button", "Running");
    unmount();
  });

  test("a program that does not start leaves the question open and says why", async () => {
    const { api } = fakeBackend([gogGame], ["one.exe", "two.exe"]);
    let refuse!: (why: string) => void;
    const start: LibraryApi["start"] = (id, program) => (program === null ? api.start(id, program) : new Promise((_, reject) => (refuse = reject)));
    const { host, unmount } = await mount(<GameLibrary api={{ ...api, start }} />);
    await settle();
    await click(withText(card(host, "Alpha"), "button", "Play"));
    await click(withText(dialog(host), "button", "one.exe"));
    assert.equal(one(dialog(host), "[role=status]").textContent, "Starting…");
    await act(async () => refuse("Windows could not start one.exe"));
    assert.equal(one(dialog(host), "[role=alert]").textContent, "Windows could not start one.exe");
    unmount();
  });

  test("the details of a game that is not from Steam say that it runs, and offer another program", async () => {
    const gone: GameView = { ...gogGame, id: "gog-2", name: "Beta", present: false };
    const { api, calls } = fakeBackend([steamGame, gogGame, gone]);
    const catalogue = fakeCatalogue([steamGame, gogGame, gone]);
    const { host, unmount } = await mount(<GameLibrary api={api} catalogueApi={catalogue.api} />);
    await settle();
    await click(withText(card(host, "Helldivers 2"), "button", "Details"));
    assert.doesNotMatch(card(host, "Helldivers 2").textContent ?? "", /Choose another program/, "Steam picks the program of its games");
    await click(withText(card(host, "Beta"), "button", "Details"));
    assert.doesNotMatch(card(host, "Beta").textContent ?? "", /Choose another program/, "its folder is not there");

    await click(withText(card(host, "Alpha"), "button", "Details"));
    await click(withText(card(host, "Alpha"), "button", "Choose another program"));
    assert.ok(calls.includes("programs gog-1"));
    assert.deepEqual([...dialog(host).querySelectorAll("li")].map((li) => li.textContent), ["bin/Alpha.exe used now", "tools/other.exe"]);
    assert.doesNotMatch(dialog(host).textContent ?? "", /SUL cannot tell/);
    assert.match(card(host, "Alpha").textContent ?? "", /Now: Not running/);
    await click(withText(dialog(host), "button", "tools/other.exe"));
    assert.ok(calls.includes("start gog-1 tools/other.exe"));
    assert.match(card(host, "Alpha").textContent ?? "", /Now: Running/);
    unmount();
  });

  test("a library that cannot be read is reported as an alert, not a blank page", async () => {
    const api: LibraryApi = { ...fakeBackend().api, list: async () => Promise.reject("the game library could not be opened: denied") };
    const { host, unmount } = await mount(<GameLibrary api={api} />);
    await settle();
    assert.equal(one(host, "p[role=alert]").textContent, "the game library could not be opened: denied");
    unmount();
  });

  test("in a plain browser the scan button is off and the page says scanning needs the desktop app", async () => {
    const { host, unmount } = await mount(<GameLibrary />);
    await settle();
    assert.equal(withText<HTMLButtonElement>(host, "button", "Scan for games").disabled, true);
    assert.match(host.textContent ?? "", /scanning needs the desktop app/);
    unmount();
  });
});

describe("the real bridge to the desktop app", () => {
  let tauri: ReturnType<typeof installTauri> | null = null;
  afterEach(() => {
    tauri?.remove();
    tauri = null;
  });

  test("there is no bridge in a plain browser", () => {
    assert.equal(tauriLibraryApi(), null);
  });

  test("each call sends the command name and camelCase argument names the Rust side expects", async () => {
    tauri = installTauri(() => []);
    const api = tauriLibraryApi()!;
    await api.list();
    await api.scan();
    await api.matrix("steam-553850");
    await api.tick("steam-553850", "steam_headless", true);
    await api.play(553850);
    await api.start("gog-1", null);
    await api.start("gog-1", "bin/two.exe");
    await api.programs("gog-1");
    await api.running();
    assert.deepEqual(tauri.calls, [
      { cmd: "list_games", args: {} },
      { cmd: "scan_games_command", args: {} },
      { cmd: "get_game_matrix", args: { gameId: "steam-553850" } },
      { cmd: "update_feature_tick", args: { gameId: "steam-553850", feature: "steam_headless", enabled: true } },
      { cmd: "launch_game_command", args: { appId: 553850 } },
      { cmd: "play_game", args: { gameId: "gog-1", program: null } },
      { cmd: "play_game", args: { gameId: "gog-1", program: "bin/two.exe" } },
      { cmd: "play_programs", args: { gameId: "gog-1" } },
      { cmd: "play_now", args: {} },
    ]);
  });

  test("a list of running games that holds anything but ids is not used", async () => {
    for (const wrong of [null, "gog-1", [1]]) {
      tauri = installTauri(() => wrong);
      await assert.rejects(tauriLibraryApi()!.running(), /does not understand/);
      tauri.remove();
    }
  });

  test("an error string from a Rust command reaches the page unchanged", async () => {
    tauri = installTauri((cmd) => {
      if (cmd === "launch_game_command") throw "a failure from Rust";
      return [steamGame];
    });
    const { host, unmount } = await mount(<GameLibrary />);
    await settle();
    await click(withText(card(host, "Helldivers 2"), "button", "Play"));
    assert.equal(one(card(host, "Helldivers 2"), "[role=alert]").textContent, "a failure from Rust");
    unmount();
  });
});

describe("the Game Library page, narrowed by the search", () => {
  const status = (host: HTMLElement) => one(host, ".page-header > p[role=status]").textContent;
  const shownGames = (host: HTMLElement) => [...host.querySelectorAll("[aria-label='Your games'] .game-card h3")].map((h) => h.textContent);

  test("only the matching games are shown, and the page says how many of how many", async () => {
    const { api } = fakeBackend([steamGame, gogGame]);
    const { host, unmount } = await mount(<GameLibrary api={api} query="alpha" />);
    await settle();
    assert.deepEqual(shownGames(host), ["Alpha"]);
    assert.equal(status(host), "Showing 1 of 2 games matching “alpha”.");
    unmount();
  });

  test("a search that matches nothing says so and shows no cards", async () => {
    const { api } = fakeBackend([steamGame, gogGame]);
    const { host, unmount } = await mount(<GameLibrary api={api} query="  zzz " />);
    await settle();
    assert.equal(host.querySelectorAll(".game-card").length, 0);
    assert.equal(status(host), "No games match “zzz”.");
    unmount();
  });

  test("a blank search changes nothing", async () => {
    const { api } = fakeBackend([steamGame, gogGame]);
    const { host, unmount } = await mount(<GameLibrary api={api} query="   " />);
    await settle();
    assert.deepEqual(shownGames(host), ["Helldivers 2", "Alpha"]);
    assert.match(status(host) ?? "", /Scans only read/);
    unmount();
  });

  test("with no games saved yet the page still invites a scan, whatever is typed", async () => {
    const { api } = fakeBackend();
    const { host, unmount } = await mount(<GameLibrary api={api} query="alpha" />);
    await settle();
    assert.match(status(host) ?? "", /No games yet/);
    unmount();
  });

  test("a card that stays visible keeps working: Compatibility opens its matrix", async () => {
    const { api, calls } = fakeBackend([steamGame, gogGame]);
    const { host, unmount } = await mount(<GameLibrary api={api} query="hell" />);
    await settle();
    await click(withText(card(host, "Helldivers 2"), "button", "Compatibility"));
    assert.ok(calls.includes("matrix steam-553850"), calls.join(", "));
    unmount();
  });
});
