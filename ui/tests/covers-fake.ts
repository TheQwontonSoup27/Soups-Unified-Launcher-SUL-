// The pictures, kept in memory, and what says whether a place on the page is near the window. Import `./dom` first.
import { act, settle } from "./dom";
import { Covers, type CoversApi } from "../src/lib/covers";

/** What watches whether a picture is near the window. The test says when it is. */
export class FakeWatcher {
  static all: FakeWatcher[] = [];
  watched: Element | null = null;
  constructor(
    private readonly tell: (seen: Array<{ isIntersecting: boolean }>) => void,
    readonly options: { root?: Element | null; rootMargin?: string },
  ) {
    FakeWatcher.all.push(this);
  }
  observe = (el: Element) => void (this.watched = el);
  disconnect = () => void (this.watched = null);
  async see(isIntersecting: boolean) {
    await act(async () => this.tell([{ isIntersecting }]));
    await settle();
  }
}

/** For `beforeEach`: every picture is drawn, and its address ends in the size of its file. */
export function fakePictures(): void {
  FakeWatcher.all = [];
  globalThis.IntersectionObserver = FakeWatcher as unknown as typeof IntersectionObserver;
  URL.createObjectURL = (file) => `blob:${(file as Blob).size}`;
  URL.revokeObjectURL = () => {};
}

export const watcherOf = (el: Element): FakeWatcher => FakeWatcher.all.find((w) => w.watched === el)!;

/** `sizes` says how large the picture of each game is. */
export function fakeCovers(sizes: Record<string, number>) {
  const asked: string[] = [];
  const api: CoversApi = {
    async cover(id) {
      asked.push(id);
      return new ArrayBuffer(sizes[id] ?? 0);
    },
  };
  return { asked, sizes, covers: new Covers(api) };
}
