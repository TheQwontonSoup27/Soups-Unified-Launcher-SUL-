import { absent, click, mount, one, resetBrowser, settle, withText } from "./dom";
import assert from "node:assert/strict";
import { beforeEach, describe, test } from "node:test";
import { Drawer } from "../src/components/Drawer";
import GameLibrary from "../src/views/GameLibrary";
import { fakeCatalogue } from "./catalogue-fake";
import type { FastDriveApi } from "../src/lib/fastDrive";
import { GB, aLibrary, gogGame, steamGame } from "./fixtures";
import { aFolder, fakeFolders } from "./folders-fake";
import { fakeManager } from "./manager-fake";
import { aView, fakePlay } from "./play-fake";

beforeEach(() => resetBrowser());

const GAMES = [steamGame, gogGame];
const fastDriveApi: FastDriveApi = {
  advice: async () => ({ drive: "C:", free: 80 * GB, kept_free: 50 * GB, fits: [{ game_id: steamGame.id, app_id: 553850, name: steamGame.name, size: 20 * GB, two_weeks: 90, last_day: "2026-03-05" }], too_big: [], makes_room: [] }),
  show: async () => {},
};
const warmApi = { games: async () => [gogGame.id], view: async () => ({ state: "idle" as const }), start: async () => Promise.reject("not used"), stop: async () => Promise.reject("not used") };

/** The page with everything on it that it can have. */
async function page(games = GAMES) {
  const m = await mount(
    <GameLibrary
      api={aLibrary(games)}
      catalogueApi={fakeCatalogue(games, { [gogGame.id]: ["RPG", "Warm-up"] }).api}
      managerApi={fakeManager().api}
      playApi={fakePlay(aView([])).api}
      warmApi={warmApi}
      fastDriveApi={fastDriveApi}
      foldersApi={fakeFolders([aFolder()]).api}
    />,
  );
  await settle();
  return m;
}
const words = (all: Iterable<Element>) => [...all].map((el) => el.textContent?.trim());

describe("the Game Library page puts the games first", () => {
  test("only the head of the page stands above the games, and nothing of the page is missing below them", async () => {
    const { host, unmount } = await page();
    const [head, games, ...below] = [...host.children];
    assert.ok(head!.matches("header.page-header"));
    assert.equal(games!.getAttribute("aria-label"), "Your games");
    const rest = below.map((el) => el.textContent).join(" ");
    for (const text of ["One interface; game-specific capabilities are clearly labelled", "Keep every game version under control", "Library folders", "Planned game adapters", "Capability status"]) {
      assert.ok(rest.includes(text), text);
    }
    unmount();
  });

  test("the head has the buttons for playing, those for finding games, and what narrows the games down; what a button opens is closed at first", async () => {
    const { host, unmount } = await page();
    const head = one(host, ".page-header");
    assert.equal(one(head, "h1").textContent, "Game Library");
    assert.deepEqual(words(head.querySelectorAll("button")), [
      ...["Favorites (0)", "Warm up 1 game", "Warm-up list", "Faster drive (1)", "Your folders (1)", "Scan for games"],
      ...["All games (2)", "Steam (1)", "GOG (1)"],
      ...["All games (2)", "RPG (1)", "Warm-up (1)", "Edit categories"],
    ]);
    absent(head.querySelector("form, fieldset, input"));
    unmount();
  });

  test("before the first scan the head asks for it and offers to add a folder, and the welcome comes right after", async () => {
    const m = await mount(<GameLibrary api={aLibrary([])} foldersApi={fakeFolders().api} />);
    await settle();
    assert.deepEqual(words(one(m.host, ".page-header").querySelectorAll("button")), ["Add a folder", "Scan for games"]);
    assert.match(m.host.children[1]!.textContent ?? "", /Keep every game version under control/);
    m.unmount();
  });
});

describe("a drawer: a button and what it opens", () => {
  test("the button opens what stands right behind it, and closes it again", async () => {
    const { host, unmount } = await mount(
      <>
        <Drawer label="Spoons (2)" title="Your spoons">
          <p>Two spoons.</p>
        </Drawer>
        <Drawer label="Forks" title="Your forks">
          <p>No forks.</p>
        </Drawer>
      </>,
    );
    const button = withText(host, "button", "Spoons (2)");
    assert.equal(button.getAttribute("aria-expanded"), "false");
    assert.equal(host.textContent, "Spoons (2)Forks", "what is closed is not made");

    await click(button);
    const opened = one(host, "section[aria-label='Your spoons']");
    assert.ok(button.nextElementSibling === opened, "so the Tab key goes from the button into it");
    assert.equal(button.getAttribute("aria-controls"), opened.id);
    assert.equal(button.getAttribute("aria-expanded"), "true");
    assert.match(opened.textContent ?? "", /Your spoons.*Two spoons\./);
    absent(host.querySelector("section[aria-label='Your forks']"));

    await click(withText(host, "button", "Forks"));
    assert.notEqual(one(host, "section[aria-label='Your forks']").id, opened.id);
    await click(button);
    absent(host.querySelector("section[aria-label='Your spoons']"));
    assert.equal(button.getAttribute("aria-expanded"), "false");
    unmount();
  });

  test("what is given for the closed drawer stands before the button, and only then", async () => {
    const { host, unmount } = await mount(
      <Drawer label="Spoons" title="Your spoons" whileClosed={<button type="button">Polish them</button>}>
        <p>Two spoons.</p>
      </Drawer>,
    );
    assert.equal(host.textContent, "Polish themSpoons");
    await click(withText(host, "button", "Spoons"));
    assert.doesNotMatch(host.textContent ?? "", /Polish/);
    await click(withText(host, "button", "Spoons"));
    assert.equal(host.textContent, "Polish themSpoons");
    unmount();
  });
});
