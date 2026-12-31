import { absent, act, click, installTauri, mount, one, resetBrowser, settle, withText } from "./dom";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { beforeEach, describe, test } from "node:test";
import App from "../src/App";
import type { Covers } from "../src/lib/covers";
import { HoursController, type HoursView } from "../src/lib/hours";
import type { GameView, LibraryApi } from "../src/lib/library";
import GameLibrary from "../src/views/GameLibrary";
import PlaytimeTracker from "../src/views/PlaytimeTracker";
import { fakeCatalogue } from "./catalogue-fake";
import { fakeCovers, fakePictures, watcherOf } from "./covers-fake";
import { aLibrary, adultGame, gogGame, steamGame } from "./fixtures";
import { fakeHours, hoursView, months2026, played } from "./hours-fake";

beforeEach(() => resetBrowser());

const GAMES = [
  played("steam-553850", 60_000, { name: "Helldivers 2", two_weeks: 95, last_day: "2026-12-28" }),
  played("steam-480", 15_000, { last_day: "2024-05-01" }),
  played("steam-9", 45, { name: "Beta", two_weeks: 45, last_day: "2026-12-29" }),
];

async function page(view: Partial<HoursView> = {}, fake = fakeHours(hoursView({ games: GAMES, ...view })), covers?: Covers) {
  const { host, unmount } = await mount(<PlaytimeTracker hours={new HoursController(fake.api)} covers={covers} />);
  await settle();
  return { host, unmount, fake };
}

const section = (host: HTMLElement, label: string) => one(host, `section[aria-label='${label}']`);
const figures = (host: HTMLElement) => [...section(host, "Your hours").querySelectorAll("dl > div")].map((d) => [...d.children].map((c) => c.textContent).join(": "));
const rows = (host: HTMLElement) => [...section(host, "Games").querySelectorAll("tbody tr")].map((tr) => [...tr.children].map((c) => c.textContent));
const names = (host: HTMLElement) => rows(host).map((r) => r[0]);
const share = (el: Element) => (el as HTMLElement).style.getPropertyValue("--share");

