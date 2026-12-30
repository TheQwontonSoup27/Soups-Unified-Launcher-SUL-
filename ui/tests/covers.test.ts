import assert from "node:assert/strict";
import { beforeEach, describe, test } from "node:test";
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
