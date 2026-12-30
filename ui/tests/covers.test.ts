import assert from "node:assert/strict";
import { afterEach, beforeEach, describe, test } from "node:test";
import { Covers } from "../src/lib/covers";

/** Answers when the test says so. A picture is named by the word in its file. */
class FakeCovers {
  asked: string[] = [];
  private readonly answers: Array<{ id: string; resolve(b: ArrayBuffer): void; reject(why: unknown): void }> = [];
  cover = (id: string) => {
    this.asked.push(id);
    return new Promise<ArrayBuffer>((resolve, reject) => this.answers.push({ id, resolve, reject }));
  };
  /** Answer the oldest open question about this game. */
  async answer(id: string, word: string | null) {
    const at = this.answers.findIndex((a) => a.id === id);
    const [open] = this.answers.splice(at, 1);
    if (word === null) open!.reject("the library has no such game");
    else open!.resolve(new TextEncoder().encode(word).buffer as ArrayBuffer);
    await new Promise((resolve) => setImmediate(resolve));
  }
}

/** The files whose address the page made and did not give back. */
const files = new Map<string, Blob>();
beforeEach(() => {
  files.clear();
  let n = 0;
  URL.createObjectURL = (file) => {
    const url = `blob:${++n}`;
    files.set(url, file as Blob);
    return url;
  };
  URL.revokeObjectURL = (url) => void files.delete(url);
});
const wordOf = async (url: string | null | undefined) => (url ? await files.get(url)?.text() : url);

describe("the pictures of the games", () => {
  test("each is asked for once, and is known when the answer is there", async () => {
    const api = new FakeCovers();
    const covers = new Covers(api);
    let told = 0;
    covers.subscribe(() => told++);
    assert.equal(covers.of("a"), undefined, "nobody knows yet");
    covers.want("a");
    covers.want("a");
    assert.equal(covers.of("a"), undefined);
    await api.answer("a", "A");
    assert.equal(await wordOf(covers.of("a")), "A");
    assert.equal(told, 1);
    covers.want("a");
    assert.deepEqual(api.asked, ["a"]);
  });

  test("four are asked for at a time, in the order in which they were wanted", async () => {
    const api = new FakeCovers();
    const covers = new Covers(api);
    for (const id of ["a", "b", "c", "d", "e", "f"]) covers.want(id);
    assert.deepEqual(api.asked, ["a", "b", "c", "d"]);
    await api.answer("c", "C");
    assert.deepEqual(api.asked, ["a", "b", "c", "d", "e"]);
    await api.answer("a", null);
    assert.deepEqual(api.asked, ["a", "b", "c", "d", "e", "f"]);
  });

  test("an empty answer and a refusal both mean that there is no picture", async () => {
    const api = new FakeCovers();
    const covers = new Covers(api);
    covers.want("a");
    covers.want("b");
    await api.answer("a", "");
    await api.answer("b", null);
    assert.equal(covers.of("a"), null);
    assert.equal(covers.of("b"), null);
    assert.equal(files.size, 0);
  });

  test("a file that cannot be drawn counts as no picture", async () => {
    const api = new FakeCovers();
    const covers = new Covers(api);
    covers.want("a");
    await api.answer("a", "half a picture");
    covers.broken("a");
    assert.equal(covers.of("a"), null);
    assert.equal(files.size, 0);
  });

  test("a picture that changed is asked for again, and the old one stays until the new one is there", async () => {
    const api = new FakeCovers();
    const covers = new Covers(api);
    covers.want("a");
    await api.answer("a", "old");
    covers.again("a");
    assert.equal(await wordOf(covers.of("a")), "old");
    await api.answer("a", "new");
    assert.equal(await wordOf(covers.of("a")), "new");
    assert.equal(files.size, 1, "the old one is given back");
    covers.again("a");
    await api.answer("a", "");
    assert.equal(covers.of("a"), null);
    assert.equal(files.size, 0);
  });

  test("an answer that was overtaken does not count", async () => {
    const api = new FakeCovers();
    const covers = new Covers(api);
    covers.want("a");
    covers.again("a");
    await api.answer("a", "old");
    assert.equal(covers.of("a"), undefined);
    await api.answer("a", "new");
    assert.equal(await wordOf(covers.of("a")), "new");
    assert.equal(files.size, 1);
  });

  test("pictures that nobody looks at any longer are given back, and each can be wanted again", async () => {
    const api = new FakeCovers();
    const covers = new Covers(api);
    for (const id of ["a", "b", "c", "d", "e", "f"]) covers.want(id);
    await api.answer("a", "A");
    covers.drop();
    assert.equal(covers.of("a"), undefined);
    await api.answer("b", "too late");
    assert.equal(covers.of("b"), undefined);
    assert.equal(files.size, 0);
    assert.deepEqual(api.asked, ["a", "b", "c", "d", "e"], "the last one still waited");
    covers.want("a");
    await api.answer("a", "again");
    assert.equal(await wordOf(covers.of("a")), "again");
  });

  test("one that nobody wanted yet is not asked for because it changed", () => {
    const api = new FakeCovers();
    new Covers(api).again("a");
    assert.deepEqual(api.asked, []);
  });

  test("when any of them can have changed, all that were wanted are asked for again", async () => {
    const api = new FakeCovers();
    const covers = new Covers(api);
    covers.want("a");
    covers.want("b");
    await api.answer("a", "A");
    await api.answer("b", "");
    covers.freshen();
    assert.deepEqual(api.asked, ["a", "b", "a", "b"]);
    await api.answer("b", "B");
    assert.equal(await wordOf(covers.of("a")), "A");
    assert.equal(await wordOf(covers.of("b")), "B");
  });
});

