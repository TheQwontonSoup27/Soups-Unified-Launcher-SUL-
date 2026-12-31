// The pictures that people made for a game, in the window in which the owner picks one, clicked through.
import { absent, click, mount, one, resetBrowser, settle, type, withText, type Mounted } from "./dom";
import assert from "node:assert/strict";
import { afterEach, beforeEach, describe, test } from "node:test";
import { ChoosePicture } from "../src/components/ChoosePicture";
import type { FanArt, PicturesView, Tile } from "../src/lib/pictures";
import { fakePictures, watcherOf } from "./covers-fake";
import { gogGame } from "./fixtures";
import { hit } from "./online-fake";
import { fakePicturesApi, fanArt } from "./pictures-fake";

const pages: Mounted[] = [];
beforeEach(() => {
  resetBrowser();
  fakePictures();
});
afterEach(() => pages.splice(0).forEach((page) => page.unmount()));

/** Fan art that the game had once, so that SUL has its file. */
const kept = (id: number): Tile => ({ which: { from: "fan_art", id }, shows: null });
const official: Tile = { which: { from: "igdb", id: "co7" }, shows: "cover" };
const YEAR = 1_600_000_000;

async function open(fan: FanArt, start: Partial<PicturesView> = {}, before: (fake: ReturnType<typeof fakePicturesApi>) => void = () => {}) {
  const fake = Object.assign(fakePicturesApi(start), { fan });
  before(fake);
  const page = await mount(<ChoosePicture api={fake.api} game={gogGame} onNew={() => {}} onClose={() => {}} />);
  pages.push(page);
  await settle();
  const dialog = one(page.host, "[role=dialog]");
  const group = () => one(dialog, "[role=group][aria-label='Fan art']");
  const pictures = () => [...group().querySelectorAll<HTMLButtonElement>("button.picture")];
  const press = async (label: string) => {
    await click(withText(group(), "button", label));
    await settle();
  };
  return {
    fake,
    dialog,
    group,
    pictures,
    press,
    text: () => group().textContent!,
    names: () => pictures().map((tile) => tile.getAttribute("aria-label") ?? tile.textContent),
    pressed: () => pictures().findIndex((tile) => tile.getAttribute("aria-pressed") === "true"),
    says: () => one(group(), "[role=status]").textContent,
    alert: () => group().querySelector("[role=alert]")?.textContent ?? "",
    labels: () => [...group().querySelectorAll("button:not(.picture)")].map((b) => b.textContent),
  };
}

