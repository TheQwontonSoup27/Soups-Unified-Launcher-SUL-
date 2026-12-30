import { test } from "node:test";
import assert from "node:assert/strict";
import {
  CatalogueController,
  categoriesOf,
  findCategory,
  isCatalogueView,
  isGameDetail,
  plainPath,
  sameCategory,
  type CatalogueView,
} from "../src/lib/catalogue";
import { aDetail, fakeCatalogue } from "./catalogue-fake";
import { gogGame, steamGame } from "./fixtures";

const GAMES = [steamGame, gogGame];
const STEAM = steamGame.id;
const GOG = gogGame.id;

async function loaded(initial: Record<string, string[]> = {}) {
  const fake = fakeCatalogue(GAMES, initial);
  const c = new CatalogueController(fake.api);
  await c.load();
  return { fake, c };
}

/** Loaded, with the details of one game open. */
async function opened(id = GOG, initial: Record<string, string[]> = {}) {
  const r = await loaded(initial);
  await r.c.open(id);
  return r;
}

// ---------------------------------------------------------------------------
// Rules the page applies
// ---------------------------------------------------------------------------

test("two categories are the same when they differ only in ASCII case, as in the core", () => {
  assert.equal(sameCategory("RPG", "rpg"), true);
  assert.equal(sameCategory("Co-op", "CO-OP"), true);
  assert.equal(sameCategory("RPG", "RPGs"), false);
  // The core compares with `eq_ignore_ascii_case`, so an accented capital is not its lower case there, and is not here.
  assert.equal(sameCategory("É", "é"), false);
});

test("a category is found under the view's own spelling, and a name nobody carries is not found", () => {
  const view: CatalogueView = { categories: [{ name: "RPG", count: 1, game_ids: [GOG] }], entries: [] };
  assert.equal(findCategory(view, "rpg")?.name, "RPG");
  assert.equal(findCategory(view, "Racing"), null);
  assert.equal(findCategory(null, "RPG"), null);
});

test("a game's categories come from the view's entries", () => {
  const view: CatalogueView = { categories: [], entries: [{ game_id: GOG, categories: ["RPG", "Co-op"] }] };
  assert.deepEqual(categoriesOf(view, GOG), ["RPG", "Co-op"]);
  assert.deepEqual(categoriesOf(view, STEAM), []);
  assert.deepEqual(categoriesOf(null, GOG), []);
});

test("a resolved Windows path is shown the way it was typed, and other paths are left alone", () => {
  assert.equal(plainPath("\\\\?\\C:\\Users\\me\\cover.png"), "C:\\Users\\me\\cover.png");
  assert.equal(plainPath("\\\\?\\UNC\\server\\share\\cover.png"), "\\\\?\\UNC\\server\\share\\cover.png");
  assert.equal(plainPath("D:\\Art\\cover.png"), "D:\\Art\\cover.png");
  assert.equal(plainPath("/home/me/cover.png"), "/home/me/cover.png");
});

test("data in the wrong shape is not accepted as a view or a detail", () => {
  const fake = fakeCatalogue(GAMES, { [GOG]: ["RPG"] });
  assert.equal(isCatalogueView(fake.view()), true);
  assert.equal(isGameDetail(fake.detail(GOG)), true);
  assert.equal(isGameDetail(aDetail(gogGame, { artwork: "a.png", adapter: { id: "gog-1", version: "1" } })), true);
  for (const bad of [null, 3, {}, { categories: [] }, { entries: [] }, { categories: [{ name: "x", count: "1", game_ids: [] }], entries: [] }, { categories: [{ name: "x", count: 1, game_ids: [3] }], entries: [] }, { categories: [], entries: [{ game_id: "x", categories: "RPG" }] }]) {
    assert.equal(isCatalogueView(bad), false, JSON.stringify(bad));
  }
  const good = aDetail(gogGame);
  for (const bad of [null, {}, { ...good, notes: undefined }, { ...good, artwork: undefined }, { ...good, categories: "RPG" }, { ...good, launch: {} }, { ...good, builds: [{}] }, { ...good, adapter: {} }, { ...good, capability_label: 3 }]) {
    assert.equal(isGameDetail(bad), false, JSON.stringify(bad));
  }
});

// ---------------------------------------------------------------------------
// The controller
// ---------------------------------------------------------------------------

test("with no backend nothing is asked, nothing is shown and nothing can be changed", async () => {
  const c = new CatalogueController(null);
  assert.equal(c.hasBackend, false);
  await c.load();
  assert.equal(c.getSnapshot().loaded, true);
  assert.equal(c.getSnapshot().view, null);
  assert.equal(c.getSnapshot().error, null);
  await c.open(GOG);
  assert.equal(c.getSnapshot().openId, null);
  assert.equal(await c.add(["RPG"]), false);
  assert.equal(await c.tag(GOG, ["RPG"], true), false);
  assert.equal(await c.setArtwork("a.png"), false);
});

