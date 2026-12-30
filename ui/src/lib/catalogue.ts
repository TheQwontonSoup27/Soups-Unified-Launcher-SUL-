import { invoke, isTauri } from "@tauri-apps/api/core";
import { messageOf } from "./library";
import type { BuildState } from "./manager";
import type { LaunchState } from "./playing";
import type { Status } from "../types";

// ---------------------------------------------------------------------------
// Wire types. They mirror `sul_builds::catalogue` (the detail) and the `cataloguing` half of `sul_app::manager` (serde).
// `src-tauri/src/ipc_tests.rs` pins the field names from the Rust side.
// ---------------------------------------------------------------------------

export interface CategoryView {
  /** The first spelling the owner gave; a repeat that differs only in ASCII case is the same category. */
  name: string;
  count: number;
  /** Game ids, in the library's order. */
  game_ids: string[];
}

export interface EntryView {
  game_id: string;
  categories: string[];
}

export interface CatalogueView {
  categories: CategoryView[];
  entries: EntryView[];
}

export interface BuildSummary {
  build_id: string;
  slot: string;
  state: BuildState;
  /** A copy SUL manages (true) or an install that stays where it is (false). */
  managed: boolean;
  active: boolean;
}

export interface AdapterInfo {
  id: string;
  version: string;
}

export interface GameDetail {
  game_id: string;
  display_name: string;
  categories: string[];
  /** Where the owner's image file is. A reference only: SUL never copies it. */
  artwork: string | null;
  builds: BuildSummary[];
  adapter: AdapterInfo | null;
  /** The weakest capability label across the game's adapter entries; Not investigated with no adapter. */
  capability: Status;
  capability_label: string;
  launch: LaunchState;
  /** Plain statements about what is missing, so an empty section is explained. */
  notes: string[];
}

export interface Edited {
  detail: GameDetail;
  view: CatalogueView;
}

export interface CatalogueApi {
  view(): Promise<CatalogueView>;
  detail(gameId: string): Promise<GameDetail>;
  /** Replaces the whole list. */
  setCategories(gameId: string, categories: string[]): Promise<Edited>;
  /** A path to an image file, or null to clear the reference. */
  setArtwork(gameId: string, path: string | null): Promise<Edited>;
}

const UNEXPECTED = "The app sent catalogue data in a shape this page does not understand, so it was not used.";

const isObject = (v: unknown): v is Record<string, unknown> => typeof v === "object" && v !== null;
const isStrings = (v: unknown): v is string[] => Array.isArray(v) && v.every((s) => typeof s === "string");

/** Whether the backend sent a view of the shape the page reads. A wrong shape would otherwise crash the page. */
export function isCatalogueView(v: unknown): v is CatalogueView {
  return (
    isObject(v) &&
    Array.isArray(v.categories) &&
    v.categories.every((c) => isObject(c) && typeof c.name === "string" && typeof c.count === "number" && isStrings(c.game_ids)) &&
    Array.isArray(v.entries) &&
    v.entries.every((e) => isObject(e) && typeof e.game_id === "string" && isStrings(e.categories))
  );
}

export const isGameDetail = (v: unknown): v is GameDetail =>
  isObject(v) &&
  typeof v.game_id === "string" &&
  typeof v.display_name === "string" &&
  isStrings(v.categories) &&
  (v.artwork === null || typeof v.artwork === "string") &&
  Array.isArray(v.builds) &&
  v.builds.every((b) => isObject(b) && typeof b.build_id === "string" && typeof b.state === "string") &&
  (v.adapter === null || (isObject(v.adapter) && typeof v.adapter.id === "string")) &&
  typeof v.capability === "string" &&
  typeof v.capability_label === "string" &&
  isObject(v.launch) &&
  typeof v.launch.state === "string" &&
  isStrings(v.notes);

function expectView(v: unknown): CatalogueView {
  if (!isCatalogueView(v)) throw new Error(UNEXPECTED);
  return v;
}

function expectDetail(v: unknown): GameDetail {
  if (!isGameDetail(v)) throw new Error(UNEXPECTED);
  return v;
}

