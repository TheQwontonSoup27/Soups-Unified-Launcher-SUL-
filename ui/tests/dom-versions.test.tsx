// The version history of a game, clicked through.
import { absent, click, installTauri, key, mount, one, resetBrowser, settle, withText, type Mounted } from "./dom";
import assert from "node:assert/strict";
import { afterEach, beforeEach, describe, test } from "node:test";
import { VersionHistory } from "../src/components/VersionHistory";
import { HoursController, writeDate, type GameHours } from "../src/lib/hours";
import type { GameView } from "../src/lib/library";
import { tauriVersionsApi, type GameNews, type Version } from "../src/lib/versions";
import GameLibrary from "../src/views/GameLibrary";
import { fakeCatalogue } from "./catalogue-fake";
import { aLibrary, gogGame, steamGame } from "./fixtures";
import { at, fakeHours, hoursView, played } from "./hours-fake";
import { fakeVersions, line, post, written } from "./versions-fake";

const pages: Mounted[] = [];
beforeEach(() => resetBrowser());
afterEach(() => pages.splice(0).forEach((page) => page.unmount()));

interface Given {
  game?: GameView;
  seen?: Version[];
  hours?: GameHours;
  before?: (fake: ReturnType<typeof fakeVersions>) => void;
}

/** The window with the version history of a game, about which Steam says this. */
async function history(pieces: GameNews[], { game = steamGame, seen = [], hours, before = () => {} }: Given = {}) {
  const fake = fakeVersions(pieces, seen);
  before(fake);
  const page = await mount(<VersionHistory api={fake.api} game={game} hours={hours} onClose={() => fake.closed++} />);
  pages.push(page);
  await settle();
  const dialog = one(page.host, "[role=dialog]");
  const rows = () => [...dialog.querySelectorAll<HTMLElement>(".timeline > li")];
  return {
    fake,
    dialog,
    rows,
    /** What each row says while it is closed: the day, the title, and whether it is new. */
    list: () => rows().map((row) => [...(row.querySelector("summary") ?? row).children].map((part) => part.textContent)),
    /** The row with this title, and what it says when it is open. */
    row: (title: string) => rows().find((row) => row.textContent!.includes(title))!,
    text: () => dialog.textContent!,
    says: () => one(dialog, "span[role=status]").textContent,
    alert: () => dialog.querySelector("[role=alert]")?.textContent ?? "",
    press: (label: string) => click(withText(dialog, "button", label)),
    labels: () => [...dialog.querySelectorAll("button")].map((b) => b.textContent),
  };
}

const day = (n: number) => writeDate(`2026-03-${String(n).padStart(2, "0")}`);
const patch = (n: number, about = {}) => post(at(2026, 3, n), `Patch ${n}`, about);
const opened = (row: HTMLElement) => one<HTMLDetailsElement>(row, ":scope > details").open;

