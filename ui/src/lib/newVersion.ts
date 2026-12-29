import { invoke, isTauri } from "@tauri-apps/api/core";
import { has, notUnderstood } from "./shape";
import { showInSteam, type SteamPage } from "./steam";

/**
 * Whether the newest version of a game is on this PC. `waiting` means that Steam still has to load it, and how many bytes that is,
 * or null when Steam has not said so. Mirrors `sul_launcher::registry::NewestHere` (serde).
 */
export type NewestHere = "installed" | { waiting: number | null };

export interface NewVersionApi {
  /** Null when Steam's files do not say so. */
  here(gameId: string): Promise<NewestHere | null>;
  show(appId: number, page: SteamPage): Promise<void>;
}

const isNewestHere = (answer: unknown): answer is NewestHere => answer === "installed" || has(answer, ["waiting"]);

/** The real backend, or null in a plain browser where there is none. */
export function tauriNewVersionApi(): NewVersionApi | null {
  if (!isTauri()) return null;
  return {
    here: async (gameId) => {
      const answer = await invoke<unknown>("newest_version", { gameId });
      if (answer !== null && !isNewestHere(answer)) throw notUnderstood("newest version");
      return answer;
    },
    show: showInSteam,
  };
}