describe("a very large picture", () => {
  const LARGE = "x".repeat(512 * 1024 + 1);
  /** What the browser was asked to draw, and with which wishes. */
  let drawn: Array<{ bytes: number; wishes: unknown }>;
  let draw: () => Promise<void>;
  const browser = globalThis as unknown as Record<string, unknown>;
  beforeEach(() => {
    drawn = [];
    draw = async () => {};
    browser.createImageBitmap = async (file: Blob, wishes: unknown) => {
      drawn.push({ bytes: file.size, wishes });
      await draw();
      return { width: 768, height: 432 };
    };
    browser.OffscreenCanvas = class {
      private readonly size: string;
      private shown = "nothing";
      constructor(width: number, height: number) {
        this.size = `${width}x${height}`;
      }
      getContext = (kind: string) => ({ transferFromImageBitmap: () => (this.shown = `a picture by ${kind}`) });
      convertToBlob = async ({ type, quality }: ImageEncodeOptions) => new Blob([`${this.shown}, ${this.size}, ${type} ${quality}`]);
    };
  });
  afterEach(() => {
    delete browser.createImageBitmap;
    delete browser.OffscreenCanvas;
  });

  test("is kept only as large as a card needs it", async () => {
    const api = new FakeCovers();
    const covers = new Covers(api);
    covers.want("a");
    await api.answer("a", LARGE);
    assert.equal(await wordOf(covers.of("a")), "a picture by bitmaprenderer, 768x432, image/webp 0.9");
    assert.deepEqual(drawn, [{ bytes: LARGE.length, wishes: { resizeHeight: 432, resizeQuality: "high" } }]);
  });

  test("stays as it is when the browser cannot make it smaller", async () => {
    draw = async () => {
      throw new Error("this is no picture");
    };
    const api = new FakeCovers();
    const covers = new Covers(api);
    covers.want("a");
    await api.answer("a", LARGE);
    assert.equal(await wordOf(covers.of("a")), LARGE);
  });

  test("others are left alone", async () => {
    const api = new FakeCovers();
    const covers = new Covers(api);
    covers.want("a");
    await api.answer("a", LARGE.slice(1));
    assert.equal(await wordOf(covers.of("a")), LARGE.slice(1));
    assert.deepEqual(drawn, []);
  });

  test("holds its place among the four until it is small", async () => {
    let ready = () => {};
    draw = () => new Promise((resolve) => (ready = resolve));
    const api = new FakeCovers();
    const covers = new Covers(api);
    for (const id of ["a", "b", "c", "d", "e"]) covers.want(id);
    await api.answer("a", LARGE);
    assert.deepEqual(api.asked, ["a", "b", "c", "d"]);
    assert.equal(covers.of("a"), undefined);
    ready();
    await new Promise((resolve) => setImmediate(resolve));
    assert.deepEqual(api.asked, ["a", "b", "c", "d", "e"]);
    assert.match((await wordOf(covers.of("a")))!, /^a picture/);
  });
});
