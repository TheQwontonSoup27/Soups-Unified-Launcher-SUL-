import assert from "node:assert/strict";
import { describe, test } from "node:test";
import { writeDate } from "../src/lib/hours";
import { factsOf, type StorePage } from "../src/lib/storePage";
import { storePage } from "./fixtures";
import { onlinePage } from "./online-fake";

/** The words of one row. */
const row = (title: string, page: Partial<StorePage>): string | undefined => factsOf(storePage(page)).find(([name]) => name === title)?.[1];
const can = (title: string, ...features: number[]): string | undefined => row(title, { features });

describe("what Steam's store says about a game", () => {
  test("nothing is said about what Steam does not say", () => {
    assert.deepEqual(factsOf(storePage()), []);
  });

  test("it says with whom one can play", () => {
    assert.equal(can("Players", 2), "Single player");
    assert.equal(can("Players", 36, 38, 2), "Single player, online co-op, online PvP");
    assert.equal(can("Players", 48, 39, 47, 37), "LAN co-op, shared or split screen co-op, LAN PvP, shared or split screen PvP");
    assert.equal(can("Players", 20, 27, 44), "MMO, cross-platform multiplayer, Remote Play Together");
  });

  test("a general word is there only when Steam has no better one", () => {
    assert.equal(can("Players", 1), "Multiplayer");
    assert.equal(can("Players", 1, 2), "Single player, multiplayer");
    assert.equal(can("Players", 1, 9), "Co-op");
    assert.equal(can("Players", 1, 9, 49, 24), "Co-op, PvP, shared or split screen");
    assert.equal(can("Players", 1, 9, 38), "Online co-op");
    assert.equal(can("Players", 1, 49, 24, 37), "Shared or split screen PvP");
    assert.equal(can("Players", 1, 20), "MMO");
    // These two say how friends can join, and not what they do together.
    assert.equal(can("Players", 1, 27, 44), "Multiplayer, cross-platform multiplayer, Remote Play Together");
  });

  test("some games need the internet also when one plays alone", () => {
    assert.equal(row("Players", { features: [2], needs_internet: true }), "Single player, needs the internet also when you play alone");
  });

  describe("how many can play, in the words of the game's own description", () => {
    const says = (text: string, about: string | null = null, features = [38]): string | undefined => row("How many", { features, about, text })?.replace(/^Its description says /, "");

    test("as many ways as there are to say it", () => {
      const ways = {
        "A 4 player online co-op horror.": "“4 player”",
        "For 1-10 players, set in a swamp of soup.": "“1-10 players”",
        "For 1–8 players": "“1–8 players”",
        "An online game with up to 6 players.": "“up to 6 players”",
        "A [b]Four-Player[/b] co-op cook-off": "“Four-Player”",
        "for one to four players": "“one to four players”",
        "Alone, or with up to three friends!": "“up to three friends”",
        "Hot 5v5 kitchens and 100-player buffets": "“5v5”, “100-player”",
        "Servers for 2+ players": "“2+ players”",
      };
      for (const [text, quote] of Object.entries(ways)) assert.equal(says(text), quote, text);
    });

    test("other numbers are left alone", () => {
      const others = ["10,500 players like it", "3 million players", "Player 2 joins", "1 player", "the story of two friends", "a 2.5 player game", "4 playerless rooms", "v5v5v5"];
      for (const text of others) assert.equal(says(text), undefined, text);
      assert.equal(says("up to 4 players", null, [2]), undefined, "nobody can join");
    });

    test("both texts are read, and the same is said only once", () => {
      assert.equal(says("Up to 8 players. 2-player duels.", "A game for up to 8 players"), "“up to 8 players”, “2-player”");
      assert.equal(says("4 player co-op, a 4-Player mode, 4 players", null), "“4 player”");
      assert.equal(says("2 players, 3 players, 4 players, 5 players", null), "“2 players”, “3 players”, “4 players”", "a few are enough");
    });
  });

  test("it says how well a controller works", () => {
    assert.equal(row("Controller", { controller: "full" }), "Full support");
    assert.equal(row("Controller", { controller: "partial", features: [55, 56, 58, 60] }), "Partial support, recommended, PlayStation 4 controller, PlayStation 5 controller");
    assert.equal(can("Controller", 55, 57), "PlayStation 4 controller, PlayStation 5 controller", "with a cable");
    assert.equal(can("Controller", 56, 58), "PlayStation 4 controller, PlayStation 5 controller", "without one");
    assert.equal(can("Controller", 52), "VR controllers");
    // Worth knowing, but only for a game about which Steam says anything.
    assert.equal(can("Controller", 2), "Steam names none");
  });

  test("it says what the game works with", () => {
    assert.equal(row("Works with", { systems: ["windows"] }), "Windows");
    const all = row("Works with", { systems: ["windows", "macos", "linux", "amiga"], deck: "verified", machine: "playable", frame: "unsupported" });
    assert.equal(all, "Windows, macOS, Linux, Steam Deck (verified), Steam Machine (playable), Steam Frame (not supported)");
    assert.equal(can("Works with", 31, 61), "VR headsets, HDR screens");
    assert.equal(can("Works with", 53), "VR headsets", "the other number for it");
    assert.equal(can("Works with", 31, 53, 54), "VR headsets (needed)");
  });

  test("it says what else the game has, in the order that matters", () => {
    assert.equal(can("Also has", 8, 35, 29, 25, 62, 30, 23, 22), "Achievements, Steam Cloud, Workshop, leaderboards, Family Sharing, trading cards, in-app purchases, Valve Anti-Cheat");
    assert.equal(can("Also has", 41, 43), "Remote Play on a phone, Remote Play on a TV");
    assert.equal(can("Also has", 30, 51), "Workshop", "Steam has two numbers for it");
    assert.equal(can("Also has", 9999), undefined, "a number that is new");
  });

  test("it says what makes the game easier to play", () => {
    assert.equal(can("Accessibility", 13, 65, 78), "Adjustable difficulty, subtitle options, captions");
  });

  test("the languages that are spoken come first", () => {
    const languages = (...of: [string, boolean][]) => row("Languages", { languages: of.map(([name, voices]) => ({ name, voices })) });
    assert.equal(languages(["english", true]), "English");
    assert.equal(languages(["english", false], ["koreana", false]), "English, Korean");
    assert.equal(languages(["german", false], ["english", true], ["schinese", false], ["japanese", true]), "English, Japanese; only as text: German, Chinese (simplified)");
    assert.equal(languages(["brazilian", false], ["latam", false], ["klingon", false]), "Portuguese (Brazil), Spanish (Latin America), Klingon");
  });

  test("a publisher is named when it is somebody else", () => {
    const of = (developers: string[], publishers: string[]) => factsOf(storePage({ developers, publishers }));
    assert.deepEqual(of(["Ladle Works", "Spoon"], ["Big Bowl"]), [
      ["Made by", "Ladle Works, Spoon"],
      ["Published by", "Big Bowl"],
    ]);
    assert.deepEqual(of(["Spoon"], ["Spoon"]), [["Made by", "Spoon"]]);
    assert.deepEqual(of([], ["spoon"]), [["Published by", "spoon"]], "a name stays as it is");
  });

  test("it says when the game came out", () => {
    const noon = new Date(2024, 2, 14, 12).getTime() / 1000;
    assert.match(row("Came out", { out: noon })!, /^(Mar 14|14 Mar),? 2024$/);
  });

  test("it says what players and critics think", () => {
    const reviews = (score: number, percent: number) => row("Reviews", { reviews: { score, percent } });
    assert.equal(reviews(9, 97), "Overwhelmingly positive: 97 of 100 recommend it");
    assert.equal(reviews(5, 60), "Mixed: 60 of 100 recommend it");
    assert.equal(reviews(1, 9), "Overwhelmingly negative: 9 of 100 recommend it");
    assert.equal(row("Critics", { critics: 85 }), "85 of 100 on Metacritic");
  });
});

