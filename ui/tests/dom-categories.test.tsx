import { absent, click, installTauri, mount, one, resetBrowser, settle, submit, type, waitFor, withText } from "./dom";
import assert from "node:assert/strict";
import { beforeEach, describe, test } from "node:test";
import { COMMON } from "../src/lib/categories";
import type { GameView, LibraryApi } from "../src/lib/library";
import type { StorePageApi } from "../src/lib/storePage";
import GameLibrary from "../src/views/GameLibrary";
import { fakeCatalogue } from "./catalogue-fake";
import { aLibrary, adultGame, gogGame, puzzleGame, steamGame } from "./fixtures";

beforeEach(() => resetBrowser());

const HD = steamGame.name; // "Helldivers 2"
const ALPHA = gogGame.name; // "Alpha"
const PUZZLE = puzzleGame.name; // Its folder has the category "Puzzle games".
const ADULT = adultGame.name; // Its folder has the category "Card games".

interface Setup {
  games?: GameView[];
  /** What the owner gave to games, by their ids. */
  given?: Record<string, string[]>;
  /** What Steam says about games, by their ids. */
  steam?: Record<string, string[]>;
  query?: string;
}

async function page({ games = [steamGame, gogGame], given = {}, steam = {}, query = "" }: Setup = {}) {
  const fake = fakeCatalogue(games, given);
  const storeApi: StorePageApi = { of: async () => null, tags: async () => steam };
  const m = await mount(<GameLibrary api={aLibrary(games)} catalogueApi={fake.api} storeApi={storeApi} query={query} />);
  await settle();
  return { fake, ...m };
}

const words = (all: Iterable<Element>) => [...all].map((el) => el.textContent);
const shown = (host: HTMLElement) => words(host.querySelectorAll("[aria-label='Your games'] article h3"));
const card = (host: HTMLElement, name: string) => withText(one(host, "[aria-label='Your games']"), "article h3", name).closest("article") as HTMLElement;
const summary = (host: HTMLElement) => one(host, ".page-header > p[role=status]").textContent ?? "";
const alerts = (host: HTMLElement) => words(host.querySelectorAll("[role=alert]")).join(" | ");
const kind = (host: HTMLElement, text: string) => click(withText(one(host, "section[aria-label='Filter by kind']"), "button", text));
/** The owner's categories on a card, and those that Steam says. */
const onCard = (host: HTMLElement, name: string) => words(card(host, name).querySelectorAll(".tag[title='One of your categories']"));
const ofSteam = (host: HTMLElement, name: string) => words(card(host, name).querySelectorAll(".tag[title='Steam says so']"));

const ROW = "section[aria-label='Filter by category'] > .row";
const chip = (host: HTMLElement, text: string) => withText<HTMLButtonElement>(one(host, ROW), "button", text);
/** The buttons that narrow the games down, with an x before those that are pressed. */
const row = (host: HTMLElement) =>
  [...one(host, ROW).children].filter((b) => b.hasAttribute("aria-pressed")).map((b) => `${b.getAttribute("aria-pressed") === "true" ? "x " : ""}${b.textContent}`);

const panel = (host: HTMLElement, name: string) => one(host, `section[aria-label='Details of ${name}']`);
const group = (host: HTMLElement, name: string) => one(panel(host, name), "[aria-label='Categories of this game']");
const said = (host: HTMLElement, name: string) => one(panel(host, name), "[role=status]").textContent ?? "";
const toggle = (host: HTMLElement, name: string, category: string) => withText<HTMLButtonElement>(group(host, name), "button[aria-pressed]", category);
const pressed = (host: HTMLElement, name: string) => words(group(host, name).querySelectorAll("button[aria-pressed=true]"));

async function open(host: HTMLElement, name: string) {
  await click(one(card(host, name), `button[aria-label='Details of ${name}']`));
  await waitFor(() => !/Loading details/.test(panel(host, name).textContent ?? ""), `details of ${name}`);
}
async function add(host: HTMLElement, name: string, text: string) {
  await type(one<HTMLInputElement>(group(host, name), "input[type=text]"), text);
  await submit(one<HTMLFormElement>(group(host, name), "form"));
}

/** Where one category is put on many games. */
const editor = (host: HTMLElement) => one(host, "section[aria-label='Put games in a category']");
const boxes = (host: HTMLElement) =>
  [...editor(host).querySelectorAll<HTMLInputElement>("input[type=checkbox]")].map((b) => `${b.checked ? "x " : ""}${b.closest("label")!.textContent}${b.disabled ? " (fixed)" : ""}`);
