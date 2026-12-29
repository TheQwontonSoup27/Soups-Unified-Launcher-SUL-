import { invoke, isTauri } from "@tauri-apps/api/core";
import { messageOf } from "./library";
import { formatBytes } from "./manager";

/** The category that keeps which games are on the warm-up list. */
export const WARM_LIST = "Warm-up";

/** How often a warm-up is asked how far it is. */
export const WARM_POLL_MS = 1000;

/** How far one game of a warm-up is. Sizes are bytes. */
export interface WarmGame {
  game_id: string;
  read: number;
  /** How much of it is to be read. 0 while SUL is still looking which files there are. */
  total: number;
  /** What does not fit into the free memory. */
  left_out: number;
}

/**
 * How the warm-up is going. Mirrors `sul_launcher::warm::WarmView` (serde), whose test pins these names. There is one warm-up
 * at a time, of one game or several. Speeds are bytes a second.
 */
export type WarmView =
  | { state: "idle" }
  | { state: "reading"; games: WarmGame[] }
  | { state: "ready"; games: WarmGame[]; skipped: number; first_speed: number; speed_now: number; ended_unix: number }
  | { state: "stopped"; games: WarmGame[]; why: "asked" | "game_started" }
  | { state: "failed"; games: WarmGame[]; message: string };

/** One that was at least begun. */
export type WarmRun = Exclude<WarmView, { state: "idle" }>;

export interface WarmApi {
  /** The ids of the games a warm-up helps: those that are not on a solid drive. */
  games(): Promise<string[]>;
  view(): Promise<WarmView>;
  start(gameIds: string[]): Promise<WarmView>;
  stop(): Promise<WarmView>;
}

const UNEXPECTED = "The app sent warm-up data in a shape this page does not understand, so it was not used.";

/** A wrong shape would otherwise crash the page. */
function expectView(v: unknown): WarmView {
  if (typeof v !== "object" || v === null || !("state" in v)) throw new Error(UNEXPECTED);
  const games = "games" in v ? v.games : v.state === "idle" ? [] : null;
  if (!Array.isArray(games) || !games.every((g) => typeof g === "object" && g !== null)) throw new Error(UNEXPECTED);
  return v as WarmView;
}

function expectIds(v: unknown): string[] {
  if (!Array.isArray(v) || !v.every((id) => typeof id === "string")) throw new Error(UNEXPECTED);
  return v;
}

/** The real backend, or null in a plain browser where there is none. */
export function tauriWarmApi(): WarmApi | null {
  if (!isTauri()) return null;
  return {
    games: async () => expectIds(await invoke<unknown>("warm_games")),
    view: async () => expectView(await invoke<unknown>("warm_view")),
    start: async (gameIds) => expectView(await invoke<unknown>("warm_start", { gameIds })),
    stop: async () => expectView(await invoke<unknown>("warm_stop")),
  };
}

/** All games of a warm-up together. */
export function together(games: WarmGame[]): Omit<WarmGame, "game_id"> {
  const sum = (key: "read" | "total" | "left_out") => games.reduce((all, g) => all + g[key], 0);
  return { read: sum("read"), total: sum("total"), left_out: sum("left_out") };
}

/** Whether a warm-up is about this one game and no other. */
export function isAbout(view: WarmView, gameId: string): view is WarmRun {
  return view.state !== "idle" && view.games.length === 1 && view.games[0]!.game_id === gameId;
}

/** How much of one game is in memory. */
export function describeGame({ read, total, left_out }: WarmGame): string {
  const size = total + left_out;
  if (size === 0) return "no files found";
  return read === size ? `all ${formatBytes(size)}` : `${formatBytes(read)} of ${formatBytes(size)}`;
}

/** What the page says of a warm-up as a whole. */
export function describeWarm(v: WarmRun): string {
  const { read, total, left_out } = together(v.games);
  const several = v.games.length > 1;
  switch (v.state) {
    case "reading":
      if (total === 0) return `Looking which files the ${several ? "games have" : "game has"}…`;
      return `Reading ${several ? `${v.games.length} games` : "the game"} into free memory: ${formatBytes(read)} of ${formatBytes(total)}.`;
    case "ready": {
      const at = new Date(v.ended_unix * 1000).toLocaleTimeString([], { hour: "2-digit", minute: "2-digit" });
      return [
        `Ready to play. ${formatBytes(read)} was read into memory at ${at} and stays there until programs need the room.`,
        left_out > 0 && `The other ${formatBytes(left_out)} did not fit.${several ? " With fewer games in the list, more of each one fits." : ""}`,
        `Speed: ${formatBytes(v.first_speed)} a second the first time, ${formatBytes(v.speed_now)} a second now.`,
        v.skipped > 0 && `${v.skipped} ${v.skipped === 1 ? "file" : "files"} could not be read.`,
      ]
        .filter(Boolean)
        .join(" ");
    }
    case "stopped":
      if (v.why === "asked") return `Stopped after ${formatBytes(read)}.`;
      return read === 0 ? "A game is running and needs the drive now. Try again when it has ended." : `Stopped after ${formatBytes(read)}, because a game started.`;
    case "failed":
      return v.message;
  }
}

export interface WarmState {
  /** The ids of the games that get a button. */
  games: string[];
  now: WarmView;
}

export class WarmController {
  private state: WarmState = { games: [], now: { state: "idle" } };
  private readonly listeners = new Set<() => void>();

  /** `api` is null when there is no backend (a plain browser). */
  constructor(private readonly api: WarmApi | null) {}

  subscribe = (listener: () => void): (() => void) => {
    this.listeners.add(listener);
    return () => this.listeners.delete(listener);
  };

  getSnapshot = (): WarmState => this.state;

  private set(patch: Partial<WarmState>): void {
    this.state = { ...this.state, ...patch };
    for (const listener of this.listeners) listener();
  }

  /** Which games gain from it, and what is going on: a warm-up goes on while another page is open. */
  async load(): Promise<void> {
    if (!this.api) return;
    try {
      const [games, now] = await Promise.all([this.api.games(), this.api.view()]);
      this.set({ games, now });
    } catch {
      // Then there is no button. The page itself says when SUL cannot open its library.
    }
  }

  /** Ask how far it is. The page calls this on a timer while a warm-up reads. */
  poll = (): Promise<void> => this.ask((api) => api.view());

  start = (gameIds: string[]): Promise<void> =>
    this.ask(
      (api) => api.start(gameIds),
      gameIds.map((game_id) => ({ game_id, read: 0, total: 0, left_out: 0 })),
    );

  stop = (): Promise<void> => this.ask((api) => api.stop());

  private async ask(question: (api: WarmApi) => Promise<WarmView>, games = "games" in this.state.now ? this.state.now.games : []): Promise<void> {
    if (!this.api) return;
    try {
      this.set({ now: await question(this.api) });
    } catch (error) {
      this.set({ now: { state: "failed", games, message: messageOf(error) } });
    }
  }
}
