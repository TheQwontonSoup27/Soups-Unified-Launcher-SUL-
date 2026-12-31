import { absent, act, click, key, mount, one, resetBrowser, settle, withText, type Mounted } from "./dom";
import assert from "node:assert/strict";
import { afterEach, beforeEach, describe, test } from "node:test";
import { ChoosePicture } from "../src/components/ChoosePicture";
import type { FanArt, PicturesView, Tile } from "../src/lib/pictures";
import GameLibrary from "../src/views/GameLibrary";
import { fakeCatalogue } from "./catalogue-fake";
import { FakeWatcher, fakeCovers, fakePictures, watcherOf } from "./covers-fake";
import { aLibrary, gogGame, steamGame } from "./fixtures";
import { fakePicturesApi, fanArt } from "./pictures-fake";

const pages: Mounted[] = [];
beforeEach(() => {
  resetBrowser();
  fakePictures();
});
afterEach(() => pages.splice(0).forEach((page) => page.unmount()));

const upright: Tile = { which: { from: "steam", file: "library_600x900.jpg" }, shows: "upright" };
const wide: Tile = { which: { from: "steam", file: "header.jpg" }, shows: "wide" };
const official: Tile = { which: { from: "igdb", id: "co7" }, shows: "cover" };
const art: Tile = { which: { from: "igdb", id: "ar7" }, shows: "artwork" };
const mine: Tile = { which: { from: "own", file: "from a friend.png" }, shows: null };
const EVERY: Partial<PicturesView> = { automatic: "steam", tiles: [mine, upright, wide, official, art] };

/** The window in which the owner picks a picture for a game, and how often the game got another one. */
async function choosing(start: Partial<PicturesView> = EVERY, fan: FanArt = { state: "not_asked", why: "no_key" }) {
  const fake = Object.assign(fakePicturesApi(start), { fan });
  const seen = { changed: 0, closed: 0 };
  const page = await mount(<ChoosePicture api={fake.api} game={gogGame} onNew={() => seen.changed++} onClose={() => seen.closed++} />);
  pages.push(page);
  await settle();
  return { fake, seen, dialog: one(page.host, "[role=dialog]"), page };
}

const group = (dialog: Element, name: string) => one(dialog, `[role=group][aria-label='${name}']`);
const tiles = (dialog: Element, name: string) => [...group(dialog, name).querySelectorAll("button")];
const nameOf = (tile: Element) => tile.getAttribute("aria-label") ?? one(tile, "small").textContent;
const pressed = (dialog: Element) => [...dialog.querySelectorAll("[aria-pressed=true]")].map((tile) => `${tile.closest("[role=group]")!.getAttribute("aria-label")}: ${nameOf(tile)}`);
const alertOf = (dialog: Element) => dialog.querySelector("[role=alert]")?.textContent ?? "";
const comesBack = () => act(async () => void window.dispatchEvent(new window.Event("focus")));

/** The owner picks a file in the window that Windows opens. */
async function pick(dialog: Element, file: File): Promise<HTMLInputElement> {
  const input = one<HTMLInputElement>(dialog, "input[type=file]");
  let value = `C:\\fakepath\\${file.name}`;
  Object.defineProperties(input, {
    files: { configurable: true, value: [file] },
    value: { configurable: true, get: () => value, set: (now: string) => void (value = now) },
  });
  await act(async () => void input.dispatchEvent(new window.Event("change", { bubbles: true })));
  await settle();
  return input;
}

/** The owner presses Ctrl+V. */
async function paste(files: File[], into: Element = document.body): Promise<void> {
  const event = Object.assign(new window.Event("paste", { bubbles: true, cancelable: true }), { clipboardData: { files } });
  await act(async () => void into.dispatchEvent(event));
  await settle();
}