const box = (host: HTMLElement, name: string) => withText(editor(host), "label", name).querySelector("input")!;
async function pick(host: HTMLElement, name: string) {
  await type(one<HTMLInputElement>(editor(host), "input[type=text]"), name);
  await submit(one<HTMLFormElement>(editor(host), "form"));
}

describe("the row of categories, clicked through", () => {
  test("without a backend there are no categories and no stars, and the games are still listed", async () => {
    const { host, unmount } = await mount(<GameLibrary api={aLibrary([steamGame, gogGame])} catalogueApi={null} />);
    await settle();
    assert.deepEqual(shown(host), [HD, ALPHA]);
    absent(host.querySelector(ROW));
    absent(host.querySelector("button[aria-label^='Favorite'], button[aria-label^='Details of']"));
    assert.doesNotMatch(host.textContent ?? "", /Favorites/);
    unmount();
  });

  test("a page with a pretend library does not reach for the real backend", async () => {
    const tauri = installTauri(() => {
      throw "the real backend must not be used";
    });
    const { host, unmount } = await mount(<GameLibrary api={aLibrary([steamGame, gogGame])} />);
    await settle();
    assert.deepEqual(tauri.calls, []);
    absent(host.querySelector(ROW));
    unmount();
    tauri.remove();
  });

  test("while no game has any, there is only the button to give them some", async () => {
    const { host, unmount } = await page();
    assert.deepEqual(words(one(host, ROW).querySelectorAll("button")), ["Edit categories"]);
    unmount();
  });

  test("it has the owner's own, that of a folder and Steam's, each with the number of its games", async () => {
    const { host, unmount } = await page({ games: [steamGame, gogGame, puzzleGame], given: { [gogGame.id]: ["Zen"] }, steam: { [steamGame.id]: ["Action", "Co-op"] } });
    assert.deepEqual(row(host), ["x All games (3)", "Puzzle games (1)", "Zen (1)", "Action (1)", "Co-op (1)"]);
    assert.deepEqual([HD, ALPHA, PUZZLE].map((name) => onCard(host, name)), [[], ["Zen"], ["Puzzle games"]]);
    unmount();
  });

  test("a card names the first ones of Steam's, too, while there are fewer than three of the owner's", async () => {
    const steam = { [steamGame.id]: ["Action", "co-op", "RPG", "Zen"], [gogGame.id]: ["Action", "Co-op"] };
    const { host, unmount } = await page({ given: { [steamGame.id]: ["Co-op", "Favorites"], [gogGame.id]: ["A", "B", "C"] }, steam });
    assert.deepEqual([onCard(host, HD), ofSteam(host, HD)], [["Co-op"], ["Action", "RPG"]], "each only once, and never a favorite");
    assert.deepEqual([onCard(host, ALPHA), ofSteam(host, ALPHA)], [["A", "B", "C"], []]);
    unmount();
  });

  test("a card names a few of the owner's and how many more there are", async () => {
    const names = ["A", "B", "C", "D", "E", "F", "G", "H"];
    const steam = { [gogGame.id]: ["Q", "R", "S", "T", "U", "V", "W"] };
    const { host, unmount } = await page({ given: { [gogGame.id]: names, [steamGame.id]: names.slice(0, 6) }, steam });
    assert.deepEqual([onCard(host, ALPHA), ofSteam(host, ALPHA)], [names.slice(0, 5), []]);
    assert.equal(withText(card(host, ALPHA), ".game-meta .muted", "+3 more").title, "F, G, H");
    assert.deepEqual(onCard(host, HD), names.slice(0, 6), "one more needs no more room than saying so");
    unmount();
  });

  test("pressing several leaves the games that have all of them and says so; pressing one again, or All games, brings the others back", async () => {
    const { host, unmount } = await page({ given: { [gogGame.id]: ["RPG", "Zen"], [steamGame.id]: ["RPG"] } });
    await click(chip(host, "RPG (2)"));
    await click(chip(host, "Zen (1)"));
    assert.deepEqual(shown(host), [ALPHA]);
    assert.deepEqual(row(host), ["All games (2)", "x RPG (1)", "x Zen (1)"]);
    assert.equal(summary(host), "Showing 1 of 2 games in “RPG” and “Zen”.");
    await click(chip(host, "Zen (1)"));
    assert.deepEqual(shown(host), [HD, ALPHA]);
    assert.deepEqual(row(host), ["All games (2)", "x RPG (2)", "Zen (1)"]);
    await click(chip(host, "All games (2)"));
    assert.deepEqual(row(host), ["x All games (2)", "RPG (2)", "Zen (1)"]);
    assert.doesNotMatch(summary(host), /Showing/);
    unmount();
  });

  test("one that would leave no game cannot be pressed", async () => {
    const { host, unmount } = await page({ given: { [gogGame.id]: ["Zen"], [steamGame.id]: ["RPG"] } });
    await click(chip(host, "RPG (1)"));
    assert.equal(chip(host, "Zen (0)").disabled, true);
    assert.equal(chip(host, "RPG (1)").disabled, false);
    unmount();
  });

  test("they and the search combine, and the search finds a category, too", async () => {
    const setup = { given: { [gogGame.id]: ["Co-op"], [steamGame.id]: ["Co-op", "RPG"] } };
    const both = await page({ ...setup, query: "alpha" });
    assert.deepEqual(shown(both.host), [ALPHA]);
    assert.equal(summary(both.host), "Showing 1 of 2 games matching “alpha”.");
    await click(chip(both.host, "RPG (1)"));
    assert.deepEqual(shown(both.host), []);
    assert.equal(summary(both.host), "No games match “alpha” in “RPG”.");
    both.unmount();
    const found = await page({ ...setup, steam: { [gogGame.id]: ["Open World"] }, query: "world co-op" });
    assert.deepEqual(shown(found.host), [ALPHA]);
    found.unmount();
  });

  test("only the first few are there until the button for all of them is pressed, and what is pressed stays", async () => {
    const many = Array.from({ length: 20 }, (_, i) => `Word ${String.fromCharCode(65 + i)}`);
    const { host, unmount } = await page({ steam: { [steamGame.id]: many, [gogGame.id]: ["Word T"] } });
    assert.deepEqual(row(host).slice(1), ["Word T (2)", ...many.slice(0, 7).map((name) => `${name} (1)`)], "that of the most games comes first");
    const more = chip(host, "All 20 categories");
    assert.equal(more.getAttribute("aria-expanded"), "false");
    await click(more);
    assert.deepEqual(row(host).slice(1), many.map((name) => `${name} (${name === "Word T" ? 2 : 1})`), "all of them are in the order of the alphabet");
    await click(chip(host, "Word R (1)"));
    await click(chip(host, "Fewer categories"));
    assert.deepEqual(row(host).slice(-2), ["Word G (1)", "x Word R (1)"]);
    unmount();
  });

  test("the lists are asked for again when a scan changed which games there are, and not otherwise", async () => {
    let listed: GameView[] = [];
    const games = [steamGame, gogGame];
    const lib: LibraryApi = { ...aLibrary(games), list: async () => listed, scan: async () => ((listed = games), { games, added: 2, updated: 0, returned: 0, missing: 0 }) };
    const fake = fakeCatalogue(games, { [gogGame.id]: ["RPG"] });
    let steam = 0;
    const storeApi: StorePageApi = { of: async () => null, tags: async () => (steam++, { [steamGame.id]: ["Action"] }) };
    const { host, unmount } = await mount(<GameLibrary api={lib} catalogueApi={fake.api} storeApi={storeApi} />);
    await settle();
    const asked = () => [fake.calls.filter((c) => c.op === "view").length, steam];
    const before = asked();
    absent(host.querySelector(ROW), "there are no games yet");

    await click(withText(host, "button", "Scan for games"));
    await waitFor(() => asked()[0] === before[0]! + 1, "one new request");
    assert.deepEqual(row(host), ["x All games (2)", "RPG (1)", "Action (1)"]);
    assert.equal(steam, before[1]! + 1);
    await click(withText(host, "button", "Scan for games"));
    await settle();
    assert.deepEqual(asked(), before.map((n) => n + 1));
    unmount();
  });

  test("when Steam's words cannot be read, the owner's are still there", async () => {
    const storeApi: StorePageApi = { of: async () => null, tags: async () => Promise.reject("no") };
    const { host, unmount } = await mount(<GameLibrary api={aLibrary([gogGame])} catalogueApi={fakeCatalogue([gogGame], { [gogGame.id]: ["RPG"] }).api} storeApi={storeApi} />);
    await settle();
    assert.deepEqual(row(host), ["x All games (1)", "RPG (1)"]);
    unmount();
  });
});

