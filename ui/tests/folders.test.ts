import assert from "node:assert/strict";
import { describe, test } from "node:test";
import { FoldersController, type FolderView, type FoldersApi } from "../src/lib/folders";
import { aFolder, fakeFolders } from "./folders-fake";

describe("the folders the owner added", () => {
  test("they are read, and a problem with that is said", async () => {
    const c = new FoldersController(fakeFolders([aFolder()]).api);
    await c.load();
    assert.deepEqual(c.getSnapshot(), { folders: [aFolder()], busy: false, error: null });

    const broken: FoldersApi = { ...fakeFolders().api, view: async () => Promise.reject("the library could not be opened") };
    const c2 = new FoldersController(broken);
    await c2.load();
    assert.deepEqual(c2.getSnapshot(), { folders: [], busy: false, error: "the library could not be opened" });
  });

  test("adding sends what was typed, without the blanks around it, and takes the list that comes back", async () => {
    const { api, calls } = fakeFolders();
    const c = new FoldersController(api);
    assert.equal(await c.add("  E:\\Mine ", " Puzzle games ", true), true);
    assert.deepEqual(calls, ["add E:\\Mine | Puzzle games | true"]);
    assert.deepEqual(c.getSnapshot().folders.map((f) => [f.path, f.kind, f.adult]), [["E:\\Mine", "Puzzle games", true]]);
  });

  test("an empty field is turned away with the reason, and nothing is sent", async () => {
    const { api, calls } = fakeFolders();
    const c = new FoldersController(api);
    assert.equal(await c.add(" ", "Puzzle games", false), false);
    assert.match(c.getSnapshot().error ?? "", /path of the folder/);
    assert.equal(await c.add("E:\\Mine", " ", false), false);
    assert.match(c.getSnapshot().error ?? "", /what kind of games/);
    assert.deepEqual(calls, []);
  });

  test("a refusal is shown in the core's words, changes nothing, and is gone after the next success", async () => {
    const { api } = fakeFolders([aFolder()]);
    const refusing: FoldersApi = { ...api, add: async (path, kind, adult) => (path === "E:\\Nope" ? Promise.reject("there is no folder E:\\Nope") : api.add(path, kind, adult)) };
    const c = new FoldersController(refusing);
    await c.load();
    assert.equal(await c.add("E:\\Nope", "Puzzle games", false), false);
    assert.equal(c.getSnapshot().error, "there is no folder E:\\Nope");
    assert.equal(c.getSnapshot().folders.length, 1);
    assert.equal(await c.add("E:\\Other", "Puzzle games", false), true);
    assert.equal(c.getSnapshot().error, null);
  });

  test("removing sends the id; one change runs at a time", async () => {
    const { api, calls } = fakeFolders([aFolder()]);
    let finish = () => {};
    const slow: FoldersApi = { ...api, remove: async (id) => (await new Promise<void>((r) => (finish = r)), api.remove(id)) };
    const c = new FoldersController(slow);
    await c.load();
    const first = c.remove("folder-1");
    assert.equal(c.getSnapshot().busy, true);
    assert.equal(await c.remove("folder-1"), false);
    assert.equal(await c.add("E:\\Other", "Puzzle games", false), false);
    finish();
    assert.equal(await first, true);
    assert.deepEqual(calls, ["view", "remove folder-1"]);
    assert.deepEqual(c.getSnapshot(), { folders: [], busy: false, error: null });
  });

  test("an answer of the wrong shape is not used", async () => {
    for (const wrong of [null, {}, [{ id: "x" }], ["x"]]) {
      const c = new FoldersController({ ...fakeFolders().api, view: async () => wrong as unknown as FolderView[] });
      await c.load();
      assert.deepEqual(c.getSnapshot().folders, []);
      assert.match(c.getSnapshot().error ?? "", /shape/);
    }
  });

  test("without a backend nothing happens", async () => {
    const c = new FoldersController(null);
    await c.load();
    assert.equal(c.hasBackend, false);
    assert.equal(await c.add("E:\\Mine", "Puzzle games", false), false);
    assert.equal(await c.remove("folder-1"), false);
    assert.deepEqual(c.getSnapshot(), { folders: [], busy: false, error: null });
  });
});