test("loading gets the categories, and a failed load is shown without a view", async () => {
  const { c } = await loaded({ [GOG]: ["RPG"] });
  assert.equal(c.getSnapshot().loaded, true);
  assert.deepEqual(c.getSnapshot().view?.categories.map((x) => x.name), ["RPG"]);

  const fake = fakeCatalogue(GAMES);
  fake.failNext("view", "the build manager could not be opened: nope");
  const bad = new CatalogueController(fake.api);
  await bad.load();
  assert.equal(bad.getSnapshot().loaded, true);
  assert.equal(bad.getSnapshot().view, null);
  assert.match(bad.getSnapshot().error ?? "", /could not be opened: nope/);
  await bad.load();
  assert.equal(bad.getSnapshot().error, null, "the next load clears the error");
});

test("opening a game asks for its details, which arrive after the page says they are loading", async () => {
  const { fake, c } = await loaded();
  const release = fake.hold();
  const opening = c.open(GOG);
  assert.equal(c.getSnapshot().openId, GOG);
  assert.equal(c.getSnapshot().detail, null);
  release();
  await opening;
  assert.equal(c.getSnapshot().detail?.game_id, GOG);
  assert.equal(c.getSnapshot().detail?.display_name, "Alpha");
  assert.deepEqual(fake.calls.filter((x) => x.op === "detail").map((x) => x.args), [[GOG]]);
});

test("opening a second game replaces the first, and a late answer for the first is not shown", async () => {
  const { fake, c } = await loaded();
  const releaseFirst = fake.holdDetail(GOG);
  const first = c.open(GOG);
  await c.open(STEAM);
  assert.equal(c.getSnapshot().detail?.game_id, STEAM);
  releaseFirst();
  await first;
  assert.equal(c.getSnapshot().openId, STEAM);
  assert.equal(c.getSnapshot().detail?.game_id, STEAM, "the answer for the game that was left is dropped");
});

test("a late failure for a game that was left is not shown either", async () => {
  const { fake, c } = await loaded();
  fake.failNext("detail", "slow and broken");
  const releaseFirst = fake.holdDetail(GOG);
  const first = c.open(GOG);
  await c.open(STEAM);
  releaseFirst();
  await first;
  assert.equal(c.getSnapshot().detailError, null);
  assert.equal(c.getSnapshot().detail?.game_id, STEAM);
});

test("opening the open game again closes it, and closing forgets its details", async () => {
  const { c } = await opened();
  await c.open(GOG);
  assert.equal(c.getSnapshot().openId, null);
  assert.equal(c.getSnapshot().detail, null);
  await c.open(GOG);
  c.close();
  assert.equal(c.getSnapshot().openId, null);
  assert.equal(c.getSnapshot().detail, null);
});

test("details that cannot be read are shown as an error and refreshing tries again", async () => {
  const { fake, c } = await loaded();
  fake.failNext("detail", "the library has no game gog-1");
  await c.open(GOG);
  assert.equal(c.getSnapshot().openId, GOG);
  assert.equal(c.getSnapshot().detail, null);
  assert.match(c.getSnapshot().detailError ?? "", /the library has no game/);
  await c.refreshDetail();
  assert.equal(c.getSnapshot().detailError, null);
  assert.equal(c.getSnapshot().detail?.game_id, GOG);
});

test("refreshing picks up what changed behind the page, and is skipped while a change is being saved", async () => {
  const { fake, c } = await opened();
  assert.deepEqual(c.getSnapshot().detail?.launch, { state: "not_running" });
  fake.setDetail(GOG, { launch: { state: "running", pid: 7, build_id: "gog-1-experimental-1", since_unix: 1_700_000_000 } });
  await c.refreshDetail();
  assert.equal(c.getSnapshot().detail?.launch.state, "running");

  const before = fake.calls.filter((x) => x.op === "detail").length;
  const release = fake.hold();
  const saving = c.setArtwork("a.png");
  await c.refreshDetail();
  assert.equal(fake.calls.filter((x) => x.op === "detail").length, before, "no second read while a change is in flight");
  release();
  await saving;
});

