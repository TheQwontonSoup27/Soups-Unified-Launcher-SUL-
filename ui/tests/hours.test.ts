import assert from "node:assert/strict";
import { describe, test } from "node:test";
import { HoursController, describeDay, describeTime, isFromSteam, nameOf, sortGames } from "../src/lib/hours";
import { fakeHours, hoursView, played } from "./hours-fake";

// Five hours behind UTC all year. A day taken for a moment in UTC would be the day before there.
process.env.TZ = "America/Jamaica";

describe("how hours are written", () => {
  test("short times in minutes, longer ones in hours, and never more than was played", () => {
    const written = [0, 1, 59, 60, 61, 90, 599, 600, 659, 660, 60_000, 74_099].map(describeTime);
    assert.deepEqual(written, ["0 min", "1 min", "59 min", "1 h", "1 h 1 min", "1 h 30 min", "9 h 59 min", "10 h", "10 h", "11 h", "1,000 h", "1,234 h"]);
  });

  test("a day is today, yesterday or a date", () => {
    const now = new Date(2027, 0, 1, 0, 30);
    assert.equal(describeDay("2027-01-01", now), "today");
    assert.equal(describeDay("2026-12-31", now), "yesterday");
    assert.match(describeDay("2026-12-30", now), /^(30 Dec|Dec 30),? 2026$/);
  });

  test("yesterday is yesterday also when the clocks went forward in between", () => {
    process.env.TZ = "America/Toronto";
    assert.equal(describeDay("2026-03-08", new Date(2026, 2, 9, 0, 30)), "yesterday");
    process.env.TZ = "America/Jamaica";
  });

  test("a game the library does not know is called by its Steam number", () => {
    assert.equal(nameOf(played("steam-480", 5)), "Steam game 480");
    assert.equal(nameOf(played("steam-480", 5, { name: "Spacewar" })), "Spacewar");
  });

  test("a game is from Steam when its id begins so", () => {
    const from = ["steam-480", "gog-steam-1", "folder-1"].filter((id) => isFromSteam(played(id, 5)));
    assert.deepEqual(from, ["steam-480"]);
  });

  test("the list can begin with the most played or with the last played", () => {
    const games = [played("a", 500, { last_day: "2025-01-01" }), played("b", 300, { last_day: "2026-12-28" }), played("c", 100, { last_day: "2026-12-28", two_weeks: 60 })];
    const ids = (by: Parameters<typeof sortGames>[1]) => sortGames(games, by).map((g) => g.id).join("");
    assert.equal(ids("minutes"), "abc");
    assert.equal(ids("last_day"), "bca", "the same day: the most played first");
    assert.equal(ids("two_weeks"), "cab");
    assert.deepEqual(games.map((g) => g.id), ["a", "b", "c"], "the list itself stays as it was");
  });
});

describe("asking for the hours", () => {
  test("it sends how far this clock is ahead of UTC, and keeps the answer", async () => {
    const fake = fakeHours(hoursView({ games: [played("steam-1", 60)] }));
    const hours = new HoursController(fake.api);
    assert.equal(hours.getSnapshot().view, null);
    await hours.load();
    assert.deepEqual(fake.calls, ["view -300"]);
    assert.equal(hours.getSnapshot().view, fake.now);
  });

  test("a question waits for the one before it, so an old answer never replaces a newer one", async () => {
    const fake = fakeHours(hoursView({ since: "2026-01-01" }));
    const { view } = fake.api;
    let answer = () => {};
    const slow = new Promise<void>((done) => (answer = done));
    fake.api.view = async (offset) => {
      const now = await view(offset);
      await slow;
      return now;
    };
    const hours = new HoursController(fake.api);
    const both = [hours.load(), hours.forget()];
    await Promise.resolve();
    assert.deepEqual(fake.calls, ["view -300"]);
    answer();
    await Promise.all(both);
    assert.equal(hours.getSnapshot().view?.since, "2026-12-29");
  });

  test("without the desktop app nothing is asked", async () => {
    const hours = new HoursController(null);
    await hours.load();
    assert.equal(hours.hasBackend, false);
    assert.deepEqual(hours.getSnapshot(), { view: null, tallies: {}, error: null });
  });

  test("a failure is said and the hours that are known stay", async () => {
    const fake = fakeHours();
    const hours = new HoursController(fake.api);
    await hours.load();
    fake.fail = "the disk is full";
    await hours.load();
    assert.deepEqual(hours.getSnapshot(), { view: fake.now, tallies: {}, error: "the disk is full" });
    await hours.load();
    assert.equal(hours.getSnapshot().error, null);
  });

  test("an answer in another shape is not used", async () => {
    const fake = fakeHours();
    const hours = new HoursController(fake.api);
    const { since: _, ...withoutSince } = hoursView();
    for (const wrong of [null, [], {}, withoutSince, { ...hoursView(), games: {} }, { ...hoursView(), games: [null] }, { ...hoursView(), programs: undefined }, { ...hoursView(), marked: undefined }, { ...hoursView(), marked: [{ id: "a" }] }, { ...hoursView(), months: [{}] }, { ...hoursView(), months: null }, { ...hoursView(), years: undefined }, { ...hoursView(), years: [{ year: 2026 }] }]) {
      fake.now = wrong as never;
      await hours.load();
      assert.match(hours.getSnapshot().error ?? "", /does not understand/, JSON.stringify(wrong));
      assert.equal(hours.getSnapshot().view, null);
    }
  });

  test("a page that comes back to the front asks again, but not every time", async () => {
    let clock = Date.UTC(2026, 11, 29);
    const fake = fakeHours();
    const hours = new HoursController(fake.api, () => clock);
    await hours.freshen();
    assert.equal(fake.calls.length, 0, "the first question is the library's");
    await hours.load();
    clock += 59_000;
    await hours.freshen();
    assert.equal(fake.calls.length, 1);
    clock += 1000;
    await hours.freshen();
    assert.equal(fake.calls.length, 2, "SUL counts minutes, so the page can be a minute old");
  });

  test("after deleting, the page shows the count that begins anew", async () => {
    const fake = fakeHours(hoursView({ since: "2026-01-01" }));
    const hours = new HoursController(fake.api);
    await hours.load();
    await hours.forget();
    assert.deepEqual(fake.calls.map((c) => c.split(" ")[0]), ["view", "forget", "view"]);
    assert.equal(hours.getSnapshot().view?.since, "2026-12-29");

    fake.fail = "it is locked";
    await hours.forget();
    assert.equal(hours.getSnapshot().error, "it is locked", "and nothing is asked after it");
    assert.equal(fake.calls.length, 4);
  });
});
