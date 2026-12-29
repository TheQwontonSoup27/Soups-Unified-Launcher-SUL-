import { absent, mount, resetBrowser, settle, stubObjectUrls, waitFor } from "./dom";
import assert from "node:assert/strict";
import { File as NodeFile } from "node:buffer";
import { afterEach, beforeEach, describe, test } from "node:test";
import {
  ACCEPTED, DEFAULT_BG, clearCustomBg, isAcceptedType, isVideoType, loadBg, loadCustomBg, saveBg, saveCustomBg, withPictures,
} from "../src/background";
import { BackgroundLayer } from "../src/components/BackgroundLayer";
import { SettingsProvider } from "../src/settings";

const KEY = "sul.bg";
let undo: Array<() => void> = [];
beforeEach(() => resetBrowser());
afterEach(async () => {
  for (const f of undo.reverse()) f();
  undo = [];
  await clearCustomBg();
});

/** Make `localStorage` fail the way it does in a private window or with site data blocked. */
function breakStorage(): () => void {
  const proto = Object.getPrototypeOf(localStorage) as Storage;
  const original = { get: proto.getItem, set: proto.setItem };
  const fail = () => {
    throw new Error("storage blocked");
  };
  proto.getItem = fail;
  proto.setItem = fail;
  return () => {
    proto.getItem = original.get;
    proto.setItem = original.set;
  };
}

describe("background settings in localStorage", () => {
  test("a fresh browser gets the default: a solid colour, 35% dimming", () => {
    assert.deepEqual(loadBg(), { mode: "solid", galleryId: "", overlay: 0.35 });
    assert.deepEqual(DEFAULT_BG, loadBg());
  });

  test("what was saved is read back", () => {
    saveBg({ mode: "gallery", galleryId: "w07", overlay: 0.5 });
    assert.deepEqual(loadBg(), { mode: "gallery", galleryId: "w07", overlay: 0.5 });
    saveBg({ mode: "custom", galleryId: "", overlay: 0 });
    assert.deepEqual(loadBg(), { mode: "custom", galleryId: "", overlay: 0 }, "0% is a valid dimming, not a missing value");
    saveBg({ mode: "solid", galleryId: "", overlay: 0.9 });
    assert.equal(loadBg().overlay, 0.9, "90% is the most the slider offers");
  });

  test("damaged or hand-edited values fall back to safe ones, field by field", () => {
    localStorage.setItem(KEY, JSON.stringify({ mode: "hologram", galleryId: 7, overlay: 5 }));
    assert.deepEqual(loadBg(), { mode: "solid", galleryId: "", overlay: 0.35 });
    localStorage.setItem(KEY, JSON.stringify({ mode: "gallery", galleryId: "w02", overlay: -0.1 }));
    assert.deepEqual(loadBg(), { mode: "gallery", galleryId: "w02", overlay: 0.35 });
    localStorage.setItem(KEY, JSON.stringify({ overlay: "0.5" }));
    assert.equal(loadBg().overlay, 0.35, "a number written as text is not trusted");
    localStorage.setItem(KEY, "{not json");
    assert.deepEqual(loadBg(), DEFAULT_BG);
  });

  test("blocked storage never throws: reading gives the default and writing is silently skipped", () => {
    undo.push(breakStorage());
    assert.deepEqual(loadBg(), DEFAULT_BG);
    assert.doesNotThrow(() => saveBg({ mode: "gallery", galleryId: "w01", overlay: 0.2 }));
  });
});

describe("accepted file types", () => {
  test("only pictures, GIFs and short-video containers are accepted", () => {
    for (const ok of ["image/png", "image/jpeg", "image/webp", "image/gif", "video/mp4", "video/webm"]) assert.ok(isAcceptedType(ok), ok);
    for (const no of ["", "application/pdf", "image/svg+xml", "image/bmp", "video/quicktime", "text/html", "image/png; charset=x"]) {
      assert.ok(!isAcceptedType(no), JSON.stringify(no));
    }
    assert.equal(ACCEPTED.split(",").length, 6, "the picker's accept list matches the checked list");
  });

  test("videos are told apart from pictures", () => {
    assert.ok(isVideoType("video/mp4"));
    assert.ok(isVideoType("video/webm"));
    assert.ok(!isVideoType("image/gif"));
  });
});

describe("the stored custom file (IndexedDB)", () => {
  test("nothing is stored at first", async () => {
    assert.equal(await loadCustomBg(), null);
  });

  test("a saved file comes back whole, and clearing removes it", async () => {
    const blob = new NodeFile(["hello"], "pic.png", { type: "image/png" });
    assert.equal(await saveCustomBg({ blob: blob as unknown as Blob, type: "image/png", name: "pic.png" }), true);
    const back = await loadCustomBg();
    assert.equal(back?.name, "pic.png");
    assert.equal(back?.type, "image/png");
    assert.equal(await (back!.blob as Blob).text(), "hello");

    await clearCustomBg();
    assert.equal(await loadCustomBg(), null);
  });

  test("saving again replaces the single stored background", async () => {
    await saveCustomBg({ blob: new NodeFile(["a"], "a.png", { type: "image/png" }) as unknown as Blob, type: "image/png", name: "a.png" });
    await saveCustomBg({ blob: new NodeFile(["b"], "b.mp4", { type: "video/mp4" }) as unknown as Blob, type: "video/mp4", name: "b.mp4" });
    assert.equal((await loadCustomBg())?.name, "b.mp4");
  });

  test("when the browser has no usable database, saving says false and the others do not throw", async () => {
    const realOpen = indexedDB.open.bind(indexedDB);
    indexedDB.open = (() => {
      throw new Error("blocked");
    }) as typeof indexedDB.open;
    try {
      assert.equal(await saveCustomBg({ blob: new NodeFile(["a"], "a.png") as unknown as Blob, type: "image/png", name: "a.png" }), false);
      assert.equal(await loadCustomBg(), null);
      await assert.doesNotReject(clearCustomBg());
    } finally {
      indexedDB.open = realOpen;
    }
  });
});

