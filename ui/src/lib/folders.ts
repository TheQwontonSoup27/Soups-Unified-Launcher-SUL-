import { invoke, isTauri } from "@tauri-apps/api/core";
import { isAdult } from "./kinds";
import { messageOf } from "./library";

/** A folder the owner told SUL to search. Mirrors `sul_launcher::service::FolderView` (serde), whose names a Rust test pins. */
export interface FolderView {
  id: string;
  path: string;
  /** What kind of games are in it, in the owner's words. It is a category of all of them. */
  kind: string;
  adult: boolean;
  /** How many of the games in it the last scan found. */
  games: number;
}

export interface FoldersApi {
  view(): Promise<FolderView[]>;
  /** Adds a folder, or changes the kind of one that is there already. Its games come with the next scan. */
  add(path: string, kind: string, adult: boolean): Promise<FolderView[]>;
  remove(id: string): Promise<FolderView[]>;
}

/** A wrong shape would otherwise crash the page. */
function expectFolders(v: unknown): FolderView[] {
  const isFolder = (f: unknown) => typeof f === "object" && f !== null && ["id", "path", "kind", "adult", "games"].every((name) => name in f);
  if (!Array.isArray(v) || !v.every(isFolder)) throw new Error("The app sent the folders in a shape this page does not understand, so they were not used.");
  return v as FolderView[];
}

/** The real backend, or null in a plain browser where there is none. */
export function tauriFoldersApi(): FoldersApi | null {
  if (!isTauri()) return null;
  return {
    view: () => invoke<FolderView[]>("folders_view"),
    add: (path, kind, adult) => invoke<FolderView[]>("folders_add", { path, kind, adult }),
    remove: (id) => invoke<FolderView[]>("folders_remove", { id }),
  };
}

export interface FoldersState {
  folders: FolderView[];
  busy: boolean;
  error: string | null;
}

export class FoldersController {
  private state: FoldersState = { folders: [], busy: false, error: null };
  private readonly listeners = new Set<() => void>();

  /** `api` is null when there is no backend (a plain browser). */
  constructor(private readonly api: FoldersApi | null) {}

  get hasBackend(): boolean {
    return this.api !== null;
  }

  subscribe = (listener: () => void): (() => void) => {
    this.listeners.add(listener);
    return () => this.listeners.delete(listener);
  };

  getSnapshot = (): FoldersState => this.state;

  async load(): Promise<void> {
    await this.change((api) => api.view());
  }

  async add(path: string, kind: string, adult: boolean): Promise<boolean> {
    if (this.api === null) return false;
    const [where, what] = [path.trim(), kind.trim()];
    if (where === "") return this.refuse("Type or paste the path of the folder first, for example D:\\My games.");
    if (what === "") return this.refuse("Say what kind of games are in the folder, for example Puzzle games. That becomes a category of all of them.");
    return this.change((api) => api.add(where, what, adult || isAdult(what)));
  }

  async remove(id: string): Promise<boolean> {
    return this.change((api) => api.remove(id));
  }

  /** One thing at a time: the answer to a second one could overwrite the first. */
  private async change(ask: (api: FoldersApi) => Promise<unknown>): Promise<boolean> {
    if (this.api === null || this.state.busy) return false;
    this.set({ busy: true, error: null });
    try {
      this.set({ folders: expectFolders(await ask(this.api)), busy: false });
      return true;
    } catch (e) {
      this.set({ busy: false, error: messageOf(e) });
      return false;
    }
  }

  private refuse(error: string): false {
    this.set({ error });
    return false;
  }

  private set(change: Partial<FoldersState>): void {
    this.state = { ...this.state, ...change };
    for (const listener of this.listeners) listener();
  }
}
