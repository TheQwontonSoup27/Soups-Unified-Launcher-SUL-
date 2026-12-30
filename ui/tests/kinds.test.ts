import assert from "node:assert/strict";
import { describe, test } from "node:test";
import { ADULT, gamesOfKind, kindOf, kindsOf, withoutGames } from "../src/lib/kinds";
import type { GameSource, GameView } from "../src/lib/library";
import { adultGame, gogGame, puzzleGame, steamGame } from "./fixtures";

const ALL: GameView[] = [adultGame, puzzleGame, steamGame, gogGame, { ...puzzleGame, id: "p2" }];
const names = (games: GameView[]) => games.map((g) => g.id);

describe("kinds of games", () => {
  test("a game is of the place it was found in, whatever its folder holds, and one for adults is NSFW wherever it is", () => {
    assert.equal(kindOf(steamGame), "Steam");
    assert.equal(kindOf(puzzleGame), "In your folder");
    assert.equal(kindOf({ ...steamGame, kind: "Racing games" }), "Steam");
    assert.deepEqual([kindOf(adultGame), kindOf({ ...steamGame, adult: true })], [ADULT, ADULT]);
  });

  test("every kind is counted: the owner's folders, Steam, the other places, and NSFW last", () => {
    const more: GameView[] = [{ ...adultGame, id: "a2", kind: "Aaa" }, { ...gogGame, id: "d", source: "drive_scan" }, { ...gogGame, id: "r", source: "registry" }];
    assert.deepEqual(kindsOf([...more, ...ALL]), [
      { label: "In your folder", count: 2 },
      { label: "Steam", count: 1 },
      { label: "GOG", count: 1 },
      { label: "Installed program", count: 1 },
      { label: "Found on a drive", count: 1 },
      { label: ADULT, count: 2 },
    ]);
    assert.deepEqual(kindsOf([]), []);
  });

  /** A game of another launcher, found there. */
  const of = (launcher: string | null, source: GameSource = "drive_scan", id = `${launcher}`): GameView => ({ ...gogGame, id, source, launcher });

  test("a game of another launcher has the name of that launcher, wherever it was found", () => {
    assert.deepEqual([kindOf(of("Epic Games")), kindOf(of("Battle.net", "registry"))], ["Epic Games", "Battle.net"]);
    assert.equal(kindOf({ ...of("Epic Games"), adult: true }), ADULT);
  });

  test("the other launchers come after Steam and GOG, by their names, and one that has no game to show has no button", () => {
    const games = [of("Xbox"), of(null), of("itch.io"), of("Epic Games"), of("Epic Games", "registry", "e2"), of(null, "registry"), { ...of("Riot Games"), adult: true }];
    assert.deepEqual(kindsOf([...games, ...ALL]), [
      { label: "In your folder", count: 2 },
      { label: "Steam", count: 1 },
      { label: "GOG", count: 1 },
      { label: "Epic Games", count: 2 },
      { label: "itch.io", count: 1 },
      { label: "Xbox", count: 1 },
      { label: "Installed program", count: 1 },
      { label: "Found on a drive", count: 1 },
      { label: ADULT, count: 2 },
    ]);
    assert.deepEqual(names(gamesOfKind(games, "Epic Games")), ["Epic Games", "e2"]);
  });

  test("GOG has one button, whether its games came with its launcher or with its own installers", () => {
    assert.deepEqual(kindsOf([gogGame, of("GOG", "registry")]), [{ label: "GOG", count: 2 }]);
  });

  test("without a chosen kind every game is shown but those for adults; a kind shows exactly its own, in the same order", () => {
    assert.deepEqual(names(gamesOfKind(ALL, null)), [puzzleGame.id, steamGame.id, gogGame.id, "p2"]);
    assert.deepEqual(names(gamesOfKind(ALL, "In your folder")), [puzzleGame.id, "p2"]);
    assert.deepEqual(names(gamesOfKind(ALL, ADULT)), [adultGame.id]);
  });

  test("a game that was just marked, or is no longer, stays where it was, and its kind keeps its button", () => {
    assert.deepEqual(names(gamesOfKind(ALL, null, [adultGame.id])), names(ALL));
    assert.deepEqual(names(gamesOfKind(ALL, "Steam", [gogGame.id])), [steamGame.id, gogGame.id]);
    assert.deepEqual(kindsOf([steamGame, puzzleGame], "GOG"), [
      { label: "In your folder", count: 1 },
      { label: "Steam", count: 1 },
      { label: "GOG", count: 0 },
    ]);
  });

  describe("a panel's state without the hidden games", () => {
    const hidden = [{ ...adultGame, id: "game-1", name: "Grown Up", install_dir: "E:\\Mine\\GrownUp" }];
    const state = {
      view: {
        builds: [{ game_id: "game-1", id: "game-1-original-1" }, { game_id: "game-12", id: "game-12-original-1" }],
        recipes: [{ recipe: { game_id: "game-1" } }, { recipe: { game_id: "other" } }],
        interrupted: [{ op: "import", detail: "game-1-legacy-2 was being copied" }, { op: "import", detail: "other-legacy-2 was being copied" }],
        ready: true,
      },
      notice: null as string | null,
      error: null as string | null,
      busy: "import",
    };

    test("what is about one of them is left out, whatever it is, and nothing else", () => {
      assert.deepEqual(withoutGames(state, hidden), {
        ...state,
        view: {
          builds: [{ game_id: "game-12", id: "game-12-original-1" }],
          recipes: [{ recipe: { game_id: "other" } }],
          interrupted: [{ op: "import", detail: "other-legacy-2 was being copied" }],
          ready: true,
        },
      });
      assert.equal(withoutGames(state, []), state, "nothing hidden: the same object, so nothing is drawn again");
      assert.equal(withoutGames({ ...state, view: null }, hidden).view, null);
    });

    test("a message that names one of them is not shown", () => {
      const said = (message: string) => {
        const { notice, error } = withoutGames({ ...state, notice: message, error: message }, hidden);
        return [notice !== null, error !== null];
      };
      assert.deepEqual(said("Saved."), [true, true]);
      assert.deepEqual(said("Build game-1-original-1 ended normally."), [false, false]);
      assert.deepEqual(said("Build game-12-original-1 ended normally."), [true, true]);
      assert.deepEqual(said("Copied Grown Up into “Main”."), [false, true], "a problem is not kept from the owner because of a word in it");
      assert.deepEqual(said("E:\\Mine\\GrownUp\\a.pak could not be read"), [true, false]);
    });
  });
});