describe("the pictures that a game can have", () => {
  test("they stand in groups that say where they come from, and the one that the game has is pressed", async () => {
    const { dialog, fake } = await choosing();
    assert.equal(dialog.getAttribute("aria-label"), `Picture of ${gogGame.name}`);
    assert.equal(dialog.className, "dialog wide");
    const groups = [...dialog.querySelectorAll("[role=group]")].map((g) => [g.getAttribute("aria-label"), [...g.querySelectorAll("button")].map(nameOf)]);
    assert.deepEqual(groups, [
      ["Automatic", ["From Steam"]],
      ["Yours", ["Your picture 1"]],
      ["From Steam", ["Upright", "Wide"]],
      ["From IGDB", ["Cover", "Artwork"]],
      ["Fan art", []],
    ]);
    assert.deepEqual(pressed(dialog), ["Automatic: From Steam"]);
    assert.deepEqual(fake.heard(), [
      ["of", gogGame.id],
      ["fanArt", gogGame.id, false],
    ]);

    const { dialog: other } = await choosing({ ...EVERY, automatic: "igdb", chosen: { from: "steam", file: "header.jpg" } });
    assert.deepEqual(pressed(other), ["From Steam: Wide"]);
    assert.equal(nameOf(tiles(other, "Automatic")[0]!), "From IGDB");
  });

  test("a group without a picture is not there, and a game without any shows its letter", async () => {
    const { dialog } = await choosing({ tiles: [official], automatic: null });
    assert.deepEqual([...dialog.querySelectorAll("[role=group]")].map((g) => g.getAttribute("aria-label")), ["Automatic", "From IGDB", "Fan art"]);
    assert.equal(nameOf(tiles(dialog, "Automatic")[0]!), "None");
    const cover = one(group(dialog, "Automatic"), ".cover");
    assert.equal(cover.textContent, gogGame.name[0]);
    assert.equal(watcherOf(cover), undefined, "there is nothing to fetch");
  });

  test("the owner's own pictures have the name of their file at hand", async () => {
    const { dialog } = await choosing();
    assert.equal(tiles(dialog, "Yours")[0]!.title, "from a friend.png");
    const { dialog: old } = await choosing({ chosen: { from: "elsewhere" }, tiles: [{ which: { from: "elsewhere" }, shows: null }, mine] });
    assert.deepEqual(tiles(old, "Yours").map((b) => [nameOf(b), b.title]), [["Your picture 1", ""], ["Your picture 2", "from a friend.png"]]);
    assert.deepEqual(pressed(old), ["Yours: Your picture 1"]);
  });

  test("a picture is fetched when it comes near the part of the window that can be seen", async () => {
    const { dialog, fake } = await choosing();
    fake.heard();
    const cover = (name: string, at = 0) => tiles(dialog, name)[at]!.querySelector(".cover")!;
    assert.ok(watcherOf(cover("From IGDB")).options.root === dialog.querySelector("h3 + div"), "what scrolls is the inside of the dialog");
    await watcherOf(cover("From IGDB", 1)).see(true);
    await watcherOf(cover("Automatic")).see(true);
    assert.deepEqual(fake.heard(), [["small", gogGame.id, art.which], ["small", gogGame.id, null]]);
    assert.equal(one(cover("From IGDB", 1), "img").getAttribute("src"), "blob:2");
    assert.equal(one(cover("Automatic"), "img").getAttribute("src"), "blob:1");
    // The same pictures again are not fetched again.
    await comesBack();
    await settle();
    assert.deepEqual(fake.heard(), [["of", gogGame.id]]);
  });

  test("when the window closes its pictures are given back, and what still waits is not fetched", async () => {
    const [made, back]: [string[], string[]] = [[], []];
    URL.createObjectURL = () => `blob:${made.push("one")}`;
    URL.revokeObjectURL = (url) => void back.push(url);
    const many = Array.from({ length: 6 }, (_, n): Tile => ({ which: { from: "igdb", id: `sc${n}` }, shows: "screenshot" }));
    const { fake } = await choosing({ automatic: "steam", tiles: many });
    await watcherOf(document.querySelector(".cover")!).see(true);
    fake.heard();
    const release = fake.hold();
    for (const watcher of FakeWatcher.all.filter((w) => w.watched)) await watcher.see(true);
    assert.equal(fake.heard().length, 4, "so many at once");
    pages.pop()!.unmount();
    release();
    await settle();
    assert.deepEqual(fake.heard(), []);
    assert.deepEqual([made.length, back], [1, ["blob:1"]], "and one that comes too late is not even made");
    await comesBack();
    assert.deepEqual(fake.heard(), [], "a closed window does not ask what is in the folder");
  });
});

