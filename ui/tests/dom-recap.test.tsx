import { absent, choose, click, mount, one, resetBrowser, settle, withText } from "./dom";
import assert from "node:assert/strict";
import { beforeEach, describe, test } from "node:test";
import type { Tallies } from "../src/lib/achievements";
import { HoursController, type HoursView } from "../src/lib/hours";
import PlaytimeTracker from "../src/views/PlaytimeTracker";
import { at, fakeHours, hoursView, played, tally } from "./hours-fake";

beforeEach(() => resetBrowser());

const GAMES = Array.from({ length: 7 }, (_, i) => played(`steam-${i}`, 1000 - i, { name: `Soup ${i}` }));
/** So many achievements of one game on one day. */
const many = (n: number, when: number) => Array.from({ length: n }, (_, i): [string, number] => [`a${i}`, when]);

async function page(tallies: Tallies, view: Partial<HoursView> = {}) {
  const fake = fakeHours(hoursView({ games: GAMES, ...view }));
  fake.tallies = tallies;
  const { host, unmount } = await mount(<PlaytimeTracker hours={new HoursController(fake.api)} />);
  await settle();
  return { host, unmount };
}

const section = (host: HTMLElement) => one(host, "section[aria-label='Your year']");
const figures = (host: HTMLElement) => [...section(host).querySelectorAll("dl > div")].map((d) => [...d.children].map((c) => c.textContent).join(": "));
const games = (host: HTMLElement) => [...section(host).querySelectorAll(".year-games > li")].map((li) => [...li.querySelectorAll("strong, span")].map((e) => e.textContent));
const pick = (host: HTMLElement, year: number) => choose(one<HTMLSelectElement>(section(host), "select"), String(year));

describe("the year on the page with the hours", () => {
  test("it shows the newest year, and any other one that is chosen", async () => {
    const { host, unmount } = await page({ "steam-0": tally([...many(3, at(2025, 3, 5)), ...many(1, at(2024, 7, 1))], 5) });
    assert.equal(one(section(host), "h3").textContent, "Your year 2025");
    assert.deepEqual([...section(host).querySelectorAll("option")].map((o) => o.textContent), ["2025", "2024"]);
    assert.deepEqual(figures(host), ["Achievements: 3", "Games with achievements: 1", "Finished to 100%: 0"]);
    await pick(host, 2024);
    assert.equal(one(section(host), "h3").textContent, "Your year 2024");
    assert.deepEqual(figures(host), ["Achievements: 1", "Games with achievements: 1", "Finished to 100%: 0"]);
    unmount();
  });

  test("with one year there is nothing to choose, and with none there is no such part", async () => {
    const single = await page({ "steam-0": tally(many(3, at(2025, 3, 5))) });
    absent(section(single.host).querySelector("select"));
    single.unmount();
    const none = await page({ "steam-0": tally([], 5) });
    absent(none.host.querySelector("section[aria-label='Your year']"));
    none.unmount();
  });

  test("hours are shown only as far as SUL counted them", async () => {
    const view: Partial<HoursView> = { since: "2026-12-29", years: [{ year: 2026, games: { "steam-1": 90 } }, { year: 2027, games: { "steam-1": 600, "steam-2": 60 } }] };
    const { host, unmount } = await page({ "steam-0": tally([...many(2, at(2027, 3, 5)), ...many(2, at(2026, 3, 5)), ...many(2, at(2025, 3, 5))]) }, view);
    const about = () => section(host).textContent ?? "";
    assert.deepEqual(figures(host), ["Played: 11 h", "Achievements: 2", "Games played: 3", "Finished to 100%: 1"]);
    assert.doesNotMatch(about(), /not count/);
    await pick(host, 2026);
    assert.match(figures(host)[0]!, /^Played since (29 Dec|Dec 29),? 2026: 1 h 30 min$/);
    assert.deepEqual(figures(host).slice(1), ["Achievements: 2", "Games with achievements: 1", "Finished to 100%: 0"]);
    assert.doesNotMatch(about(), /not count/);
    await pick(host, 2025);
    assert.deepEqual(figures(host), ["Achievements: 2", "Games with achievements: 1", "Finished to 100%: 0"]);
    assert.match(about(), /SUL did not count hours yet in 2025, and Steam keeps only totals\./);
    unmount();
  });

  test("achievements have a column for each month", async () => {
    const { host, unmount } = await page({ "steam-0": tally([...many(1, at(2025, 12, 5)), ...many(4, at(2025, 3, 5))]) });
    const months = [...section(host).querySelectorAll<HTMLElement>(".months li")];
    assert.deepEqual(months.map((m) => m.textContent), ["0Jan", "0Feb", "4Mar", "0Apr", "0May", "0Jun", "0Jul", "0Aug", "0Sep", "0Oct", "0Nov", "1Dec"]);
    assert.equal(months[2]!.title, "March 2025: 4 achievements");
    assert.equal(months[11]!.title, "December 2025: 1 achievement");
    assert.deepEqual([2, 11].map((m) => (months[m]!.querySelector(".month-bar") as HTMLElement).style.getPropertyValue("--share")), ["1", "0.25"]);
    unmount();
  });

  test("it names the best day", async () => {
    const { host, unmount } = await page({ "steam-0": tally([...many(1, at(2025, 12, 5)), ...many(4, at(2025, 3, 5)), ...many(1, at(2024, 1, 5))]) });
    assert.match(section(host).textContent ?? "", /Your best day was (5 March|March 5), with 4 achievements\./);
    await pick(host, 2024);
    assert.doesNotMatch(section(host).textContent ?? "", /best day/);
    unmount();
  });

  test("the first five games are shown, and the others when asked", async () => {
    const tallies = Object.fromEntries(GAMES.map((g, i) => [g.id, tally(many(i + 1, at(2026, 3, 5)), i % 2)]));
    const { host, unmount } = await page(tallies, { years: [{ year: 2026, games: { "steam-6": 90 } }] });
    const day = /^100% on (5 Mar|Mar 5)$/;
    const [first, second, ...others] = games(host);
    assert.deepEqual(first!.slice(0, 3), ["Soup 6", "7 achievements", "1 h 30 min"]);
    assert.match(first![3]!, day);
    assert.deepEqual(second, ["Soup 5", "6 achievements"]);
    assert.deepEqual(others.map((g) => g[0]), ["Soup 4", "Soup 3", "Soup 2"]);
    await click(withText(section(host), "button", "Show all 7 games"));
    assert.equal(games(host).length, 7);
    assert.equal(games(host)[6]![1], "1 achievement");
    await click(withText(section(host), "button", "Show five games"));
    assert.equal(games(host).length, 5);
    unmount();

    const five = await page(Object.fromEntries(Object.entries(tallies).slice(0, 5)));
    absent(section(five.host).querySelector("button"));
    five.unmount();
  });

  test("a game that was only played says nothing of achievements", async () => {
    const { host, unmount } = await page({}, { years: [{ year: 2026, games: { "steam-1": 90 } }] });
    assert.deepEqual(games(host), [["Soup 1", "1 h 30 min"]]);
    absent(section(host).querySelector(".months"), "there is nothing to draw");
    assert.match(figures(host)[0]!, /^Played since/);
    unmount();
  });
});
