import assert from "node:assert/strict";
import { describe, test } from "node:test";
import { writeDate } from "../src/lib/hours";
import { describeHere, describePlayed, describeVersion, runs, timeline } from "../src/lib/versions";
import { gogGame, steamGame } from "./fixtures";
import { at, played } from "./hours-fake";
import { line, post } from "./versions-fake";

describe("what happened to a game, the newest first", () => {
  const posts = [post(500, "Third"), post(300, "Second"), post(100, "First")];
  const seen = [200, 400].map((since, n) => ({ name: `${n + 1}`, since }));
  const told = (older: number | null) => timeline(posts, seen, older).map((entry) => ("post" in entry ? entry.post.title : `${entry.first ? "first" : "then"} ${entry.version.name}`));

  test("the versions that were on this PC stand between the posts", () => {
    assert.deepEqual(told(null), ["Third", "then 2", "Second", "first 1", "First"]);
    assert.deepEqual(timeline([], [], null), []);
  });

  test("what is older than the posts that are there waits for the next ones", () => {
    assert.deepEqual(told(200), ["Third", "then 2", "Second", "First"]);
    assert.deepEqual(told(199), ["Third", "then 2", "Second", "first 1", "First"]);
  });
});

describe("what is said about the versions on this PC", () => {
  test("Steam's numbers mean nothing to people, the names of the others do", () => {
    const steam = (first: boolean) => describeVersion(steamGame, { name: "17012345", since: 1 }, first);
    assert.deepEqual([steam(true), steam(false)], ["Installed or updated on this PC", "Updated on this PC"]);
    const other = (name: string, first: boolean) => describeVersion(gogGame, { name, since: 1 }, first);
    assert.deepEqual([other("1.0", true), other("1.2", false)], ["Version 1.0 on this PC, as SUL saw it first", "Version 1.2 on this PC"]);
    assert.equal(other("v1.2", false), "Version 1.2 on this PC");
    assert.equal(other("V2 beta", false), "Version 2 beta on this PC");
    assert.equal(other("valley 3", false), "Version valley 3 on this PC");
  });

  test("the one that is here now, if anything says it", () => {
    const seen = [
      { name: "1.0", since: 1 },
      { name: "v1.2", since: 2 },
    ];
    assert.equal(describeHere(gogGame, seen), "Version 1.2 is on this PC.");
    assert.equal(describeHere(gogGame, []), "Neither the files of this game nor its folder say which version is on this PC.");
    assert.equal(describeHere(steamGame, seen), null);
    assert.equal(describeHere({ ...gogGame, present: false }, seen), null, "it is not on this PC any more");
  });
});

describe("how many updates there were since the game was played", () => {
  const update = (day: number, hour?: number) => post(at(2026, 3, day, hour), `Patch ${day}`);
  const says = (updates: ReturnType<typeof post>[], older: number | null = null) => describePlayed(updates, played("a", 5, { last_day: "2026-03-14" }), older);
  const last = `You last played on ${writeDate("2026-03-14")}.`;
  const wrote = (what: string) => `${last} Since then its makers wrote about ${what}.`;

  test("those of the day itself do not count", () => {
    assert.equal(says([update(14, 23), update(2)]), wrote("no update"));
    assert.equal(says([update(15, 0), update(14)]), wrote("1 update"));
    assert.equal(says([update(20), update(15), update(14)]), wrote("2 updates"));
  });

  test("when all that are there came later, there can be more", () => {
    const later = [update(20), update(15)];
    assert.equal(says(later, 7), wrote("at least 2 updates"));
    assert.equal(says([update(20)], 7), wrote("at least 1 update"));
    assert.equal(says([...later, update(1)], 7), wrote("2 updates"));
    assert.equal(says([], 7), last, "nothing can be said yet");
  });

  test("makers who never write about updates leave it open", () => {
    assert.equal(says([]), last);
  });
});

test("neighbours of the same kind belong together", () => {
  const lines = [line("a"), line("b", { kind: "point" }), line("c", { kind: "point" }), line("d"), line("e", { kind: "point" })];
  assert.deepEqual(
    runs(lines, (one) => one.kind === "point").map((run) => run.map((one) => one.text).join("")),
    ["a", "bc", "d", "e"],
  );
  assert.deepEqual(runs([], String), []);
});
