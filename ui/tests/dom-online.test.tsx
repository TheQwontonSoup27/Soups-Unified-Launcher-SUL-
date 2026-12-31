// Looking games up online, clicked through: what a game's details say then, and the page in Settings with the key.
import { absent, act, click, installTauri, mount, one, pass, resetBrowser, settle, stubObjectUrls, type, withText } from "./dom";
import assert from "node:assert/strict";
import { afterEach, beforeEach, describe, test } from "node:test";
import { App } from "../src/App";
import { AboutGame } from "../src/components/AboutGame";
import type { GameView } from "../src/lib/library";
import { tauriOnlineApi, useLookUps, type Hit, type OnlineApi, type OnlineGame } from "../src/lib/online";
import type { StorePage } from "../src/lib/storePage";
import GameLibrary from "../src/views/GameLibrary";
import { OnlinePanel } from "../src/views/OnlinePanel";
import { fakeCatalogue } from "./catalogue-fake";
import { fakePictures, watcherOf } from "./covers-fake";
import { aLibrary, gogGame, steamGame, storePage } from "./fixtures";
import { fakeOnline, hit, onlinePage, view } from "./online-fake";

beforeEach(() => resetBrowser());

const all = (host: Element, what: string) => [...host.querySelectorAll(what)].map((el) => el.textContent);
const button = (host: Element, label: string) => withText<HTMLButtonElement>(host, "button", label);

/** Whether pressing Enter in this form would make the window load SUL's page anew, as a form does by itself. */
async function loadsAnew(form: Element): Promise<boolean> {
  const press = new window.Event("submit", { bubbles: true, cancelable: true });
  await act(async () => void form.dispatchEvent(press));
  await settle();
  return !press.defaultPrevented;
}

const soup = onlinePage({
  name: "Soup Quest",
  about: "Cook, then eat.",
  out: 1_600_000_000,
  kinds: ["RPG", "Cooking"],
  modes: ["Singleplayer", "Co-op"],
  developers: ["Ladle"],
  publishers: ["Spoon"],
  players: { online: 0, online_coop: 4, offline: 0, offline_coop: 0, lan_coop: false, split_screen: false, campaign_coop: false, drop_in: false },
});
const known: OnlineGame = { state: "known", page: soup, chosen: false };

async function details(found: OnlineGame, { game = gogGame, steam = null }: { game?: GameView; steam?: StorePage | null } = {}) {
  const fake = fakeOnline({ [game.id]: found });
  const store = { of: async () => steam, tags: async () => ({}) };
  const { host, unmount } = await mount(<AboutGame game={game} api={store} online={fake.online} />);
  await settle();
  return { fake, host, unmount, text: () => host.textContent ?? "" };
}

