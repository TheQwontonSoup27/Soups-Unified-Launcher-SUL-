import { act, click, installTauri, mount, one, resetBrowser, settle, withText, type Mounted } from "./dom";
import assert from "node:assert/strict";
import { afterEach, beforeEach, describe, mock, test } from "node:test";
import { App } from "../src/App";
import type { GameView } from "../src/lib/library";
import { LOOK_AGAIN_MS, SLOW_MS } from "../src/lib/newGames";
import { aFolder } from "./folders-fake";
import { adultGame, gogGame, puzzleGame, steamGame } from "./fixtures";

/** The app with a library, on a PC that has other games as well. A look finds them when the test lets it end. */
function aPc(listed: GameView[], there: GameView[]) {
  const pc = { listed, there, open: [] as (() => Promise<void>)[] };
  const look = () =>
    new Promise((found) =>
      pc.open.push(async () => {
        const known = pc.listed.map((g) => g.id);
        const same = known.join() === pc.there.map((g) => g.id).join();
        pc.listed = pc.there;
        found(same ? null : pc.there.map((g) => g.id).filter((id) => !known.includes(id)));
        await settle();
      }),
    );
  tauri = installTauri((cmd) => {
    if (cmd === "list_games") return pc.listed;
    if (cmd === "look_for_games") return look();
    if (cmd === "folders_view") return [aFolder()];
    return cmd === "scan_games_command" ? { games: pc.listed, added: 0, updated: 0, returned: 0, missing: 0 } : null;
  });
  return pc;
}

let tauri: ReturnType<typeof installTauri>;
let page: Mounted;
let clock = 0;
beforeEach(() => {
  resetBrowser();
  clock = 1_000_000;
  mock.method(Date, "now", () => clock);
});
afterEach(() => {
  page.unmount();
  tauri.remove();
  mock.restoreAll();
});

const open = async () => {
  page = await mount(<App splashMs={0} />);
  await settle();
  return page.host;
};
const names = (host: HTMLElement) => [...host.querySelectorAll(".game-card h3")].map((h) => h.textContent);
const says = (host: HTMLElement) => one(host, ".library-head > p[role=status]").textContent;
const comesBack = async (after: number) => {
  clock += after;
  await act(async () => window.dispatchEvent(new Event("focus")));
  await settle();
};
const go = (host: HTMLElement, label: string) => click(withText(host, "button.nav-item", label));
const wait = (ms: number) => act(async () => void (await new Promise((r) => setTimeout(r, ms))));

describe("new games, found without a scan", () => {
  test("the saved games are there at once, and a new one comes in by itself and is named", async () => {
    const pc = aPc([steamGame], [steamGame, gogGame]);
    const host = await open();
    assert.deepEqual(names(host), [steamGame.name], "nobody waits for the look");
    assert.equal(one<HTMLButtonElement>(host, ".library-head > button:last-of-type").disabled, false, "a scan can be asked for all the same");
    await pc.open[0]!();
    assert.deepEqual(names(host), [steamGame.name, gogGame.name]);
    assert.equal(says(host), "New: Alpha.");
  });

  test("SUL looks again when its owner comes back to it, but not each time", async () => {
    const pc = aPc([steamGame], [steamGame]);
    const host = await open();
    await pc.open[0]!();
    pc.there = [steamGame, gogGame, adultGame];
    await comesBack(LOOK_AGAIN_MS - 1);
    assert.equal(pc.open.length, 1);
    await comesBack(1);
    await pc.open[1]!();
    assert.equal(says(host), "New: Alpha.", "nothing about the game for adults");
    pc.there = [steamGame];
    await comesBack(LOOK_AGAIN_MS);
    await pc.open[2]!();
    assert.deepEqual(names(host), [steamGame.name]);
    assert.equal(says(host), "New: Alpha.", "what is gone is no news about it");
  });

  test("what was found while another page was open is named when the library is opened, and only once", async () => {
    const pc = aPc([steamGame], [steamGame, gogGame]);
    const host = await open();
    await go(host, "Settings");
    await pc.open[0]!();
    await go(host, "Game Library");
    await settle();
    assert.equal(says(host), "New: Alpha.");
    await go(host, "Settings");
    await go(host, "Game Library");
    await settle();
    assert.match(says(host)!, /^Scans only read/);
  });

  test("the answer to a scan takes the place of the news, and the other way round", async () => {
    const pc = aPc([steamGame], [steamGame, gogGame]);
    const host = await open();
    await pc.open[0]!();
    await click(withText(host, "button", "Scan for games"));
    assert.equal(says(host), "Found 2 games.");
    pc.there = [steamGame, gogGame, puzzleGame];
    await comesBack(LOOK_AGAIN_MS);
    await pc.open[1]!();
    assert.equal(says(host), "New: Puzzle One.");
  });

  test("only a look that takes long is told", async () => {
    const pc = aPc([], [steamGame]);
    const host = await open();
    assert.match(says(host)!, /^No games yet/);
    await wait(SLOW_MS + 50);
    assert.equal(says(host), "Looking for the games on this computer…");
    await pc.open[0]!();
    assert.equal(says(host), "New: Helldivers 2.");
    await comesBack(LOOK_AGAIN_MS);
    await wait(SLOW_MS + 50);
    assert.equal(says(host), "Looking for new games…");
    await pc.open[1]!();
    assert.equal(says(host), "New: Helldivers 2.");
  });

  test("the owner can switch it off where the folders are", async () => {
    const pc = aPc([steamGame], [steamGame]);
    const host = await open();
    await pc.open[0]!();
    await click(withText(host, "button", "Your folders (1)"));
    const box = () => withText(one(host, "section[aria-label='Folders with games']"), "label", "Look for new games by itself, when SUL opens and when you come back to it").querySelector("input")!;
    assert.equal(box().checked, true);
    await click(box());
    assert.equal(box().checked, false);
    await comesBack(LOOK_AGAIN_MS);
    assert.equal(pc.open.length, 1);
    page.unmount();
    await open();
    assert.equal(pc.open.length, 1, "also the next time SUL opens");
  });
});
