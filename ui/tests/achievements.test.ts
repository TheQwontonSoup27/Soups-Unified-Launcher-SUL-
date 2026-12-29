import assert from "node:assert/strict";
import { describe, test } from "node:test";
import { describeTally, shareOf } from "../src/lib/achievements";
import { HoursController } from "../src/lib/hours";
import { achievementSet, fakeHours, hoursView, played, tally } from "./hours-fake";

describe("how achievements are counted", () => {
  test("how many of how many", () => {
    const of = (unlocked: number, total: number) => describeTally({ unlocked, total });
    assert.deepEqual([of(0, 40), of(12, 40), of(40, 40), of(1, 1), of(1034, 1342)], ["0 of 40", "12 of 40", "all 40", "1 of 1", "1,034 of 1,342"]);
  });

  test("the share that is unlocked; a game without achievements comes after all others", () => {
    assert.equal(shareOf(tally([["a", 1]], 3)), 0.25);
    assert.equal(shareOf(tally([], 3)), 0);
    assert.ok(shareOf(undefined) < 0);
    assert.ok(shareOf(tally([])) < 0);
  });
});

describe("asking for the achievements", () => {
  test("the hours are there at once and do not wait for the achievements", async () => {
    const fake = fakeHours(hoursView({ games: [played("steam-1", 60)] }));
    fake.tallies = { "steam-1": tally([["Spoon", 5]], 1) };
    let answer = () => {};
    const slow = new Promise<void>((done) => (answer = done));
    fake.api.tallies = async () => (await slow, fake.tallies);
    const hours = new HoursController(fake.api);
    const asked = hours.load();
    await new Promise((done) => setTimeout(done, 0));
    assert.equal(hours.getSnapshot().view, fake.now);
    assert.deepEqual(hours.getSnapshot().tallies, {});
    answer();
    await asked;
    assert.equal(hours.getSnapshot().tallies, fake.tallies);
  });

  test("a failure is said, and what was known stays", async () => {
    const fake = fakeHours();
    fake.tallies = { "steam-1": tally([["Spoon", 5]]) };
    const hours = new HoursController(fake.api);
    await hours.load();
    fake.api.tallies = async () => Promise.reject("it is locked");
    await hours.load();
    const { view, tallies, error } = hours.getSnapshot();
    assert.deepEqual([view, tallies, error], [fake.now, fake.tallies, "it is locked"]);
  });

  test("an answer in another shape is not used", async () => {
    const fake = fakeHours();
    const hours = new HoursController(fake.api);
    for (const wrong of [null, [], 5, { a: null }, { a: { total: 1, unlocked: 1, finished: null } }, { a: { total: 1, unlocked: 1, list: [] } }, { a: { total: 1, unlocked: 1, finished: null, list: [null] } }]) {
      fake.tallies = wrong as never;
      await hours.load();
      assert.match(hours.getSnapshot().error ?? "", /does not understand/, JSON.stringify(wrong));
      assert.deepEqual(hours.getSnapshot().tallies, {});
    }
    const without = (name: string) => [Object.fromEntries(Object.entries(achievementSet()).filter(([key]) => key !== name))];
    for (const wrong of [null, {}, [null], without("total"), without("gone"), [{ ...achievementSet(), open: null }], [{ ...achievementSet(), unlocked: [{}] }]]) {
      fake.sets = { a: wrong as never };
      if (wrong !== null) await assert.rejects(hours.achievementsOf("a"), /does not understand/, JSON.stringify(wrong));
    }
  });

  test("without the desktop app there are none", async () => {
    assert.deepEqual(await new HoursController(null).achievementsOf("a"), []);
  });
});