describe("what IGDB says, in the details of a game", () => {
  test("a game that Steam does not know gets everything from there", async () => {
    const { host, unmount, text } = await details(known);
    assert.equal(one(host, "h4").firstChild!.textContent, "About this game");
    assert.match(text(), /Cook, then eat\./);
    assert.deepEqual(all(host, ".tag-list li"), ["RPG", "Cooking"]);
    assert.deepEqual(all(host, "dt"), ["Players", "How many", "Made by", "Published by", "Came out"]);
    assert.deepEqual(all(host, "dd").slice(0, 4), ["Singleplayer, Co-op", "Up to 4 online in co-op", "Ladle", "Spoon"]);
    assert.match(text(), /This is what IGDB says about “Soup Quest” \(2020\)\./);
    unmount();
  });

  test("a game of which IGDB knows no date and no words has none", async () => {
    const { host, unmount, text } = await details({ state: "known", page: onlinePage(), chosen: false });
    assert.match(text(), /This is what IGDB says about “Soup Quest”\./);
    assert.deepEqual(all(host, ".tag-list, dl"), []);
    assert.equal(host.querySelectorAll("p").length, 1);
    unmount();
  });

  test("without an answer the page keeps what it knew", async () => {
    const { fake, unmount, text } = await details(known);
    fake.api.of = async () => Promise.reject("no answer");
    await act(async () => fake.online.choose("another", 3));
    await settle();
    assert.match(text(), /Cook, then eat\./);
    unmount();
  });

  test("for a game of Steam it adds what Steam does not say", async () => {
    const steam = storePage({ about: "Stir the soup.", tags: ["Co-op"], features: [38], developers: ["Ladle Works"] });
    const { host, unmount, text } = await details(known, { game: steamGame, steam });
    assert.match(text(), /Stir the soup\./);
    assert.doesNotMatch(text(), /Cook, then eat/);
    assert.deepEqual(all(host, ".tag-list li"), ["Co-op"]);
    assert.deepEqual(all(host, "dt"), ["Players", "How many", "Controller", "Made by", "Published by", "Came out"]);
    assert.deepEqual(all(host, "dd").slice(0, 4), ["Online co-op", "Up to 4 online in co-op", "Steam names none", "Ladle Works"]);
    assert.match(text(), /This is what Steam keeps on this PC, and what IGDB says about “Soup Quest” \(2020\)\./);
    assert.doesNotMatch(text(), /does not say how many/);
    unmount();
  });

  test("the words of IGDB fill in for a description that Steam does not have yet", async () => {
    const { text, unmount } = await details(known, { game: steamGame, steam: storePage({ tags: ["Co-op"] }) });
    assert.match(text(), /Cook, then eat\./);
    assert.doesNotMatch(text(), /Open the game’s page/);
    unmount();
  });

  test("without a key it says that there is one more way", async () => {
    const none: OnlineGame = { state: "not_asked", why: "no_key" };
    const own = await details(none);
    assert.match(own.text(), /^About this game.*SUL can look this game up on the internet: how many can play it, what kind of game it is, a few sentences and pictures\. See Settings, Online\.$/);
    own.unmount();
    const steam = await details(none, { game: steamGame, steam: storePage({ about: "Stir." }) });
    assert.match(steam.text(), /Steam itself does not say how many can play\. SUL can look that up on the internet: see Settings, Online\./);
    steam.unmount();
  });

  test("a game that is left out is not talked about", async () => {
    const { host, unmount } = await details({ state: "not_asked", why: "left_out" });
    assert.equal(host.innerHTML, "");
    unmount();
  });

  test("a game that is new can be looked up at once", async () => {
    const { fake, host, unmount, text } = await details({ state: "not_asked", why: "not_yet" });
    assert.match(text(), /SUL has not looked this game up yet\./);
    fake.now.progress = { state: "looking", done: 0, of: 1 };
    await click(button(host, "Look it up now"));
    assert.deepEqual(fake.asked.at(-1), ["lookUp", false]);
    assert.match(text(), /SUL has not looked this game up yet\. Looking games up: 0 of 1\./);
    assert.doesNotMatch(text(), /Look it up now/);
    fake.games[gogGame.id] = known;
    fake.now.progress = { state: "ended", at: 1 };
    await act(async () => fake.online.poll());
    await settle();
    assert.match(text(), /Cook, then eat\./);
    unmount();
  });

  test("when more than one game has the name, the owner says which", async () => {
    const urls = stubObjectUrls();
    const several: OnlineGame = { state: "several", hits: [hit(3, { name: "Soup", out: 1_600_000_000, cover: "co3" }), hit(4, { name: "Soup", main: false }), hit(5, { name: "Soup" })] };
    const { fake, host, unmount, text } = await details(several);
    assert.match(text(), /IGDB has more than one game that this can be\. Which one is it\?/);
    assert.deepEqual(all(host, ".hits button"), ["Soup (2020)", "Soup (an addition or another edition)", "Soup"]);
    assert.equal(host.querySelectorAll(".hits img").length, 1);
    assert.deepEqual(fake.asked.filter(([what]) => what === "smallCover"), [["smallCover", "co3"]]);
    await click(host.querySelectorAll(".hits button")[1]!);
    await settle();
    assert.deepEqual(fake.asked.filter(([what]) => what === "choose"), [["choose", gogGame.id, 4]]);
    assert.match(text(), /This is what IGDB says about “Soup 4”/);
    absent(host.querySelector(".hits"));
    assert.equal(urls.revoked.length, 1);
    urls.restore();
    unmount();
  });

  test("with only one that it can be, the question is another one", async () => {
    const { unmount, text } = await details({ state: "several", hits: [hit(3)] });
    assert.match(text(), /IGDB has one game that this can be\. Is it this one\?/);
    unmount();
  });

  test("one for adults says so, and its picture is shown only in the details of a game for adults", async () => {
    const urls = stubObjectUrls();
    const several: OnlineGame = { state: "several", hits: [hit(3, { name: "Soup", out: 1_600_000_000, cover: "co3", adult: true }), hit(4, { cover: "co4" })] };
    const covers = async (game: GameView) => {
      const { fake, host, unmount } = await details(several, { game });
      assert.deepEqual(all(host, ".hits button"), ["Soup (2020, NSFW)", "Soup 4"]);
      unmount();
      return fake.asked.filter(([what]) => what === "smallCover").map(([, cover]) => cover);
    };
    assert.deepEqual(await covers(gogGame), ["co4"]);
    assert.deepEqual(await covers({ ...gogGame, adult: true }), ["co3", "co4"]);
    urls.restore();
  });

  test("a game that was not found can be looked for under another name", async () => {
    const { fake, host, unmount, text } = await details({ state: "unknown" });
    assert.match(text(), /IGDB does not know a game with this name\./);
    absent(host.querySelector(".hits"));
    fake.hits = [hit(5, { name: "Pot" })];
    await type(one(host, "input"), "pot");
    await click(button(host, "Look for it"));
    await settle();
    assert.deepEqual(fake.asked.at(-1), ["search", "pot"]);
    assert.deepEqual(all(host, ".hits button"), ["Pot"]);
    await click(one(host, ".hits button"));
    await settle();
    assert.match(text(), /IGDB says about “Soup 5”/);
    unmount();
  });

  test("a name that finds nothing, and a line that is dead, are said", async () => {
    const { fake, host, unmount, text } = await details({ state: "unknown" });
    await type(one(host, "input"), " ");
    assert.equal(button(host, "Look for it").disabled, true);
    await type(one(host, "input"), "xyz");
    await click(button(host, "Look for it"));
    await settle();
    assert.match(text(), /IGDB finds nothing for “xyz”\./);
    fake.fails = "api.igdb.com cannot be reached. Is this PC online?";
    await click(button(host, "Look for it"));
    await settle();
    assert.equal(one(host, "[role=alert]").textContent, fake.fails);
    fake.fails = null;
    await click(button(host, "Look for it"));
    await settle();
    absent(host.querySelector("[role=alert]"));
    unmount();
  });

  test("a small cover that comes when nobody looks any more is thrown away", async () => {
    const urls = stubObjectUrls();
    const { fake, host, unmount } = await details({ state: "unknown" });
    let answer = (_: ArrayBuffer) => {};
    fake.api.smallCover = () => new Promise((resolve) => (answer = resolve));
    fake.hits = [hit(3, { cover: "co3" })];
    await click(button(host, "Look for it"));
    await settle();
    unmount();
    await act(async () => answer(new ArrayBuffer(3)));
    assert.equal(URL.createObjectURL(new Blob()), "blob:test/1", "none was made before this one");
    urls.restore();
  });

  test("Enter in the field looks for the name, and does not load the page anew", async () => {
    const { fake, host, unmount } = await details({ state: "several", hits: [hit(3)] });
    fake.asked.length = 0;
    assert.equal(await loadsAnew(one(host, "form")), false);
    assert.deepEqual(fake.asked, [["search", gogGame.name]]);
    unmount();
  });

  test("one thing goes on at a time", async () => {
    const { fake, host, unmount } = await details({ state: "several", hits: [hit(3)] });
    let answer = (_: Hit[]) => {};
    fake.api.search = () => new Promise((resolve) => (answer = resolve));
    const rest = () => ["Soup 3", "Look for it", "It is not on IGDB"].map((label) => button(host, label).disabled);
    assert.deepEqual(rest(), [false, false, false]);
    await click(button(host, "Look for it"));
    assert.deepEqual(rest(), [true, true, true]);
    await act(async () => answer([hit(3)]));
    assert.deepEqual(rest(), [false, false, false]);
    unmount();
  });

  test("whoever shows the games hears of a choice before SUL does", async () => {
    const fake = fakeOnline({ [gogGame.id]: { state: "several", hits: [hit(3)] } });
    const heard = () => fake.asked.push(["heard"]);
    const { host, unmount } = await mount(<AboutGame game={gogGame} api={null} online={fake.online} onChoose={heard} />);
    await settle();
    fake.asked.length = 0;
    await click(button(host, "Soup 3"));
    await settle();
    assert.deepEqual(fake.asked.slice(0, 2), [["heard"], ["choose", gogGame.id, 3]]);
    unmount();
  });

  test("a long list is cut, and that is said", async () => {
    const { fake, host, unmount, text } = await details({ state: "unknown" });
    fake.hits = Array.from({ length: 13 }, (_, n) => hit(n + 1));
    await click(button(host, "Look for it"));
    await settle();
    assert.equal(host.querySelectorAll(".hits button").length, 12);
    assert.match(text(), /There are more\. Type more of the name\./);
    fake.hits.pop();
    await click(button(host, "Look for it"));
    await settle();
    assert.equal(host.querySelectorAll(".hits button").length, 12);
    assert.doesNotMatch(text(), /There are more/);
    unmount();
  });

  test("a game that is not there can still be looked for later", async () => {
    const { host, unmount, text } = await details({ state: "none_of_these" });
    assert.match(text(), /You said that this game is not on IGDB\./);
    absent(host.querySelector("input"));
    await click(button(host, "Look for it again"));
    assert.equal(one<HTMLInputElement>(host, "input").value, gogGame.name);
    unmount();
  });

  test("the wrong game can be put right, or taken away", async () => {
    const { fake, host, unmount, text } = await details(known);
    absent(host.querySelector("input"));
    await click(button(host, "Not this game?"));
    await settle();
    assert.equal(one<HTMLInputElement>(host, "input").value, gogGame.name);
    await click(button(host, "It is not on IGDB"));
    await settle();
    assert.deepEqual(fake.asked.filter(([what]) => what === "choose"), [["choose", gogGame.id, null]]);
    assert.match(text(), /You said that this game is not on IGDB\./);
    assert.doesNotMatch(text(), /Cook, then eat/);
    unmount();
  });
});

