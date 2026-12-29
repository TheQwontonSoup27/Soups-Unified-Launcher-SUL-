import { absent, click, installTauri, mount, one, pass, resetBrowser, settle, withText, type Mounted } from "./dom";
import assert from "node:assert/strict";
import { afterEach, beforeEach, describe, test } from "node:test";
import type { GameView } from "../src/lib/library";
import { WARM_POLL_MS, type WarmApi, type WarmGame, type WarmView } from "../src/lib/warm";
import GameLibrary from "../src/views/GameLibrary";
import { fakeCatalogue } from "./catalogue-fake";
import { GB, MB, aLibrary, adultGame, gogGame, steamGame } from "./fixtures";

beforeEach(() => resetBrowser());

/** A page asks again and again while a warm-up reads, so one that is left open would go on asking in the next test. */
const open: Mounted[] = [];
afterEach(() => open.splice(0).forEach((page) => page.unmount()));

const third: GameView = { ...gogGame, id: "epic-1", name: "Beta" };
const GAMES = [steamGame, gogGame, third];
const HD = steamGame.name;
const game_id = steamGame.id;

const part = (game_id: string, read = 0, total = 0, left_out = 0): WarmGame => ({ game_id, read, total, left_out });
/** Helldivers 2 alone. */
const hd = (read = 0, total = 0, left_out = 0) => [part(game_id, read, total, left_out)];


/** A backend whose warm-up does what the test says. Helldivers 2 and Beta are on a hard disk, Alpha is on a solid drive. */
class FakeWarm implements WarmApi {
  calls: string[] = [];
  constructor(
    public now: WarmView = { state: "idle" },
    public helped = [game_id, third.id],
  ) {}
  games = async () => this.helped;
  view = async () => {
    this.calls.push("view");
    return this.now;
  };
  start = async (ids: string[]) => {
    this.calls.push(`start ${ids}`);
    return (this.now = { state: "reading", games: ids.map((id) => part(id)) });
  };
  stop = async () => {
    this.calls.push("stop");
    const games = "games" in this.now ? this.now.games : [];
    return (this.now = { state: "stopped", games, why: "asked" });
  };
}

async function page(fake: WarmApi | null, catalogue: ReturnType<typeof fakeCatalogue> | null = null, games = GAMES) {
  const m = await mount(<GameLibrary api={aLibrary(games)} managerApi={null} playApi={null} catalogueApi={catalogue?.api ?? null} warmApi={fake} />);
  open.push(m);
  await settle();
  return m.host;
}

const card = (host: HTMLElement, name: string) => withText(one(host, "[aria-label='Your games']"), "article h3", name).closest("article") as HTMLElement;
const button = (host: HTMLElement) => one<HTMLButtonElement>(card(host, HD), "button[aria-label^='Warm up'], button[aria-label^='Stop warming']");
/** What the card says once the page has asked again. */
const says = async (host: HTMLElement, what: RegExp) => {
  await pass(WARM_POLL_MS);
  assert.match(card(host, HD).textContent ?? "", what);
};

