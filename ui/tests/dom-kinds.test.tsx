import { absent, choose, click, installTauri, mount, one, resetBrowser, settle, submit, type, withText } from "./dom";
import assert from "node:assert/strict";
import { beforeEach, describe, test } from "node:test";
import type { GameView, LibraryApi } from "../src/lib/library";
import GameLibrary from "../src/views/GameLibrary";
import ModsView from "../src/views/ModsView";
import { aRecipe, fakeBuilder, recipeView } from "./builder-fake";
import { fakeCatalogue } from "./catalogue-fake";
import { aLibrary, adultGame, gogGame, puzzleGame, steamGame } from "./fixtures";
import { aFolder, fakeFolders } from "./folders-fake";
import { build, fakeManager } from "./manager-fake";
import { fakeMods, mod } from "./mods-fake";
import { aBuild, aRefusal, aView, fakePlay } from "./play-fake";

beforeEach(() => resetBrowser());

const ALL: GameView[] = [adultGame, steamGame, gogGame, puzzleGame];
const ADULT = adultGame.name; // "Grown Up", in a folder of the category "Card games"

/** A library that lists `games`, and `afterScan` once it was scanned. */
function library(games: GameView[] = ALL, afterScan = games) {
  const calls: string[] = [];
  let now = games;
  const api: LibraryApi = {
    ...aLibrary(games),
    list: async () => (calls.push("list"), now),
    scan: async () => {
      calls.push("scan");
      now = afterScan;
      return { games: now, added: 0, updated: 0, returned: 0, missing: 0 };
    },
  };
  return { api, calls };
}

async function page(props: Partial<Parameters<typeof GameLibrary>[0]> = {}) {
  const m = await mount(<GameLibrary api={library().api} {...props} />);
  await settle();
  return m;
}

const shown = (host: HTMLElement) => [...(host.querySelector("[aria-label='Your games']")?.querySelectorAll("article h3") ?? [])].map((h) => h.textContent);
const row = (host: HTMLElement, label: string) => one(host, `section[aria-label='${label}']`);
const buttons = (host: HTMLElement, label: string) => [...row(host, label).querySelectorAll("button")].map((b) => b.textContent);
const KINDS = "Filter by kind";
const press = (host: HTMLElement, button: string, label = KINDS) => click(withText(row(host, label), "button", button));
const summary = (host: HTMLElement) => one(host, ".page-header > p[role=status]").textContent ?? "";
const folders = (host: HTMLElement) => one(host, "section[aria-label='Folders with games']");
const form = (host: HTMLElement) => one<HTMLFormElement>(folders(host), "form");
const field = (host: HTMLElement, label: string) => withText(form(host), "label", label).querySelector("input") as HTMLInputElement;

/** Nothing on the page may give a game for adults away: not its name, and not its id or its folder either. */
function namesNoAdultGame(host: HTMLElement) {
  for (const word of [ADULT, adultGame.id, adultGame.install_dir]) assert.ok(!host.innerHTML.includes(word), `the page shows ${word}`);
}