test("adding categories sends the game's list with the new ones last, and shows the detail and the view after it", async () => {
  const { fake, c } = await opened(GOG, { [GOG]: ["RPG"] });
  assert.equal(await c.add(["Co-op"]), true);
  assert.deepEqual(fake.edits(), [{ op: "setCategories", args: [GOG, ["RPG", "Co-op"]] }]);
  const s = c.getSnapshot();
  assert.deepEqual(s.detail?.categories, ["RPG", "Co-op"]);
  assert.deepEqual(s.view?.categories.map((x) => x.name), ["Co-op", "RPG"]);
  assert.equal(s.notice, "Added “Co-op”.");
  assert.equal(s.detailError, null);
  assert.equal(await c.add(["rpg", "Zen", "Late", "Short"]), true);
  assert.deepEqual(fake.edits().at(-1), { op: "setCategories", args: [GOG, ["RPG", "Co-op", "Zen", "Late", "Short"]] }, "what it has already keeps its place and its spelling");
  assert.equal(c.getSnapshot().notice, "Added “Zen”, “Late” and “Short”.");
});

test("no name, or only ones the game already has, are turned away on the page and nothing is sent", async () => {
  const { fake, c } = await opened(GOG, { [GOG]: ["RPG", "Zen"] });
  assert.equal(await c.add([]), false);
  assert.equal(c.getSnapshot().detailError, "Type a category name first.");
  assert.equal(await c.add(["rpg", "Zen"]), false);
  assert.equal(c.getSnapshot().detailError, null);
  assert.equal(c.getSnapshot().notice, "Alpha already has “rpg” and “Zen”.");
  assert.deepEqual(fake.edits(), []);
});

test("a name the core refuses is shown in the core's words and the details stay as they were", async () => {
  const { fake, c } = await opened(GOG, { [GOG]: ["RPG"] });
  assert.equal(await c.add(["x".repeat(41)]), false);
  assert.match(c.getSnapshot().detailError ?? "", /a category must be 1 to 40 characters/);
  assert.equal(c.getSnapshot().error, null, "it is said once, and there");
  assert.deepEqual(c.getSnapshot().detail?.categories, ["RPG"]);
  assert.equal(fake.edits().length, 1, "it was sent, and refused by the core");
});

test("taking a category off sends the list without it, ignoring ASCII case, and the last one leaves an empty list", async () => {
  const { fake, c } = await opened(GOG, { [GOG]: ["RPG", "Co-op"] });
  assert.equal(await c.tag(GOG, ["rpg"], false), true);
  assert.deepEqual(fake.edits().at(-1), { op: "setCategories", args: [GOG, ["Co-op"]] });
  assert.equal(c.getSnapshot().notice, "Removed “rpg”.");
  assert.equal(await c.tag(GOG, ["Co-op"], false), true);
  assert.deepEqual(fake.edits().at(-1), { op: "setCategories", args: [GOG, []] });
  assert.deepEqual(c.getSnapshot().detail?.categories, []);
  assert.deepEqual(c.getSnapshot().view?.categories, []);
});

test("a game can get a category without its details being open, and keeps its others", async () => {
  const { fake, c } = await loaded({ [GOG]: ["RPG", "warm-up"] });
  await c.tag(GOG, ["Warm-up"], true);
  assert.deepEqual(fake.edits().at(-1), { op: "setCategories", args: [GOG, ["RPG", "Warm-up"]] }, "one spelling, once");
  await c.tag(GOG, ["Warm-up"], false);
  assert.deepEqual(fake.edits().at(-1), { op: "setCategories", args: [GOG, ["RPG"]] });
  assert.deepEqual(c.getSnapshot().view?.entries, [{ game_id: GOG, categories: ["RPG"] }]);
  assert.equal(c.getSnapshot().openId, null);
  assert.equal(c.getSnapshot().notice, null, "there are no details to say it in");
});

test("open details show at once what their game got, and nothing of another game", async () => {
  const { c } = await opened();
  await c.tag(GOG, ["Warm-up"], true);
  assert.deepEqual(c.getSnapshot().detail?.categories, ["Warm-up"]);
  await c.tag(STEAM, ["Zen"], true);
  assert.equal(c.getSnapshot().detail?.game_id, GOG);
  assert.equal(c.getSnapshot().notice, "Added “Warm-up”.");
});

test("quick changes wait for each other, so none is lost, also those from the card and from the details", async () => {
  const { fake, c } = await opened();
  const release = fake.hold();
  const all = [c.tag(GOG, ["A"], true), c.add(["B"]), c.tag(STEAM, ["A"], true), c.tag(GOG, ["C"], true), c.tag(GOG, ["A"], false)];
  release();
  await Promise.all(all);
  assert.deepEqual(fake.view().entries.find((e) => e.game_id === GOG)?.categories, ["B", "C"]);
  assert.deepEqual(c.getSnapshot().view, fake.view());
});

test("a change that is refused is said, and the next one still works", async () => {
  const { fake, c } = await loaded();
  fake.failNext("setCategories", "could not save");
  assert.equal(await c.tag(GOG, ["A"], true), false);
  assert.equal(c.getSnapshot().error, "could not save");
  assert.equal(await c.tag(GOG, ["B"], true), true);
  assert.equal(c.getSnapshot().error, null);
  assert.deepEqual(fake.view().entries, [{ game_id: GOG, categories: ["B"] }]);
});

