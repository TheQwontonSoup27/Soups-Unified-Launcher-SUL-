import { describe, test } from "node:test";
import assert from "node:assert/strict";
import { COMMON, FAVORITES, categoriesAmong, categoriesIn, filterSummary, narrow, offered, whoSays, type Choice, type WhoSays } from "../src/lib/categories";
import type { CatalogueView } from "../src/lib/catalogue";
import type { GameView } from "../src/lib/library";
import { adultGame, gogGame, puzzleGame, steamGame } from "./fixtures";

const STEAM = steamGame.id;
const GOG = gogGame.id;
const PUZZLE = puzzleGame.id; // Its folder is of the kind "Puzzle games".

/** What the owner gave to games, by their ids, and what Steam says about some. */
const says = (given: Record<string, string[]>, steam: Record<string, string[]> = {}) => {
  const view: CatalogueView = { categories: [], entries: Object.entries(given).map(([game_id, categories]) => ({ game_id, categories })) };
  return whoSays(view, steam);
};
/** What is said about these games while this is pressed. */
const narrowed = (games: GameView[], who: WhoSays, pressed: string[] = [], held: Choice["held"] = null, kind: string | null = null) => narrow(games, who, { pressed, held }, kind);

describe("which categories a game has", () => {
  test("those the owner gave it, that of its folder and Steam's, each only once and as the owner spells it", () => {
    const { given, itself, own, all } = says({ [PUZZLE]: ["rpg", "Zen"], [STEAM]: ["Co-op"] }, { [STEAM]: ["Action", "CO-OP"], [PUZZLE]: ["RPG", "puzzle GAMES"] });
    assert.deepEqual(given(puzzleGame), ["rpg", "Zen"]);
    assert.deepEqual(itself(puzzleGame), ["Puzzle games", "RPG"], "it has these whatever the owner gives it");
    assert.deepEqual(own(puzzleGame), ["rpg", "Zen", "Puzzle games"]);
    assert.deepEqual(all(puzzleGame), ["rpg", "Zen", "Puzzle games"]);
    assert.deepEqual(own(steamGame), ["Co-op"]);
    assert.deepEqual(all(steamGame), ["Co-op", "Action"]);
    assert.deepEqual(all(gogGame), []);
  });

  test("without an answer from the app there is still that of the folder", () => {
    const { given, all } = whoSays(null, {});
    assert.deepEqual([given(puzzleGame), all(puzzleGame), all(steamGame)], [[], ["Puzzle games"], []]);
  });

  test("among some games they are listed by name, each with the games that have it, and a game counts once", () => {
    const { all } = says({ [STEAM]: ["RPG", "co-op"], [GOG]: ["Zen", "rpg"], [PUZZLE]: ["Late"] });
    assert.deepEqual(categoriesAmong([steamGame, gogGame], all), [
      { name: "co-op", games: [STEAM] },
      { name: "RPG", games: [STEAM, GOG] },
      { name: "Zen", games: [GOG] },
    ]);
    assert.deepEqual(categoriesAmong([steamGame], () => ["Puzzle", "PUZZLE"]), [{ name: "Puzzle", games: [STEAM] }]);
    // The app tells "É" from "é", so the page must not take two such categories for one.
    assert.deepEqual(categoriesAmong([steamGame], () => ["Été", "été", "ÉTÉ"]).length, 3);
  });

  test("typed ones are split at commas, and one that is in use already keeps its spelling", () => {
    assert.deepEqual(categoriesIn("  Co-op ", []), ["Co-op"]);
    assert.deepEqual(categoriesIn("rpg, Open world ,, RPG , ", ["RPG", "Zen"]), ["RPG", "Open world"]);
    assert.deepEqual(categoriesIn(" , ", ["RPG"]), []);
  });
});

