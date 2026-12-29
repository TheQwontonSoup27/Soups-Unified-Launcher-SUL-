import { absent, act, click, installTauri, mount, one, resetBrowser, settle, submit, type, withText, type Mounted } from "./dom";
import assert from "node:assert/strict";
import { afterEach, beforeEach, describe, test } from "node:test";
import { App } from "../src/App";
import { Cover } from "../src/components/Cover";
import type { Covers } from "../src/lib/covers";
import type { GameView } from "../src/lib/library";
import GameLibrary from "../src/views/GameLibrary";
import { fakeCatalogue } from "./catalogue-fake";
import { FakeWatcher, fakeCovers, fakePictures, watcherOf } from "./covers-fake";
import { aLibrary, gogGame, steamGame } from "./fixtures";

const pages: Mounted[] = [];
beforeEach(() => {
  resetBrowser();
  fakePictures();
});
afterEach(() => pages.splice(0).forEach((page) => page.unmount()));

const GAMES = [steamGame, gogGame];

async function show(covers: Covers | undefined, catalogue = fakeCatalogue(GAMES)) {
  const page = await mount(<GameLibrary api={aLibrary(GAMES)} managerApi={null} playApi={null} catalogueApi={catalogue.api} warmApi={null} covers={covers} />);
  pages.push(page);
  await settle();
  return page.host;
}

const card = (host: HTMLElement, game: GameView) => withText(one(host, "[aria-label='Your games']"), "article h3", game.name).closest("article") as HTMLElement;
const cover = (host: HTMLElement, game: GameView) => one(card(host, game), ".cover");
const comesNear = (host: HTMLElement, game: GameView) => watcherOf(cover(host, game)).see(true);

describe("the pictures on the cards", () => {
  test("a card asks for its picture when it comes near the window, and shows it", async () => {
    const { covers, asked } = fakeCovers({ [steamGame.id]: 7 });
    const host = await show(covers);
    assert.deepEqual(asked, []);
    const watcher = watcherOf(cover(host, steamGame));
    await watcher.see(false);
    assert.deepEqual(asked, []);
    await watcher.see(true);
    assert.deepEqual(asked, [steamGame.id]);
    assert.equal(one<HTMLImageElement>(cover(host, steamGame), "img").getAttribute("src"), "blob:7");
    assert.equal(watcher.watched, null, "it is not watched any longer");
    absent(cover(host, gogGame).querySelector("img"));
  });

  test("a game without a picture shows the first letter of its name, but only once that is known", async () => {
    const { covers } = fakeCovers({});
    const host = await show(covers);
    assert.equal(cover(host, gogGame).textContent, "");
    await comesNear(host, gogGame);
    assert.equal(cover(host, gogGame).textContent, gogGame.name[0]);
  });

  test("the first letter can be a sign that takes the place of two", async () => {
    const page = await mount(<Cover covers={fakeCovers({}).covers} gameId="any" name="🎲 Dice" />);
    pages.push(page);
    await FakeWatcher.all[0]!.see(true);
    assert.equal(page.host.textContent, "🎲");
  });

  test("a card that is gone is not watched any longer", async () => {
    const host = await show(fakeCovers({}).covers);
    const watcher = watcherOf(cover(host, steamGame));
    pages.pop()!.unmount();
    assert.equal(watcher.watched, null);
  });

  test("a picture that cannot be drawn makes room for the letter", async () => {
    const { covers } = fakeCovers({ [steamGame.id]: 7 });
    const host = await show(covers);
    await comesNear(host, steamGame);
    await act(async () => void one(cover(host, steamGame), "img").dispatchEvent(new window.Event("error")));
    absent(cover(host, steamGame).querySelector("img"));
    assert.equal(cover(host, steamGame).textContent, steamGame.name[0]);
  });

  test("a screen reader passes over it, because the name is beside it", async () => {
    const { covers } = fakeCovers({ [steamGame.id]: 7 });
    const host = await show(covers);
    assert.equal(cover(host, steamGame).getAttribute("aria-hidden"), "true");
  });

  test("when the owner chooses another picture, or none, the card follows", async () => {
    const { covers, asked, sizes } = fakeCovers({ [gogGame.id]: 7 });
    const host = await show(covers);
    await comesNear(host, gogGame);
    await click(withText(card(host, gogGame), "button", "Details"));
    assert.deepEqual(asked, [gogGame.id]);
    const src = () => one(cover(host, gogGame), "img").getAttribute("src");

    sizes[gogGame.id] = 8;
    await type(one<HTMLInputElement>(card(host, gogGame), "[aria-label='Artwork of this game'] input"), "C:\\Pictures\\alpha.png");
    await submit(one<HTMLFormElement>(card(host, gogGame), "[aria-label='Artwork of this game'] form"));
    await settle();
    assert.equal(src(), "blob:8");

    sizes[gogGame.id] = 9;
    await click(withText(card(host, gogGame), "button", "Clear"));
    await settle();
    assert.equal(src(), "blob:9");
  });

  test("a picture that is refused changes nothing", async () => {
    const { covers, asked } = fakeCovers({ [gogGame.id]: 7 });
    const host = await show(covers);
    await comesNear(host, gogGame);
    await click(withText(card(host, gogGame), "button", "Details"));
    await type(one<HTMLInputElement>(card(host, gogGame), "[aria-label='Artwork of this game'] input"), "C:\\Games\\alpha.exe");
    await submit(one<HTMLFormElement>(card(host, gogGame), "[aria-label='Artwork of this game'] form"));
    await settle();
    assert.deepEqual(asked, [gogGame.id]);
  });

  test("without a store of pictures the cards keep no room for one", async () => {
    const host = await show(undefined);
    absent(host.querySelector(".cover"));
  });

  test("the app reads each picture once, however often the library is opened", async () => {
    const tauri = installTauri((cmd) => {
      if (cmd === "list_games") return GAMES;
      if (cmd === "game_cover") return new ArrayBuffer(7);
      throw "not used here";
    });
    const page = await mount(<App splashMs={0} />);
    pages.push(page);
    await settle();
    await comesNear(page.host, steamGame);
    assert.equal(one(cover(page.host, steamGame), "img").getAttribute("src"), "blob:7");
    await click(withText(page.host, "nav button", "Settings"));
    await click(withText(page.host, "nav button", "Game Library"));
    await settle();
    assert.equal(one(cover(page.host, steamGame), "img").getAttribute("src"), "blob:7", "it is there at once");
    assert.equal(tauri.calls.filter((c) => c.cmd === "game_cover").length, 1);
    tauri.remove();
  });
});
