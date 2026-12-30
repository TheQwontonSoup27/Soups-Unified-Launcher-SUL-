import { invoke, isTauri } from "@tauri-apps/api/core";
import { has, isList, notUnderstood } from "./shape";

// Wire types. They mirror `src-tauri/src/pictures.rs`, and `src-tauri/src/ipc_tests.rs` pins them from the Rust side.

/** One of the pictures that a game can have. */
export type Which =
  /** It lies in SUL's folder for the pictures of the game. */
  | { from: "own"; file: string }
  | { from: "steam"; file: string }
  | { from: "igdb"; id: string }
  /** The game has it, but it lies somewhere else: older versions of SUL took any file. */
  | { from: "elsewhere" };

export interface Tile {
  which: Which;
  /** What it was made for. Nobody knows that of the owner's own pictures. */
  shows: "upright" | "wide" | "background" | "cover" | "artwork" | "screenshot" | null;
}

export interface PicturesView {
  /** The one that the owner picked, if there still is one. */
  chosen: Which | null;
  /** Where the picture comes from that the game has when the owner picked none. */
  automatic: "steam" | "igdb" | null;
  /** The owner's own first. */
  tiles: Tile[];
  /** How many files in the folder of the game are no pictures that SUL can show. */
  others: number;
  /** Whether there are pictures from IGDB, and if not, why. */
  online: "here" | "no_key" | "left_out" | "unclear" | "nothing";
}

export interface PicturesApi {
  of(gameId: string): Promise<PicturesView>;
  /** One picture, small. Null stands for the one that the game has when the owner picked none. */
  small(gameId: string, which: Which | null): Promise<ArrayBuffer>;
  use(gameId: string, which: Which | null): Promise<PicturesView>;
  /** Puts a picture into the folder of the game, and gives it to the game. */
  add(gameId: string, picture: ArrayBuffer): Promise<PicturesView>;
  /** Shows the folder of the game in Windows' Explorer. */
  openFolder(gameId: string): Promise<void>;
}

/** The largest picture that SUL takes: `MAX_BYTES` in `sul_launcher::pictures`. */
export const MOST_BYTES = 20 * 1024 * 1024;

function expectView(v: unknown): PicturesView {
  const view = v as PicturesView;
  if (has(v, ["chosen", "automatic", "tiles", "others", "online"]) && isList(view.tiles, ["which", "shows"]) && view.tiles.every((tile) => has(tile.which, ["from"]))) return view;
  throw notUnderstood("pictures");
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
  };
}