describe("favorites, clicked through", () => {
  const button = (host: HTMLElement) => one<HTMLButtonElement>(host, ".library-head > .star");
  const star = (host: HTMLElement, name: string) => one<HTMLButtonElement>(card(host, name), `button[aria-label='Favorite: ${name}']`);

  test("a star makes a game one, and the button beside the title shows only those", async () => {
    const { fake, host, unmount } = await page({ given: { [gogGame.id]: ["RPG"] } });
    assert.ok(one(host, "h1").nextElementSibling === button(host));
    assert.equal(button(host).textContent, "Favorites (0)");
    assert.equal(star(host, ALPHA).getAttribute("aria-pressed"), "false");
    await click(star(host, ALPHA));
    assert.deepEqual(fake.edits(), [{ op: "setCategories", args: [gogGame.id, ["RPG", "Favorites"]] }]);
    assert.equal(star(host, ALPHA).getAttribute("aria-pressed"), "true");
    assert.equal(button(host).textContent, "Favorites (1)");
    assert.deepEqual(row(host), ["x All games (2)", "RPG (1)"], "they are not among the categories");
    assert.deepEqual(onCard(host, ALPHA), ["RPG"], "nor on the card");

    await click(button(host));
    assert.deepEqual(shown(host), [ALPHA]);
    assert.equal(button(host).getAttribute("aria-pressed"), "true");
    assert.equal(summary(host), "Showing 1 of 2 games in your favorites.");
    await click(button(host));
    assert.deepEqual(shown(host), [HD, ALPHA]);
    unmount();
  });

  test("before there are any, the button says how to get one, and All games leads back", async () => {
    const { host, unmount } = await page({ given: { [gogGame.id]: ["RPG"] } });
    await click(button(host));
    assert.deepEqual(shown(host), []);
    assert.equal(summary(host), "None of these games is a favorite yet. The star on a game makes it one.");
    await click(chip(host, "All games (2)"));
    assert.deepEqual(shown(host), [HD, ALPHA]);
    assert.equal(button(host).getAttribute("aria-pressed"), "false");
    unmount();
  });

  test("a star that is taken away by mistake can be pressed again, because the game stays until the next button", async () => {
    const { host, unmount } = await page({ given: { [gogGame.id]: ["Favorites"], [steamGame.id]: ["Favorites"] } });
    await click(button(host));
    await click(star(host, ALPHA));
    await click(star(host, HD));
    assert.deepEqual(shown(host), [HD, ALPHA]);
    assert.equal(button(host).textContent, "Favorites (0)");
    await click(star(host, HD));
    await click(button(host));
    await click(button(host));
    assert.deepEqual(shown(host), [HD]);
    unmount();
  });
});

