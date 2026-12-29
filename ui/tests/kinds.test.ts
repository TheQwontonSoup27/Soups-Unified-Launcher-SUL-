import assert from "node:assert/strict";
import { describe, test } from "node:test";
import { gamesOfKind, kindKey, kindOf, kindsOf, withoutGames } from "../src/lib/kinds";
import type { GameView } from "../src/lib/library";
import { adultGame, gogGame, puzzleGame, steamGame } from "./fixtures";

const ALL: GameView[] = [adultGame, puzzleGame, steamGame, gogGame, { ...puzzleGame, id: "p2" }];
const names = (games: GameView[]) => games.map((g) => g.id);

describe("kinds of games", () => {
  test("a game is of its folder's kind, whoever found it, and else of the place it was found", () => {
    assert.equal(kindOf(puzzleGame), "Puzzle games");
    assert.equal(kindOf({ ...steamGame, kind: "Racing games" }), "Racing games");
    assert.equal(kindOf(steamGame), "Steam");
    assert.equal(kindOf({ ...puzzleGame, kind: null }), "In your folder");
  });

  test("every kind is counted: places first, then the owner's own, and those for adults last", () => {
    const early = { ...adultGame, id: "a2", kind: "Aaa" };
    assert.deepEqual(
      kindsOf([...ALL, early, { ...puzzleGame, id: "b", kind: "Bbb" }]).map((k) => [k.label, k.adult, k.count]),
      [
        ["GOG", false, 1],
        ["Steam", false, 1],
        ["Bbb", false, 1],
        ["Puzzle games", false, 2],
        ["Aaa", true, 1],
        ["Card games", true, 1],
      ],
    );
    assert.deepEqual(kindsOf([]), []);
  });

  test("without a chosen kind every game is shown but those for adults; a kind shows exactly its own, in the same order", () => {
    assert.deepEqual(names(gamesOfKind(ALL, null)), [puzzleGame.id, steamGame.id, gogGame.id, "p2"]);
    const kind = (label: string) => kindsOf(ALL).find((k) => k.label === label)!;
    assert.deepEqual(names(gamesOfKind(ALL, kind("Puzzle games"))), [puzzleGame.id, "p2"]);
    assert.deepEqual(names(gamesOfKind(ALL, kind("Card games"))), [adultGame.id]);
  });

  test("one name for adult games and for others makes two kinds, however it is written", () => {
    const games: GameView[] = [puzzleGame, { ...puzzleGame, id: "x", kind: "puzzle GAMES" }, { ...puzzleGame, id: "y", adult: true }];
    const kinds = kindsOf(games);
    assert.deepEqual(kinds.map((k) => [k.label, k.adult, k.count]), [["Puzzle games", false, 2], ["Puzzle games", true, 1]]);
    assert.deepEqual(names(gamesOfKind(games, kinds[0]!)), [puzzleGame.id, "x"]);
    assert.deepEqual(names(gamesOfKind(games, kinds[1]!)), ["y"]);
    assert.equal(kindKey(" Puzzle Games ", true), kinds[1]!.key, "what was typed in the form finds the kind it made");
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