describe("kinds of games on the Game Library page, clicked through", () => {
  test("it starts with every game but those for adults; a kind shows exactly its games, and All games brings the others back", async () => {
    const { host, unmount } = await page();
    assert.deepEqual(buttons(host, KINDS), ["All games (3)", "In your folder (1)", "Steam (1)", "GOG (1)", "NSFW (1)"]);
    assert.deepEqual(shown(host), [steamGame.name, gogGame.name, puzzleGame.name]);
    namesNoAdultGame(host);

    await press(host, "In your folder (1)");
    assert.deepEqual(shown(host), [puzzleGame.name]);
    await press(host, "NSFW (1)");
    assert.deepEqual(shown(host), [ADULT]);
    assert.equal(withText(row(host, KINDS), "button", "NSFW (1)").getAttribute("aria-pressed"), "true");
    assert.deepEqual([...one(host, ".game-meta").querySelectorAll(".tag-kind")].map((t) => t.textContent), ["NSFW"], "its card names one kind, too");

    await press(host, "All games (3)");
    assert.deepEqual(shown(host), [steamGame.name, gogGame.name, puzzleGame.name]);
    namesNoAdultGame(host);
    unmount();
  });

  test("a game of another launcher is found under the name of that launcher", async () => {
    const epic: GameView = { ...puzzleGame, id: "epic", name: "Far Quest", source: "drive_scan", launcher: "Epic Games", kind: null };
    const { host, unmount } = await page({ api: library([...ALL, epic]).api });
    assert.deepEqual(buttons(host, KINDS), ["All games (4)", "In your folder (1)", "Steam (1)", "GOG (1)", "Epic Games (1)", "NSFW (1)"]);
    await press(host, "Epic Games (1)");
    assert.deepEqual(shown(host), [epic.name]);
    assert.deepEqual([...one(host, ".game-meta").querySelectorAll(".tag-kind")].map((t) => t.textContent), ["Epic Games"], "its card says so, too");
    unmount();
  });

  test("games of one kind need no buttons, unless they are for adults", async () => {
    const one = await page({ api: library([steamGame]).api });
    absent(one.host.querySelector(`section[aria-label='${KINDS}']`));
    one.unmount();
    const { host, unmount } = await page({ api: library([adultGame]).api });
    assert.deepEqual(buttons(host, KINDS), ["All games (0)", "NSFW (1)"]);
    assert.deepEqual(shown(host), []);
    unmount();
  });

  test("the search looks in the chosen kind, and says so when games for adults were left out", async () => {
    const { host, unmount } = await page({ query: "grown" });
    assert.deepEqual(shown(host), []);
    assert.equal(summary(host), "No games match “grown”. Games marked NSFW are searched only while their button is pressed.");
    await press(host, "NSFW (1)");
    assert.deepEqual(shown(host), [ADULT]);
    assert.equal(summary(host), "Showing 1 of 1 games matching “grown”.");
    unmount();
    const other = await page({ api: library([steamGame, gogGame]).api, query: "grown" });
    assert.equal(summary(other.host), "No games match “grown”.");
    other.unmount();
  });

  test("All games brings every game back, whatever else was pressed; another kind keeps the categories that it has, too", async () => {
    const { api } = fakeCatalogue(ALL, { [steamGame.id]: ["RPG", "Zen"], [gogGame.id]: ["RPG"] });
    const { host, unmount } = await page({ catalogueApi: api });
    const CATEGORIES = "Filter by category";
    await press(host, "Zen (1)", CATEGORIES);
    await press(host, "RPG (1)", CATEGORIES);
    await press(host, "GOG (1)");
    assert.deepEqual(shown(host), [gogGame.name]);
    assert.equal(summary(host), "Showing 1 of 1 games in “RPG”.");
    await press(host, "All games (3)");
    assert.deepEqual(shown(host), [steamGame.name, gogGame.name, puzzleGame.name]);
    assert.equal(withText(row(host, CATEGORIES), "button", "All games (3)").getAttribute("aria-pressed"), "true");
    unmount();
  });

  test("the builds and the Play panel name a game for adults only while its kind is chosen", async () => {
    const id = "grown-original-1";
    const manager = fakeManager({ builds: [build(id, adultGame.id, "original")] });
    const plays = fakePlay(aView([aBuild(id, { game_id: adultGame.id })], { history: [{ ...aRefusal(id, { reason: "no_adapter" }), game_id: adultGame.id }] }));
    const { host, unmount } = await page({ managerApi: manager.api, playApi: plays.api });
    const offered = () => [...one(host, "form[aria-label='Add a build']").querySelectorAll("select")[0]!.options].map((o) => o.textContent);
    namesNoAdultGame(host);
    assert.deepEqual(offered(), [steamGame.name, gogGame.name, puzzleGame.name]);

    await press(host, "NSFW (1)");
    assert.ok(offered().includes(ADULT));
    one(host, `[aria-label='Managed builds'] [aria-label='Builds of ${ADULT}']`);
    assert.match(one(host, "section[aria-label='Play a managed build']").textContent ?? "", new RegExp(ADULT));
    unmount();
  });

  test("what a panel said about a game for adults is gone when another kind is chosen", async () => {
    const { host, unmount } = await page({ managerApi: fakeManager().api });
    await press(host, "NSFW (1)");
    const add = one(host, "form[aria-label='Add a build']");
    await choose(add.querySelector("select")!, adultGame.id);
    await type(withText(add, "label", "Game version").querySelector("input")!, "1.0");
    await click(withText(add, "button", "Record in place…"));
    await click(withText(one(host, "[role=dialog]"), "button", "Record"));
    assert.match(host.textContent ?? "", new RegExp(`Recorded ${ADULT} where it is`));

    await press(host, "All games (3)");
    namesNoAdultGame(host);
    unmount();
  });
});

