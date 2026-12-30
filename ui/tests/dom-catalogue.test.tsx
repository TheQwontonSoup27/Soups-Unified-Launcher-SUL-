import { absent, click, installTauri, mount, one, resetBrowser, settle, submit, type, waitFor, withText } from "./dom";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { dirname, join, resolve } from "node:path";
import { afterEach, beforeEach, describe, test } from "node:test";
import { fileURLToPath } from "node:url";
import { useState } from "react";
import { tauriCatalogueApi, type CatalogueView, type GameDetail } from "../src/lib/catalogue";
import type { GameView } from "../src/lib/library";
import GameLibrary from "../src/views/GameLibrary";
import { aDetail, fakeCatalogue } from "./catalogue-fake";
import { aLibrary, gogGame, steamGame } from "./fixtures";

beforeEach(() => resetBrowser());

const GAMES: GameView[] = [steamGame, gogGame];
const HD = steamGame.name; // "Helldivers 2"
const ALPHA = gogGame.name; // "Alpha"

async function page() {
  const fake = fakeCatalogue(GAMES);
  const m = await mount(<GameLibrary api={aLibrary(GAMES)} managerApi={null} playApi={null} catalogueApi={fake.api} />);
  await settle();
  return { fake, ...m };
}

/** The cards in the grid, by name, in the order shown. */
const shown = (host: HTMLElement) => [...(host.querySelector("[aria-label='Your games']")?.querySelectorAll("article h3") ?? [])].map((h) => h.textContent);
const card = (host: HTMLElement, name: string) => withText(one(host, "[aria-label='Your games']"), "article h3", name).closest("article") as HTMLElement;
const detailsButton = (host: HTMLElement, name: string) => one<HTMLButtonElement>(card(host, name), `button[aria-label='Details of ${name}']`);
const panel = (host: HTMLElement, name: string) => one(host, `section[aria-label='Details of ${name}']`);
const alertText = (host: HTMLElement) => [...host.querySelectorAll("[role=alert]")].map((e) => e.textContent).join(" | ");
const statusOf = (host: HTMLElement, name: string) => one(panel(host, name), "[role=status]").textContent ?? "";

async function openDetails(host: HTMLElement, name: string) {
  await click(detailsButton(host, name));
  await waitFor(() => !/Loading details/.test(panel(host, name).textContent ?? ""), `details of ${name}`);
}