describe("the way to the app", () => {
  let tauri: ReturnType<typeof installTauri> | null = null;
  afterEach(() => (tauri?.remove(), (tauri = null)));

  test("a plain browser has none", () => {
    assert.equal(tauriOnlineApi(), null);
  });

  test("an answer in another shape is not used", async () => {
    const without = (all: object, name: string) => Object.fromEntries(Object.entries(all).filter(([key]) => key !== name));
    const several = (hits: unknown) => ({ state: "several", hits });
    const page = (about: unknown) => ({ state: "known", chosen: false, page: about });
    const wrong: [ask: (api: OnlineApi) => Promise<unknown>, answers: unknown[]][] = [
      [(api) => api.view(), [null, without(view(), "unclear"), without(view(), "fan_key"), { ...view(), progress: null }, { ...view(), progress: {} }]],
      [(api) => api.search("Soup"), [null, [without(hit(1), "adult")]]],
      [(api) => api.of("a"), [null, {}, several(undefined), several([without(hit(1), "cover")]), page(null), page(without(soup, "players")), page({ ...soup, modes: null })]],
      [(api) => api.cards(), [null, { kinds: {} }, { kinds: null, unclear: [] }, { kinds: { a: "RPG" }, unclear: [] }, { kinds: { a: [1] }, unclear: [] }, { kinds: {}, unclear: [5] }]],
    ];
    let answer: unknown = null;
    tauri = installTauri(() => answer);
    for (const [ask, answers] of wrong) for (answer of answers) await assert.rejects(ask(tauriOnlineApi()!), /does not understand/, JSON.stringify(answer));
  });
});