describe("the version history of a game from Steam", () => {
  test("the updates stand there with their day, the newest first and open; a press opens another", async () => {
    const { dialog, fake, rows, list, row, text } = await history([written([patch(14), patch(3)])]);
    assert.equal(dialog.getAttribute("aria-label"), `Version history of ${steamGame.name}`);
    assert.equal(dialog.className, "dialog wide");
    assert.match(text(), /Experimental/);
    assert.doesNotMatch(text(), /None of/);
    assert.deepEqual(list(), [
      [day(14), "Patch 14"],
      [day(3), "Patch 3"],
    ]);
    assert.deepEqual(rows().map(opened), [true, false]);
    assert.match(row("Patch 14").textContent!, /About Patch 14/);
    assert.doesNotMatch(row("Patch 3").textContent!, /About Patch 3/, "only what is open is drawn");
    await click(one(row("Patch 3"), "summary"));
    assert.deepEqual(rows().map(opened), [true, true]);
    assert.match(row("Patch 3").textContent!, /About Patch 3/);
    await click(one(row("Patch 14"), "summary"));
    assert.deepEqual(rows().map(opened), [false, true]);
    assert.doesNotMatch(row("Patch 14").textContent!, /About Patch 14/);
    assert.deepEqual(fake.heard(), [
      ["seen", steamGame.id],
      ["news", steamGame.id, null],
    ]);
  });

  test("what came after it was played is counted and marked", async () => {
    const hours = played(steamGame.id, 600, { last_day: "2026-03-05" });
    const { list, text } = await history([written([patch(14), patch(6), patch(5), patch(3)])], { hours });
    assert.ok(text().includes(`You last played on ${day(5)}. Since then its makers wrote about 2 updates.`), text());
    assert.deepEqual(
      list().map(([, title, mark]) => [title, mark]),
      [
        ["Patch 14", "New"],
        ["Patch 6", "New"],
        ["Patch 5", undefined],
        ["Patch 3", undefined],
      ],
    );
    const never = await history([written([patch(14)])]);
    assert.doesNotMatch(never.text(), /You last played/);
    assert.deepEqual(never.list(), [[day(14), "Patch 14"]]);
  });

  test("the updates of this PC stand between them", async () => {
    const seen = [
      { name: "17012345", since: at(2026, 3, 4) },
      { name: "17099999", since: at(2026, 3, 15) },
    ];
    const { list, text } = await history([written([patch(14), patch(3)])], { seen });
    assert.deepEqual(list(), [
      [day(15), "Updated on this PC"],
      [day(14), "Patch 14"],
      [day(4), "Installed or updated on this PC"],
      [day(3), "Patch 3"],
    ]);
    assert.doesNotMatch(text(), /17012345|17099999/, "these numbers mean nothing to people");
    assert.match(text(), /only the last one is known/);
    const none = await history([written([patch(14)])]);
    assert.doesNotMatch(none.text(), /only the last one is known/);
  });

  test("other news are one press away", async () => {
    const sale = patch(9, { title: "Spring sale", update: false });
    const { dialog, list, press } = await history([written([patch(14), sale])]);
    const pressed = () => one(dialog, "[role=group][aria-label='What to show'] [aria-pressed=true]").textContent;
    assert.deepEqual([pressed(), list().map(([, title]) => title)], ["Updates", ["Patch 14"]]);
    await press("All news");
    assert.deepEqual([pressed(), list().map(([, title]) => title)], ["All news", ["Patch 14", "Spring sale"]]);
    await press("Updates");
    assert.deepEqual([pressed(), list().map(([, title]) => title)], ["Updates", ["Patch 14"]]);
  });

  test("only an update is marked as new, not every other news", async () => {
    const hours = played(steamGame.id, 600, { last_day: "2026-03-05" });
    const { list, press, text } = await history([written([patch(14, { update: false }), patch(9)])], { hours });
    await press("All news");
    assert.deepEqual(list(), [
      [day(14), "Patch 14"],
      [day(9), "Patch 9", "New"],
    ]);
    assert.match(text(), /wrote about 1 update\./);
    const first = await history([written([patch(14, { update: false }), patch(9)], { older: 7 })], { hours });
    assert.match(first.text(), /wrote about at least 1 update\./, "there can be older ones that came after that day, too");
  });

  test("older ones come with a press, until there are none", async () => {
    const [before, longBefore] = [at(2026, 3, 9), at(2026, 3, 2, 20)];
    const pieces = [written([patch(14)], { older: before }), written([patch(3)], { older: longBefore }), written([patch(1)])];
    const seen = [{ name: "1", since: at(2026, 3, 2) }];
    const { fake, list, press, labels } = await history(pieces, { seen });
    const titles = () => list().map(([, title]) => title);
    assert.deepEqual(titles(), ["Patch 14"], "what is older than that waits for the older posts");
    fake.heard();
    await press("Show older");
    assert.deepEqual(titles(), ["Patch 14", "Patch 3"]);
    await press("Show older");
    assert.deepEqual(titles(), ["Patch 14", "Patch 3", "Installed or updated on this PC", "Patch 1"]);
    assert.ok(!labels().includes("Show older"));
    assert.deepEqual(fake.heard(), [
      ["news", steamGame.id, before],
      ["news", steamGame.id, longBefore],
    ]);
  });

  test("when none of them is about an update, that is said", async () => {
    const other = patch(14, { update: false });
    const some = await history([written([other], { older: 7 })]);
    assert.match(some.text(), /None of the newest posts is about an update\. “Show older” goes further back\./);
    await some.press("All news");
    assert.doesNotMatch(some.text(), /None of/);
    const all = await history([written([other])]);
    assert.match(all.text(), /None of the posts about this game seems to be about an update\. All of them are under “All news”\./);
    const nothing = await history([written([])]);
    assert.match(nothing.text(), /Its makers have written nothing about it on Steam\./);
    absent(nothing.dialog.querySelector("[aria-label='What to show']"));
    assert.deepEqual(nothing.labels(), ["Show in Steam", "Done"]);
  });

  test("Steam can show it, too, and what comes of that is said", async () => {
    const { fake, press, dialog, alert } = await history([written([patch(14)])]);
    fake.heard();
    await press("Show in Steam");
    assert.deepEqual(fake.heard(), [["show", steamGame.steam_app_id]]);
    assert.ok([...dialog.querySelectorAll("[role=status]")].some((said) => said.textContent === "Asked Steam to show what is new."));
    fake.fails = "Steam is not there";
    await press("Show in Steam");
    assert.equal(alert(), "Steam is not there");
  });

  test("Done and Escape close it", async () => {
    const { fake, press } = await history([written([])]);
    await press("Done");
    await key("Escape");
    assert.equal(fake.closed, 2);
  });
});

