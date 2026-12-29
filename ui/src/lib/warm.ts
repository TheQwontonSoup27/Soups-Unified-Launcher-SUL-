import { invoke, isTauri } from "@tauri-apps/api/core";
import { messageOf } from "./library";
import { formatBytes } from "./manager";

/**
 * How the warm-up is going. Mirrors `sul_launcher::warm::WarmView` (serde), whose test pins these names. There is one warm-up
 * at a time. Sizes are bytes and speeds are bytes a second.
 */
export type WarmView =
  | { state: "idle" }
  /** `total` is 0 while SUL is still looking which files there are. */
  | { state: "reading"; game_id: string; read: number; total: number }
  | { state: "ready"; game_id: string; read: number; left_out: number; skipped: number; first_speed: number; speed_now: number; ended_unix: number }
  | { state: "stopped"; game_id: string; read: number; total: number; why: "asked" | "game_started" }
  | { state: "failed"; game_id: string; message: string };

export interface WarmApi {
  /** The ids of the games a warm-up helps: those that are not on a solid drive. */
  games(): Promise<string[]>;
  view(): Promise<WarmView>;
  start(gameId: string): Promise<WarmView>;
  stop(): Promise<WarmView>;
}

const UNEXPECTED = "The app sent warm-up data in a shape this page does not understand, so it was not used.";

/** A wrong shape would otherwise crash the page. */
function expectView(v: unknown): WarmView {
  if (typeof v !== "object" || v === null || !("state" in v) || (v.state !== "idle" && !("game_id" in v))) throw new Error(UNEXPECTED);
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
    start: async (gameId) => expectView(await invoke<unknown>("warm_start", { gameId })),
    stop: async () => expectView(await invoke<unknown>("warm_stop")),
  };
}

/** What the game's card says. */
export function describeWarm(v: Exclude<WarmView, { state: "idle" }>): string {
  switch (v.state) {
    case "reading":
      return v.total === 0 ? "Looking which files the game has…" : `Reading the game into free memory: ${formatBytes(v.read)} of ${formatBytes(v.total)}.`;
    case "ready": {
      const at = new Date(v.ended_unix * 1000).toLocaleTimeString([], { hour: "2-digit", minute: "2-digit" });
      return [
        `Ready to play. ${formatBytes(v.read)} was read into memory at ${at} and stays there until programs need the room.`,
        v.left_out > 0 && `The other ${formatBytes(v.left_out)} did not fit.`,
        `Speed: ${formatBytes(v.first_speed)} a second the first time, ${formatBytes(v.speed_now)} a second now.`,
        v.skipped > 0 && `${v.skipped} ${v.skipped === 1 ? "file" : "files"} could not be read.`,
      ]
        .filter(Boolean)
        .join(" ");
    }
    case "stopped":
      if (v.why === "asked") return `Stopped after ${formatBytes(v.read)}.`;
      return v.read === 0 ? "A game is running and needs the drive now. Try again when it has ended." : `Stopped after ${formatBytes(v.read)}, because a game started.`;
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

  start = (gameId: string): Promise<void> => this.ask((api) => api.start(gameId), gameId);

  stop = (): Promise<void> => this.ask((api) => api.stop());

  private async ask(question: (api: WarmApi) => Promise<WarmView>, game_id = "game_id" in this.state.now ? this.state.now.game_id : ""): Promise<void> {
    if (!this.api) return;
    try {
      this.set({ now: await question(this.api) });
    } catch (error) {
      this.set({ now: { state: "failed", game_id, message: messageOf(error) } });
    }
  }
}