describe("a game's details, opened from its card", () => {
  test("Details opens inside that game's card only, says it is loading, then shows what SUL knows", async () => {
    const { fake, host, unmount } = await page();
    const release = fake.holdDetail(gogGame.id);
    await click(detailsButton(host, ALPHA));
    assert.match(statusOf(host, ALPHA), /Loading details/);
    assert.equal(detailsButton(host, ALPHA).getAttribute("aria-expanded"), "true");
    assert.equal(detailsButton(host, ALPHA).textContent, "Details", "the text stays, so the card keeps its size");
    assert.ok(card(host, ALPHA).contains(panel(host, ALPHA)), "the details belong to the game");
    absent(one(card(host, ALPHA), ".game-card").querySelector(".game-detail"), "but they are not in its box, which stays as it is");
    assert.ok(card(host, ALPHA).contains(one(host, ".game-card-open")), "only this card is marked");
    absent(host.querySelector(`section[aria-label='Details of ${HD}']`));
    release();
    await waitFor(() => !/Loading details/.test(panel(host, ALPHA).textContent ?? ""), "the details");

    const [first, ...parts] = panel(host, ALPHA).children;
    assert.match(first!.textContent ?? "", /^Now: Not running/, "what a player looks for comes first");
    assert.deepEqual(parts.slice(0, 3).map((el) => el.getAttribute("aria-label")), ["Categories of this game", "Artwork of this game", "What SUL can do with this game"]);

    const text = panel(host, ALPHA).textContent ?? "";
    assert.match(text, /Adapter:\s*none registered/);
    assert.match(text, /Now:\s*Not running/);
    assert.match(text, /No adapter is registered for this game/);
    assert.match(text, /SUL has no build of this game yet/);
    assert.equal(one(panel(host, ALPHA), "div[aria-label='Builds of this game'] p").textContent, "None yet.", "the builds list says it is empty instead of showing nothing");
    assert.equal(one(panel(host, ALPHA), ".badge").textContent, "Not investigated");
    unmount();
  });

  test("builds, the adapter, the capability label and what is running come from the core's detail, in words", async () => {
    const { fake, host, unmount } = await page();
    const detail: Partial<GameDetail> = {
      builds: [
        { build_id: "gog-1-stable-1", slot: "stable", state: "ready", managed: false, active: true },
        { build_id: "gog-1-experimental-1", slot: "experimental", state: "failed", managed: true, active: false },
      ],
      adapter: { id: "made-up", version: "0.1" },
      capability: "experimental",
      capability_label: "Experimental",
      launch: { state: "running", pid: 4242, build_id: "gog-1-stable-1", since_unix: 1_700_000_000 },
      notes: ["Only made-up programs were tested."],
    };
    fake.setDetail(gogGame.id, detail);
    await openDetails(host, ALPHA);
    const p = panel(host, ALPHA);
    assert.equal(one(p, ".badge").textContent, "Experimental");
    assert.match(p.textContent ?? "", /Adapter:\s*made-up 0\.1/);
    assert.match(p.textContent ?? "", /Now:\s*Running \(process 4242\)/);
    const builds = [...one(p, "div[aria-label='Builds of this game']").querySelectorAll("li")].map((li) => li.textContent ?? "");
    assert.equal(builds.length, 2);
    assert.match(builds[0]!, /gog-1-stable-1.*stable.*install stays in place.*active/);
    assert.match(builds[1]!, /gog-1-experimental-1.*experimental.*managed copy.*Does not match its manifest/);
    assert.doesNotMatch(builds[1]!, /active/);
    assert.match(one(p, "ul[aria-label=Notes]").textContent ?? "", /Only made-up programs were tested\./);
    unmount();
  });

  test("pressing Details again, or Close, hides the details; opening a second game replaces the first", async () => {
    const { host, unmount } = await page();
    await openDetails(host, ALPHA);
    await click(detailsButton(host, ALPHA));
    absent(host.querySelector(`section[aria-label='Details of ${ALPHA}']`));
    assert.equal(detailsButton(host, ALPHA).getAttribute("aria-expanded"), "false");

    await openDetails(host, ALPHA);
    await openDetails(host, HD);
    absent(host.querySelector(`section[aria-label='Details of ${ALPHA}']`));
    assert.ok(panel(host, HD));

    await click(one(panel(host, HD), "button[aria-label='Close details']"));
    absent(host.querySelector("section[aria-label^='Details of']"));
    unmount();
  });

  describe("what it opens is below the card and can be long, so the page moves", () => {
    /** Each time the page was moved: to which game, and how. */
    const moved: string[] = [];
    const real = HTMLElement.prototype.scrollIntoView;
    beforeEach(() => {
      moved.length = 0;
      HTMLElement.prototype.scrollIntoView = function (how) {
        moved.push(`${one(this, "h3").textContent}: ${(how as ScrollIntoViewOptions).block}`);
      };
    });
    afterEach(() => {
      HTMLElement.prototype.scrollIntoView = real;
    });
    const matrixButton = (host: HTMLElement, name: string) => withText(card(host, name), "button", "Compatibility");

    test("opening brings the card to the top; opening more below it, or closing a part of it, moves nothing", async () => {
      const { host, unmount } = await page();
      await openDetails(host, ALPHA);
      assert.deepEqual(moved.splice(0), ["Alpha: start"]);
      await click(withText(panel(host, ALPHA), "button", "Co-op"));
      await click(matrixButton(host, ALPHA));
      await click(detailsButton(host, ALPHA));
      assert.deepEqual(moved, []);
      await click(matrixButton(host, ALPHA));
      await click(matrixButton(host, HD));
      assert.deepEqual(moved, ["Alpha: nearest", `${HD}: start`]);
      unmount();
    });

    test("Close is at the far end of the details, so closing brings the card back into the window", async () => {
      const { host, unmount } = await page();
      await openDetails(host, ALPHA);
      moved.length = 0;
      await click(one(panel(host, ALPHA), "button[aria-label='Close details']"));
      assert.deepEqual(moved, ["Alpha: nearest"]);
      unmount();
    });

    test("when a second game replaces the first, the page goes to the second only, wherever it stands", async () => {
      const { host, unmount } = await page();
      await openDetails(host, ALPHA);
      await openDetails(host, HD);
      await openDetails(host, ALPHA);
      assert.deepEqual(moved, ["Alpha: start", `${HD}: start`, "Alpha: start"]);
      unmount();
    });

    test("an open game that a search hid and shows again does not pull the page to it", async () => {
      const [lib, fake] = [aLibrary(GAMES), fakeCatalogue(GAMES)];
      function Page() {
        const [query, setQuery] = useState("");
        return (
          <>
            <button type="button" onClick={() => setQuery(query === "" ? "hell" : "")}>
              Search
            </button>
            <GameLibrary api={lib} managerApi={null} playApi={null} catalogueApi={fake.api} query={query} />
          </>
        );
      }
      const { host, unmount } = await mount(<Page />);
      await settle();
      await openDetails(host, ALPHA);
      moved.length = 0;
      await click(withText(host, "button", "Search"));
      assert.deepEqual(shown(host), [HD]);
      await click(withText(host, "button", "Search"));
      assert.ok(panel(host, ALPHA));
      assert.deepEqual(moved, []);
      unmount();
    });
  });

  test("details that cannot be read are shown as an error, and Refresh tries again", async () => {
    const { fake, host, unmount } = await page();
    fake.failNext("detail", "the catalogue file could not be read");
    await click(detailsButton(host, ALPHA));
    await waitFor(() => /could not be read/.test(alertText(host)), "the error");
    absent(panel(host, ALPHA).querySelector(".badge"));
    assert.doesNotMatch(statusOf(host, ALPHA), /Loading details/);

    await click(one(panel(host, ALPHA), "button[aria-label='Refresh details']"));
    await waitFor(() => panel(host, ALPHA).querySelector(".badge") !== null, "the details after refreshing");
    assert.equal(alertText(host), "");
    unmount();
  });

  test("Refresh picks up what changed behind the page (a build became active, a game started)", async () => {
    const { fake, host, unmount } = await page();
    await openDetails(host, ALPHA);
    assert.match(panel(host, ALPHA).textContent ?? "", /Now:\s*Not running/);
    fake.setDetail(gogGame.id, { launch: { state: "running", pid: 99, build_id: "gog-1-stable-1", since_unix: 1_700_000_000 } });
    await click(one(panel(host, ALPHA), "button[aria-label='Refresh details']"));
    await waitFor(() => /Running \(process 99\)/.test(panel(host, ALPHA).textContent ?? ""), "the new state");
    unmount();
  });
});

