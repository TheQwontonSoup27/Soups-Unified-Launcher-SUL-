import { invoke, isTauri } from "@tauri-apps/api/core";
import { expectHits, type Hit } from "./online";
import { has, isList, notUnderstood } from "./shape";

// Wire types. They mirror `src-tauri/src/pictures.rs` and `sul_net::FanArt`, and `src-tauri/src/ipc_tests.rs` pins them from the Rust side.

/** One of the pictures that a game can have. */
export type Which =
  /** It lies in SUL's folder for the pictures of the game. */
  | { from: "own"; file: string }
  | { from: "steam"; file: string }
  | { from: "igdb"; id: string }
  /** From SteamGridDB, by its number there. */
  | { from: "fan_art"; id: number }
  /** The game has it, but it lies somewhere else: older versions of SUL took any file. */
  | { from: "elsewhere" };

export interface Tile {
  which: Which;
  /** What it was made for. Nobody knows that of the owner's own pictures, and only SteamGridDB of the fan art. */
  shows: "upright" | "wide" | "background" | "cover" | "artwork" | "screenshot" | null;
}

export interface PicturesView {
  /** The one that the owner picked, if there still is one. */
  chosen: Which | null;
  /** Where the picture comes from that the game has when the owner picked none. */
  automatic: "steam" | "igdb" | null;
  /** The owner's own first, and last the fan art that the game had once. */
  tiles: Tile[];
  /** How many files in the folder of the game are no pictures that SUL can show. */
  others: number;
  /** Whether there are pictures from IGDB, and if not, why. */
  online: "here" | "no_key" | "left_out" | "unclear" | "nothing";
}

/** A game on SteamGridDB. */
export interface FanGame {
  id: number;
  name: string;
  /** In seconds since 1970. */
  out: number | null;
}

export interface FanPicture {
  id: number;
  shows: "square" | "upright" | "wide";
}

/** What SteamGridDB has for one game. */
export type FanArt =
  | { state: "not_asked"; why: "no_key" | "left_out" }
  /** `game` is null when it was found by its number in Steam. With `more` there can be more pictures. */
  | { state: "known"; game: FanGame | null; chosen: boolean; pictures: FanPicture[]; more: boolean }
  /** The owner has to say which one it is. */
  | { state: "several"; hits: Hit[] }
  | { state: "unknown" };

export interface PicturesApi {
  of(gameId: string): Promise<PicturesView>;
  /** One picture, small. Null stands for the one that the game has when the owner picked none. */
  small(gameId: string, which: Which | null): Promise<ArrayBuffer>;
  use(gameId: string, which: Which | null): Promise<PicturesView>;
  /** Puts a picture into the folder of the game, and gives it to the game. */
  add(gameId: string, picture: ArrayBuffer): Promise<PicturesView>;
  /** Shows the folder of the game in Windows' Explorer. */
  openFolder(gameId: string): Promise<void>;
  /** The first pictures, or `more` of them than were offered until now. */
  fanArt(gameId: string, more: boolean): Promise<FanArt>;
  /** The games that SteamGridDB finds for a name. */
  fanGames(name: string): Promise<Hit[]>;
  /** Which game there it is; null when SUL is to find it by itself. */
  chooseFanGame(gameId: string, fanId: number | null): Promise<FanArt>;
}

/** The largest picture that SUL takes: `MAX_BYTES` in `sul_launcher::pictures`. */
export const MOST_BYTES = 20 * 1024 * 1024;

function expectView(v: unknown): PicturesView {
  const view = v as PicturesView;
  if (has(v, ["chosen", "automatic", "tiles", "others", "online"]) && isList(view.tiles, ["which", "shows"]) && view.tiles.every((tile) => has(tile.which, ["from"]))) return view;
  throw notUnderstood("pictures");
}

function expectFanArt(answer: unknown): FanArt {
  const art = answer as FanArt;
  if (!has(answer, ["state"])) throw notUnderstood("fan art");
  if (art.state === "several") expectHits(art.hits);
  if (art.state === "known") {
    const { game, pictures } = art;
    const whole = has(art, ["game", "chosen", "more"]) && (game === null || has(game, ["id", "name", "out"])) && isList(pictures, ["id", "shows"]);
    if (!whole) throw notUnderstood("fan art");
  }
  return art;
}

/** The desktop app, or null in a plain browser. */
export function tauriPicturesApi(): PicturesApi | null {
  if (!isTauri()) return null;
  return {
    of: async (gameId) => expectView(await invoke("pictures_of", { gameId })),
    small: (gameId, which) => invoke<ArrayBuffer>("picture_small", { gameId, which }),
    use: async (gameId, which) => expectView(await invoke("picture_use", { gameId, which })),
    // As it is, and not as JSON: that would take seconds for a large one.
    add: async (gameId, picture) => expectView(await invoke("picture_add", picture, { headers: { "game-id": gameId } })),
    openFolder: (gameId) => invoke<void>("pictures_open_folder", { gameId }),
    fanArt: async (gameId, more) => expectFanArt(await invoke("fan_art_of", { gameId, more })),
    fanGames: async (name) => expectHits(await invoke("fan_art_search", { name })),
    chooseFanGame: async (gameId, fanId) => expectFanArt(await invoke("fan_art_choose", { gameId, fanId })),
  };
}