describe("warming a game up from its card", () => {
  test("only a game that gains from it has the button", async () => {
    const host = await page(new FakeWarm());
    assert.equal(button(host).textContent, "Warm up");
    absent(card(host, gogGame.name).querySelector("button[aria-label^='Warm up']"));
    absent(host.querySelector("progress"));
  });

  test("an answer the page does not understand gives no button and does not break the page", async () => {
    const tauri = installTauri((cmd) => (cmd === "list_games" ? GAMES : null));
    const { host, unmount } = await mount(<GameLibrary />);
    await settle();
    assert.ok(card(host, HD));
    absent(host.querySelector("button[aria-label^='Warm up']"));
    absent(host.querySelector(".warm-list"));
    unmount();
    tauri.remove();
  });

  test("a view whose games are not a list is not used either", async () => {
    const wrong = [{ state: "reading" }, { state: "ready", games: "g" }, { state: "stopped", games: [null] }];
    for (const view of wrong) {
      const tauri = installTauri((cmd) => (cmd === "list_games" ? GAMES : cmd === "warm_view" ? view : [game_id]));
      const { host, unmount } = await mount(<GameLibrary />);
      await settle();
      assert.ok(card(host, HD), JSON.stringify(view));
      absent(host.querySelector("button[aria-label^='Warm up']"));
      unmount();
      tauri.remove();
    }
  });

  test("without the desktop app there is no button", async () => {
    const host = await page(null);
    absent(host.querySelector("button[aria-label^='Warm up']"));
  });

  test("it says how far it is, and the same button stops it", async () => {
    const fake = new FakeWarm();
    const host = await page(fake);
    await click(button(host));
    assert.ok(fake.calls.includes(`start ${game_id}`));
    assert.match(card(host, HD).textContent ?? "", /Looking which files/);
    assert.match(card(host, HD).textContent ?? "", /Experimental/);

    fake.now = { state: "reading", games: hd(0, 40 * GB) };
    await says(host, /into free memory: 0 B of 40 GB/);
    fake.now = { state: "reading", games: hd(12 * GB, 40 * GB, 5 * GB) };
    await says(host, /12 GB of 40 GB/);
    assert.equal(one<HTMLProgressElement>(host, "progress").getAttribute("value"), String(12 * GB));
    assert.equal(one<HTMLProgressElement>(host, "progress").getAttribute("max"), String(40 * GB));

    assert.equal(button(host).textContent, "Stop");
    await click(button(host));
    await says(host, /Stopped after 12 GB/);
    assert.equal(button(host).textContent, "Warm up");
    absent(host.querySelector("progress"));
  });

  test("at the end it says what is in memory and how much faster that is, and asks no more", async () => {
    const fake = new FakeWarm({ state: "reading", games: hd(1, 2) });
    const host = await page(fake);
    fake.now = { state: "ready", games: hd(6.4 * GB, 6.4 * GB, 52 * GB), skipped: 3, first_speed: 35 * MB, speed_now: 3.5 * GB, ended_unix: 1_800_000_000 };
    await says(host, /Ready to play/);
    const text = card(host, HD).textContent ?? "";
    const at = new Date(1_800_000_000_000).toLocaleTimeString([], { hour: "2-digit", minute: "2-digit" });
    for (const part of [`6.4 GB was read into memory at ${at}`, "35 MB a second the first time, 3.5 GB a second now", "The other 52 GB did not fit", "3 files could not be read"]) {
      assert.ok(text.includes(part), `${part} is not in: ${text}`);
    }
    assert.doesNotMatch(text, /fewer games/, "there is only this one");
    const asked = fake.calls.length;
    await pass(5 * WARM_POLL_MS);
    assert.equal(fake.calls.length, asked);
  });

  test("what does not matter is not said", async () => {
    const host = await page(new FakeWarm({ state: "ready", games: hd(6.4 * GB, 6.4 * GB), skipped: 0, first_speed: 35 * MB, speed_now: 3.5 * GB, ended_unix: 1_800_000_000 }));
    assert.doesNotMatch(card(host, HD).textContent ?? "", /did not fit|could not be read/);
  });

  test("a game that starts ends it, and the card says why", async () => {
    const fake = new FakeWarm({ state: "reading", games: hd(1, 2) });
    const host = await page(fake);
    fake.now = { state: "stopped", games: hd(12 * GB, 40 * GB), why: "game_started" };
    await says(host, /Stopped after 12 GB, because a game started/);

    const none = await page(new FakeWarm({ state: "stopped", games: hd(0, 40 * GB), why: "game_started" }));
    await says(none, /A game is running and needs the drive now/);
  });

  test("a refusal and a failure are said on the card", async () => {
    const fake = new FakeWarm();
    fake.start = async () => {
      throw "the last scan did not find Helldivers 2";
    };
    const host = await page(fake);
    await click(button(host));
    assert.match(one(card(host, HD), "[role=alert]").textContent ?? "", /the last scan did not find/);

    const failed = await page(new FakeWarm({ state: "failed", games: hd(), message: "there is too little free memory for this now" }));
    assert.match(one(card(failed, HD), "[role=alert]").textContent ?? "", /too little free memory/);
  });
});

/** The head of the page, with the button that warms the listed games up, and how that goes. */
const head = (host: HTMLElement) => one(host, ".page-header");
const press = (host: HTMLElement, text: string) => click(withText(head(host), "button", text));
/** Opens the list, or closes it again. */
const turn = (host: HTMLElement) => press(host, "Warm-up list");
const list = (host: HTMLElement) => one(host, "section[aria-label='Warm-up list']");
const boxes = (host: HTMLElement) => [...list(host).querySelectorAll<HTMLInputElement>("input[type=checkbox]")].map((box) => `${box.checked ? "x" : "-"} ${box.closest("label")?.textContent}`);
const tick = (host: HTMLElement, name: string) => click(one(withText(list(host), "label", name), "input"));
const PICKED = { [steamGame.id]: ["Warm-up"], [gogGame.id]: ["RPG"], [third.id]: ["RPG", "Warm-up"] };