describe("the page in Settings", () => {
  async function panel(...start: Parameters<typeof fakeOnline>) {
    const fake = fakeOnline(...start);
    await fake.online.poll();
    const page = await mount(<OnlinePanel online={fake.online} />);
    await settle();
    fake.asked.length = 0;
    // Looking games up, and below that the fan art: each has a key of its own. The version history needs none.
    const [host, fanArt, versions] = page.host.querySelectorAll("section") as unknown as [HTMLElement, HTMLElement, HTMLElement];
    return { fake, host, fanArt, versions, unmount: page.unmount, text: () => host.textContent ?? "" };
  }
  const field = (host: Element, label: string) => one<HTMLInputElement>([...host.querySelectorAll("label")].find((el) => el.textContent!.trim().startsWith(label))!, "input");

  test("it says how to get a key, and takes one", async () => {
    const { fake, host, unmount, text } = await panel({}, { key: false });
    assert.match(text(), /SUL sends only the number that a game has in Steam, or its name\. IGDB belongs to Twitch, and Twitch can see for which games your key asks\./);
    assert.ok(host.querySelectorAll("ol li").length >= 4);
    assert.match(text(), /Without it Twitch gives nobody a key\. It asks for a phone number for that\./);
    const [id, proof] = [field(host, "Client ID"), field(host, "Client Secret")];
    assert.equal(proof.type, "password");
    assert.equal(button(host, "Save the key").disabled, true);
    await type(id, "abc");
    await type(proof, "def");
    fake.now.progress = { state: "looking", done: 0, of: 40 };
    await click(button(host, "Save the key"));
    await settle();
    assert.deepEqual(fake.asked, [["saveKey", "abc", "def"]]);
    assert.match(text(), /SUL has your key\. Windows keeps it where it keeps passwords: in the Credential Manager\./);
    assert.match(one(host, "[role=status]").textContent ?? "", /Looking games up: 0 of 40\./);
    assert.equal(host.querySelectorAll("input:not([type=checkbox])").length, 0, "the key is not shown any more");
    unmount();
  });

  test("what the version history sends stands there, too, and that it needs no key", async () => {
    const { versions, unmount } = await panel({}, { key: false });
    assert.match(versions.textContent!, /^Version history.*“Version history” in the details of a game shows what its makers wrote about its updates on Steam\. This needs no key\./);
    assert.match(versions.textContent!, /SUL asks Steam only when you open that window, and sends only the number that the game has there\./);
    assert.match(versions.textContent!, /To find this number for a game from elsewhere, SUL asks IGDB, with your key\./);
    assert.match(versions.textContent!, /Games marked NSFW stay out of this, too, when you leave them out above\./);
    absent(versions.querySelector("input, button"));
    unmount();
  });

  test("saving a key does not load the page anew", async () => {
    const { host, unmount } = await panel({}, { key: false });
    assert.equal(await loadsAnew(one(host, "form")), false);
    unmount();
  });

  test("a key that is refused stays in the fields, and the reason is said", async () => {
    const { fake, host, unmount } = await panel({}, { key: false });
    await type(field(host, "Client ID"), "abc");
    await type(field(host, "Client Secret"), "def");
    fake.fails = "Twitch does not accept this key.";
    await click(button(host, "Save the key"));
    await settle();
    assert.equal(one(host, "[role=alert]").textContent, fake.fails);
    assert.ok(host.querySelector("form + [role=alert]"), "beside the button, not at the top of a long page");
    assert.equal(field(host, "Client ID").value, "abc");
    unmount();
  });

  test("with a key, what went wrong is said beside the buttons, too", async () => {
    const { fake, host, unmount } = await panel({}, {});
    fake.fails = "The disk is full.";
    await click(button(host, "Look all games up again"));
    await settle();
    assert.deepEqual(all(host, "[role=alert]"), [fake.fails]);
    assert.ok(host.querySelector(".row + [role=alert]"));
    unmount();
  });

  test("when SUL cannot say how things stand, it says why", async () => {
    const fake = fakeOnline();
    fake.fails = "It is broken.";
    const { host, unmount } = await mount(<OnlinePanel online={fake.online} />);
    await settle();
    assert.deepEqual(all(host, "[role=alert]"), [fake.fails]);
    unmount();
  });

  test("with a key it says what was found, and looks again when asked", async () => {
    const { fake, host, unmount, text } = await panel({}, { known: 40, unclear: 2 });
    assert.match(text(), /Found 40 games\. For 2 you have to say which game it is/);
    assert.doesNotMatch(text(), /desktop app/);
    await click(button(host, "Look all games up again"));
    assert.deepEqual(fake.asked, [["lookUp", true]]);
    unmount();
  });

  test("a look-up can be stopped", async () => {
    const { fake, host, unmount } = await panel({}, { progress: { state: "looking", done: 2, of: 9 } });
    await click(button(host, "Stop"));
    await settle();
    assert.deepEqual(fake.asked, [["stop"]]);
    assert.ok(button(host, "Look all games up again"));
    unmount();
  });

  test("games for adults can be left out", async () => {
    const { fake, host, unmount, text } = await panel({}, {});
    assert.match(text(), /When IGDB calls a game erotic, SUL marks it NSFW by itself\./);
    const box = field(host, "Also look up games marked NSFW");
    assert.equal(box.checked, true);
    await click(box);
    await settle();
    assert.deepEqual(fake.asked, [["adultToo", false]]);
    assert.equal(field(host, "Also look up games marked NSFW").checked, false);
    unmount();
  });

  test("the key goes only after a question, with what was found or without", async () => {
    const { fake, host, unmount } = await panel({}, { known: 3 });
    await click(button(host, "Remove the key"));
    assert.deepEqual(fake.asked, []);
    const question = () => one(host, "[role=dialog]");
    const forget = () => field(question(), "Also forget what SUL found");
    await click(forget());
    await click(button(question(), "Cancel"));
    absent(host.querySelector("[role=dialog]"));
    await click(button(host, "Remove the key"));
    assert.equal(forget().checked, false, "it is asked anew each time");
    await click(forget());
    await click(button(question(), "Remove"));
    await settle();
    assert.deepEqual(fake.asked, [["removeKey", true]]);
    absent(host.querySelector("[role=dialog]"));
    assert.ok(field(host, "Client ID"));
    unmount();
  });

  test("why SUL cannot have a key here is said", async () => {
    const { fake, host, fanArt, unmount } = await panel({}, { key: false, problem: "a key can be kept only on Windows" });
    assert.equal(one(host, "[role=alert]").textContent, "SUL cannot look for its key: a key can be kept only on Windows.");
    for (const section of [host, fanArt]) absent(section.querySelector("form"));
    fake.fails = "The disk is full.";
    await click(field(host, "Also look up games marked NSFW"));
    await settle();
    assert.equal(all(host, "[role=alert]").at(-1), fake.fails);
    unmount();
  });

  test("the key for the fan art: it says how to get one, and takes one", async () => {
    const { fake, host, fanArt, unmount } = await panel({}, { key: false });
    assert.match(fanArt.textContent!, /^Fan art.*“Change the picture” in the details of a game shows the pictures that people made for it, too/);
    assert.match(fanArt.textContent!, /SUL sends the number that the game has in Steam, or its name, and only when you open that window\. Games marked NSFW stay out of this, too, when you leave them out above\./);
    assert.ok(fanArt.querySelectorAll("ol li").length >= 3);
    const proof = field(fanArt, "API key");
    assert.equal(proof.type, "password");
    assert.equal(button(fanArt, "Save the key").disabled, true);
    await type(proof, "abc");
    await click(button(fanArt, "Save the key"));
    await settle();
    assert.deepEqual(fake.asked, [["saveFanKey", "abc"]]);
    assert.match(fanArt.textContent!, /SUL has your key for SteamGridDB\. Windows keeps it where it keeps passwords: in the Credential Manager\./);
    absent(fanArt.querySelector("input"), "the key is not shown any more");
    assert.ok(field(host, "Client ID"), "the other key is another matter");
    // The page does not remember it either.
    await click(button(fanArt, "Remove the key"));
    await click(button(one(fanArt, "[role=dialog]"), "Remove"));
    await settle();
    assert.equal(field(fanArt, "API key").value, "");
    unmount();
  });

  test("while a key for the fan art is tried, that is said, and it is tried once", async () => {
    const { fake, fanArt, unmount } = await panel({}, {});
    let answer = () => {};
    fake.api.saveFanKey = () => new Promise((resolve) => (answer = () => resolve(view({ fan_key: true }))));
    await type(field(fanArt, "API key"), "abc");
    await click(button(fanArt, "Save the key"));
    assert.equal(button(fanArt, "Asking SteamGridDB…").disabled, true);
    await act(async () => answer());
    assert.match(fanArt.textContent!, /SUL has your key/);
    unmount();
  });

  test("what goes wrong with a key is said beside that key", async () => {
    const { fake, host, fanArt, unmount } = await panel({}, { key: false });
    fake.fails = "SteamGridDB does not accept this key.";
    assert.equal(await loadsAnew(one(fanArt, "form")), false);
    await type(field(fanArt, "API key"), "abc");
    await click(button(fanArt, "Save the key"));
    await settle();
    assert.equal(one(fanArt, "form + [role=alert]").textContent, fake.fails);
    assert.equal(field(fanArt, "API key").value, "abc");
    absent(host.querySelector("[role=alert]"));
    await type(field(host, "Client ID"), "abc");
    await type(field(host, "Client Secret"), "def");
    fake.fails = "Twitch does not accept this key.";
    await click(button(host, "Save the key"));
    await settle();
    assert.equal(one(host, "[role=alert]").textContent, fake.fails);
    assert.equal(one(fanArt, "[role=alert]").textContent, "SteamGridDB does not accept this key.");
    fake.fails = null;
    await click(button(fanArt, "Save the key"));
    await settle();
    absent(fanArt.querySelector("[role=alert]"));
    unmount();
  });

  test("the key for the fan art goes only after a question", async () => {
    const { fake, fanArt, unmount } = await panel({}, { fan_key: true });
    const question = () => one(fanArt, "[role=dialog]");
    await click(button(fanArt, "Remove the key"));
    assert.match(question().textContent!, /The pictures that your games have stay\. .*At SteamGridDB the key still exists: you can delete it where you made it\./);
    await click(button(question(), "Cancel"));
    absent(fanArt.querySelector("[role=dialog]"));
    assert.deepEqual(fake.asked, []);
    fake.fails = "Windows does not let SUL at its keys.";
    await click(button(fanArt, "Remove the key"));
    await click(button(question(), "Remove"));
    await settle();
    absent(fanArt.querySelector("[role=dialog]"));
    assert.equal(one(fanArt, ".row + [role=alert]").textContent, fake.fails);
    fake.fails = null;
    await click(button(fanArt, "Remove the key"));
    await click(button(question(), "Remove"));
    await settle();
    assert.deepEqual(fake.asked, [["removeFanKey"], ["removeFanKey"]]);
    assert.ok(field(fanArt, "API key"));
    absent(fanArt.querySelector("[role=alert]"));
    unmount();
  });

  test("a plain browser says that this needs the app", async () => {
    const { host, unmount } = await mount(<OnlinePanel />);
    assert.match(host.textContent ?? "", /needs the desktop app/);
    absent(host.querySelector("input"));
    unmount();
  });
});