describe("the words of an update", () => {
  /** The open update with these lines. */
  const words = async (...lines: ReturnType<typeof line>[]) => one((await history([written([patch(14, { lines })])])).dialog, ".post");
  const parts = (host: Element) => [...host.children].map((part) => [part.localName, part.textContent]);

  test("headings, paragraphs and lists look like that", async () => {
    const point = (text: string, depth = 0) => line(text, { kind: "point", depth });
    const text = await words(line("Fixes", { kind: "heading" }), line("Many."), point("The soup"), point("Too hot", 1), line("Bye."), point("One more"));
    assert.deepEqual(parts(text), [
      ["h4", "Fixes"],
      ["p", "Many."],
      ["ul", "The soupToo hot"],
      ["p", "Bye."],
      ["ul", "One more"],
    ]);
    assert.deepEqual([...text.querySelectorAll("li")].map((li) => parseInt(li.style.marginInlineStart)), [0, 18, 0]);
  });

  test("what gives something of the game away is read only after a press", async () => {
    const hidden = { spoiler: true };
    const text = await words(line("Fixed the end."), line("The soup", hidden), line("was poisoned.", hidden), line("Bye."));
    assert.deepEqual(
      parts(text).map(([name]) => name),
      ["p", "details", "p"],
    );
    const secret = one<HTMLDetailsElement>(text, "details");
    assert.equal(secret.open, false);
    assert.equal(one(secret, "summary").textContent, "This gives something of the game away. Press to read it.");
    assert.deepEqual([...secret.querySelectorAll("p")].map((p) => p.textContent), ["The soup", "was poisoned."]);
    // To open and close it does nothing to the post around it.
    for (const open of [true, false]) {
      await click(one(secret, "summary"));
      assert.deepEqual([secret.open, text.closest("details")!.open, text.isConnected], [open, true, true]);
    }
  });

  test("one with only pictures says so", async () => {
    assert.equal((await words()).textContent, "This one has no words, only pictures or a film.");
  });
});