describe("the categories of one game, in its details", () => {
  test("it is offered the common ones and those of the other games; a press puts it in one and the next takes it out", async () => {
    const { fake, host, unmount } = await page({ given: { [steamGame.id]: ["Zen", "Favorites"] } });
    await open(host, ALPHA);
    assert.deepEqual(words(group(host, ALPHA).querySelectorAll("button[aria-pressed]")), [...COMMON, "Zen"].sort((a, b) => a.localeCompare(b)));
    await click(toggle(host, ALPHA, "Zen"));
    await click(toggle(host, ALPHA, "Puzzle"));
    assert.deepEqual(pressed(host, ALPHA), ["Puzzle", "Zen"]);
    assert.deepEqual(onCard(host, ALPHA), ["Zen", "Puzzle"]);
    assert.equal(said(host, ALPHA), "Added “Puzzle”.");
    await click(toggle(host, ALPHA, "Zen"));
    assert.deepEqual(fake.edits().at(-1), { op: "setCategories", args: [gogGame.id, ["Puzzle"]] });
    assert.equal(said(host, ALPHA), "Removed “Zen”.");
    unmount();
  });

  test("new ones can be typed, several with commas, and one in use keeps its spelling", async () => {
    const { fake, host, unmount } = await page({ given: { [steamGame.id]: ["Zen"] }, steam: { [steamGame.id]: ["Open World Survival Craft"] } });
    await open(host, ALPHA);
    const input = one<HTMLInputElement>(group(host, ALPHA), "input[type=text]");
    const suggested = [...one(group(host, ALPHA), `datalist#${CSS.escape(input.getAttribute("list")!)}`).children].map((o) => o.getAttribute("value"));
    assert.ok(suggested.includes("Open World Survival Craft"), "Steam's are suggested");
    await add(host, ALPHA, " zen, Cooking ");
    assert.deepEqual(fake.edits(), [{ op: "setCategories", args: [gogGame.id, ["Zen", "Cooking"]] }]);
    assert.equal(input.value, "");
    assert.deepEqual(pressed(host, ALPHA), ["Cooking", "Zen"]);
    unmount();
  });

  test("no name, and one that the game has already, are turned away; what the app refuses is said and stays typed", async () => {
    const { fake, host, unmount } = await page({ given: { [gogGame.id]: ["RPG"] } });
    await open(host, ALPHA);
    await add(host, ALPHA, " , ");
    assert.equal(alerts(host), "Type a category name first.");
    await add(host, ALPHA, "rpg");
    assert.equal(said(host, ALPHA), "Alpha already has “RPG”.");
    assert.deepEqual(fake.edits(), []);
    await add(host, ALPHA, "x".repeat(41));
    assert.match(alerts(host), /1 to 40 characters/);
    assert.equal(one<HTMLInputElement>(group(host, ALPHA), "input[type=text]").value, "x".repeat(41));
    assert.deepEqual(fake.view().entries, [{ game_id: gogGame.id, categories: ["RPG"] }]);
    unmount();
  });

  test("what its folder or Steam says is pressed by itself and cannot be taken off", async () => {
    const { host, unmount } = await page({ games: [{ ...steamGame, kind: "Shooters" }, gogGame], steam: { [steamGame.id]: ["Action", "Cooking"] } });
    await open(host, HD);
    const fixed = [...group(host, HD).querySelectorAll<HTMLButtonElement>("button[aria-pressed]")].filter((b) => b.disabled);
    assert.deepEqual(words(fixed), ["Action", "Shooters"], "Steam's others are named further up");
    assert.match(group(host, HD).textContent ?? "", /What Steam or its folder says is pressed already\./);
    assert.deepEqual(pressed(host, HD), ["Action", "Shooters"]);
    await open(host, ALPHA);
    assert.equal(toggle(host, ALPHA, "Shooters").disabled, false);
    assert.doesNotMatch(group(host, ALPHA).textContent ?? "", /pressed already/);
    unmount();
  });

  test("one that no other game has stays after it was taken off, until the details are closed", async () => {
    const { host, unmount } = await page({ given: { [gogGame.id]: ["Late"] } });
    await open(host, ALPHA);
    await click(toggle(host, ALPHA, "Late"));
    assert.equal(toggle(host, ALPHA, "Late").getAttribute("aria-pressed"), "false");
    await click(toggle(host, ALPHA, "Late"));
    assert.deepEqual(pressed(host, ALPHA), ["Late"]);
    unmount();
  });

  test("a game that loses the pressed category stays in the list until the next button", async () => {
    const { host, unmount } = await page({ given: { [gogGame.id]: ["RPG"] } });
    await click(chip(host, "RPG (1)"));
    await open(host, ALPHA);
    await click(toggle(host, ALPHA, "RPG"));
    assert.deepEqual(shown(host), [ALPHA]);
    assert.deepEqual(row(host), ["All games (2)", "x RPG (0)"]);
    await click(chip(host, "RPG (0)"));
    assert.deepEqual(shown(host), [HD, ALPHA]);
    assert.deepEqual(row(host), [], "no game is in it any more");
    unmount();
  });
});