test("the gallery has only the pictures that are built in, in the order of the list", () => {
  const w = (id: string) => ({ id, name: id, file: `wallpapers/${id}.jpg`, thumb: `wallpapers/thumbs/${id}.jpg`, lowRes: false });
  const list = ["a", "b", "c", "d"].map(w);
  const pictures = ["wallpapers/README.md", "wallpapers/d.jpg", "wallpapers/thumbs/d.jpg", "wallpapers/b.jpg", "wallpapers/thumbs/b.jpg", "wallpapers/c.jpg", "wallpapers/thumbs/a.jpg"];
  assert.deepEqual(withPictures(list, pictures), [w("b"), w("d")], "c has no small picture, and a only that");
  assert.deepEqual(withPictures(list, []), [], "a fresh clone has none");
});

describe("the background layer", () => {
  const wallpapers = [{ id: "w01", name: "One", file: "wallpapers/w01.jpg", thumb: "wallpapers/thumbs/w01.jpg", lowRes: false }];

  async function layer() {
    const m = await mount(
      <SettingsProvider wallpapers={wallpapers}>
        <BackgroundLayer />
      </SettingsProvider>,
    );
    await settle();
    return m;
  }

  test("a solid background has no picture and no dimming layer, and is hidden from screen readers", async () => {
    const { host, unmount } = await layer();
    const el = host.querySelector(".bg-layer")!;
    assert.equal(el.getAttribute("aria-hidden"), "true");
    absent(el.querySelector("img, video"));
    absent(el.querySelector(".bg-dim"));
    unmount();
  });

  test("a gallery background shows that image, dimmed by the saved amount", async () => {
    localStorage.setItem(KEY, JSON.stringify({ mode: "gallery", galleryId: "w01", overlay: 0.5 }));
    const { host, unmount } = await layer();
    assert.equal(host.querySelector("img")?.getAttribute("src"), "wallpapers/w01.jpg");
    assert.equal((host.querySelector(".bg-dim") as HTMLElement).style.opacity, "0.5");
    unmount();
  });

  test("a gallery choice that no longer exists shows nothing rather than a broken image", async () => {
    localStorage.setItem(KEY, JSON.stringify({ mode: "gallery", galleryId: "gone", overlay: 0.5 }));
    const { host, unmount } = await layer();
    absent(host.querySelector("img, video"));
    absent(host.querySelector(".bg-dim"));
    unmount();
  });

  test("My file shows nothing until a file is actually stored", async () => {
    localStorage.setItem(KEY, JSON.stringify({ mode: "custom", galleryId: "", overlay: 0.3 }));
    const { host, unmount } = await layer();
    absent(host.querySelector("img, video"));
    unmount();
  });

  test("a moving background stops while SUL is hidden and carries on when it is back", async () => {
    const urls = stubObjectUrls();
    undo.push(() => urls.restore());
    const calls: string[] = [];
    const proto = HTMLMediaElement.prototype;
    const original = { play: proto.play, pause: proto.pause };
    proto.play = async () => void calls.push("play");
    proto.pause = () => void calls.push("pause");
    undo.push(() => Object.assign(proto, original));
    let hidden = false;
    Object.defineProperty(document, "hidden", { configurable: true, get: () => hidden });
    undo.push(() => void delete (document as { hidden?: boolean }).hidden);
    const hide = (now: boolean) => {
      hidden = now;
      document.dispatchEvent(new Event("visibilitychange"));
    };

    localStorage.setItem(KEY, JSON.stringify({ mode: "custom", galleryId: "", overlay: 0.3 }));
    await saveCustomBg({ blob: new NodeFile(["x"], "v.webm", { type: "video/webm" }) as unknown as Blob, type: "video/webm", name: "v.webm" });
    const { host, unmount } = await layer();
    await waitFor(() => host.querySelector("video") !== null, "the stored video to be read and shown");
    calls.length = 0;

    hide(true);
    assert.deepEqual(calls, ["pause"]);
    hide(false);
    assert.deepEqual(calls, ["pause", "play"]);
    unmount();
    hide(true);
    assert.deepEqual(calls, ["pause", "play"], "a background that is gone is left alone");
  });

  test("a stored picture is shown as an image; a stored video plays muted and looped", async () => {
    const urls = stubObjectUrls();
    undo.push(() => urls.restore());
    localStorage.setItem(KEY, JSON.stringify({ mode: "custom", galleryId: "", overlay: 0.3 }));

    await saveCustomBg({ blob: new NodeFile(["x"], "p.png", { type: "image/png" }) as unknown as Blob, type: "image/png", name: "p.png" });
    let m = await layer();
    await waitFor(() => m.host.querySelector("img") !== null, "the stored picture to be read and shown");
    assert.match(m.host.querySelector("img")?.getAttribute("src") ?? "", /^blob:test\//);
    absent(m.host.querySelector("video"));
    m.unmount();

    await saveCustomBg({ blob: new NodeFile(["x"], "v.mp4", { type: "video/mp4" }) as unknown as Blob, type: "video/mp4", name: "v.mp4" });
    m = await layer();
    await waitFor(() => m.host.querySelector("video") !== null, "the stored video to be read and shown");
    const video = m.host.querySelector("video")!;
    assert.ok(video, "a video element");
    assert.ok(video.hasAttribute("autoplay") && video.hasAttribute("loop") && video.hasAttribute("muted") && video.hasAttribute("playsinline"));
    absent(m.host.querySelector("img"));
    m.unmount();
  });
});
