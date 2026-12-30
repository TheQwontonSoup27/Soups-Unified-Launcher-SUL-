import { invoke, isTauri } from "@tauri-apps/api/core";

export interface CoversApi {
  /** The file with the picture of a game, empty when there is none. */
  cover(gameId: string): Promise<ArrayBuffer>;
}

/** The desktop app, or null in a plain browser. */
export function tauriCoversApi(): CoversApi | null {
  return isTauri() ? { cover: (gameId) => invoke<ArrayBuffer>("game_cover", { gameId }) } : null;
}

/** How many pictures are read at the same time, so that a long list does not keep the app from other work. */
const AT_ONCE = 4;

/** The pictures of the games. There is one for the whole app, so each picture is read once. */
export class Covers {
  /** The address of each picture that was read, null for a game that has none. */
  private readonly found = new Map<string, string | null>();
  /** How often each game was asked about. Only the answer to the last question counts. */
  private readonly asked = new Map<string, number>();
  private readonly waiting: string[] = [];
  private open = 0;
  private readonly listeners = new Set<() => void>();

  constructor(private readonly api: CoversApi) {}

  subscribe = (listener: () => void): (() => void) => {
    this.listeners.add(listener);
    return () => this.listeners.delete(listener);
  };

  /** The address of a game's picture, null when there is none, undefined while that is not known. */
  of = (gameId: string): string | null | undefined => this.found.get(gameId);

  /** Read the picture of this game, unless that was done before. */
  want(gameId: string): void {
    if (!this.asked.has(gameId)) this.ask(gameId);
  }

  /** The game got another picture. */
  again(gameId: string): void {
    if (this.asked.has(gameId)) this.ask(gameId);
  }

  /** Any of the games can have another picture now. */
  freshen = (): void => {
    for (const gameId of [...this.asked.keys()]) this.ask(gameId);
  };

  /** The picture of this game cannot be drawn. */
  broken(gameId: string): void {
    this.set(gameId, null);
  }

  private ask(gameId: string): void {
    this.asked.set(gameId, (this.asked.get(gameId) ?? 0) + 1);
    this.waiting.push(gameId);
    this.next();
  }

  private next(): void {
    while (this.open < AT_ONCE && this.waiting.length > 0) void this.read(this.waiting.shift()!);
  }

  private async read(gameId: string): Promise<void> {
    const question = this.asked.get(gameId);
    this.open++;
    const file = await this.api.cover(gameId).catch(() => new ArrayBuffer(0));
    this.open--;
    if (this.asked.get(gameId) === question) this.set(gameId, file.byteLength > 0 ? URL.createObjectURL(new Blob([file])) : null);
    this.next();
  }

  private set(gameId: string, url: string | null): void {
    const before = this.found.get(gameId);
    this.found.set(gameId, url);
    if (before) URL.revokeObjectURL(before);
    for (const listener of this.listeners) listener();
  }
}