describe("the library", () => {
  const cards = (host: Element) => [...host.querySelectorAll(".game-card h3")].map((el) => el.textContent);
  const lookUps = (fake: ReturnType<typeof fakeOnline>) => fake.asked.filter(([what]) => what === "lookUp");
  const library = (fake: ReturnType<typeof fakeOnline>, tags: Record<string, string[]> = {}, api = aLibrary([steamGame, gogGame])) => (
    <GameLibrary
      api={api}
      catalogueApi={fakeCatalogue([steamGame, gogGame]).api}
      storeApi={{ of: async () => null, tags: async () => tags }}
      online={fake.online}
    />
  );
  const chips = (host: Element) => [...host.querySelectorAll(".library-head button")].map((el) => el.textContent!).filter((label) => /^(Cooking|RPG|Stew)/.test(label));

  test("its categories have the words of IGDB for the games that Steam does not know", async () => {
    const fake = fakeOnline({ [gogGame.id]: known, [steamGame.id]: { state: "known", chosen: false, page: onlinePage({ kinds: ["Stew"] }) } });
    const { host, unmount } = await mount(library(fake, { [steamGame.id]: ["RPG"] }));
    await settle();
    assert.deepEqual(chips(host), ["RPG (2)", "Cooking (1)"]);
    await click(withText(host, "button", "Cooking (1)"));
    assert.deepEqual(cards(host), [gogGame.name]);
    unmount();
  });

  test("a game from Steam for which Steam has no words has those of IGDB", async () => {
    const { host, unmount } = await mount(library(fakeOnline({ [steamGame.id]: known }), { [steamGame.id]: [] }));
    await settle();
    assert.deepEqual(chips(host), ["Cooking (1)", "RPG (1)"]);
    unmount();
  });

  test("they are there as soon as SUL has found them", async () => {
    const fake = fakeOnline({}, { progress: { state: "looking", done: 0, of: 1 } });
    const { host, unmount } = await mount(library(fake));
    await act(async () => fake.online.poll());
    await settle();
    assert.deepEqual(chips(host), []);
    fake.games[gogGame.id] = known;
    fake.now.progress = { state: "ended", at: 1 };
    await act(async () => fake.online.poll());
    await settle();
    assert.deepEqual(chips(host), ["Cooking (1)", "RPG (1)"]);
    unmount();
  });

  test("what a scan finds is looked up at once", async () => {
    const fake = fakeOnline();
    const both = [steamGame, gogGame];
    const { host, unmount } = await mount(library(fake, {}, { ...aLibrary(both), list: async () => [steamGame] }));
    await settle();
    assert.deepEqual(lookUps(fake), [["lookUp", false]]);
    await click(button(host, "Scan for games"));
    await settle();
    assert.deepEqual(cards(host), both.map((g) => g.name));
    assert.deepEqual(lookUps(fake), [
      ["lookUp", false],
      ["lookUp", false],
    ]);
    unmount();
  });

  test("what a scan finds while SUL is looking is looked up when that is over", async () => {
    let games = [steamGame];
    const api = aLibrary(games);
    const scan = async () => ({ ...(await api.scan()), games: (games = [steamGame, gogGame]) });
    const fake = fakeOnline();
    const { host, unmount } = await mount(library(fake, {}, { ...api, scan, list: async () => [...games] }));
    await settle();
    fake.now.progress = { state: "looking", done: 0, of: 1 };
    await act(async () => fake.online.poll());
    await click(button(host, "Scan for games"));
    await settle();
    assert.equal(lookUps(fake).length, 1);
    fake.now.progress = { state: "ended", at: 1 };
    await act(async () => fake.online.poll());
    await settle();
    assert.equal(lookUps(fake).length, 2);
    unmount();
  });

  test("a game that IGDB calls erotic goes behind the button NSFW by itself, and SUL then looks for its picture", async () => {
    let games = [steamGame, gogGame];
    const fake = fakeOnline({}, { progress: { state: "looking", done: 0, of: 2 } });
    const { host, unmount } = await mount(library(fake, {}, { ...aLibrary(games), list: async () => games }));
    await settle();
    assert.deepEqual(cards(host), [steamGame.name, gogGame.name]);
    assert.equal(lookUps(fake).length, 1);
    games = [steamGame, { ...gogGame, adult: true }];
    fake.games[gogGame.id] = known;
    fake.now.progress = { state: "ended", at: 1 };
    await act(async () => fake.online.poll());
    await settle();
    assert.deepEqual(cards(host), [steamGame.name]);
    assert.deepEqual(chips(host), []);
    assert.equal(lookUps(fake).length, 2);
    unmount();
  });

  test("a card asks which game it is where SUL cannot tell, and opens the answers", async () => {
    const several: OnlineGame = { state: "several", hits: [hit(3), hit(4)] };
    const { host, unmount } = await mount(library(fakeOnline({ [gogGame.id]: several, [steamGame.id]: known })));
    await settle();
    const asks = () => [...host.querySelectorAll(".game-card")].filter((card) => /Which game is it\?/.test(card.textContent!)).map((card) => one(card, "h3").textContent);
    assert.deepEqual(asks(), [gogGame.name]);
    await click(button(host, "Which game is it?"));
    await settle();
    const panel = () => one(host, `section[aria-label="Details of ${gogGame.name}"]`);
    assert.match(panel().textContent!, /Which one is it\?/);
    await click(button(host, "Which game is it?"));
    await settle();
    await click(button(panel(), "Soup 3"));
    await settle();
    assert.match(panel().textContent!, /IGDB says about “Soup 3”/);
    assert.deepEqual(asks(), []);
    unmount();
  });

  test("a game that a choice makes one for adults stays until the next button, as one that is marked does", async () => {
    let games = [steamGame, gogGame];
    const fake = fakeOnline({ [gogGame.id]: { state: "several", hits: [hit(3, { adult: true })] } });
    const { choose } = fake.api;
    fake.api.choose = (id, igdbId) => {
      games = [steamGame, { ...gogGame, adult: true }];
      return choose(id, igdbId);
    };
    const { host, unmount } = await mount(library(fake, {}, { ...aLibrary(games), list: async () => games }));
    await settle();
    await click(button(host, "Which game is it?"));
    await settle();
    await click(button(host, "Soup 3 (NSFW)"));
    await settle();
    assert.deepEqual(cards(host), [steamGame.name, gogGame.name]);
    assert.ok(button(host, "NSFW (1)"));
    await click(button(host, "Steam (1)"));
    assert.deepEqual(cards(host), [steamGame.name]);
    unmount();
  });

  test("the details of a game have them, too", async () => {
    const { host, unmount } = await mount(library(fakeOnline({ [gogGame.id]: known })));
    await settle();
    await click(one(host, `button[aria-label="Details of ${gogGame.name}"]`));
    await settle();
    assert.match(one(host, `section[aria-label="Details of ${gogGame.name}"]`).textContent ?? "", /About this game.*Cook, then eat\./);
    unmount();
  });
});