describe("fan art among the pictures that a game can have", () => {
  test("it stands last, and says which game it is for", async () => {
    const { dialog, fake, names, text, pressed, says, labels } = await open(fanArt([3, 4, 5]), { tiles: [official] });
    assert.deepEqual([...dialog.querySelectorAll("[role=group]")].map((g) => g.getAttribute("aria-label")), ["Automatic", "From IGDB", "Fan art"]);
    assert.deepEqual(names(), ["Square", "Upright", "Wide"]);
    assert.match(text(), /SteamGridDB calls this game “Soup Quest” \(2020\)\. SUL leaves out what is marked there as adult or as a joke\./);
    assert.deepEqual([pressed(), says(), labels()], [-1, "", ["Not this game?"]]);
    assert.deepEqual(fake.heard(), [
      ["of", gogGame.id],
      ["fanArt", gogGame.id, false],
    ]);
  });

  test("it says how SUL knows which game it is", async () => {
    const by = async (about: Parameters<typeof fanArt>[1]) => (await open(fanArt([3], about))).text();
    assert.match(await by({ game: null }), /SteamGridDB knows this game by its number in Steam\. SUL leaves out/);
    assert.match(await by({ game: { id: 5, name: "Soup", out: null } }), /SteamGridDB calls this game “Soup”\. SUL leaves out/);
    assert.match(await by({ chosen: true }), /You chose “Soup Quest” \(2020\) on SteamGridDB\. SUL leaves out/);
  });

  test("one press gives it to the game, and it stays where it is", async () => {
    const { fake, names, pictures, press, pressed } = await open(fanArt([3, 4, 5], { more: true }));
    fake.heard();
    await click(pictures()[1]!);
    await settle();
    assert.deepEqual(fake.heard(), [["use", gogGame.id, { from: "fan_art", id: 4 }]]);
    assert.deepEqual([names(), pressed()], [["Square", "Upright", "Wide"], 1]);
    // It is there even when SteamGridDB does not know the game any more.
    fake.fan = { state: "unknown" };
    await press("More");
    assert.deepEqual([names(), pressed()], [["Fan art 1"], 0]);
  });

  test("what the game had once comes first, and nothing twice", async () => {
    let release = () => {};
    const { fake, names, pictures, pressed, says, labels } = await open(fanArt([3, 4, 5]), { tiles: [official, kept(5), kept(9)], chosen: kept(9).which }, (fake) => (release = fake.hold("fanArt")));
    assert.deepEqual([names(), pressed(), says(), labels()], [["Fan art 1", "Fan art 2"], 1, "Asking SteamGridDB…", []]);
    release();
    await settle();
    assert.deepEqual([names(), pressed(), says()], [["Wide", "Fan art 2", "Square", "Upright"], 1, ""]);
    fake.heard();
    await watcherOf(one(pictures()[1]!, ".cover")).see(true);
    assert.deepEqual(fake.heard(), [["small", gogGame.id, { from: "fan_art", id: 9 }]]);
  });

  test("more come when the owner wants them", async () => {
    const { fake, names, press, says, labels } = await open(fanArt([3, 4], { more: true }));
    assert.deepEqual(labels(), ["Not this game?", "More"]);
    fake.heard();
    fake.fan = fanArt([4, 5], { more: true });
    await press("More");
    assert.deepEqual(fake.heard(), [["fanArt", gogGame.id, true]]);
    assert.deepEqual([names(), says()], [["Square", "Upright", "Wide"], ""]);
    // There can be more even when an answer has nothing new.
    await press("More");
    assert.deepEqual([names(), says(), labels()], [["Square", "Upright", "Wide"], "Nothing new there yet.", ["Not this game?", "More"]]);
    // The last question can find nothing new.
    fake.fan = fanArt([]);
    await press("More");
    assert.deepEqual([names(), says(), labels()], [["Square", "Upright", "Wide"], "There are no more.", ["Not this game?"]]);
  });

  test("one question goes on at a time, and the rest of the window does not wait for it", async () => {
    const { dialog, fake, group, pictures, says } = await open(fanArt([3], { more: true }), { tiles: [official] });
    const release = fake.hold("fanArt");
    fake.heard();
    fake.fan = fanArt([4], { more: true });
    await click(withText(group(), "button", "More"));
    const rest = () => ["More", "Not this game?"].map((label) => withText<HTMLButtonElement>(group(), "button", label).disabled);
    assert.deepEqual([rest(), says()], [[true, true], "Asking SteamGridDB…"]);
    await click(one(dialog, "[aria-label='From IGDB'] button"));
    await click(pictures()[0]!);
    assert.deepEqual(fake.heard().map(([what]) => what), ["fanArt", "use", "use"]);
    release();
    await settle();
    assert.deepEqual([rest(), says()], [[false, false], ""]);
  });

  test("when there is none, it says so", async () => {
    const none = await open(fanArt([]));
    assert.match(none.text(), /There is no fan art for this game yet\./);
    // So many are marked there that SUL has not found one yet.
    const { labels, text } = await open(fanArt([], { more: true }));
    assert.deepEqual(labels(), ["Not this game?", "More"]);
    assert.doesNotMatch(text(), /There is no fan art/);
    const { text: here } = await open(fanArt([]), { tiles: [kept(9)] });
    assert.doesNotMatch(here(), /There is no fan art/);
  });

  test("without a key it says where to get one, and what the game had once is still there", async () => {
    const { text, names, labels } = await open({ state: "not_asked", why: "no_key" }, { tiles: [kept(9)] });
    assert.match(text(), /With a free key for SteamGridDB, pictures that fans made for this game are here, too\. See Settings, Online\./);
    assert.deepEqual([names(), labels()], [["Fan art 1"], []]);
  });

  test("a game that is left out online has only what it had once", async () => {
    const left: FanArt = { state: "not_asked", why: "left_out" };
    const { dialog } = await open(left, { online: "left_out" });
    absent(dialog.querySelector("[role=group][aria-label='Fan art']"));
    assert.match(dialog.textContent!, /only when you allow it in Settings, Online\./);
    const { names, text } = await open(left, { online: "left_out", tiles: [kept(9)] });
    assert.deepEqual([names(), text()], [["Fan art 1"], "Fan art"]);
  });

  test("when SteamGridDB cannot be asked, that is said beside its pictures, and it can be asked again", async () => {
    const gone = "www.steamgriddb.com cannot be reached. Is this PC online?";
    const { fake, alert, labels, press, names } = await open(fanArt([3, 4], { more: true }), { tiles: [kept(9)] }, (fake) => Object.assign(fake, { fails: gone, failing: "fanArt" }));
    assert.deepEqual([alert(), labels(), names()], [gone, ["Try again"], ["Fan art 1"]]);
    fake.heard();
    fake.fails = null;
    await press("Try again");
    assert.deepEqual(fake.heard(), [["fanArt", gogGame.id, false]]);
    assert.deepEqual([alert(), names()], ["", ["Fan art 1", "Square", "Upright"]]);
    // What is here stays here.
    fake.fails = gone;
    await press("More");
    assert.deepEqual([alert(), labels(), names()], [gone, ["Not this game?", "More"], ["Fan art 1", "Square", "Upright"]]);
    fake.fails = null;
    fake.fan = fanArt([5]);
    await press("More");
    assert.deepEqual([alert(), names()], ["", ["Fan art 1", "Square", "Upright", "Wide"]]);
  });
});