describe("what IGDB adds to it", () => {
  const players = (about: object) => onlinePage({ players: about as never });

  test("a game that Steam does not know has only what IGDB says", () => {
    const page = onlinePage({ modes: ["Singleplayer", "Co-op"], developers: ["Ladle"], publishers: ["Ladle", "Spoon"], players: { online_coop: 4 } as never });
    assert.deepEqual(factsOf(null, page), [
      ["Players", "Singleplayer, Co-op"],
      ["How many", "Up to 4 online in co-op"],
      ["Made by", "Ladle"],
      ["Published by", "Spoon"],
    ]);
    assert.deepEqual(factsOf(null, null), []);
  });

  test("what Steam says is not said again in other words", () => {
    const steam = storePage({ features: [38], developers: ["Ladle Works"], publishers: ["Spoon Inc."], out: 1_700_000_000 });
    const both = factsOf(steam, onlinePage({ modes: ["Co-op"], developers: ["Ladle"], publishers: ["Spoon"], out: 1_600_000_000 }));
    assert.deepEqual(
      both.filter(([title]) => title !== "How many"),
      factsOf(steam),
    );
  });

  test("how many can play is said by both", () => {
    const steam = storePage({ features: [38], text: "For 1-4 players" });
    const say = (igdb: Parameters<typeof factsOf>[1], page: StorePage | null = steam) => factsOf(page, igdb).find(([title]) => title === "How many")?.[1];
    assert.equal(say(null), "Its description says “1-4 players”");
    assert.equal(say(players({ online_coop: 4 })), "Up to 4 online in co-op; its description says “1-4 players”");
    assert.equal(say(players({}), storePage({ features: [38] })), "IGDB does not say it");
    assert.equal(say(players({}), storePage({ features: [2] })), undefined, "nobody can join");
    assert.equal(say(onlinePage({ modes: ["Singleplayer"] }), null), undefined);
    assert.equal(say(onlinePage({ modes: ["Singleplayer", "Multiplayer"] }), null), "IGDB does not say it");
  });

  test("the day on which a game came out is the same everywhere", () => {
    const said = ["America/Los_Angeles", "Asia/Tokyo"].map((place) => {
      process.env.TZ = place;
      return factsOf(null, onlinePage({ out: Date.UTC(2020, 8, 13) / 1000 }));
    });
    delete process.env.TZ;
    assert.deepEqual(said[0], [["Came out", writeDate("2020-09-13")]]);
    assert.deepEqual(said[1], said[0]);
  });
});
