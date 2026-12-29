import { absent, click, installTauri, mount, one, resetBrowser, settle, waitFor, withText, type Mounted } from "./dom";
import assert from "node:assert/strict";
import { afterEach, beforeEach, describe, test } from "node:test";
import type { LibraryApi } from "../src/lib/library";
import type { WarmApi, WarmView } from "../src/lib/warm";
import GameLibrary from "../src/views/GameLibrary";
import { gogGame, steamGame } from "./fixtures";

beforeEach(() => resetBrowser());

/** A page asks again and again while a warm-up reads, so one that is left open would keep a failed test running for ever. */
const open: Mounted[] = [];
afterEach(() => open.splice(0).forEach((page) => page.unmount()));

const GAMES = [steamGame, gogGame];
const HD = steamGame.name;
const game_id = steamGame.id;

const library: LibraryApi = {
  list: async () => GAMES,
  scan: async () => ({ games: GAMES, added: 0, updated: 0, returned: 0, missing: 0 }),
  matrix: async () => {
    throw "not used here";
  },
  tick: async () => {
    throw "not used here";
  },
  play: async () => {},
};

/** A backend whose warm-up does what the test says. Helldivers 2 is on a hard disk, Alpha on a solid drive. */
class FakeWarm implements WarmApi {
  calls: string[] = [];
  constructor(public now: WarmView = { state: "idle" }) {}
  games = async () => [game_id];
  view = async () => {
    this.calls.push("view");
    return this.now;
  };
  start = async (id: string) => {
    this.calls.push(`start ${id}`);
    return (this.now = { state: "reading", game_id: id, read: 0, total: 0 });
  };
  stop = async () => {
    this.calls.push("stop");
    return (this.now = { state: "stopped", game_id, read: 12e9, total: 40e9, why: "asked" });
  };
}

async function page(fake: WarmApi | null) {
  const m = await mount(<GameLibrary api={library} managerApi={null} playApi={null} catalogueApi={null} warmApi={fake} warmMs={1} />);
  open.push(m);
  await settle();
  return m.host;
}

const card = (host: HTMLElement, name: string) => withText(one(host, "[aria-label='Your games']"), "article h3", name).closest("article") as HTMLElement;
const button = (host: HTMLElement) => one<HTMLButtonElement>(card(host, HD), "button[aria-label^='Warm up'], button[aria-label^='Stop warming']");
const says = (host: HTMLElement, what: RegExp) => waitFor(() => what.test(card(host, HD).textContent ?? ""), String(what));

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
    unmount();
    tauri.remove();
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

    fake.now = { state: "reading", game_id, read: 12e9, total: 40e9 };
    await says(host, /12 GB of 40 GB/);
    assert.equal(one<HTMLProgressElement>(host, "progress").getAttribute("value"), "12000000000");
    assert.equal(one<HTMLProgressElement>(host, "progress").getAttribute("max"), "40000000000");

    assert.equal(button(host).textContent, "Stop");
    await click(button(host));
    await says(host, /Stopped after 12 GB/);
    assert.equal(button(host).textContent, "Warm up");
    absent(host.querySelector("progress"));
  });

  test("at the end it says what is in memory and how much faster that is, and asks no more", async () => {
    const fake = new FakeWarm({ state: "reading", game_id, read: 1, total: 2 });
    const host = await page(fake);
    fake.now = { state: "ready", game_id, read: 6.4e9, left_out: 52e9, skipped: 3, first_speed: 35e6, speed_now: 3.5e9, ended_unix: 1_800_000_000 };
    await says(host, /Ready to play/);
    const text = card(host, HD).textContent ?? "";
    const at = new Date(1_800_000_000_000).toLocaleTimeString([], { hour: "2-digit", minute: "2-digit" });
    for (const part of [`6.4 GB was read into memory at ${at}`, "35 MB a second the first time, 3.5 GB a second now", "The other 52 GB did not fit", "3 files could not be read"]) {
      assert.ok(text.includes(part), `${part} is not in: ${text}`);
    }
    const asked = fake.calls.length;
    await new Promise((resolve) => setTimeout(resolve, 30));
    assert.equal(fake.calls.length, asked);
  });

  test("what does not matter is not said", async () => {
    const host = await page(new FakeWarm({ state: "ready", game_id, read: 6.4e9, left_out: 0, skipped: 0, first_speed: 35e6, speed_now: 3.5e9, ended_unix: 1_800_000_000 }));
    assert.doesNotMatch(card(host, HD).textContent ?? "", /did not fit|could not be read/);
  });

  test("a game that starts ends it, and the card says why", async () => {
    const fake = new FakeWarm({ state: "reading", game_id, read: 1, total: 2 });
    const host = await page(fake);
    fake.now = { state: "stopped", game_id, read: 12e9, total: 40e9, why: "game_started" };
    await says(host, /Stopped after 12 GB, because a game started/);

    const none = await page(new FakeWarm({ state: "stopped", game_id, read: 0, total: 40e9, why: "game_started" }));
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

    const failed = await page(new FakeWarm({ state: "failed", game_id, message: "there is too little free memory for this now" }));
    assert.match(one(card(failed, HD), "[role=alert]").textContent ?? "", /too little free memory/);
  });
});
