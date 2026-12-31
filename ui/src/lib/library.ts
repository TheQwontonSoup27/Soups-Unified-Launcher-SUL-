import { invoke, isTauri } from "@tauri-apps/api/core";
import type { Status } from "../types";
import { expectIds } from "./shape";

// ---------------------------------------------------------------------------
// Wire types. They mirror `sul_launcher::service` (serde, snake_case); the Rust side has a test
// that pins these names.
// ---------------------------------------------------------------------------

export type GameSource = "steam" | "gog" | "registry" | "drive_scan" | "folder" | "emulated" | "manual";

export type Compatibility = "unverified" | "compatible" | "incompatible" | "not_applicable";

export type FeatureId =
  | "save_isolation"
  | "config_override"
  | "steam_headless"
  | "controller_remap"
  | "overlay"
  | "discord_rpc"
  | "mods"
  | "diagnostics";

export interface GameView {
  id: string;
  name: string;
  install_dir: string;
  source: GameSource;
  store_id: string | null;
  publisher: string | null;
  /** The name of the launcher it belongs to, unless its source is one. */
  launcher: string | null;
  /** The app id the Play button hands to Steam. Null for every game that is not from Steam. */
  steam_app_id: number | null;
  /** Whether the most recent scan found the game. */
  present: boolean;
  headline: Status;
  /** The kind of games of the added folder it lies in, in the owner's words. */
  kind: string | null;
  /** It is for adults: show it only while its kind is chosen (`lib/kinds.ts`). */
  adult: boolean;
  /** The owner said so of the game itself. Otherwise its folder and Steam did. */
  adult_by_owner: boolean;
}

export interface ScanView {
  games: GameView[];
  added: number;
  updated: number;
  returned: number;
  missing: number;
}

export interface FeatureRowView {
  feature: FeatureId;
  label: string;
  /** The user's tick. */
  enabled: boolean;
  compatibility: Compatibility;
  /** The capability label, derived from the verdict by the core so it cannot overclaim. */
  status: Status;
  /** Whether ticking is allowed. Unticking always is. */
  can_enable: boolean;
  note: string | null;
}

export interface MatrixView {
  game_id: string;
  game_name: string;
  headline: Status;
  rows: FeatureRowView[];
}

/** What came of Play for a game that no store starts. Mirrors `sul_launcher::play::Played`. */
export type Played = { state: "started"; program: string } | { state: "unclear"; programs: string[] };

/** What a game can be started with. Every program is a path below its folder. */
export interface ProgramsView {
  /** The likeliest comes first. */
  programs: string[];
  /** The one that starts it now, if that is clear. */
  now: string | null;
}

// ---------------------------------------------------------------------------
// Backend
// ---------------------------------------------------------------------------

/** How often SUL is asked whether a game still runs. */
export const PLAY_POLL_MS = 2000;
/** How often SUL is asked whether a game was started without it. */
export const LOOK_MS = 15_000;

/** The commands of `src-tauri/src/commands.rs`. */
export interface LibraryApi {
  list(): Promise<GameView[]>;
  scan(): Promise<ScanView>;
  /** Says of one game whether it is for adults. The answer is the game as it is listed then. */
  markAdult(gameId: string, adult: boolean): Promise<GameView>;
  matrix(gameId: string): Promise<MatrixView>;
  tick(gameId: string, feature: FeatureId, enabled: boolean): Promise<MatrixView>;
  /** Asks Steam to start one of its games. */
  play(appId: number): Promise<void>;
  /** Starts a game that no store starts. With no `program`, SUL takes the one it knows, or answers with those to pick from. */
  start(gameId: string, program: string | null): Promise<Played>;
  programs(gameId: string): Promise<ProgramsView>;
  /** The ids of the games that run, also those that were started without SUL. The games of Steam are not among them. */
  running(): Promise<string[]>;
}

/** The real backend, or null in a plain browser (`npm run dev`) where there is none. */
export function tauriLibraryApi(): LibraryApi | null {
  if (!isTauri()) return null;
  return {
    list: () => invoke<GameView[]>("list_games"),
    scan: () => invoke<ScanView>("scan_games_command"),
    markAdult: (gameId, adult) => invoke<GameView>("library_mark_adult", { gameId, adult }),
    matrix: (gameId) => invoke<MatrixView>("get_game_matrix", { gameId }),
    tick: (gameId, feature, enabled) => invoke<MatrixView>("update_feature_tick", { gameId, feature, enabled }),
    play: (appId) => invoke<void>("launch_game_command", { appId }),
    start: (gameId, program) => invoke<Played>("play_game", { gameId, program }),
    programs: (gameId) => invoke<ProgramsView>("play_programs", { gameId }),
    running: async () => expectIds(await invoke<unknown>("play_now")),
  };
}

