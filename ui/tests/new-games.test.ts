import assert from "node:assert/strict";
import { beforeEach, mock, test } from "node:test";
import { describeNew } from "../src/lib/library";
import { LOOK_AGAIN_MS, NewGamesController, SLOW_MS } from "../src/lib/newGames";
import { adultGame, gogGame, puzzleGame, steamGame } from "./fixtures";

const kept = new Map<string, string>();
Object.assign(globalThis, { localStorage: { getItem: (key: string) => kept.get(key) ?? null, setItem: (key: string, value: string) => void kept.set(key, value) } });
beforeEach(() => {
  kept.clear();
  mock.timers.reset();
  mock.timers.enable({ apis: ["setTimeout", "Date"], now: 1_000_000 });
});

/** Looks that end when the test says what they found. */
function looks() {
  const open: { resolve(found: string[] | null): void; reject(why: string): void }[] = [];
  const news = new NewGamesController({ look: () => new Promise((resolve, reject) => open.push({ resolve, reject })) });
  return { news, open };
}

test("SUL looks once a minute at most, and never twice at the same time", async () => {
  const { news, open } = looks();
  const first = news.look();
  mock.timers.tick(LOOK_AGAIN_MS * 2);
  await news.look();
  assert.equal(open.length, 1, "the first look goes on");
  open[0]!.resolve(null);
  await first;
  mock.timers.tick(LOOK_AGAIN_MS - 1);
  await news.look();
  assert.equal(open.length, 1);
  mock.timers.tick(1);
  void news.look();
  assert.equal(open.length, 2);
});

test("a clock that was set back does not keep SUL from looking", async () => {
  const { news, open } = looks();
  void news.look();
  open[0]!.resolve(null);
  await new Promise(setImmediate);
  mock.timers.setTime(0);
  void news.look();
  assert.equal(open.length, 2);
});

test("only a look that changed something is news, and each new game is handed over once", async () => {
  const { news, open } = looks();
  const look = async (found: string[] | null) => {
    mock.timers.tick(LOOK_AGAIN_MS);
    const done = news.look();
    open.at(-1)!.resolve(found);
    await done;
    return news.getSnapshot().news;
  };
  assert.equal(await look(null), 0);
  assert.equal(await look(["a"]), 1);
  assert.equal(await look([]), 2, "a game has another name or is gone");
  assert.equal(await look(["b", "c"]), 3);
  assert.deepEqual(news.take(), ["a", "b", "c"]);
  assert.deepEqual(news.take(), []);
});

test("a look that takes long is told, a quick one is not", async () => {
  const { news, open } = looks();
  const said: boolean[] = [];
  news.subscribe(() => said.push(news.getSnapshot().slow));
  const quick = news.look();
  mock.timers.tick(SLOW_MS - 1);
  open[0]!.resolve(null);
  await quick;
  mock.timers.tick(LOOK_AGAIN_MS);
  assert.deepEqual(said, []);
  const long = news.look();
  mock.timers.tick(SLOW_MS);
  assert.deepEqual(said, [true]);
  open[1]!.resolve(null);
  await long;
  assert.deepEqual(said, [true, false]);
});

test("a look that fails is not told, because nobody asked for it, and the next one goes on as usual", async () => {
  const { news, open } = looks();
  const first = news.look();
  mock.timers.tick(SLOW_MS);
  open[0]!.reject("scanning needs Windows");
  await first;
  assert.deepEqual(news.getSnapshot(), { wanted: true, slow: false, news: 0 });
  mock.timers.tick(LOOK_AGAIN_MS);
  void news.look();
  assert.equal(open.length, 2);
});

test("the owner can switch it off, and SUL remembers that", async () => {
  const { news, open } = looks();
  news.want(false);
  await news.look();
  assert.equal(open.length, 0);
  assert.equal(looks().news.getSnapshot().wanted, false, "also the next time SUL opens");
  news.want(true);
  assert.equal(open.length, 1, "it looks at once");
  assert.equal(looks().news.getSnapshot().wanted, true);
});

test("without a place to remember it, SUL looks", () => {
  const broken = () => assert.fail("blocked");
  mock.method(localStorage, "getItem", broken);
  mock.method(localStorage, "setItem", broken);
  const { news } = looks();
  assert.equal(news.getSnapshot().wanted, true);
  news.want(false);
  assert.equal(news.getSnapshot().wanted, false);
  mock.restoreAll();
});

test("in a plain browser there is nothing to look for", async () => {
  const news = new NewGamesController(null);
  await news.look();
  assert.deepEqual(news.getSnapshot(), { wanted: true, slow: false, news: 0 });
});

test("up to three new games are named, and never one for adults", () => {
  const four = [steamGame, gogGame, puzzleGame, { ...gogGame, name: "Beta" }];
  assert.equal(describeNew([gogGame]), "New: Alpha.");
  assert.equal(describeNew(four.slice(0, 3)), "New: Helldivers 2, Alpha, Puzzle One.");
  assert.equal(describeNew([adultGame, ...four]), "New: Helldivers 2, Alpha, Puzzle One and 1 more.");
  assert.equal(describeNew([adultGame]), null);
  assert.equal(describeNew([]), null);
});