describe("folders with games on the Game Library page, clicked through", () => {
  /** The page with its folders opened. */
  async function opened(button: string, props: Parameters<typeof page>[0]) {
    const m = await page(props);
    await click(withText(one(m.host, ".page-header"), "button", button));
    return m;
  }

  test("each folder is listed with its kind and how many games were found in it", async () => {
    const { host, unmount } = await opened("Your folders (2)", { foldersApi: fakeFolders([aFolder(), aFolder({ id: "2", path: "E:\\Mine\\Cards", kind: "Card games", adult: true, games: 0 })]).api });
    assert.deepEqual(
      [...folders(host).querySelectorAll("li")].map((li) => [li.querySelector("code")?.textContent, [...li.querySelectorAll(".tag")].map((t) => t.textContent), li.querySelector(".muted")?.textContent]),
      [
        ["E:\\Mine\\Puzzles", ["Puzzle games"], "1 game found"],
        ["E:\\Mine\\Cards", ["Card games", "NSFW"], "No games found"],
      ],
    );
    unmount();
  });

  test("adding a folder sends it, searches it and shows its games at once and no others, whatever was pressed", async () => {
    const other: GameView = { ...adultGame, id: "lib-other-1", name: "Other", kind: "Other games" };
    const lib = library([steamGame], [...ALL, other]);
    const fake = fakeFolders();
    const { host, unmount } = await opened("Add a folder", { api: lib.api, foldersApi: fake.api, catalogueApi: fakeCatalogue(ALL).api });
    await click(withText(one(host, ".page-header"), "button", "Favorites (0)"));
    await type(field(host, "Folder"), "E:\\Mine\\Cards");
    await type(field(host, "Category of these games"), "card games");
    await click(one(form(host), "input[type=checkbox]"));
    await submit(form(host));
    await settle();
    assert.deepEqual(fake.calls.filter((c) => c !== "view"), ["add E:\\Mine\\Cards | card games | true"]);
    assert.deepEqual(lib.calls, ["list", "scan"]);
    assert.deepEqual(shown(host), [ADULT]);
    assert.equal(summary(host), "Showing 1 of 2 games in “Card games”.");
    assert.equal(fake.calls.at(-1), "view", "the numbers of games are asked for again after the search");
    assert.equal(field(host, "Folder").value, "");
    assert.equal(one<HTMLInputElement>(form(host), "input[type=checkbox]").checked, false);
    unmount();
  });

  test("a folder whose category is typed as NSFW gets that mark, whether its box was ticked or not", async () => {
    const fake = fakeFolders();
    const { host, unmount } = await opened("Add a folder", { foldersApi: fake.api });
    await type(field(host, "Folder"), "E:\\Mine\\Cards");
    await type(field(host, "Category of these games"), " nsfw ");
    await submit(form(host));
    assert.ok(fake.calls.includes("add E:\\Mine\\Cards | nsfw | true"));
    unmount();
  });

  test("a refused folder shows the reason and keeps what was typed, and nothing is searched", async () => {
    const lib = library();
    const { host, unmount } = await opened("Add a folder", { api: lib.api, foldersApi: { ...fakeFolders().api, add: async () => Promise.reject("there is no folder E:\\Nope") } });
    await type(field(host, "Folder"), "E:\\Nope");
    await type(field(host, "Category of these games"), "Puzzle games");
    await submit(form(host));
    assert.equal(one(folders(host), "[role=alert]").textContent, "there is no folder E:\\Nope");
    assert.equal(field(host, "Folder").value, "E:\\Nope");
    assert.deepEqual(lib.calls, ["list"]);
    unmount();
  });

  test("taking a folder out asks first and says that no file is touched; then its games are gone, and the others are shown", async () => {
    const lib = library(ALL, [steamGame]);
    const fake = fakeFolders([aFolder()]);
    const { host, unmount } = await opened("Your folders (1)", { api: lib.api, foldersApi: fake.api });
    await press(host, "In your folder (1)");
    const takeOut = () => click(one(folders(host), "button[aria-label='Take out E:\\\\Mine\\\\Puzzles']"));
    await takeOut();
    assert.match(one(host, "[role=dialog]").textContent ?? "", /E:\\Mine\\Puzzles.*Nothing on the drive is deleted, moved or changed/);
    await click(withText(one(host, "[role=dialog]"), "button", "Cancel"));
    absent(host.querySelector("[role=dialog]"));
    assert.deepEqual(fake.calls.filter((c) => c !== "view"), []);

    await takeOut();
    await click(withText(one(host, "[role=dialog]"), "button", "Take out"));
    await settle();
    absent(host.querySelector("[role=dialog]"));
    assert.ok(fake.calls.includes("remove folder-1"));
    assert.deepEqual(lib.calls, ["list", "scan"]);
    assert.deepEqual(shown(host), [steamGame.name]);
    assert.equal(folders(host).querySelectorAll("li").length, 0);
    unmount();
  });

  test("Change puts the folder into the form, where its kind can be corrected", async () => {
    const { host, unmount } = await opened("Your folders (1)", { foldersApi: fakeFolders([aFolder({ adult: true })]).api });
    await click(one(folders(host), "button[aria-label='Change E:\\\\Mine\\\\Puzzles']"));
    assert.equal(field(host, "Folder").value, "E:\\Mine\\Puzzles");
    assert.equal(field(host, "Category of these games").value, "Puzzle games");
    assert.equal(one<HTMLInputElement>(form(host), "input[type=checkbox]").checked, true);
    unmount();
  });

  test("without a backend there is no such panel, and a page with a pretend library does not reach for the real one", async () => {
    const tauri = installTauri(() => []);
    const { host, unmount } = await page();
    assert.doesNotMatch(one(host, ".page-header").textContent ?? "", /Add a folder|Your folders/);
    assert.deepEqual(tauri.calls, []);
    unmount();
    tauri.remove();
  });
});

describe("kinds of games on the Mods page, clicked through", () => {
  test("a game for adults is offered and named only while its kind is chosen", async () => {
    const mods = fakeMods({ mods: [mod(adultGame.id, "louder", "1.0")] });
    const builder = fakeBuilder({ recipes: [recipeView(aRecipe(adultGame.id))] });
    const { host, unmount } = await mount(<ModsView libraryApi={library().api} api={mods.api} builderApi={builder.api} />);
    await settle();
    namesNoAdultGame(host);
    assert.deepEqual(buttons(host, KINDS), ["All games (3)", "In your folder (1)", "Steam (1)", "GOG (1)", "NSFW (1)"]);
    await press(host, "NSFW (1)");
    assert.match(one(host, "section[aria-label='Mods and profiles']").textContent ?? "", new RegExp(ADULT));
    assert.match(one(host, "section[aria-label='Mod builder and patches']").textContent ?? "", new RegExp(ADULT));
    unmount();
  });
});
