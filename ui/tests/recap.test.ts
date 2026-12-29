import assert from "node:assert/strict";
import { describe, test } from "node:test";
import { recapsOf, type Recap } from "../src/lib/recap";
import { at, hoursView, played, tally } from "./hours-fake";

const years = (recaps: Recap[]) => recaps.map((r) => r.year);
/** What each game gave in a year: its name, its achievements, its minutes. */
const gave = (recap: Recap) => recap.games.map((g) => [g.game.name, g.achievements, g.minutes]);

const A = played("steam-1", 6000, { name: "Alpha" });
const B = played("steam-2", 600, { name: "Beta" });
const C = played("steam-3", 60, { name: "Gamma" });

describe("a year in games", () => {
  test("every year in which something was unlocked or played has one, the newest first", () => {
    const view = hoursView({ games: [A, B], since: "2026-12-29", years: [{ year: 2026, games: { "steam-2": 30 } }, { year: 2027, games: {} }] });
    assert.deepEqual(years(recapsOf(view, {})), [2026], "nothing happened in 2027 yet");
    const tallies = { "steam-1": tally([["New", at(2027, 1, 1, 0)], ["Old", at(2019, 12, 31, 23)], ["Undated", null]]) };
    assert.deepEqual(years(recapsOf(view, tallies)), [2027, 2026, 2019]);
    assert.deepEqual(recapsOf(hoursView(), {}), []);
  });

  test("achievements are counted by month and by game, on the day they were unlocked here", () => {
    const tallies = {
      "steam-1": tally([["d", at(2024, 12, 31, 23)], ["c", at(2024, 3, 5)], ["b", at(2024, 3, 1, 0)], ["a", at(2023, 3, 5)]], 6),
      "steam-2": tally([["e", at(2024, 1, 1, 0)]], 1),
      "steam-3": tally([], 4),
    };
    const [last, before] = recapsOf(hoursView({ games: [A, B, C] }), tallies);
    assert.deepEqual([last!.year, last!.achievements, last!.months], [2024, 4, [1, 0, 2, 0, 0, 0, 0, 0, 0, 0, 0, 1]]);
    assert.deepEqual(gave(last!), [["Alpha", 3, 0], ["Beta", 1, 0]], "a game that gave nothing is not in it");
    assert.deepEqual([before!.year, before!.achievements, gave(before!)], [2023, 1, [["Alpha", 1, 0]]]);
  });

  test("the best day is the first one with the most achievements, of all games together", () => {
    const best = (list: Array<[string, number]>, other: Array<[string, number]> = []) =>
      recapsOf(hoursView({ games: [A, B] }), { "steam-1": tally(list), "steam-2": tally(other) })[0]!.best;
    const [may, june] = [at(2024, 5, 7), at(2024, 6, 8)];
    assert.deepEqual(best([["d", june], ["c", june], ["b", may], ["a", may]]), { day: "2024-05-07", achievements: 2 });
    assert.deepEqual(best([["c", june], ["b", may]], [["e", june]]), { day: "2024-06-08", achievements: 2 });
    assert.equal(best([["b", june], ["a", may]]), null, "one on a day is nothing special");
  });

  test("a game is finished in the year in which its last achievement was unlocked", () => {
    const tallies = {
      "steam-1": tally([["b", at(2024, 3, 5)], ["a", at(2023, 3, 5)]]),
      "steam-2": tally([["c", at(2024, 3, 5)]], 1),
      // The last one unlocked is sold apart from the game.
      "steam-3": { ...tally([["e", at(2024, 8, 9)], ["d", at(2023, 7, 8)]]), total: 1, unlocked: 1, finished: at(2023, 7, 8) },
    };
    const [last, before] = recapsOf(hoursView({ games: [A, B, C] }), tallies);
    const finished = (recap: Recap) => recap.games.map((g) => [g.game.name, g.finished]);
    assert.deepEqual(finished(last!), [["Alpha", "2024-03-05"], ["Beta", null], ["Gamma", null]]);
    assert.deepEqual(finished(before!), [["Alpha", null], ["Gamma", "2023-07-08"]]);
  });

  test("hours are those SUL counted, and it says how much of the year that is", () => {
    const view = hoursView({
      games: [A, B, C],
      since: "2026-12-29",
      years: [
        { year: 2026, games: { "steam-1": 30, "steam-2": 90 } },
        { year: 2027, games: { "steam-2": 40, "steam-3": 200 } },
      ],
    });
    const tallies = { "steam-1": tally([["b", at(2026, 3, 5)], ["a", at(2025, 3, 5)]]) };
    const [y27, y26, y25] = recapsOf(view, tallies);
    assert.deepEqual([y27!.counted, y26!.counted, y25!.counted], ["whole", "part", "not"]);
    assert.deepEqual([y27!.minutes, y26!.minutes, y25!.minutes], [240, 120, 0]);
    assert.deepEqual(gave(y27!), [["Gamma", 0, 200], ["Beta", 0, 40]]);
    const from = (since: string) => recapsOf({ ...view, since }, tallies).map((r) => r.counted);
    assert.deepEqual(from("2026-01-01"), ["whole", "whole", "not"]);
    assert.deepEqual(from("2026-01-02"), ["whole", "part", "not"]);
  });

  test("the hours put the games in order only when SUL counted the whole year", () => {
    const years = [2026, 2027].map((year) => ({ year, games: { "steam-1": 30, "steam-2": 90, "steam-3": 90 } }));
    const both = (n: number) => Array.from({ length: n }, (_, i): [string, number] => [`a${i}`, at(2026 + (i % 2), 3, 5)]);
    const tallies = { "steam-1": tally(both(6)), "steam-3": tally(both(2)) };
    const [y27, y26] = recapsOf(hoursView({ games: [A, B, C], years }), tallies);
    assert.deepEqual(gave(y27!), [["Gamma", 1, 90], ["Beta", 0, 90], ["Alpha", 3, 30]]);
    assert.deepEqual(gave(y26!), [["Alpha", 3, 30], ["Gamma", 1, 90], ["Beta", 0, 90]]);
  });

  test("only what the page shows is in it: no program and nothing that was left out", () => {
    const view = hoursView({ games: [A], programs: [B], left_out: 1, years: [{ year: 2026, games: { "steam-1": 5 } }] });
    const tallies = { "steam-2": tally([["b", at(2026, 3, 5)]]), "steam-7": tally([["x", at(2026, 3, 5)], ["y", at(2020, 3, 5)]]) };
    const [only, ...more] = recapsOf(view, tallies);
    assert.deepEqual([only!.achievements, only!.months.join(""), only!.best, gave(only!)], [0, "0".repeat(12), null, [["Alpha", 0, 5]]]);
    assert.equal(more.length, 0);
  });
});
