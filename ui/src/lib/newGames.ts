import { invoke, isTauri } from "@tauri-apps/api/core";
import { expectIds } from "./shape";

/** SUL looks for new games by itself, but not again before this time is over. */
export const LOOK_AGAIN_MS = 60_000;
/** The owner is told of a look that takes longer than this. Most take a tenth of a second, but a drive that sleeps takes some. */
export const SLOW_MS = 500;

export interface NewGamesApi {
  /** Looks through this PC. The answer: the ids of the games that are new, or null when nothing changed at all. */
  look(): Promise<string[] | null>;
}

/** The real backend, or null in a plain browser. */
export function tauriNewGamesApi(): NewGamesApi | null {
  if (!isTauri()) return null;
  return {
    look: async () => {
      const found = await invoke<unknown>("look_for_games");
      return found === null ? null : expectIds(found);
    },
  };
}

const KEY = "sul.look";

function loadWanted(): boolean {
  try { return localStorage.getItem(KEY) !== "0"; } catch { return true; }
}
function saveWanted(wanted: boolean): void {
  try { localStorage.setItem(KEY, wanted ? "1" : "0"); } catch { /* then it is for now only */ }
}

export interface NewGamesState {
  /** Whether SUL may look by itself. It does until the owner says no. */
  wanted: boolean;
  /** A look goes on for so long that the owner is told. */
  slow: boolean;
  /** Goes up when the games have changed: some are new, or one is gone or has another name. */
  news: number;
}

/** Looks for new games without being asked, whichever page is open. Works with `useSyncExternalStore`. */
export class NewGamesController {
  private state: NewGamesState = { wanted: loadWanted(), slow: false, news: 0 };
  private readonly listeners = new Set<() => void>();
  private found: string[] = [];
  private busy = false;
  private last = -Infinity;

  /** `api` is null when there is no backend. */
  constructor(private readonly api: NewGamesApi | null) {}

  get hasBackend(): boolean {
    return this.api !== null;
  }

  subscribe = (listener: () => void): (() => void) => {
    this.listeners.add(listener);
    return () => this.listeners.delete(listener);
  };

  getSnapshot = (): NewGamesState => this.state;

  private set(patch: Partial<NewGamesState>): void {
    this.state = { ...this.state, ...patch };
    for (const listener of this.listeners) listener();
  }

  /** Look, unless SUL has just done that. */
  look = async (): Promise<void> => {
    if (!this.api || !this.state.wanted || this.busy || Math.abs(Date.now() - this.last) < LOOK_AGAIN_MS) return;
    this.busy = true;
    const slow = setTimeout(() => this.set({ slow: true }), SLOW_MS);
    try {
      const found = await this.api.look();
      if (found !== null) {
        this.found.push(...found);
        this.set({ news: this.state.news + 1 });
      }
    } catch {
      // Nobody asked for this, so nobody is told. "Scan for games" says what is wrong.
    }
    clearTimeout(slow);
    if (this.state.slow) this.set({ slow: false });
    this.busy = false;
    this.last = Date.now();
  };

  /** The ids of the games that are new. Each is handed over only once. */
  take(): string[] {
    return this.found.splice(0);
  }

  /** The owner says whether SUL may look by itself. */
  want(wanted: boolean): void {
    saveWanted(wanted);
    this.set({ wanted });
    void this.look();
  }
}
