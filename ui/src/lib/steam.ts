import { invoke } from "@tauri-apps/api/core";

/** What Steam can show of a game: where it can be moved and checked, or what is new in its last version. */
export type SteamPage = "properties" | "news";

export const showInSteam = (appId: number, page: SteamPage): Promise<void> => invoke<void>("show_in_steam", { appId, page });