function expectEdited(v: unknown): Edited {
  if (!isObject(v) || !isGameDetail(v.detail) || !isCatalogueView(v.view)) throw new Error(UNEXPECTED);
  return v as unknown as Edited;
}

/** The real backend, or null in a plain browser where there is none. */
export function tauriCatalogueApi(): CatalogueApi | null {
  if (!isTauri()) return null;
  return {
    view: async () => expectView(await invoke<unknown>("catalogue_view")),
    detail: async (gameId) => expectDetail(await invoke<unknown>("game_detail", { gameId })),
    setCategories: async (gameId, categories) => expectEdited(await invoke<unknown>("catalogue_set_categories", { gameId, categories })),
    setArtwork: async (gameId, path) => expectEdited(await invoke<unknown>("catalogue_set_artwork", { gameId, path })),
  };
}

// ---------------------------------------------------------------------------
// Small rules the page applies (the core enforces the real ones)
// ---------------------------------------------------------------------------

/** Two spellings of one category have the same key. The core compares them ignoring ASCII case only (`eq_ignore_ascii_case`), so the page does the same. */
export const categoryKey = (name: string): string => name.replace(/[A-Z]+/g, (letters) => letters.toLowerCase());
export const sameCategory = (a: string, b: string): boolean => categoryKey(a) === categoryKey(b);

/** The view's own spelling of a category, found ignoring ASCII case, or null when no game carries it. */
export const findCategory = (view: CatalogueView | null, name: string): CategoryView | null => view?.categories.find((c) => sameCategory(c.name, name)) ?? null;

/** The categories the owner gave one game, from the view. */
export function categoriesOf(view: CatalogueView | null, gameId: string): string[] {
  return view?.entries.find((e) => e.game_id === gameId)?.categories ?? [];
}

/** "a, b and c" */
export function listed(words: string[]): string {
  const [last, ...others] = [...words].reverse();
  return others.length === 0 ? (last ?? "") : `${others.reverse().join(", ")} and ${last}`;
}

const quoted = (names: string[]): string => listed(names.map((name) => `“${name}”`));

/** Windows gives a local path as `\\?\C:\…` after it is resolved; the owner typed `C:\…`, so that is what is shown. */
export function plainPath(path: string): string {
  return path.replace(/^\\\\\?\\(?=[A-Za-z]:\\)/, "");
}

// ---------------------------------------------------------------------------
// The controller
// ---------------------------------------------------------------------------

export interface CatalogueState {
  loaded: boolean;
  view: CatalogueView | null;
  /** The game whose details are open, or null. */
  openId: string | null;
  /** The detail of `openId`, once it has arrived. */
  detail: GameDetail | null;
  /** What is running, or null. */
  busy: string | null;
  /** A problem with the category list itself. */
  error: string | null;
  /** A problem with the open game's details or an edit of them. */
  detailError: string | null;
  notice: string | null;
}

export const EMPTY_CATALOGUE: CatalogueState = { loaded: false, view: null, openId: null, detail: null, busy: null, error: null, detailError: null, notice: null };

export class CatalogueController {
  private state: CatalogueState = EMPTY_CATALOGUE;
  private readonly listeners = new Set<() => void>();
  /** The last change. The next one waits for it, because each answer holds all categories. */
  private last: Promise<unknown> = Promise.resolve();

  /** `api` is null when there is no backend (a plain browser). */
  constructor(private readonly api: CatalogueApi | null) {}

  get hasBackend(): boolean {
    return this.api !== null;
  }

  subscribe = (listener: () => void): (() => void) => {
    this.listeners.add(listener);
    return () => this.listeners.delete(listener);
  };

  getSnapshot = (): CatalogueState => this.state;

  private set(patch: Partial<CatalogueState>): void {
    this.state = { ...this.state, ...patch };
    for (const listener of this.listeners) listener();
  }

  async load(): Promise<void> {
    if (!this.api) {
      this.set({ loaded: true });
      return;
    }
    try {
      this.set({ view: await this.api.view(), loaded: true, error: null });
    } catch (error) {
      this.set({ loaded: true, error: messageOf(error) });
    }
  }