/** Errors from `invoke` are plain strings; anything else is described as well as it can be. */
export function messageOf(error: unknown): string {
  if (typeof error === "string") return error;
  if (error instanceof Error) return error.message;
  return "Something went wrong.";
}

// ---------------------------------------------------------------------------
// Labels
// ---------------------------------------------------------------------------

export const COMPAT_LABEL: Record<Compatibility, string> = {
  unverified: "Unverified",
  compatible: "Compatible",
  incompatible: "Incompatible",
  not_applicable: "Not applicable",
};

export const COMPAT_HELP: Record<Compatibility, string> = {
  unverified: "Nothing has checked this game yet. You can still tick the feature.",
  compatible: "Checked and expected to work with this game.",
  incompatible: "Known not to work with this game. It cannot be ticked.",
  not_applicable: "Can never apply to this game. It cannot be ticked.",
};

export const SOURCE_LABEL: Record<GameSource, string> = {
  steam: "Steam",
  gog: "GOG",
  registry: "Installed program",
  drive_scan: "Found on a drive",
  folder: "In your folder",
  emulated: "Emulated",
  manual: "Added manually",
};

/** Where a game comes from: from its launcher, or else from the place where SUL found it. */
export const comesFrom = (game: GameView): string => game.launcher ?? SOURCE_LABEL[game.source];

// ---------------------------------------------------------------------------
// Rules the UI shows (the core enforces them; this only explains them)
// ---------------------------------------------------------------------------

/** Why Play is unavailable for a game, or null when it can be pressed. */
export function playBlockedReason(game: GameView): string | null {
  return game.present ? null : "Not found on the last scan.";
}

export function describeScan(scan: ScanView): string {
  const present = scan.games.filter((g) => g.present);
  const found = present.length;
  const adults = present.filter((g) => g.adult).length;
  const parts: string[] = [];
  if (scan.added > 0) parts.push(`${scan.added} new`);
  if (scan.returned > 0) parts.push(`${scan.returned} back`);
  if (scan.missing > 0) parts.push(`${scan.missing} no longer found`);
  const noun = found === 1 ? "game" : "games";
  const kept = adults > 0 ? ` Marked NSFW and shown only while their button is pressed: ${adults}.` : "";
  return `Found ${found} ${noun}${parts.length > 0 ? ` (${parts.join(", ")})` : ""}.${kept}`;
}

/** What is said about the games that SUL found by itself, or null. Those for adults are shown only while their button is pressed, so nothing is said about them. */
export function describeNew(games: GameView[]): string | null {
  const names = games.filter((g) => !g.adult).map((g) => g.name);
  if (names.length === 0) return null;
  const rest = names.length - 3;
  return `New: ${names.slice(0, 3).join(", ")}${rest > 0 ? ` and ${rest} more` : ""}.`;
}

/**
 * The games that match a search. Every word typed must appear, in any order and in any case, in the
 * game's name, its publisher, its categories or the words for where it comes from ("Steam", "Epic Games"...).
 * An empty search matches everything.
 */
export function filterGames(games: GameView[], query: string, categoriesOf: (game: GameView) => string[] = (game) => [game.kind ?? ""]): GameView[] {
  const words = query.toLowerCase().split(/\s+/).filter((word) => word !== "");
  if (words.length === 0) return games;
  return games.filter((game) => {
    const text = [game.name, game.publisher ?? "", comesFrom(game), ...categoriesOf(game)].join(" ").toLowerCase();
    return words.every((word) => text.includes(word));
  });
}

// ---------------------------------------------------------------------------
// Controller: all state and logic behind the library page, without any React or DOM.
// ---------------------------------------------------------------------------

export interface LibraryState {
  /** False until the first read of the saved library finished. */
  loaded: boolean;
  games: GameView[];
  /** Matrices read so far, by game id. */
  matrices: Record<string, MatrixView>;
  expanded: Record<string, true>;
  scanning: boolean;
  /** What came of the last scan, or which games SUL found by itself since. */
  scanSummary: string | null;
  /** A problem with the library as a whole (reading it, scanning it, saving a mark in it). */
  error: string | null;
  /** A problem with one game's matrix, tick or launch. */
  gameErrors: Record<string, string>;
  /** Confirmations for one game, such as "Asked Steam to start it". */
  notices: Record<string, string>;
  /** Operations in flight: `${gameId}:${feature}`, `${gameId}:matrix`, `${gameId}:programs`, `${gameId}:play` and `${gameId}:adult`. */
  pending: Record<string, true>;
  /** The ids of the games that run. Those that Steam starts are not among them. */
  running: string[];
  /** The game whose program the owner is asked for now. */
  asking: ({ game: GameView } & ProgramsView) | null;
}

