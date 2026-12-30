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

/** A larger file is made smaller first: drawn as it is, a picture of a whole screen takes tens of megabytes of memory. */
const LARGE = 512 * 1024;

/** Three times the height that a card gives a picture, for a screen that shows everything that much larger. An upright one fills the width of
 * the card's square and is cut below, so of that it has twice as much as it needs. */
const HEIGHT = 432;

/** A picture for a card, null when there is none. */
async function forCard(file: ArrayBuffer): Promise<Blob | null> {
  const whole = new Blob([file]);
  if (whole.size <= LARGE) return whole.size > 0 ? whole : null;
  try {
    const small = await createImageBitmap(whole, { resizeHeight: HEIGHT, resizeQuality: "high" });
    const canvas = new OffscreenCanvas(small.width, small.height);
    canvas.getContext("bitmaprenderer")!.transferFromImageBitmap(small);
    return await canvas.convertToBlob({ type: "image/webp", quality: 0.9 });
  } catch {
    return whole;
  }
}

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

  /** Nobody looks at these pictures any longer: give them back, and read none that still waits. */
  drop(): void {
    this.waiting.length = 0;
    this.asked.clear();
    for (const url of this.found.values()) if (url) URL.revokeObjectURL(url);
    this.found.clear();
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
    const picture = await this.api.cover(gameId).then(forCard, () => null);
    this.open--;
    if (this.asked.get(gameId) === question) this.set(gameId, picture && URL.createObjectURL(picture));
    this.next();
  }

  private set(gameId: string, url: string | null): void {
    const before = this.found.get(gameId);
    this.found.set(gameId, url);
    if (before) URL.revokeObjectURL(before);
    for (const listener of this.listeners) listener();
  }
}