describe("the version history of a game from elsewhere", () => {
  const seen = [
    { name: "1.0", since: at(2026, 3, 2) },
    { name: "1.2", since: at(2026, 3, 9) },
  ];

  test("it says which game on Steam it was taken for, and which version is here", async () => {
    const { text, list, labels } = await history([written([patch(14), patch(3)], { found: "Alpha Deluxe" })], { game: gogGame, seen });
    assert.match(text(), /Version 1\.2 is on this PC\./);
    assert.match(text(), /This is what is written about “Alpha Deluxe” on Steam\. Your edition can get an update on another day\./);
    assert.deepEqual(
      list().map(([, title]) => title),
      ["Patch 14", "Version 1.2 on this PC", "Patch 3", "Version 1.0 on this PC, as SUL saw it first"],
    );
    assert.match(text(), /as its installer, its launcher or its folder calls it/);
    assert.deepEqual(labels(), ["Updates", "All news", "Done"], "Steam does not have this game");
  });

  test("without notes there are still the versions, and why there are none", async () => {
    for (const [why, words] of [
      ["no_key", /With a free key for IGDB, SUL can find out whether this game is on Steam, too\. See Settings, Online\./],
      ["left_out", /SUL looks games marked NSFW up online only when you allow it in Settings, Online\./],
      ["not_yet", /SUL has not looked this game up online yet.*under “About this game”/],
      ["not_found", /SUL cannot tell which game on IGDB this is.*under “About this game”/],
      ["not_on_steam", /IGDB knows no page of this game on Steam/],
    ] as const) {
      const { text, list, labels, dialog } = await history([{ state: "nowhere", why }], { game: gogGame, seen });
      assert.match(text(), words);
      assert.deepEqual(list(), [
        [day(9), "Version 1.2 on this PC"],
        [day(2), "Version 1.0 on this PC, as SUL saw it first"],
      ]);
      absent(dialog.querySelector("[aria-label='What to show']"));
      assert.deepEqual(labels(), ["Done"]);
    }
  });

  test("when nothing says which version is here, that is said", async () => {
    const { text, list } = await history([{ state: "nowhere", why: "not_on_steam" }], { game: gogGame });
    assert.match(text(), /Neither the files of this game nor its folder say which version is on this PC\./);
    assert.doesNotMatch(text(), /as its installer/);
    assert.deepEqual(list(), []);
  });
});

describe("asking Steam", () => {
  test("it is said while it goes on, and what SUL knows itself is there already", async () => {
    let go = () => {};
    const seen = [{ name: "1", since: at(2026, 3, 2) }];
    const { says, list } = await history([written([patch(14)])], { seen, before: (fake) => (go = fake.hold()) });
    assert.equal(says(), "Asking Steam…");
    assert.equal(list().length, 1);
    go();
    await settle();
    assert.equal(says(), "");
    assert.equal(list().length, 2);
  });

  test("a failure is told and can be tried again, at the start and further back", async () => {
    const { fake, alert, press, list, labels } = await history([written([patch(14)], { older: 7 }), written([patch(3)])], { before: (fake) => (fake.fails = "Is this PC online?") });
    assert.equal(alert(), "Is this PC online?");
    assert.deepEqual(list(), []);
    fake.fails = null;
    await press("Try again");
    assert.deepEqual([alert(), list().length], ["", 1]);
    assert.ok(!labels().includes("Try again"));

    fake.fails = "It took too long";
    await press("Show older");
    assert.deepEqual([alert(), list().length], ["It took too long", 1], "what is there stays");
    assert.deepEqual(labels(), ["Updates", "All news", "Show older", "Show in Steam", "Done"]);
    fake.fails = null;
    await press("Show older");
    assert.deepEqual([alert(), list().length], ["", 2]);
  });

  test("when SUL's own list cannot be read, the notes are still there and nothing wrong is said", async () => {
    const { text, list } = await history([written([patch(14)])], { game: gogGame, before: (fake) => (fake.api.seen = async () => Promise.reject("It is broken")) });
    assert.deepEqual(list(), [[day(14), "Patch 14"]]);
    assert.doesNotMatch(text(), /Neither the files|broken/);
  });

  test("a second press while Steam is asked asks nothing twice", async () => {
    const { fake, dialog } = await history([written([patch(14)], { older: 7 }), written([patch(3)])]);
    fake.heard();
    const go = fake.hold();
    const older = withText<HTMLButtonElement>(dialog, "button", "Show older");
    await click(older);
    assert.equal(older.disabled, true);
    go();
    await settle();
    assert.equal(fake.heard().length, 1);
  });
});