export const EMPTY_LIBRARY: LibraryState = {
  loaded: false,
  games: [],
  matrices: {},
  expanded: {},
  scanning: false,
  scanSummary: null,
  error: null,
  gameErrors: {},
  notices: {},
  pending: {},
  running: [],
  asking: null,
};

/** What the grid and its cards may ask for. */
export interface LibraryActions {
  toggleExpanded(gameId: string): void;
  setTick(gameId: string, feature: FeatureId, enabled: boolean): void;
  play(game: GameView): void;
}

function without<T>(record: Record<string, T>, key: string): Record<string, T> {
  const { [key]: _dropped, ...rest } = record;
  return rest;
}

export function pendingKey(gameId: string, what: string): string {
  return `${gameId}:${what}`;
}

/**
 * Holds the library page's state. Works with `useSyncExternalStore`: `getSnapshot` returns the same
 * object until something changes. Every operation that fails leaves the data as it was and says so.
 */
export class LibraryController implements LibraryActions {
  private state: LibraryState = EMPTY_LIBRARY;
  private readonly listeners = new Set<() => void>();

  /** `api` is null when there is no backend (a plain browser). */
  constructor(private readonly api: LibraryApi | null) {}

  get hasBackend(): boolean {
    return this.api !== null;
  }

  subscribe = (listener: () => void): (() => void) => {
    this.listeners.add(listener);
    return () => this.listeners.delete(listener);
  };

  getSnapshot = (): LibraryState => this.state;

  private set(patch: Partial<LibraryState>): void {
    this.state = { ...this.state, ...patch };
    for (const listener of this.listeners) listener();
  }

  private begin(key: string): boolean {
    if (this.state.pending[key]) return false;
    this.set({ pending: { ...this.state.pending, [key]: true } });
    return true;
  }

  private end(key: string): void {
    this.set({ pending: without(this.state.pending, key) });
  }

  /** Show a problem for one game. It replaces any confirmation the game showed. */
  private showError(gameId: string, message: string): void {
    this.set({
      gameErrors: { ...this.state.gameErrors, [gameId]: message },
      notices: without(this.state.notices, gameId),
    });
  }

  /** Show a confirmation for one game. It replaces any problem the game showed. */
  private showNotice(gameId: string, message: string): void {
    this.set({
      notices: { ...this.state.notices, [gameId]: message },
      gameErrors: without(this.state.gameErrors, gameId),
    });
  }

  private clearError(gameId: string): void {
    this.set({ gameErrors: without(this.state.gameErrors, gameId) });
  }

  /** Read the saved library. No scan: the games found last time are shown straight away. */
  async load(): Promise<void> {
    if (!this.api) {
      this.set({ loaded: true });
      return;
    }
    try {
      this.set({ games: await this.api.list(), loaded: true, error: null });
    } catch (error) {
      this.set({ loaded: true, error: messageOf(error) });
    }
    await this.poll();
  }

  /** Read the list again, because something else than this page changed a game. What the page says stays. */
  async freshen(): Promise<void> {
    if (!this.api) return;
    try {
      this.set({ games: await this.api.list() });
    } catch {
      // Then the page keeps what it knew.
    }
  }

  /** Read the list again, because SUL found by itself that it has changed, and name those of these games that are new. */
  async renew(ids: string[]): Promise<void> {
    await this.freshen();
    const said = describeNew(this.state.games.filter((g) => ids.includes(g.id)));
    if (said !== null) this.set({ scanSummary: said });
  }

  /** Ask which games run. */
  async poll(): Promise<void> {
    if (!this.api) return;
    try {
      const running = await this.api.running();
      if (running.join("\n") !== this.state.running.join("\n")) this.set({ running });
    } catch {
      // Then the page keeps what it knew.
    }
  }

  /** Scan this machine, then refresh the matrices that are open. */
  async scan(): Promise<void> {
    if (!this.api || this.state.scanning) return;
    this.set({ scanning: true, error: null, scanSummary: null });
    try {
      const result = await this.api.scan();
      this.set({ games: result.games, scanning: false, scanSummary: describeScan(result) });
    } catch (error) {
      // The previous list stays; the scan simply did not happen.
      this.set({ scanning: false, error: messageOf(error) });
      return;
    }
    const known = new Set(this.state.games.map((g) => g.id));
    await Promise.all(Object.keys(this.state.expanded).filter((id) => known.has(id)).map((id) => this.loadMatrix(id)));
  }