test("while it is not known what a game has, nothing is sent, because that would take the others off", async () => {
  const fake = fakeCatalogue(GAMES, { [GOG]: ["RPG"] });
  fake.failNext("view", "the disk is busy");
  const c = new CatalogueController(fake.api);
  await c.load();
  assert.equal(await c.tag(GOG, ["A"], true), false);
  assert.deepEqual(fake.edits(), []);
  // Its details say what it has.
  await c.open(GOG);
  assert.equal(await c.tag(GOG, ["A"], true), true);
  assert.deepEqual(fake.view().entries, [{ game_id: GOG, categories: ["RPG", "A"] }]);
});

test("without an open game there is nothing to add to", async () => {
  const { fake, c } = await loaded({ [GOG]: ["RPG"] });
  assert.equal(await c.add(["Co-op"]), false);
  assert.equal(await c.setArtwork("C:\\a.png"), false);
  assert.equal(await c.clearArtwork(), false);
  assert.deepEqual(fake.edits(), []);
});

test("an artwork path is trimmed and sent, and the reference shown comes back from the core", async () => {
  const { fake, c } = await opened();
  assert.equal(await c.setArtwork("  C:\\Art\\cover.png "), true);
  assert.deepEqual(fake.edits(), [{ op: "setArtwork", args: [GOG, "C:\\Art\\cover.png"] }]);
  assert.equal(c.getSnapshot().detail?.artwork, "\\\\?\\C:\\Art\\cover.png");
  assert.equal(c.getSnapshot().notice, "Artwork reference saved. The image is not copied.");
});

test("a blank artwork path is turned away on the page and clearing sends null", async () => {
  const { fake, c } = await opened();
  assert.equal(await c.setArtwork("   "), false);
  assert.equal(c.getSnapshot().detailError, "Type the path of an image file first.");
  assert.deepEqual(fake.edits(), []);
  await c.setArtwork("a.png");
  assert.equal(await c.clearArtwork(), true);
  assert.deepEqual(fake.edits().at(-1), { op: "setArtwork", args: [GOG, null] });
  assert.equal(c.getSnapshot().detail?.artwork, null);
  assert.equal(c.getSnapshot().notice, "Artwork reference cleared.");
});

test("a file the core will not use as artwork is shown in the core's words and the reference stays", async () => {
  const { c } = await opened();
  await c.setArtwork("good.png");
  assert.equal(await c.setArtwork("notes.txt"), false);
  assert.match(c.getSnapshot().detailError ?? "", /artwork must be a \.png, \.jpg, \.jpeg or \.webp file: notes\.txt/);
  assert.equal(c.getSnapshot().detail?.artwork, "good.png");
});

test("only one picture is set at a time", async () => {
  const { fake, c } = await opened(GOG, { [GOG]: ["RPG"] });
  const release = fake.hold();
  const first = c.setArtwork("a.png");
  assert.equal(c.getSnapshot().busy, "artwork");
  assert.equal(await c.setArtwork("b.png"), false);
  assert.equal(await c.clearArtwork(), false);
  assert.equal(fake.edits().length, 1);
  release();
  assert.equal(await first, true);
  assert.equal(c.getSnapshot().busy, null);
});

test("an error is cleared by the next change, and a notice by the next thing done", async () => {
  const { fake, c } = await opened();
  fake.failNext("setCategories", "could not save");
  assert.equal(await c.add(["RPG"]), false);
  assert.equal(c.getSnapshot().detailError, "could not save");
  assert.equal(await c.add(["RPG"]), true);
  assert.equal(c.getSnapshot().detailError, null);
  assert.equal(c.getSnapshot().notice, "Added “RPG”.");
  await c.refreshDetail();
  assert.equal(c.getSnapshot().notice, null);
});

test("a change that finishes after the details were closed updates the lists but does not bring the details back", async () => {
  const { fake, c } = await opened();
  const release = fake.hold();
  const saving = c.add(["RPG"]);
  c.close();
  release();
  assert.equal(await saving, true);
  assert.equal(c.getSnapshot().openId, null);
  assert.equal(c.getSnapshot().detail, null);
  assert.deepEqual(c.getSnapshot().view?.categories.map((x) => x.name), ["RPG"], "the chips still learn what was saved");
});

test("listeners hear about every change and stop hearing when they unsubscribe", async () => {
  const { c } = await loaded();
  let heard = 0;
  const off = c.subscribe(() => heard++);
  c.close();
  assert.equal(heard, 1);
  off();
  c.close();
  assert.equal(heard, 1);
});