  /** Open the details of a game (or close them when they are already open). The newest answer wins. */
  async open(gameId: string): Promise<void> {
    const api = this.api;
    if (!api) return;
    if (this.state.openId === gameId) {
      this.close();
      return;
    }
    this.set({ openId: gameId, detail: null, detailError: null, notice: null });
    await this.fetchDetail(api, gameId);
  }

  /** Ask for the open game's details again (what runs or which build is active may have changed). */
  async refreshDetail(): Promise<void> {
    const api = this.api;
    const id = this.state.openId;
    if (!api || id === null || this.state.busy !== null) return;
    this.set({ detailError: null, notice: null });
    await this.fetchDetail(api, id);
  }

  private async fetchDetail(api: CatalogueApi, gameId: string): Promise<void> {
    try {
      const detail = await api.detail(gameId);
      if (this.state.openId === gameId) this.set({ detail });
    } catch (error) {
      if (this.state.openId === gameId) this.set({ detailError: messageOf(error) });
    }
  }

  close(): void {
    this.set({ openId: null, detail: null, detailError: null, notice: null });
  }

  /** Give the open game categories that were typed. No name, or only ones it has already, are turned away here and nothing is sent. */
  async add(names: string[]): Promise<boolean> {
    const { detail } = this.state;
    if (names.length === 0) {
      this.set({ detailError: "Type a category name first.", notice: null });
      return false;
    }
    if (detail === null) return false;
    const more = names.filter((name) => !detail.categories.some((c) => sameCategory(c, name)));
    if (more.length === 0) {
      this.set({ detailError: null, notice: `${detail.display_name} already has ${quoted(names)}.` });
      return false;
    }
    return this.tag(detail.game_id, more, true);
  }

  /** Point the open game at an image file. A blank path is turned away here and nothing is sent. */
  async setArtwork(path: string): Promise<boolean> {
    const p = path.trim();
    if (p === "") {
      this.set({ detailError: "Type the path of an image file first.", notice: null });
      return false;
    }
    return this.edit("artwork", (api, id) => api.setArtwork(id, p), "Artwork reference saved. The image is not copied.");
  }

  async clearArtwork(): Promise<boolean> {
    return this.edit("artwork", (api, id) => api.setArtwork(id, null), "Artwork reference cleared.");
  }

  /**
   * Put categories on a game or take them off, whether its details are open or not. The game keeps its others. Each change waits
   * for the one before and starts from what that left, so quick ones all count.
   */
  tag(gameId: string, names: string[], on: boolean): Promise<boolean> {
    const change = async () => {
      const { view, detail } = this.state;
      const has = detail?.game_id === gameId ? detail.categories : view && categoriesOf(view, gameId);
      // The whole list is sent. Without knowing it, that would take the others off.
      if (!this.api || has === null) return false;
      const others = has.filter((c) => !names.some((name) => sameCategory(c, name)));
      const isOpen = () => this.state.openId === gameId;
      try {
        const edited = await this.api.setCategories(gameId, on ? [...others, ...names] : others);
        this.set({ view: edited.view, error: null, ...(isOpen() && { detail: edited.detail, detailError: null, notice: `${on ? "Added" : "Removed"} ${quoted(names)}.` }) });
        return true;
      } catch (error) {
        this.set(isOpen() ? { detailError: messageOf(error), notice: null } : { error: messageOf(error) });
        return false;
      }
    };
    return this.next(change);
  }

  private next<T>(change: () => Promise<T>): Promise<T> {
    const done = this.last.then(change);
    this.last = done.catch(() => {});
    return done;
  }

  /** One picture at a time. The answer carries the detail and the category view after it, so both are replaced together. */
  private async edit(what: string, run: (api: CatalogueApi, gameId: string) => Promise<Edited>, done: string): Promise<boolean> {
    const api = this.api;
    const id = this.state.openId;
    if (!api || id === null || this.state.busy !== null) return false;
    this.set({ busy: what, detailError: null, notice: null });
    try {
      const edited = await this.next(() => run(api, id));
      this.set({ view: edited.view, detail: this.state.openId === id ? edited.detail : this.state.detail, busy: null, notice: done });
      return true;
    } catch (error) {
      this.set({ busy: null, detailError: messageOf(error) });
      return false;
    }
  }
}