describe("which game on SteamGridDB it is", () => {
  const fields = (group: Element) => group.querySelectorAll("input").length;

  test("when more than one has the name, the owner says which", async () => {
    const { fake, group, names, press, text, labels } = await open({ state: "several", hits: [hit(3, { name: "Soup", out: YEAR }), hit(4, { name: "Soup" })] });
    assert.match(text(), /SteamGridDB has more than one game that this can be\. Which one is it\?/);
    assert.equal(one(group(), "ul").getAttribute("aria-label"), "Games on SteamGridDB");
    absent(group().querySelector(".hits .cover"), "SteamGridDB shows no picture beside a name");
    assert.deepEqual(labels(), ["Soup (2020)", "Soup", "Look for it"]);
    fake.heard();
    fake.fan = fanArt([3], { chosen: true, game: { id: 4, name: "Soup", out: null } });
    await press("Soup");
    assert.deepEqual(fake.heard(), [["chooseFanGame", gogGame.id, 4]]);
    assert.match(text(), /You chose “Soup” on SteamGridDB\./);
    assert.deepEqual([names(), fields(group())], [["Square"], 0]);
    const { text: single } = await open({ state: "several", hits: [hit(3)] });
    assert.match(single(), /SteamGridDB has one game that this can be\. Is it this one\?/);
  });

  test("for a game that is not found there is another name, or a picture of one's own", async () => {
    const { fake, group, press, text, names, alert } = await open({ state: "unknown" });
    assert.match(text(), /SteamGridDB does not know this game\. Try another name for it, or add a picture of your own at the top\./);
    fake.heard();
    await type(one(group(), "input"), "pot");
    await press("Look for it");
    assert.match(text(), /SteamGridDB finds nothing for “pot”\./);
    fake.hits = [hit(8, { name: "Pot" })];
    await press("Look for it");
    assert.deepEqual(fake.heard(), [["fanGames", "pot"], ["fanGames", "pot"]]);
    // What goes wrong with the choice is said there, and it can be made again.
    fake.fails = "SteamGridDB does not know this game";
    await press("Pot");
    assert.equal(alert(), fake.fails);
    fake.fails = null;
    fake.fan = fanArt([4], { chosen: true });
    await press("Pot");
    assert.deepEqual([names(), alert()], [["Upright"], ""]);
  });

  test("the wrong game can be put right, and SUL can find it by itself again", async () => {
    const { fake, group, press, names, labels } = await open(fanArt([3, 4], { more: true }));
    assert.equal(fields(group()), 0);
    await press("Not this game?");
    assert.equal(one<HTMLInputElement>(group(), "input").value, gogGame.name);
    assert.deepEqual(labels(), ["Not this game?", "Look for it", "More"], "SUL found this one by itself");
    fake.hits = [hit(8, { name: "Pot" })];
    await press("Look for it");
    fake.fan = fanArt([5], { chosen: true });
    await press("Pot");
    assert.deepEqual([names(), labels()], [["Wide"], ["Not this game?"]], "nothing of the other one is left");
    await press("Not this game?");
    assert.deepEqual(labels(), ["Not this game?", "Look for it", "Let SUL find it"]);
    await press("Not this game?");
    assert.deepEqual(labels(), ["Not this game?"], "it is the right one after all");
    await press("Not this game?");
    fake.heard();
    fake.fan = fanArt([3, 4]);
    await press("Let SUL find it");
    assert.deepEqual(fake.heard(), [["chooseFanGame", gogGame.id, null]]);
    assert.deepEqual([names(), labels()], [["Square", "Upright"], ["Not this game?"]]);
  });

  test("when SUL cannot tell by itself which one it is, the owner says it again", async () => {
    const { fake, press, labels } = await open(fanArt([5], { chosen: true }));
    await press("Not this game?");
    fake.fan = { state: "several", hits: [hit(3, { name: "Soup" }), hit(4, { name: "Stew" })] };
    await press("Let SUL find it");
    assert.deepEqual(labels(), ["Soup", "Stew", "Look for it"]);
  });

  test("more pictures of the wrong one do not come after those of the right one", async () => {
    const { fake, group, press, names } = await open(fanArt([3], { more: true }));
    await press("Not this game?");
    fake.hits = [hit(8, { name: "Pot" })];
    await press("Look for it");
    const release = fake.hold("fanArt");
    fake.fan = fanArt([3, 6]);
    await click(withText(group(), "button", "More"));
    fake.fan = fanArt([5], { chosen: true });
    await press("Pot");
    assert.deepEqual(names(), ["Wide"]);
    release();
    await settle();
    assert.deepEqual(names(), ["Wide"]);
  });

  test("a picture that the game got from the wrong one comes first among those of the right one", async () => {
    const { fake, pictures, press, names, pressed } = await open(fanArt([3, 4]));
    await click(pictures()[1]!);
    await settle();
    await press("Not this game?");
    fake.hits = [hit(8, { name: "Pot" })];
    await press("Look for it");
    fake.fan = fanArt([6, 5], { chosen: true });
    await press("Pot");
    assert.deepEqual([names(), pressed()], [["Fan art 1", "Square", "Wide"], 0]);
  });
});