  /** Say of one game whether it is for adults, whatever its folder and Steam say. */
  async markAdult(gameId: string, adult: boolean): Promise<void> {
    const key = pendingKey(gameId, "adult");
    if (!this.api || !this.begin(key)) return;
    try {
      const marked = await this.api.markAdult(gameId, adult);
      this.set({ games: this.state.games.map((g) => (g.id === gameId ? marked : g)), error: null });
    } catch (error) {
      this.set({ error: messageOf(error) });
    } finally {
      this.end(key);
    }
  }

  async loadMatrix(gameId: string): Promise<void> {
    if (!this.api) return;
    const key = pendingKey(gameId, "matrix");
    if (!this.begin(key)) return;
    try {
      const matrix = await this.api.matrix(gameId);
      this.set({ matrices: { ...this.state.matrices, [gameId]: matrix } });
      this.clearError(gameId);
    } catch (error) {
      this.showError(gameId, messageOf(error));
    } finally {
      this.end(key);
    }
  }

  toggleExpanded = (gameId: string): void => {
    if (this.state.expanded[gameId]) {
      this.set({ expanded: without(this.state.expanded, gameId) });
      return;
    }
    this.set({ expanded: { ...this.state.expanded, [gameId]: true } });
    if (!this.state.matrices[gameId]) void this.loadMatrix(gameId);
  };

  /** Tick or untick a feature. The backend decides whether that is allowed; the matrix shown is its answer. */
  setTick = (gameId: string, feature: FeatureId, enabled: boolean): void => {
    void this.tickAsync(gameId, feature, enabled);
  };

  async tickAsync(gameId: string, feature: FeatureId, enabled: boolean): Promise<void> {
    if (!this.api) return;
    const key = pendingKey(gameId, feature);
    if (!this.begin(key)) return;
    try {
      const matrix = await this.api.tick(gameId, feature, enabled);
      this.set({
        matrices: { ...this.state.matrices, [gameId]: matrix },
        games: this.state.games.map((g) => (g.id === gameId ? { ...g, headline: matrix.headline } : g)),
      });
      this.clearError(gameId);
    } catch (error) {
      this.showError(gameId, messageOf(error));
    } finally {
      this.end(key);
    }
  }

  play = (game: GameView): void => {
    void this.playAsync(game, null);
  };

  private async playAsync(game: GameView, program: string | null): Promise<void> {
    if (!this.api) return;
    const blocked = playBlockedReason(game);
    if (blocked !== null) {
      this.showError(game.id, blocked);
      return;
    }
    const key = pendingKey(game.id, "play");
    if (!this.begin(key)) return;
    let unclear: string[] | null = null;
    try {
      if (game.steam_app_id === null) {
        const played = await this.api.start(game.id, program);
        if (played.state === "unclear") unclear = played.programs;
        else this.showStarted(game, played.program);
      } else {
        await this.api.play(game.steam_app_id);
        this.showNotice(game.id, `Asked Steam to start ${game.name}.`);
      }
    } catch (error) {
      this.showError(game.id, messageOf(error));
    } finally {
      // Before the wait ends, so the button does not say "Play" in between.
      if (game.steam_app_id === null) await this.poll();
      this.end(key);
    }
    if (unclear !== null) this.ask(game, { programs: unclear, now: null });
  }

  private showStarted(game: GameView, program: string): void {
    if (this.state.asking?.game.id === game.id) this.leave();
    this.showNotice(game.id, `Started ${game.name} with ${program}. If that is the wrong program, choose another one under Details.`);
  }

  private ask(game: GameView, programs: ProgramsView): void {
    this.clearError(game.id);
    this.set({ asking: { game, ...programs } });
  }

  /** Ask the owner for the program of a game, also when SUL knows one. */
  choose = (game: GameView): void => {
    void this.chooseAsync(game);
  };

  private async chooseAsync(game: GameView): Promise<void> {
    if (!this.api) return;
    const key = pendingKey(game.id, "programs");
    if (!this.begin(key)) return;
    try {
      this.ask(game, await this.api.programs(game.id));
    } catch (error) {
      this.showError(game.id, messageOf(error));
    } finally {
      this.end(key);
    }
  }

  /** The owner's answer: start the game with this program, and remember it. */
  pick = (program: string): void => {
    if (this.state.asking) void this.playAsync(this.state.asking.game, program);
  };

  /** Close the question without an answer. */
  leave = (): void => this.set({ asking: null });
}