describe("following a look-up", () => {
  test("whoever shows pictures is told only when there is something new", async () => {
    const { online } = fakeOnline();
    let news = 0;
    const onNews = () => void news++;
    const Follower = () => (useLookUps(online, onNews), null);
    const { unmount } = await mount(<Follower />);
    assert.equal(news, 0);
    await act(async () => online.choose(gogGame.id, 3));
    assert.equal(news, 1);
    unmount();
  });
});

describe("the app", () => {
  let tauri: ReturnType<typeof installTauri>;
  afterEach(() => tauri.remove());

  test("looks new games up when it is opened, follows that, and shows the pictures that came", async () => {
    fakePictures();
    let now = view({ progress: { state: "looking", done: 0, of: 1 } });
    let size = 0;
    tauri = installTauri((cmd) => {
      if (cmd === "online_look_up" || cmd === "online_view") return now;
      if (cmd === "game_cover") return new ArrayBuffer(size);
      return cmd === "list_games" ? [gogGame] : cmd === "online_cards" ? { kinds: {}, unclear: [] } : null;
    });
    const asked = (cmd: string) => tauri.calls.filter((c) => c.cmd === cmd);
    const { host, unmount } = await mount(<App splashMs={0} />);
    await settle();
    assert.deepEqual(asked("online_look_up"), [{ cmd: "online_look_up", args: { again: false } }]);
    const cover = one(host, ".game-card .cover");
    await watcherOf(cover).see(true);
    assert.equal(asked("game_cover").length, 1);
    absent(cover.querySelector("img"));

    await pass(1000);
    assert.equal(asked("online_view").length, 1);
    assert.equal(asked("game_cover").length, 1, "nothing new yet");
    now = view({ known: 1, progress: { state: "ended", at: 1 } });
    size = 5;
    await pass(1000);
    assert.equal(asked("game_cover").length, 2);
    assert.equal(one(cover, "img").getAttribute("src"), "blob:5");
    await pass(5000);
    assert.equal(asked("online_view").length, 2, "there is nothing more to follow");
    assert.equal(asked("online_look_up").length, 1);
    unmount();
  });

  test("Settings has a page for it", async () => {
    tauri = installTauri((cmd) => (cmd.startsWith("online_") ? (cmd === "online_cards" ? { kinds: {}, unclear: [] } : view({ known: 7 })) : cmd === "list_games" ? [] : null));
    const { host, unmount } = await mount(<App splashMs={0} />);
    await settle();
    await click(withText(host, "button.nav-item", "Settings"));
    await click(withText(host, "[role=tab]", "Online"));
    assert.match(one(host, "[role=tabpanel]").textContent ?? "", /Found 7 games\./);
    unmount();
  });
});