describe("one category for many games", () => {
  test("a category is picked or typed, then each game of the page has a box for it", async () => {
    const { fake, host, unmount } = await page({ given: { [gogGame.id]: ["Zen", "Favorites"] } });
    await click(chip(host, "Edit categories"));
    const offered = words(editor(host).querySelectorAll("button[aria-pressed]"));
    assert.ok(offered.includes("Zen") && offered.includes("Puzzle") && !offered.includes("Favorites"));
    assert.deepEqual(boxes(host), []);
    await click(withText(editor(host), "button", "Zen"));
    assert.deepEqual(boxes(host), [HD, `x ${ALPHA}`]);
    await click(box(host, HD));
    assert.deepEqual(boxes(host), [`x ${HD}`, `x ${ALPHA}`]);

    await pick(host, " Cooking ");
    assert.equal(one(editor(host), "legend").textContent, "Games in “Cooking”");
    assert.equal(one<HTMLInputElement>(editor(host), "input[type=text]").value, "");
    await click(box(host, HD));
    await click(box(host, ALPHA));
    await click(box(host, HD));
    assert.deepEqual(fake.view().entries, [
      { game_id: steamGame.id, categories: ["Zen"] },
      { game_id: gogGame.id, categories: ["Zen", "Favorites", "Cooking"] },
    ]);
    unmount();
  });

  test("a game that is in it by itself cannot lose it here, and the search leaves fewer boxes", async () => {
    const setup = { games: [steamGame, gogGame, puzzleGame], steam: { [steamGame.id]: ["Puzzle"] } };
    const { host, unmount } = await page(setup);
    await click(chip(host, "Edit categories"));
    await pick(host, "puzzle");
    assert.equal(one(editor(host), "legend").textContent, "Games in “Puzzle”");
    assert.deepEqual(boxes(host), [`x ${HD} (fixed)`, ALPHA, PUZZLE]);
    await click(withText(editor(host), "button", "Puzzle games"));
    assert.deepEqual(boxes(host), [HD, ALPHA, `x ${PUZZLE} (fixed)`]);
    unmount();
    const few = await page({ ...setup, query: "one" });
    await click(chip(few.host, "Edit categories"));
    await pick(few.host, "Zen");
    assert.deepEqual(boxes(few.host), [PUZZLE]);
    few.unmount();
  });

  test("a box that cannot be saved stays as it was, and that is said", async () => {
    const { fake, host, unmount } = await page({ given: { [gogGame.id]: ["Zen"] } });
    await click(chip(host, "Edit categories"));
    await pick(host, "Zen");
    fake.failNext("setCategories", "the disk is full");
    await click(box(host, HD));
    assert.deepEqual(boxes(host), [HD, `x ${ALPHA}`]);
    assert.equal(alerts(host), "the disk is full");
    unmount();
  });

  test("a game that loses the pressed category here stays among the cards, too", async () => {
    const { host, unmount } = await page({ given: { [gogGame.id]: ["Zen"] } });
    await click(chip(host, "Zen (1)"));
    await click(chip(host, "Edit categories"));
    await click(withText(editor(host), "button", "Zen"));
    await click(box(host, ALPHA));
    assert.deepEqual(shown(host), [ALPHA]);
    assert.deepEqual(boxes(host), [HD, ALPHA], "and the category stays picked");
    unmount();
  });
});