describe("the page with the hours", () => {
  test("it says how long everything was played, and each game, the most played first", async () => {
    const { host, unmount } = await page();
    const [all, twoWeeks, month, games] = figures(host);
    assert.deepEqual([all, twoWeeks, games], ["In all: 1,250 h", "Last two weeks: 2 h 20 min", "Games played: 3"]);
    assert.match(month!, /^Since (29 Dec|Dec 29),? 2026: 0 min$/, "SUL does not know the whole month");
    const list = rows(host);
    assert.deepEqual(list.map((r) => r.slice(0, 3)), [
      ["Helldivers 2", "1,000 h", "1 h 35 min"],
      ["Steam game 480", "250 h", ""],
      ["Beta", "45 min", "45 min"],
    ]);
    assert.match(list[1]![3]!, /2024/);
    assert.deepEqual([...section(host, "Games").querySelectorAll(".share-bar")].map(share), ["1", "0.25", "0.00075"]);
    assert.match(section(host, "Your hours").textContent ?? "", /account One/);
    absent(host.querySelector("[role=alert]"));
    unmount();
  });

  test("months that SUL knows have a column; the others are marked as unknown and never as zero", async () => {
    const { host, unmount } = await page({ since: "2026-10-15", months: months2026(120, 0, 600) });
    const months = [...section(host, "Month by month").querySelectorAll("li")];
    assert.equal(months.length, 12);
    assert.deepEqual(months.slice(8).map((m) => m.textContent), ["–Sep", "2 hOct", "0 minNov", "10 hDec"]);
    assert.deepEqual(months.map((m) => m.querySelector(".month-bar")).map((b) => (b ? share(b) : null)).slice(8), [null, "0.2", "0", "1"]);
    assert.equal(months[11]!.title, "December 2026: 10 h");
    assert.equal(months[8]!.title, "September 2026: not known");
    assert.match(section(host, "Month by month").textContent ?? "", /has counted since .*15.* Steam keeps only totals/);
    assert.equal(figures(host)[2], "This month: 10 h", "it knows the whole month");
    unmount();

    const year = await page({ since: "2025-06-01", months: months2026(...Array<number>(12).fill(0)) });
    assert.doesNotMatch(section(year.host, "Month by month").textContent ?? "", /Steam keeps only totals/, "nothing is unknown");
    const bars = [...section(year.host, "Month by month").querySelectorAll(".month-bar")];
    assert.deepEqual(bars.map(share), Array(12).fill("0"), "and nothing was played");
    year.unmount();
    const first = await page({ since: "2026-12-01" });
    assert.match(figures(first.host)[2]!, /^This month/, "counted from its first day");
    first.unmount();
  });

  test("the list can be sorted by its other columns", async () => {
    const { host, unmount } = await page();
    const head = (name: string) => withText(section(host, "Games"), "th button", name);
    const sorted = () => [...section(host, "Games").querySelectorAll("th[aria-sort]")].map((th) => th.textContent);
    const longest = () => [...section(host, "Games").querySelectorAll(".share-bar")].map((bar) => Number(share(bar)));
    assert.deepEqual(sorted(), ["In all"]);
    await click(head("Last played"));
    assert.deepEqual(names(host), ["Beta", "Helldivers 2", "Steam game 480"]);
    assert.deepEqual(longest(), [0.00075, 1, 0.25], "a date has no length: the bars stay those of all the time");
    assert.deepEqual(sorted(), ["Last played"]);
    await click(head("Last two weeks"));
    assert.deepEqual(names(host), ["Helldivers 2", "Beta", "Steam game 480"]);
    assert.deepEqual(longest(), [1, 45 / 95, 0], "the bars show the times the list is sorted by");
    await click(head("In all"));
    assert.deepEqual(names(host), ["Helldivers 2", "Steam game 480", "Beta"]);
    unmount();
  });

  test("a picture stands beside the name of each game, also in the year, and each is read once", async () => {
    fakePictures();
    const { covers, asked } = fakeCovers({ "steam-480": 7 });
    const fake = fakeHours(hoursView({ games: GAMES, years: [{ year: 2026, games: { "steam-480": 5 } }] }));
    const { host, unmount } = await page({}, fake, covers);
    const pictures = [...host.querySelectorAll(".cover")];
    assert.equal(section(host, "Games").querySelectorAll("th[scope=row] .cover").length, 3);
    assert.equal(section(host, "Your year").querySelectorAll("li .cover").length, 1);
    for (const picture of pictures) await watcherOf(picture).see(true);
    assert.deepEqual([...asked].sort(), ["steam-480", "steam-553850", "steam-9"]);
    assert.deepEqual([...host.querySelectorAll(".cover img")].map((img) => img.getAttribute("src")), ["blob:7", "blob:7"]);
    assert.deepEqual(names(host), ["HHelldivers 2", "Steam game 480", "BBeta"], "without a picture there is the first letter");
    unmount();
  });

  test("a picture stays a square of its own size: the row it stands in does not stretch it", async () => {
    // With the real style sheet, so that what counts is the rule that wins. The one for the name once won over the picture's own.
    const styles = document.createElement("style");
    styles.textContent = readFileSync(new URL("../src/styles.css", import.meta.url), "utf8");
    document.head.append(styles);
    const fake = fakeHours(hoursView({ games: GAMES, years: [{ year: 2026, games: { "steam-480": 5 } }] }));
    const { host, unmount } = await page({}, fake, fakeCovers({}).covers);
    const shapes = (where: string) => [...section(host, where).querySelectorAll(".cover")].map((picture) => {
      const { width, height, flex } = getComputedStyle(picture);
      return `${width} x ${height}, ${flex}`;
    });
    assert.deepEqual(shapes("Games"), Array(3).fill("48px x 48px, 0 0 auto"));
    assert.deepEqual(shapes("Your year"), ["144px x 144px, 0 0 auto"]);
    unmount();
    styles.remove();
  });

  test("a long list begins with ten games and shows the others when asked", async () => {
    const many = Array.from({ length: 12 }, (_, i) => played(`steam-${i}`, 1000 - i));
    const { host, unmount } = await page({ games: many });
    assert.equal(names(host).length, 10);
    await click(withText(section(host, "Games"), "button", "Show all 12 games"));
    assert.equal(names(host).length, 12);
    await click(withText(section(host, "Games"), "button", "Show ten games"));
    assert.equal(names(host).length, 10);
    unmount();
    const ten = await page({ games: many.slice(0, 10) });
    assert.doesNotMatch(section(ten.host, "Games").textContent ?? "", /Show/);
    ten.unmount();
  });

  test("when Steam cannot be asked it says why, and still shows what it knows", async () => {
    const { host, unmount } = await page({ problem: "Steam was not found on this PC.", account: null });
    assert.match(one(host, "[role=alert]").textContent ?? "", /Steam was not found on this PC\. Of the games from Steam, these are the last hours SUL knows\./);
    assert.match(section(host, "Your hours").textContent ?? "", /Steam counts its own games, and SUL reads that/);
    assert.equal(names(host).length, 3);
    unmount();

    const nothing = await page({ problem: "Steam was not found on this PC.", account: null, since: null, games: [], months: months2026() });
    assert.equal(one(nothing.host, "[role=alert]").textContent, "Steam was not found on this PC.");
    assert.match(nothing.host.textContent ?? "", /Nothing is counted yet/, "it can still count the others");
    absent(nothing.host.querySelector("table, dl, li, button"), "there is nothing to show and nothing to delete");
    nothing.unmount();
  });

  test("games that are not from Steam are counted by SUL, so they need no Steam", async () => {
    const { host, unmount } = await page({ problem: "Steam was not found on this PC.", account: null, games: [played("folder-1", 150, { name: "Alpha" })] });
    assert.equal(one(host, "[role=alert]").textContent, "Steam was not found on this PC.", "these hours are not old");
    assert.match(section(host, "Your hours").textContent ?? "", /SUL counts all other games itself, while it is open\./);
    assert.deepEqual(names(host), ["Alpha"]);
    unmount();
  });

  test("a failure of SUL's own is said too", async () => {
    const fake = fakeHours();
    fake.fail = "the saved hours could not be opened";
    const { host, unmount } = await page({}, fake);
    assert.equal(one(host, "[role=alert]").textContent, "the saved hours could not be opened");
    unmount();
  });

  test("before anything was played it says so", async () => {
    const { host, unmount } = await page({ games: [] });
    assert.match(host.textContent ?? "", /Nothing is counted yet\. Your hours show here after you played a game/);
    absent(host.querySelector("table"));
    unmount();
  });

  test("games for adults are not counted here, and the page says so", async () => {
    const [a, b] = [played("folder-1", 60), played("steam-7", 600)];
    const one_ = await page({ marked: [a] });
    assert.match(section(one_.host, "Games").textContent ?? "", /1 game marked NSFW is not counted here\./);
    one_.unmount();
    const two = await page({ marked: [a, b] });
    assert.match(section(two.host, "Games").textContent ?? "", /2 games marked NSFW are not counted here\./);
    two.unmount();
    const none = await page();
    assert.doesNotMatch(none.host.textContent ?? "", /NSFW/);
    none.unmount();
  });

  test("programs are named apart from the games", async () => {
    const programs = [played("steam-20", 72_000, { name: "Wallpapers", two_weeks: 9000 }), played("steam-21", 90, { name: "Paint" })];
    const { host, unmount } = await page({ programs });
    assert.match(section(host, "Games").textContent ?? "", /Programs are not counted as games: Wallpapers \(1,200 h\), Paint \(1 h 30 min\)\./);
    assert.equal(names(host).length, 3);
    assert.equal(figures(host)[0], "In all: 1,250 h");
    unmount();
    const none = await page();
    assert.doesNotMatch(section(none.host, "Games").textContent ?? "", /Programs/);
    none.unmount();
  });

  test("it says what SUL keeps, and deletes it only after a second yes", async () => {
    const { host, unmount, fake } = await page();
    const kept = () => section(host, "What SUL keeps");
    const press = (text: string) => click(withText(kept(), "button", text));
    assert.match(kept().textContent ?? "", /how long each game was played.*achievements you unlocked.*on this PC.*Nothing is sent anywhere/);
    await press("Delete what SUL counted");
    await press("Keep it");
    await press("Delete what SUL counted");
    assert.match(kept().textContent ?? "", /Steam's own files stays.* not from Steam are kept only here, so they are gone for good/);
    assert.ok(!fake.calls.includes("forget"));
    await press("Yes, delete it");
    await settle();
    assert.ok(fake.calls.includes("forget"));
    assert.ok(withText(kept(), "button", "Delete what SUL counted"), "and the question is gone");
    unmount();
  });

  test("without the desktop app it says that it needs it", async () => {
    const { host, unmount } = await mount(<PlaytimeTracker hours={new HoursController(null)} />);
    assert.match(host.textContent ?? "", /Browser preview/);
    absent(host.querySelector("table, dl, button"));
    unmount();
  });
});

describe("the hours in the library", () => {
  /** A library with one game more after the scan. */
  function library(): LibraryApi {
    let games: GameView[] = [steamGame];
    return {
      ...aLibrary(games),
      list: async () => games,
      scan: async () => ({ games: (games = [steamGame, gogGame]), added: 1, updated: 0, returned: 0, missing: 0 }),
    };
  }
  const card = (host: HTMLElement, name: string) => withText(one(host, "[aria-label='Your games']"), "article h3", name).closest("article")!;

  test("a card says how long its game was played, and its details say when", async () => {
    const fake = fakeHours(hoursView({ games: [played(steamGame.id, 6000, { two_weeks: 90, this_month: 60, this_year: 600, last_day: "2024-05-01" })] }));
    const { host, unmount } = await mount(<GameLibrary api={library()} catalogueApi={fakeCatalogue([steamGame, gogGame]).api} hours={new HoursController(fake.api)} />);
    await settle();
    assert.equal(fake.calls.length, 1, "asked once at the start");
    assert.match(card(host, steamGame.name).textContent ?? "", /100 h played · last played .*2024/);

    await click(withText(one(host, ".page-header"), "button", "Scan for games"));
    await settle();
    assert.equal(fake.calls.length, 2, "and again when a scan can have found others");
    assert.doesNotMatch(card(host, gogGame.name).textContent ?? "", /played/);

    await click(withText(card(host, gogGame.name), "button", "Details"));
    await settle();
    assert.doesNotMatch(one(host, ".game-detail").textContent ?? "", /Played/);
    await click(withText(card(host, steamGame.name), "button", "Details"));
    await settle();
    assert.match(one(host, ".game-detail").textContent ?? "", /Played: 100 h in all, 1 h 30 min in the last two weeks\. Since SUL counts: 1 h this month, 10 h this year\./);
    unmount();
  });

  test("a game played today or yesterday needs no date, and one without hours no sentence", async () => {
    const now = new Date();
    const today = [now.getFullYear(), now.getMonth() + 1, now.getDate()].map((n) => String(n).padStart(2, "0")).join("-");
    const fake = fakeHours(hoursView({ games: [played(steamGame.id, 30, { last_day: today })] }));
    const { host, unmount } = await mount(<GameLibrary api={library()} catalogueApi={fakeCatalogue([steamGame]).api} hours={new HoursController(fake.api)} />);
    await settle();
    assert.match(card(host, steamGame.name).textContent ?? "", /30 min played · last played today/);
    unmount();
    const never = await mount(<GameLibrary api={library()} catalogueApi={fakeCatalogue([steamGame]).api} hours={new HoursController(fakeHours().api)} />);
    await settle();
    await click(withText(card(never.host, steamGame.name), "button", "Details"));
    await settle();
    assert.doesNotMatch(card(never.host, steamGame.name).textContent ?? "", /[Pp]layed/);
    never.unmount();
  });

  test("the card of a program says how long it ran too", async () => {
    const fake = fakeHours(hoursView({ programs: [played(steamGame.id, 6000)] }));
    const { host, unmount } = await mount(<GameLibrary api={library()} catalogueApi={fakeCatalogue([steamGame]).api} hours={new HoursController(fake.api)} />);
    await settle();
    assert.match(card(host, steamGame.name).textContent ?? "", /100 h played/);
    unmount();
  });

  test("a game that SUL counts itself says that nothing from before is known", async () => {
    const fake = fakeHours(hoursView({ games: [played(gogGame.id, 90, { two_weeks: 30, this_month: 60, this_year: 90 })] }));
    const { host, unmount } = await mount(<GameLibrary api={aLibrary([steamGame, gogGame])} catalogueApi={fakeCatalogue([steamGame, gogGame]).api} hours={new HoursController(fake.api)} />);
    await settle();
    const line = [...card(host, gogGame.name).querySelectorAll("p")].find((p) => p.textContent?.startsWith("1 h 30 min played"));
    assert.match(line?.title ?? "", /SUL counts this game itself.* before .*not known/);
    await click(withText(card(host, gogGame.name), "button", "Details"));
    await settle();
    assert.match(one(host, ".game-detail").textContent ?? "", /Played since SUL counts: 1 h 30 min in all, 30 min in the last two weeks, 1 h this month, 1 h 30 min this year\./);
    unmount();
  });

  test("the card of a game marked NSFW says how long it was played, once the owner shows it", async () => {
    const marked = [played(adultGame.id, 90)];
    const fake = fakeHours(hoursView({ marked }));
    const { host, unmount } = await mount(<GameLibrary api={aLibrary([steamGame, adultGame])} hours={new HoursController(fake.api)} />);
    await settle();
    assert.doesNotMatch(host.textContent ?? "", /played/);
    await click(withText(host, "button", "NSFW (1)"));
    assert.match(card(host, adultGame.name).textContent ?? "", /1 h 30 min played/);
    unmount();
  });

  test("the app asks when it starts and keeps the answer for every page; coming back to it asks again only later", async () => {
    const view = hoursView({ games: [played(steamGame.id, 6000)] });
    const tauri = installTauri((cmd) => (cmd === "hours_view" ? view : cmd === "list_games" ? [steamGame] : cmd === "app_info" ? { version: "1", install_mode: "portable", app_root: "x" } : cmd === "look_for_games" ? null : []));
    const asked = () => tauri.calls.filter((c) => c.cmd === "hours_view").length;
    try {
      const { host, unmount } = await mount(<App splashMs={0} />);
      await settle();
      assert.equal(asked(), 1);
      await act(async () => void window.dispatchEvent(new Event("focus")));
      assert.equal(asked(), 1);
      await click(withText(one(host, ".sidebar"), "button", "General Playtime Tracker"));
      assert.ok(host.querySelector(".hours-table .cover"), "the page has the hours at once, and the app's pictures");
      unmount();
    } finally {
      tauri.remove();
    }
  });
});