describe("a game's artwork reference", () => {
  test("it says what is and is not done: only the place of the file is kept, nothing is copied, and the card shows it", async () => {
    const { host, unmount } = await page();
    await openDetails(host, ALPHA);
    const art = one(panel(host, ALPHA), "div[aria-label='Artwork of this game']");
    assert.match(art.textContent ?? "", /No image chosen\./);
    assert.match(art.textContent ?? "", /The card shows the image you choose here/);
    assert.match(art.textContent ?? "", /SUL only remembers where it is and does not copy it/);
    assert.match(art.textContent ?? "", /the picture that Steam keeps on this PC, or the one SUL found online/);
    absent(art.querySelector("button[aria-label='Clear artwork']"), "nothing to clear yet");
    unmount();
  });

  test("a path is sent trimmed, shown the way it was typed (without the \\\\?\\ prefix), and can be cleared", async () => {
    const { fake, host, unmount } = await page();
    await openDetails(host, ALPHA);
    const art = () => one(panel(host, ALPHA), "div[aria-label='Artwork of this game']");
    await type(one<HTMLInputElement>(art(), "input[type=text]"), "  C:\\Pictures\\alpha.png ");
    await submit(one<HTMLFormElement>(art(), "form"));
    await waitFor(() => /Artwork reference saved\. The image is not copied\./.test(statusOf(host, ALPHA)), "the notice");
    assert.deepEqual(fake.edits(), [{ op: "setArtwork", args: [gogGame.id, "C:\\Pictures\\alpha.png"] }]);
    assert.equal(one(art(), "code").textContent, "C:\\Pictures\\alpha.png");
    assert.equal(one<HTMLInputElement>(art(), "input[type=text]").value, "");

    await click(one(art(), "button[aria-label='Clear artwork']"));
    await waitFor(() => /Artwork reference cleared\./.test(statusOf(host, ALPHA)), "the notice");
    assert.deepEqual(fake.edits()[1], { op: "setArtwork", args: [gogGame.id, null] });
    assert.match(art().textContent ?? "", /No image chosen\./);
    unmount();
  });

  test("while it is being saved the buttons are held and the page says so", async () => {
    const { fake, host, unmount } = await page();
    await openDetails(host, ALPHA);
    const art = one(panel(host, ALPHA), "div[aria-label='Artwork of this game']");
    await type(one<HTMLInputElement>(art, "input[type=text]"), "C:\\Pictures\\alpha.png");
    const release = fake.hold();
    await submit(one<HTMLFormElement>(art, "form"));
    assert.equal(statusOf(host, ALPHA), "Saving…");
    for (const label of ["Use this image", "Refresh details"]) {
      assert.equal(one<HTMLButtonElement>(panel(host, ALPHA), `button[aria-label='${label}']`).disabled, true, label);
    }
    release();
    await waitFor(() => statusOf(host, ALPHA) !== "Saving…", "the save to finish");
    unmount();
  });

  test("a blank path is turned away on the page; a file the core will not use is shown in the core's words and the typed path stays", async () => {
    const { fake, host, unmount } = await page();
    await openDetails(host, ALPHA);
    const art = () => one(panel(host, ALPHA), "div[aria-label='Artwork of this game']");
    await submit(one<HTMLFormElement>(art(), "form"));
    assert.match(alertText(host), /Type the path of an image file first\./);
    assert.deepEqual(fake.edits(), []);

    await type(one<HTMLInputElement>(art(), "input[type=text]"), "C:\\Games\\alpha.exe");
    await submit(one<HTMLFormElement>(art(), "form"));
    await waitFor(() => /must be a \.png, \.jpg, \.jpeg or \.webp file/.test(alertText(host)), "the refusal");
    assert.equal(one<HTMLInputElement>(art(), "input[type=text]").value, "C:\\Games\\alpha.exe");
    assert.match(art().textContent ?? "", /No image chosen\./);
    unmount();
  });
});