describe("NSFW, a mark for each game", () => {
  const MARK = "NSFW (for adults): shown only while the button NSFW is pressed";
  const mark = (host: HTMLElement, name: string) => [...group(host, name).querySelectorAll("label")].find((l) => l.textContent?.startsWith(MARK))!.querySelector("input")!;
  const kinds = (host: HTMLElement) => words(host.querySelectorAll("section[aria-label='Filter by kind'] button"));
  const kindOnCard = (host: HTMLElement, name: string) => one(card(host, name), ".tag-kind").textContent;
  const itself = (host: HTMLElement, name: string) => group(host, name).textContent!.includes("Steam or its folder says so.");

  test("the box in its details marks a game; the numbers change at once, and the game stays until the next button", async () => {
    const { host, unmount } = await page({ games: [steamGame, gogGame, puzzleGame], given: { [gogGame.id]: ["Zen"] } });
    await open(host, ALPHA);
    assert.deepEqual([mark(host, ALPHA).checked, itself(host, ALPHA)], [false, false]);
    await click(mark(host, ALPHA));
    assert.deepEqual([mark(host, ALPHA).checked, itself(host, ALPHA)], [true, false]);
    assert.equal(kindOnCard(host, ALPHA), "NSFW");
    assert.deepEqual(kinds(host), ["All games (2)", "In your folder (1)", "Steam (1)", "NSFW (1)"]);
    assert.deepEqual(row(host), ["x All games (2)", "Puzzle games (1)", "Zen (0)"]);
    assert.deepEqual(shown(host), [HD, ALPHA, PUZZLE]);
    assert.deepEqual(pressed(host, ALPHA), ["Zen"]);
    await kind(host, "NSFW (1)");
    assert.deepEqual(shown(host), [ALPHA]);
    unmount();
  });

  test("whatever is pressed next lets go of a marked game, and then nothing on the page gives it away", async () => {
    for (const next of ["Favorites (0)", "Puzzle games (1)", "Steam (1)"]) {
      const { host, unmount } = await page({ games: [steamGame, gogGame, puzzleGame], given: { [gogGame.id]: ["Zen"] } });
      await open(host, ALPHA);
      await click(mark(host, ALPHA));
      await click(withText(host, ".library-head button", next));
      assert.deepEqual([ALPHA, "Zen"].filter((word) => host.innerHTML.includes(word)), [], next);
      unmount();
    }
  });

  test("a mark that is taken away leaves the game where it is, too, and its kind keeps its button until the next one", async () => {
    const { host, unmount } = await page({ games: [steamGame, gogGame, adultGame] });
    await kind(host, "NSFW (1)");
    await open(host, ADULT);
    assert.deepEqual([mark(host, ADULT).checked, itself(host, ADULT)], [true, true]);
    await click(mark(host, ADULT));
    assert.deepEqual([mark(host, ADULT).checked, itself(host, ADULT)], [false, false]);
    assert.deepEqual(shown(host), [ADULT]);
    assert.deepEqual(kinds(host), ["All games (3)", "In your folder (1)", "Steam (1)", "GOG (1)", "NSFW (0)"]);
    await kind(host, "All games (3)");
    assert.deepEqual(shown(host), [HD, ALPHA, ADULT]);
    assert.deepEqual(kinds(host), ["All games (3)", "In your folder (1)", "Steam (1)", "GOG (1)"]);
    unmount();
  });

  test("a game that is marked while its kind has gone from the page does not bring that back", async () => {
    let listed = [steamGame, gogGame];
    const lib: LibraryApi = { ...aLibrary(listed), list: async () => listed, scan: async () => ({ games: (listed = [steamGame]), added: 0, updated: 0, returned: 0, missing: 0 }) };
    const { host, unmount } = await mount(<GameLibrary api={lib} catalogueApi={fakeCatalogue(listed).api} />);
    await settle();
    await kind(host, "GOG (1)");
    await click(withText(host, "button", "Scan for games"));
    await settle();
    await open(host, HD);
    await click(mark(host, HD));
    assert.deepEqual(kinds(host), ["All games (0)", "NSFW (1)"]);
    assert.deepEqual(shown(host), [HD]);
    unmount();
  });

  test("typed among the categories it is the mark, and never a category", async () => {
    const { fake, host, unmount } = await page({ games: [steamGame, { ...gogGame, kind: "NSFW" }] });
    assert.deepEqual([row(host), onCard(host, ALPHA)], [[], []]);
    await click(chip(host, "Edit categories"));
    await pick(host, "NSFW");
    assert.deepEqual(boxes(host), [HD, ALPHA], "also in a folder that is called so, the owner decides");
    await open(host, HD);
    await add(host, HD, "nsfw");
    assert.equal(mark(host, HD).checked, true);
    assert.equal(one<HTMLInputElement>(group(host, HD), "input[type=text]").value, "");
    assert.equal(alerts(host), "");
    assert.deepEqual(fake.edits(), []);
    await open(host, ALPHA);
    await add(host, ALPHA, "Cooking, Nsfw");
    assert.equal(mark(host, ALPHA).checked, true);
    assert.deepEqual(fake.edits(), [{ op: "setCategories", args: [gogGame.id, ["Cooking"]] }]);
    assert.ok(!words(group(host, ALPHA).querySelectorAll("button")).includes("NSFW"));
    unmount();
  });

  test("many games get it at once where categories are edited, and there those of a marked folder can lose it, too", async () => {
    const { host, unmount } = await page({ games: [steamGame, gogGame, adultGame] });
    await click(chip(host, "Edit categories"));
    const green = withText(editor(host), "button.btn-kind", "NSFW");
    await click(green);
    assert.equal(green.getAttribute("aria-pressed"), "true");
    assert.equal(one(editor(host), "legend").textContent, MARK);
    assert.deepEqual(boxes(host), [HD, ALPHA]);
    await click(box(host, HD));
    await click(box(host, ALPHA));
    await click(box(host, HD));
    assert.deepEqual(boxes(host), [HD, `x ${ALPHA}`]);
    assert.deepEqual(shown(host), [HD, ALPHA]);

    await kind(host, "NSFW (2)");
    await click(chip(host, "Edit categories"));
    await pick(host, "nsfw");
    assert.deepEqual(boxes(host), [`x ${ALPHA}`, `x ${ADULT}`]);
    await click(box(host, ADULT));
    assert.deepEqual(boxes(host), [`x ${ALPHA}`, ADULT]);
    unmount();
  });

  test("one that cannot be saved is not shown as if it were, and that is said", async () => {
    const lib: LibraryApi = { ...aLibrary([steamGame, gogGame]), markAdult: async () => Promise.reject("the disk is full") };
    const { host, unmount } = await mount(<GameLibrary api={lib} catalogueApi={fakeCatalogue([steamGame, gogGame]).api} />);
    await settle();
    await open(host, ALPHA);
    await click(mark(host, ALPHA));
    assert.equal(mark(host, ALPHA).checked, false);
    assert.equal(alerts(host), "the disk is full");
    unmount();
  });
});

