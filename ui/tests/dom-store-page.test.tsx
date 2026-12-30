import { click, installTauri, mount, one, resetBrowser, settle } from "./dom";
import assert from "node:assert/strict";
import { beforeEach, describe, test } from "node:test";
import { AboutGame } from "../src/components/AboutGame";
import type { GameView } from "../src/lib/library";
import { tauriStorePageApi, type StorePage, type StorePageApi } from "../src/lib/storePage";
import GameLibrary from "../src/views/GameLibrary";
import { fakeCatalogue } from "./catalogue-fake";
import { aLibrary, gogGame, steamGame, storePage } from "./fixtures";

beforeEach(() => resetBrowser());

const soup = storePage({ about: "Stir the soup. Then eat it.", tags: ["Cooking", "Co-op"], features: [38], developers: ["Ladle Works"] });

function fakeStore(page: StorePage | null) {
  const asked: string[] = [];
  const api: StorePageApi = {
    async of(gameId) {
      asked.push(gameId);
      return page;
    },
    tags: async () => ({}),
  };
  return { asked, api };
}

async function shown(page: StorePage | null, game: GameView = steamGame) {
  const { asked, api } = fakeStore(page);
  const { host, unmount } = await mount(<AboutGame game={game} api={api} />);
  await settle();
  return { host, unmount, asked, text: host.textContent ?? "" };
}

const all = (host: HTMLElement, what: string) => [...host.querySelectorAll(what)].map((el) => el.textContent);

describe("what Steam's store says, in the details of a game", () => {
  test("there are a few sentences, the tags and what the game can do", async () => {
    const { host, unmount, asked, text } = await shown(soup);
    assert.deepEqual(asked, [steamGame.id]);
    assert.equal(one(host, "h4").firstChild!.textContent, "About this game");
    assert.match(text, /Experimental/);
    assert.match(text, /Stir the soup\. Then eat it\./);
    assert.deepEqual(all(host, "li"), ["Cooking", "Co-op"]);
    assert.deepEqual(all(host, "dt"), ["Players", "Controller", "Made by"]);
    assert.deepEqual(all(host, "dd"), ["Online co-op", "Steam names none", "Ladle Works"]);
    // Steam does not keep that, and one may look for it.
    assert.match(text, /Steam itself does not say how many can play\./);
    assert.doesNotMatch(text, /Open the game’s page/);
    unmount();
  });

  test("it says how the sentences get there when Steam does not have them yet", async () => {
    const { host, unmount, text } = await shown({ ...soup, about: null, tags: [] });
    assert.match(text, /Open the game’s page in your Steam library once: then its description is here, too/);
    assert.deepEqual(all(host, "ul"), []);
    unmount();
  });

  test("nothing is shown when Steam says nothing, and other stores are not asked", async () => {
    for (const page of [null, storePage()]) {
      const { host, unmount } = await shown(page);
      assert.equal(host.innerHTML, "");
      unmount();
    }
    const { host, unmount, asked } = await shown(soup, gogGame);
    assert.equal(host.innerHTML, "");
    assert.deepEqual(asked, []);
    unmount();
  });

  test("the app is asked, and an answer in another shape is not used", async () => {
    const good = JSON.parse(JSON.stringify(soup));
    const without = Object.keys(good).map((name) => ({ ...good, [name]: undefined }));
    const noLists = Object.keys(good).flatMap((name) => (Array.isArray(good[name]) ? [{ ...good, [name]: "Co-op" }] : []));
    for (const answer of [good, 5, [], ...without, ...noLists, { ...good, languages: ["english"] }]) {
      const tauri = installTauri(() => JSON.parse(JSON.stringify(answer)));
      const { host, unmount } = await mount(<AboutGame game={steamGame} />);
      await settle();
      assert.equal(host.innerHTML !== "", answer === good, JSON.stringify(answer));
      assert.deepEqual(tauri.calls, [{ cmd: "store_page", args: { gameId: steamGame.id } }]);
      unmount();
      tauri.remove();
    }
    const { host, unmount } = await mount(<AboutGame game={steamGame} />);
    await settle();
    assert.equal(host.innerHTML, "", "a plain browser has nobody to ask");
    unmount();

    const tauri = installTauri(() => null);
    assert.equal(await tauriStorePageApi()!.of(steamGame.id), null, "a game that Steam does not know is no failure");
    tauri.remove();
  });

  test("the app is asked for the tags of all games, and an answer in another shape is not used", async () => {
    const good = { [steamGame.id]: ["Cooking", "Co-op"], "steam-2": [] };
    let answer: unknown = good;
    const tauri = installTauri(() => JSON.parse(JSON.stringify(answer)));
    assert.deepEqual(await tauriStorePageApi()!.tags(), good);
    assert.deepEqual(tauri.calls, [{ cmd: "steam_tags", args: {} }]);
    for (answer of [null, 5, "Co-op", ["Co-op"], { [steamGame.id]: "Co-op" }, { [steamGame.id]: [5] }]) {
      await assert.rejects(tauriStorePageApi()!.tags(), /tags of the store in a shape this page does not understand/, JSON.stringify(answer));
    }
    tauri.remove();
  });

  test("the library asks for it when the details of a game are open", async () => {
    const { asked, api } = fakeStore(soup);
    const { host, unmount } = await mount(<GameLibrary api={aLibrary([steamGame, gogGame])} catalogueApi={fakeCatalogue([steamGame, gogGame]).api} storeApi={api} />);
    await settle();
    assert.deepEqual(asked, []);
    await click(one(host, `button[aria-label="Details of ${steamGame.name}"]`));
    await settle();
    assert.match(one(host, `section[aria-label="Details of ${steamGame.name}"]`).textContent ?? "", /About this game.*Stir the soup.*Categories/);
    assert.deepEqual(asked, [steamGame.id]);
    unmount();
  });
});