describe("the warm-up list: several games with one button", () => {
  test("games are ticked once, and one button warms them all up", async () => {
    const [fake, catalogue] = [new FakeWarm(), fakeCatalogue(GAMES, { [third.id]: ["RPG"] })];
    const host = await page(fake, catalogue);
    await turn(host);
    assert.deepEqual(boxes(host), ["- Helldivers 2", "- Beta"], "Alpha is on a solid drive");
    const inside = () => [...list(host).children].map((part) => part.tagName);
    assert.deepEqual(inside(), ["H3", "P", "BUTTON", "FIELDSET"], "the button is above the boxes, in view however many there are");
    assert.ok(withText<HTMLButtonElement>(list(host), "button", "Warm up 0 games").disabled);
    await tick(host, HD);
    await tick(host, "Beta");
    assert.deepEqual(boxes(host), ["x Helldivers 2", "x Beta"]);
    assert.deepEqual(inside(), ["H3", "P", "BUTTON", "FIELDSET"], "nothing moves under the mouse between two ticks");
    assert.ok(!withText<HTMLButtonElement>(list(host), "button", "Warm up 2 games").disabled);
    assert.deepEqual(catalogue.edits().at(-1)?.args, [third.id, ["RPG", "Warm-up"]]);
    assert.ok(!fake.calls.some((call) => call.startsWith("start")), "ticking starts nothing");

    await turn(host);
    absent(head(host).querySelector("input"));
    assert.equal(withText(head(host), "button", "Warm up 2 games").title, "Helldivers 2, Beta");
    await press(host, "Warm up 2 games");
    assert.ok(fake.calls.includes(`start ${game_id},${third.id}`));
  });

  test("the ticks are kept, and a game can leave the list again", async () => {
    const catalogue = fakeCatalogue(GAMES, PICKED);
    const host = await page(new FakeWarm(), catalogue);
    await turn(host);
    await tick(host, "Beta");
    assert.deepEqual(catalogue.edits().at(-1)?.args, [third.id, ["RPG"]]);
    await turn(host);
    assert.ok(withText(head(host), "button", "Warm up 1 game"));
    await turn(host);
    await tick(host, HD);
    assert.ok(withText<HTMLButtonElement>(list(host), "button", "Warm up 0 games").disabled);
    await turn(host);
    assert.doesNotMatch(head(host).textContent ?? "", /Warm up \d/, "with no game in the list there is nothing to press");
  });

  test("while it reads, the list says how far each game is, and its button stops it", async () => {
    const games = [part(game_id, 2 * GB, 30 * GB, 5 * GB), part(third.id, GB, GB)];
    const fake = new FakeWarm({ state: "reading", games });
    const host = await page(fake, fakeCatalogue(GAMES, PICKED));
    const text = head(host).textContent ?? "";
    assert.match(text, /Reading 2 games into free memory: 3\.0 GB of 31 GB/);
    assert.match(text, /Helldivers 2: 2\.0 GB of 35 GB/);
    assert.match(text, /Beta: all 1\.0 GB/);
    assert.equal(one(head(host), "progress").getAttribute("max"), String(31 * GB));
    absent(card(host, HD).querySelector("progress"));
    assert.equal(button(host).textContent, "Warm up", "the game's own button is for that game alone");

    await turn(host);
    assert.ok(!withText<HTMLButtonElement>(list(host), "button", "Stop").disabled);
    await press(host, "Stop");
    await turn(host);
    assert.ok(fake.calls.includes("stop"));
    assert.match(head(host).textContent ?? "", /Stopped after 3\.0 GB/);
    assert.ok(withText(head(host), "button", "Warm up 2 games"));
  });

  test("it can still be stopped when its games have left the list meanwhile", async () => {
    const fake = new FakeWarm({ state: "reading", games: [part(game_id), part(third.id)] });
    const host = await page(fake, fakeCatalogue(GAMES));
    await press(host, "Stop");
    assert.ok(fake.calls.includes("stop"));
  });

  test("before it knows the files it says so, and lists no numbers", async () => {
    const host = await page(new FakeWarm({ state: "reading", games: [part(game_id), part(third.id)] }), fakeCatalogue(GAMES, PICKED));
    assert.match(head(host).textContent ?? "", /Looking which files the games have/);
    absent(head(host).querySelector("li"));
    assert.equal(one(head(host), "progress").hasAttribute("value"), false);
  });

  test("at the end it says what each game has in memory and what to do when not everything fits", async () => {
    const games = [part(game_id, 11 * GB, 11 * GB, 24 * GB), part(third.id), part("gone-1", 5 * GB, 5 * GB)];
    const ready = { state: "ready", games, skipped: 0, first_speed: 35 * MB, speed_now: 3.5 * GB, ended_unix: 1_800_000_000 } as const;
    const host = await page(new FakeWarm(ready), fakeCatalogue(GAMES, PICKED));
    const text = head(host).textContent ?? "";
    assert.match(text, /Ready to play. 16 GB was read into memory/);
    assert.match(text, /The other 24 GB did not fit. With fewer games in the list, more of each one fits./);
    assert.deepEqual(
      [...head(host).querySelectorAll("li")].map((li) => li.textContent),
      ["Helldivers 2: 11 GB of 35 GB", "Beta: no files found"],
      "a game that this page does not show is not named",
    );
  });

  test("with one game in the list, the head still says how it goes", async () => {
    const host = await page(new FakeWarm({ state: "reading", games: hd(GB, 2 * GB) }), fakeCatalogue(GAMES, { [game_id]: ["Warm-up"] }));
    assert.match(head(host).textContent ?? "", /Reading the game into free memory: 1\.0 GB of 2\.0 GB/);
    absent(head(host).querySelector("li"));
  });

  test("the warm-up of a game that is started from its card is not the list's", async () => {
    const host = await page(new FakeWarm({ state: "reading", games: hd(GB, 2 * GB) }), fakeCatalogue(GAMES, PICKED));
    absent(head(host).querySelector("progress"));
    assert.ok(withText(head(host), "button", "Warm up 2 games"));
  });

  test("a refusal is said in the head, and a tick that cannot be saved is said too", async () => {
    const [fake, catalogue] = [new FakeWarm(), fakeCatalogue(GAMES, PICKED)];
    fake.start = async () => {
      throw "the last scan did not find Beta";
    };
    const host = await page(fake, catalogue);
    await press(host, "Warm up 2 games");
    assert.match(one(head(host), "[role=alert]").textContent ?? "", /did not find Beta/);
    absent(head(host).querySelector("li"));

    await turn(host);
    catalogue.failNext("setCategories", "the disk is full");
    await tick(host, "Beta");
    assert.deepEqual(boxes(host), ["x Helldivers 2", "x Beta"]);
    assert.ok([...host.querySelectorAll("[role=alert]")].some((alert) => alert.textContent === "the disk is full"));
  });

  test("a game for adults is in the list only while its kind is chosen", async () => {
    const all = [steamGame, gogGame, adultGame];
    const ids = [game_id, adultGame.id];
    const fake = new FakeWarm({ state: "idle" }, ids);
    const host = await page(fake, fakeCatalogue(all, { [game_id]: ["Warm-up"], [adultGame.id]: ["Warm-up"] }), all);
    const kind = (name: string) => click(withText(one(host, "section[aria-label='Filter by kind']"), "button", name));
    const givesAway = () => host.innerHTML.includes(adultGame.name) || host.innerHTML.includes(adultGame.install_dir);
    await turn(host);
    assert.deepEqual(boxes(host), ["x Helldivers 2"]);
    await turn(host);
    await press(host, "Warm up 1 game");
    assert.ok(fake.calls.includes(`start ${game_id}`), "the button warms up what it names and nothing else");
    await press(host, "Stop");
    assert.ok(!givesAway());

    await kind("Card games 18+ (1)");
    await press(host, "Warm up 2 games");
    assert.ok(fake.calls.includes(`start ${ids}`));
    await kind("All games (2)");
    assert.match(head(host).textContent ?? "", /Looking which files the games have/);
    assert.ok(!givesAway());

    fake.now = { state: "failed", games: ids.map((id) => part(id)), message: `cannot open ${adultGame.install_dir}` };
    await pass(WARM_POLL_MS);
    absent(head(host).querySelector("progress"));
    assert.ok(!givesAway(), "nor does a failure tell its folder");
  });

  test("a list that went away while it was open comes back closed, with its button", async () => {
    const all = [steamGame, gogGame, adultGame];
    const host = await page(new FakeWarm({ state: "idle" }, [adultGame.id]), fakeCatalogue(all, { [adultGame.id]: ["Warm-up"] }), all);
    const kind = (name: string) => click(withText(one(host, "section[aria-label='Filter by kind']"), "button", name));
    await kind("Card games 18+ (1)");
    await turn(host);
    await kind("All games (2)");
    assert.doesNotMatch(head(host).textContent ?? "", /Warm-up list/);
    await kind("Card games 18+ (1)");
    absent(head(host).querySelector("section[aria-label='Warm-up list']"));
    assert.ok(withText(head(host), "button", "Warm up 1 game"));
  });

  test("there is no list when no game gains from it, or when SUL could not keep it", async () => {
    const says = async (page: Promise<HTMLElement>) => head(await page).textContent ?? "";
    assert.match(await says(page(new FakeWarm(), fakeCatalogue(GAMES))), /Warm-up list/);
    assert.doesNotMatch(await says(page(new FakeWarm({ state: "idle" }, []), fakeCatalogue(GAMES))), /Warm-up list/);
    assert.doesNotMatch(await says(page(new FakeWarm())), /Warm-up list/);
  });
});
