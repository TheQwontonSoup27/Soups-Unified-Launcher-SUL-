import type { Compatibility, FeatureId, FeatureRowView, GameView, LibraryApi, MatrixView } from "../src/lib/library";
import type { StorePage } from "../src/lib/storePage";

export const MB = 1024 ** 2;
export const GB = 1024 ** 3;

export const steamGame: GameView = {
  id: "steam-553850",
  name: "Helldivers 2",
  install_dir: "D:\\SteamLibrary\\steamapps\\common\\Helldivers 2",
  source: "steam",
  store_id: "553850",
  publisher: null,
  launcher: null,
  steam_app_id: 553850,
  present: true,
  headline: "not_investigated",
  kind: null,
  adult: false,
  adult_by_owner: false,
};

export const gogGame: GameView = {
  id: "gog-1",
  name: "Alpha",
  install_dir: "D:\\GOG Games\\Alpha",
  source: "gog",
  store_id: "1",
  publisher: "Alpha Studio",
  launcher: null,
  steam_app_id: null,
  present: true,
  headline: "unsupported",
  kind: null,
  adult: false,
  adult_by_owner: false,
};

/** Two games of folders the owner added, one of them for adults. */
export const puzzleGame: GameView = {
  id: "lib-puzzle-1",
  name: "Puzzle One",
  install_dir: "E:\\Mine\\Puzzles\\PuzzleOne-1.0-pc",
  source: "folder",
  store_id: null,
  publisher: null,
  launcher: null,
  steam_app_id: null,
  present: true,
  headline: "unsupported",
  kind: "Puzzle games",
  adult: false,
  adult_by_owner: false,
};

export const adultGame: GameView = { ...puzzleGame, id: "lib-grown-up-1", name: "Grown Up", install_dir: "E:\\Mine\\Cards\\GrownUp-1.0-pc", kind: "Card games", adult: true };

/** What Steam's store says about a game: nothing but this. */
export const storePage = (page: Partial<StorePage> = {}): StorePage => ({
  about: null,
  text: null,
  tags: [],
  features: [],
  controller: null,
  systems: [],
  deck: null,
  machine: null,
  frame: null,
  needs_internet: false,
  languages: [],
  developers: [],
  publishers: [],
  out: null,
  reviews: null,
  critics: null,
  ...page,
});

/** A library that lists these games and can mark them for adults, and does nothing else, for tests of other parts of the page. */
export function aLibrary(games: GameView[]): LibraryApi {
  const notUsed = async () => Promise.reject("not used here");
  return {
    list: async () => games,
    scan: async () => ({ games, added: 0, updated: 0, returned: 0, missing: 0 }),
    markAdult: async (id, adult) => {
      const game = games.find((g) => g.id === id)!;
      return { ...game, adult, adult_by_owner: adult !== game.adult };
    },
    matrix: notUsed,
    tick: notUsed,
    play: notUsed,
    start: notUsed,
    programs: notUsed,
    running: async () => [],
  };
}

export const FEATURES: Array<[FeatureId, string]> = [
  ["save_isolation", "Save isolation"],
  ["config_override", "Config override"],
  ["steam_headless", "Steam headless launch"],
  ["controller_remap", "Controller remapping"],
  ["overlay", "Console overlay"],
  ["discord_rpc", "Discord Rich Presence"],
  ["mods", "Mods"],
  ["diagnostics", "Diagnostics"],
];

/** A matrix as the core produces it: Steam headless is not applicable to a game that is not from Steam. */
export function matrixFor(game: GameView, ticked: FeatureId[] = []): MatrixView {
  const rows: FeatureRowView[] = FEATURES.map(([feature, label]) => {
    const notApplicable = feature === "steam_headless" && game.source !== "steam";
    const compatibility: Compatibility = notApplicable ? "not_applicable" : "unverified";
    return {
      feature,
      label,
      enabled: ticked.includes(feature),
      compatibility,
      status: notApplicable ? "unsupported" : "not_investigated",
      can_enable: !notApplicable,
      note: notApplicable ? "Steam titles only" : null,
    };
  });
  return { game_id: game.id, game_name: game.name, headline: game.headline, rows };
}