describe("games for adults have their categories to themselves", () => {
  test("what kind of game one is stands apart from its mark: a category can have games with and without it", async () => {
    const novel = "Visual Novel";
    const { host, unmount } = await page({ games: [steamGame, gogGame, { ...adultGame, kind: novel }], steam: { [steamGame.id]: [novel] } });
    await click(chip(host, "Visual Novel (1)"));
    assert.deepEqual(shown(host), [HD]);
    await kind(host, "NSFW (1)");
    assert.deepEqual(shown(host), [ADULT]);
    assert.deepEqual(row(host), ["All games (1)", "x Visual Novel (1)"]);
    assert.equal(one(card(host, ADULT), ".tag-kind").textContent, "NSFW");
    assert.deepEqual(onCard(host, ADULT), [novel]);
    unmount();
  });

  const setup: Setup = {
    games: [steamGame, gogGame, adultGame],
    given: { [steamGame.id]: ["RPG"], [adultGame.id]: ["RPG", "Late", "Favorites"] },
  };
  /** Nothing on the page may give away what kind of games they are. */
  const givesAway = (host: HTMLElement) => ["Late", "Card games", ADULT].filter((word) => host.innerHTML.includes(word));
  const favorites = (host: HTMLElement) => one(host, ".library-head > .star").textContent;

  test("they are named only while NSFW is pressed: not in the rows, the details, the suggestions or the boxes", async () => {
    const { host, unmount } = await page(setup);
    assert.deepEqual(row(host), ["x All games (2)", "RPG (1)"]);
    assert.equal(favorites(host), "Favorites (0)");
    await open(host, HD);
    await click(chip(host, "Edit categories"));
    await click(withText(one(host, "section[aria-label='Put games in a category']"), "button", "RPG"));
    assert.deepEqual(givesAway(host), []);

    await kind(host, "NSFW (1)");
    absent(host.querySelector("section[aria-label='Put games in a category']"), "each kind starts anew");
    assert.deepEqual(row(host), ["x All games (1)", "Card games (1)", "Late (1)", "RPG (1)"]);
    assert.equal(favorites(host), "Favorites (1)");
    assert.deepEqual(onCard(host, ADULT), ["RPG", "Late", "Card games"]);
    await click(chip(host, "Late (1)"));
    assert.deepEqual(shown(host), [ADULT]);
    await open(host, ADULT);
    await click(chip(host, "Edit categories"));
    for (const place of [group(host, ADULT), one(host, "section[aria-label='Put games in a category']")]) {
      const [own, usual] = [...place.querySelectorAll("ul")].slice(-2).map((list) => words(list.querySelectorAll("button[aria-pressed]")));
      assert.deepEqual(own, ["Card games", "Late"], "what only such games have comes first");
      assert.deepEqual(usual, COMMON);
    }
    await click(toggle(host, ADULT, "Late"));
    assert.deepEqual(row(host), ["All games (1)", "Card games (0)", "RPG (0)", "x Late (0)"]);

    await kind(host, "Steam (1)");
    assert.deepEqual(givesAway(host), []);
    assert.deepEqual(shown(host), [HD], "and none of them narrows the others down");
    unmount();
  });

  test("they are not found by a search for one of their categories, and nothing says that there is one", async () => {
    const { host, unmount } = await page({ ...setup, query: "late" });
    assert.deepEqual(shown(host), []);
    assert.equal(summary(host), "No games match “late”. Games marked NSFW are searched only while their button is pressed.");
    unmount();
  });
});