describe("another picture for a game", () => {
  test("one press gives it to the game, and meanwhile nothing else can be pressed", async () => {
    const { dialog, fake, seen } = await choosing();
    fake.heard();
    const release = fake.hold();
    await click(tiles(dialog, "From IGDB")[1]!);
    assert.equal(one(dialog, "div.row > [role=status]").textContent, "One moment…");
    assert.ok([...dialog.querySelectorAll<HTMLButtonElement>("[role=group] button")].every((b) => b.disabled));
    assert.equal(withText<HTMLButtonElement>(dialog, "button", "Add a picture…").disabled, true);
    assert.equal(seen.changed, 0, "not before the game has it");
    release();
    await settle();
    assert.deepEqual(fake.heard(), [["use", gogGame.id, art.which]]);
    assert.deepEqual(pressed(dialog), ["From IGDB: Artwork"]);
    assert.equal(one(dialog, "div.row > [role=status]").textContent, "");
    assert.equal(tiles(dialog, "Yours")[0]!.disabled, false);
    assert.equal(seen.changed, 1);

    await click(tiles(dialog, "Automatic")[0]!);
    assert.deepEqual(fake.heard(), [["use", gogGame.id, null]]);
    assert.deepEqual(pressed(dialog), ["Automatic: From Steam"]);
    assert.deepEqual(seen, { changed: 2, closed: 0 });
  });

  test("what goes wrong is said, and the game keeps its picture", async () => {
    const { dialog, fake, seen } = await choosing();
    fake.fails = "IGDB cannot be reached";
    await click(tiles(dialog, "From IGDB")[0]!);
    assert.equal(alertOf(dialog), "IGDB cannot be reached");
    assert.deepEqual(pressed(dialog), ["Automatic: From Steam"]);
    assert.equal(seen.changed, 0);
    fake.fails = null;
    await click(tiles(dialog, "From IGDB")[0]!);
    assert.equal(alertOf(dialog), "");
    assert.equal(seen.changed, 1);
  });

  test("the owner adds a picture of their own", async () => {
    const { dialog, fake, seen } = await choosing();
    fake.heard();
    const input = one<HTMLInputElement>(dialog, "input[type=file]");
    assert.equal(input.accept, "image/png,image/jpeg,image/webp");
    let opened = 0;
    input.click = () => void opened++;
    await click(withText(dialog, "button", "Add a picture…"));
    assert.equal(opened, 1);
    await pick(dialog, new File(["12345"], "mine.png", { type: "image/png" }));
    assert.deepEqual(fake.heard(), [["add", gogGame.id, 5]]);
    assert.deepEqual(pressed(dialog), ["Yours: Your picture 1"]);
    assert.equal(tiles(dialog, "Yours").length, 2);
    assert.equal(seen.changed, 1);
    assert.equal(input.value, "", "the same file can be picked again");
  });

  test("a file that is too large is not even sent", async () => {
    const { dialog, fake, seen } = await choosing();
    fake.heard();
    const limit = 20 * 1024 * 1024;
    const large = (size: number) => Object.defineProperty(new File(["12345"], "large.png"), "size", { value: size });
    await pick(dialog, large(limit + 1));
    assert.equal(alertOf(dialog), "This picture is larger than 20 MB. SUL shows none that large.");
    assert.deepEqual([fake.heard(), seen.changed], [[], 0]);
    await pick(dialog, large(limit));
    assert.equal(alertOf(dialog), "");
    assert.equal(fake.heard().length, 1);
  });

  test("a picture that was copied somewhere comes with Ctrl+V", async () => {
    const { dialog, fake } = await choosing();
    fake.heard();
    await paste([new File(["words"], "a.txt", { type: "text/plain" }), new File(["1234"], "image.png", { type: "image/png" })]);
    assert.deepEqual(fake.heard(), [["add", gogGame.id, 4]]);
    await paste([]);
    assert.equal(alertOf(dialog), "What you copied is not a picture.");
    assert.deepEqual(fake.heard(), []);
    // One at a time.
    const release = fake.hold();
    await paste([new File(["1"], "image.png", { type: "image/png" })]);
    await paste([new File(["22"], "image.png", { type: "image/png" })]);
    release();
    await settle();
    assert.deepEqual(fake.heard(), [["add", gogGame.id, 1]]);
    pages.pop()!.unmount();
    await paste([new File(["1234"], "image.png", { type: "image/png" })]);
    assert.deepEqual(fake.heard(), []);
  });

  test("words that are pasted into a field are no picture, and that is no mistake", async () => {
    const { dialog, fake } = await choosing(EVERY, { state: "unknown" });
    fake.heard();
    const field = one(dialog, "input[type=text]");
    await paste([], field);
    assert.equal(alertOf(dialog), "");
    await paste([new File(["1234"], "image.png", { type: "image/png" })], field);
    assert.deepEqual(fake.heard(), [["add", gogGame.id, 4]]);
  });

  test("the owner opens the folder, puts a picture there and finds it when they come back", async () => {
    const { dialog, fake, seen } = await choosing({ automatic: "steam", tiles: [upright] });
    fake.heard();
    await click(withText(dialog, "button", "Open the folder"));
    assert.deepEqual(fake.heard(), [["openFolder", gogGame.id]]);
    assert.doesNotMatch(dialog.textContent!, /in the folder (is|are) no/);
    fake.now = { ...fake.now, tiles: [mine, upright], others: 1 };
    await comesBack();
    await settle();
    assert.equal(tiles(dialog, "Yours").length, 1);
    assert.match(dialog.textContent!, /1 file in the folder is no picture that SUL can show\./);
    assert.equal(seen.changed, 0);
    fake.now = { ...fake.now, others: 2 };
    await comesBack();
    await settle();
    assert.match(dialog.textContent!, /2 files in the folder are no pictures that SUL can show\./);
    fake.fails = "Windows does not show it";
    await click(withText(dialog, "button", "Open the folder"));
    assert.equal(alertOf(dialog), "Windows does not show it");
  });

  test("an answer from before the change does not undo it on the page", async () => {
    const { dialog, fake } = await choosing();
    fake.heard();
    const release = fake.hold("of");
    await comesBack();
    await click(tiles(dialog, "Yours")[0]!);
    assert.deepEqual(fake.heard(), [["of", gogGame.id], ["use", gogGame.id, mine.which]]);
    assert.deepEqual(pressed(dialog), ["Yours: Your picture 1"]);
    // Only now comes the answer to the first question, and it does not know of the change.
    release();
    await settle();
    assert.deepEqual(pressed(dialog), ["Yours: Your picture 1"]);
  });

  test("while the game gets a picture the list is not asked for", async () => {
    const { dialog, fake } = await choosing();
    const release = fake.hold();
    await click(tiles(dialog, "Yours")[0]!);
    fake.heard();
    await comesBack();
    assert.deepEqual(fake.heard(), []);
    release();
    await settle();
    assert.deepEqual(pressed(dialog), ["Yours: Your picture 1"]);
  });

  test("the window says when it cannot be told the pictures", async () => {
    const fake = fakePicturesApi();
    fake.fails = "the build manager could not be opened";
    const page = await mount(<ChoosePicture api={fake.api} game={gogGame} onNew={() => {}} onClose={() => {}} />);
    pages.push(page);
    await settle();
    assert.equal(alertOf(page.host), "the build manager could not be opened");
    assert.equal(page.host.querySelectorAll("[role=group]").length, 0);
  });

  test("it says why nothing comes from IGDB", async () => {
    for (const [online, words] of [
      ["no_key", /With a free key for IGDB, the official pictures of this game are here, too\. See Settings, Online\./],
      ["left_out", /SUL looks games marked NSFW up online only when you allow it in Settings, Online\./],
      ["unclear", /SUL cannot tell which game on IGDB this is\. Choose it in the details of the game, and its official pictures are here\./],
      ["nothing", /SUL knows of no pictures of this game on IGDB\./],
    ] as const) {
      const { dialog } = await choosing({ online });
      assert.match(dialog.textContent!, words);
    }
    const { dialog } = await choosing({ online: "here", tiles: [official] }, fanArt([3]));
    assert.doesNotMatch(dialog.textContent!, /Settings|cannot tell|knows of no/);
  });

  test("Done and Escape close it", async () => {
    const { dialog, seen } = await choosing();
    await click(withText(dialog, "button", "Done"));
    await key("Escape");
    assert.equal(seen.closed, 2);
  });
});