describe("the real wiring", () => {
  const ROOT = resolve(dirname(fileURLToPath(import.meta.url)), "..", "..");
  const rust = (rel: string) => readFileSync(join(ROOT, rel), "utf8");
  const camel = (snake: string) => snake.replace(/_([a-z])/g, (_, c: string) => c.toUpperCase());
  /** Top-level parameter names of a Rust command, camelCased, without `State`. */
  function expectedArgs(command: string): string[] {
    const m = new RegExp(`fn\\s+${command}\\s*\\(([\\s\\S]*?)\\)\\s*->`).exec(rust("src-tauri/src/commands.rs"));
    assert.ok(m, `no fn ${command} in src-tauri/src/commands.rs`);
    return m[1]!
      .split(/,(?![^<(]*[>)])/)
      .map((p) => p.trim())
      .filter((p) => p !== "" && !/State\s*</.test(p))
      .map((p) => camel(p.split(":")[0]!.trim()))
      .sort();
  }
  const registered = () => /generate_handler!\[([\s\S]*?)\]/.exec(rust("src-tauri/src/lib.rs"))![1]!.split(",").map((s) => s.trim().replace(/^commands::/, ""));

  const view: CatalogueView = { categories: [], entries: [] };
  const detail = aDetail(gogGame);
  const answer = (cmd: string): unknown => (cmd === "catalogue_view" ? view : cmd === "game_detail" ? detail : { detail, view });

  test("every command name and argument is the one the Rust commands take (camelCase top-level arguments)", async () => {
    const tauri = installTauri(answer);
    const api = tauriCatalogueApi();
    assert.ok(api, "inside the webview there is a backend");
    await api.view();
    await api.detail(gogGame.id);
    await api.setCategories(gogGame.id, ["RPG"]);
    await api.setArtwork(gogGame.id, "C:\\a.png");
    await api.setArtwork(gogGame.id, null);
    assert.deepEqual(tauri.calls, [
      { cmd: "catalogue_view", args: {} },
      { cmd: "game_detail", args: { gameId: gogGame.id } },
      { cmd: "catalogue_set_categories", args: { gameId: gogGame.id, categories: ["RPG"] } },
      { cmd: "catalogue_set_artwork", args: { gameId: gogGame.id, path: "C:\\a.png" } },
      { cmd: "catalogue_set_artwork", args: { gameId: gogGame.id, path: null } },
    ]);
    tauri.remove();
  });

  test("each of those commands is registered in src-tauri and takes exactly the arguments the page sends", async () => {
    const tauri = installTauri(answer);
    const api = tauriCatalogueApi()!;
    await api.view();
    await api.detail(gogGame.id);
    await api.setCategories(gogGame.id, []);
    await api.setArtwork(gogGame.id, null);
    const names = registered();
    for (const c of tauri.calls) {
      assert.ok(names.includes(c.cmd), `${c.cmd} is sent by the page but not registered`);
      assert.deepEqual(Object.keys(c.args).sort(), expectedArgs(c.cmd), c.cmd);
    }
    assert.equal(tauri.calls.length, 4);
    assert.deepEqual(expectedArgs("catalogue_set_categories"), ["categories", "gameId"], "the parser really reads the Rust signature");
    tauri.remove();
  });

  test("in a plain browser there is no backend", () => {
    assert.equal(tauriCatalogueApi(), null);
  });

  test("data in the wrong shape is refused with a plain message instead of reaching the page", async () => {
    for (const junk of [[], null, "text", { categories: [] }, { categories: [{ name: 1 }], entries: [] }, { detail: {}, view }]) {
      const tauri = installTauri(() => junk);
      const api = tauriCatalogueApi()!;
      await assert.rejects(api.view(), /does not understand/);
      await assert.rejects(api.detail(gogGame.id), /does not understand/);
      await assert.rejects(api.setCategories(gogGame.id, []), /does not understand/);
      await assert.rejects(api.setArtwork(gogGame.id, null), /does not understand/);
      tauri.remove();
    }
  });

  test("a failing command's plain-text error reaches the page", async () => {
    const tauri = installTauri((cmd) => {
      if (cmd === "catalogue_view") throw "the catalogue file could not be read; it was left alone";
      return [];
    });
    const { host, unmount } = await mount(<GameLibrary api={aLibrary(GAMES)} managerApi={null} playApi={null} catalogueApi={tauriCatalogueApi()} />);
    await settle();
    await waitFor(() => /catalogue file could not be read/.test(alertText(host)), "the error");
    assert.deepEqual(shown(host), [HD, ALPHA], "the games are still listed");
    unmount();
    tauri.remove();
  });
});