describe("where the version history opens", () => {
  const library = async (hours = hoursView()) => {
    const games = [steamGame, gogGame];
    const fake = fakeVersions([written([patch(14)]), written([patch(14)])]);
    const steam = { here: async () => null, show: async () => {} };
    const page = await mount(<GameLibrary api={aLibrary(games)} catalogueApi={fakeCatalogue(games).api} versionsApi={fake.api} newVersionApi={steam} hours={new HoursController(fakeHours(hours).api)} />);
    pages.push(page);
    await settle();
    const details = async (game: GameView) => {
      await click(one(page.host, `button[aria-label="Details of ${game.name}"]`));
      return one(page.host, `section[aria-label="Details of ${game.name}"]`);
    };
    return { host: page.host, fake, details };
  };

  test("behind a button in the details, and Steam is asked only then", async () => {
    const { host, fake, details } = await library();
    for (const game of [steamGame, gogGame]) {
      const button = withText(await details(game), "button", "Version history");
      assert.ok([...button.parentElement!.children].every((one) => one.localName === "button"), "the buttons stand together, whatever the width of the window");
      assert.deepEqual(fake.heard(), []);
      await click(button);
      const dialog = one(host, "[role=dialog]");
      assert.equal(dialog.getAttribute("aria-label"), `Version history of ${game.name}`);
      assert.deepEqual(fake.heard(), [
        ["seen", game.id],
        ["news", game.id, null],
      ]);
      await click(withText(dialog, "button", "Done"));
      absent(host.querySelector("[role=dialog]"));
    }
  });

  test("“What is new” opens it, too, and it knows when the game was played", async () => {
    const { host, details } = await library(hoursView({ games: [played(steamGame.id, 600, { last_day: "2026-03-05", new_version: "2026-03-14" })] }));
    await click(withText(await details(steamGame), "button", "What is new"));
    assert.match(one(host, "[role=dialog]").textContent!, /Since then its makers wrote about 1 update\./);
  });

  test("a plain browser has nobody to ask", async () => {
    const page = await mount(<GameLibrary api={aLibrary([steamGame])} catalogueApi={fakeCatalogue([steamGame]).api} />);
    pages.push(page);
    await settle();
    await click(one(page.host, `button[aria-label="Details of ${steamGame.name}"]`));
    assert.ok(![...page.host.querySelectorAll("button")].some((b) => b.textContent === "Version history"));
    assert.equal(tauriVersionsApi(), null);
  });
});

describe("what the app says about versions", () => {
  test("an answer in another shape is not used", async () => {
    let said: unknown;
    const tauri = installTauri(() => said);
    const api = tauriVersionsApi()!;
    const good = written([patch(14)], { older: 7 });
    const [one] = good.posts;
    const broken = [
      null,
      {},
      "here",
      { state: "nowhere" },
      { ...good, posts: null },
      { ...good, posts: [{ at: 1, title: "x", update: true }] },
      { ...good, posts: [{ at: 1, title: "x", lines: [] }] },
      { ...good, posts: [{ ...one, lines: [{ text: "x" }] }] },
      Object.fromEntries(Object.entries(good).filter(([name]) => name !== "older")),
      Object.fromEntries(Object.entries(good).filter(([name]) => name !== "found")),
    ];
    for (said of broken) await assert.rejects(api.news("g", null), /does not understand/, JSON.stringify(said));
    for (said of [good, { state: "nowhere", why: "no_key" }]) assert.deepEqual(await api.news("g", 7), said);
    assert.deepEqual(tauri.calls.at(-1), { cmd: "online_news", args: { gameId: "g", until: 7 } });
    for (said of [null, {}, [{ name: "1" }]]) await assert.rejects(api.seen("g"), /does not understand/, JSON.stringify(said));
    said = [{ name: "1", since: 5 }];
    assert.deepEqual(await api.seen("g"), said);
    tauri.remove();
  });
});