describe("in the details of a game", () => {
  const GAMES = [steamGame, gogGame];
  async function library(fake: ReturnType<typeof fakePicturesApi> | null) {
    const { covers, asked, sizes } = fakeCovers({ [gogGame.id]: 7 });
    const page = await mount(
      <GameLibrary api={aLibrary(GAMES)} managerApi={null} playApi={null} catalogueApi={fakeCatalogue(GAMES).api} warmApi={null} picturesApi={fake?.api ?? null} covers={covers} />,
    );
    pages.push(page);
    await settle();
    const card = withText(one(page.host, "[aria-label='Your games']"), "article h3", gogGame.name).closest("article") as HTMLElement;
    await watcherOf(one(card, ".cover")).see(true);
    await click(withText(card, "button", "Details"));
    return { host: page.host, card, asked, sizes };
  }

  test("a button at the top opens the pictures, and the card shows the new one", async () => {
    const fake = fakePicturesApi(EVERY);
    const { host, card, asked, sizes } = await library(fake);
    assert.equal(one(card, ".cover img").getAttribute("src"), "blob:7");
    await click(withText(one(card, ".game-detail > :first-child"), "button", "Change the picture"));
    const dialog = one(host, "[role=dialog]");
    absent(card.querySelector("[role=dialog]"), "it belongs to the page, not to the card");
    sizes[gogGame.id] = 8;
    await click(tiles(dialog, "From IGDB")[0]!);
    await settle();
    assert.equal(one(card, ".cover img").getAttribute("src"), "blob:8");
    assert.deepEqual(asked, [gogGame.id, gogGame.id]);
    await click(withText(dialog, "button", "Done"));
    absent(host.querySelector("[role=dialog]"));
    assert.deepEqual(asked, [gogGame.id, gogGame.id]);
  });

  test("without the desktop app there is no such button", async () => {
    const { card } = await library(null);
    assert.doesNotMatch(card.textContent!, /Change the picture/);
  });
});