describe("the row of buttons that narrows the games down", () => {
  const GAMES = [steamGame, gogGame, puzzleGame];
  const row = (now: ReturnType<typeof narrow>) => now.row.map((b) => `${b.pressed ? "x " : ""}${b.name} ${b.left}`);

  test("the owner's own come first, then Steam's, and of each the one that the most games have", () => {
    const now = narrowed(GAMES, says({ [GOG]: ["Zen"] }, { [STEAM]: ["Action", "Co-op"], [GOG]: ["Co-op"] }));
    assert.deepEqual(row(now), ["Puzzle games 1", "Zen 1", "Co-op 2", "Action 1"]);
    assert.deepEqual(now.shown, GAMES);
  });

  test("several leave the games that have all of them, and each button says how many it would leave", () => {
    const who = says({ [STEAM]: ["RPG", "Co-op"], [GOG]: ["rpg", "Zen"] });
    const now = narrowed(GAMES, who, ["rpg"]);
    assert.deepEqual(now.shown, [steamGame, gogGame]);
    assert.deepEqual(row(now), ["x RPG 2", "Co-op 1", "Puzzle games 0", "Zen 1"]);
    assert.deepEqual(narrowed(GAMES, who, ["RPG", "Zen"]).shown, [gogGame]);
  });

  test("one that none of these games has narrows nothing down and is not named", () => {
    const now = narrowed([steamGame, gogGame], says({ [STEAM]: ["RPG"], [adultGame.id]: ["Late"] }), ["Late"]);
    assert.deepEqual([now.shown, now.chosen, row(now)], [[steamGame, gogGame], [], ["RPG 1"]]);
  });

  test("the favorites have a button of their own, which can be pressed before there are any", () => {
    const who = says({ [STEAM]: ["favorites", "RPG"], [GOG]: ["RPG"] });
    const now = narrowed(GAMES, who, [FAVORITES]);
    assert.deepEqual(now.shown, [steamGame]);
    assert.deepEqual(now.favorites, { left: 1, pressed: true });
    assert.deepEqual(row(now), ["RPG 1", "Puzzle games 0"], "it is not among the others, and they count in it");
    const none = narrowed([gogGame], who, [FAVORITES]);
    assert.deepEqual([none.shown, none.chosen, none.favorites], [[], [FAVORITES], { left: 0, pressed: true }]);
  });

  test("a game that is held stays with what was pressed, even when it lost it, but only while the same kind is chosen", () => {
    const games = [steamGame, gogGame];
    const who = says({ [GOG]: ["Zen"] }, { [GOG]: ["Action"] });
    const held = { kind: "NSFW", ids: [STEAM], chosen: ["RPG"] };
    const now = narrowed(games, who, ["RPG"], held, "NSFW");
    assert.deepEqual(now.shown, [steamGame]);
    assert.deepEqual(row(now), ["Zen 0", "x RPG 0", "Action 0"], "it still stands among the owner's own");
    // Nothing of the games for adults may be left on the page then.
    const other = narrowed(games, who, ["RPG"], held);
    assert.deepEqual([other.shown, other.chosen, row(other)], [games, [], ["Zen 1", "Action 1"]]);
  });
});

describe("the categories that a game is offered", () => {
  test("those of the other games and some common ones, each once and by name, without the favorites", () => {
    const { own } = says({ [STEAM]: ["puzzle", "Zen", "Favorites"] });
    const { usual, adult } = offered([steamGame, gogGame], own);
    assert.deepEqual(usual, [...COMMON.filter((name) => name !== "Puzzle"), "puzzle", "Zen"].sort((a, b) => a.localeCompare(b)));
    assert.ok(usual.includes("Visual Novel"), "whether a game is one has nothing to do with whether it is for adults");
    assert.deepEqual(adult, []);
  });

  test("one that only games for adults have stands apart, and one that others have too does not", () => {
    const { own } = says({ [STEAM]: ["Zen"], [adultGame.id]: ["zen", "Late", "RPG"] });
    const { usual, adult } = offered([steamGame, adultGame], own);
    assert.deepEqual(adult, ["Card games", "Late"]);
    assert.ok(usual.includes("Zen") && !usual.includes("Late"));
  });
});

test("the sentence above the games says what narrows them down, and is nothing when nothing does", () => {
  assert.equal(filterSummary("", [], 2, 2), null);
  assert.equal(filterSummary("   ", [], 2, 2), null);
  // The wording for a search alone is the one the page always had.
  assert.equal(filterSummary(" alp ", [], 1, 2), "Showing 1 of 2 games matching “alp”.");
  assert.equal(filterSummary("zzz", [], 0, 2), "No games match “zzz”.");
  assert.equal(filterSummary("", ["RPG"], 1, 2), "Showing 1 of 2 games in “RPG”.");
  assert.equal(filterSummary("", ["RPG", "Co-op"], 1, 2), "Showing 1 of 2 games in “RPG” and “Co-op”.");
  assert.equal(filterSummary("", ["A", "B", "C"], 0, 2), "No games are in “A”, “B” and “C”.");
  assert.equal(filterSummary("alp", ["RPG"], 1, 2), "Showing 1 of 2 games matching “alp” in “RPG”.");
  assert.equal(filterSummary("alp", ["RPG"], 0, 2), "No games match “alp” in “RPG”.");
  assert.equal(filterSummary("", ["RPG", FAVORITES], 1, 2), "Showing 1 of 2 games in “RPG” and your favorites.");
  assert.equal(filterSummary("alp", [FAVORITES], 0, 2), "No games match “alp” in your favorites.");
  assert.equal(filterSummary("", [FAVORITES], 0, 2), "None of these games is a favorite yet. The star on a game makes it one.");
});
