import { absent, act, click, installTauri, mount, one, resetBrowser, settle, withText } from "./dom";
import assert from "node:assert/strict";
import { beforeEach, describe, test } from "node:test";
import { Crashes } from "../src/components/Crashes";
import { describeLastCrash, type Crash, type CrashesApi, type GameCrashes, type Why } from "../src/lib/crashes";
import { HoursController, type GameHours } from "../src/lib/hours";
import type { GameView } from "../src/lib/library";
import GameLibrary from "../src/views/GameLibrary";
import { fakeCatalogue } from "./catalogue-fake";
import { aLibrary, gogGame, steamGame } from "./fixtures";
import { fakeHours, hoursView, played } from "./hours-fake";

beforeEach(() => resetBrowser());

/** Five past twelve, so many days ago. */
const noon = (daysAgo: number) => {
  const now = new Date();
  return new Date(now.getFullYear(), now.getMonth(), now.getDate() - daysAgo, 12, 5).getTime() / 1000;
};
const day = (daysAgo: number) => new Date(noon(daysAgo) * 1000).toLocaleDateString("sv");
/** That time, as this computer writes it: "12:05", "12:05 PM" or "12:05 p.m.". */
const NOON = new Date(noon(0) * 1000).toLocaleTimeString([], { hour: "2-digit", minute: "2-digit" });

const crash = (extra: Partial<Crash> = {}): Crash => ({
  at: noon(0),
  ran: 42 * 60 + 10,
  program: "SoupQuest.exe",
  version: "1.2.0.0",
  why: "graphics",
  fault: { file: "nvwgf2umx.dll", version: "32.0.15.6614", code: "c0000005", place: "00000000003b2c1e" },
  ...extra,
});

const crashesOf = (game: GameView, crashes: Crash[], extra: Partial<GameCrashes> = {}): GameCrashes => ({ game_id: game.id, crashes, same_place: 1, scattered: false, ...extra });

function fakeWindows(...answers: GameCrashes[][]) {
  const fake = {
    calls: [] as string[],
    /** What the next questions wait for. */
    ready: Promise.resolve() as Promise<void>,
    api: {
      async view() {
        fake.calls.push("view");
        await fake.ready;
        return answers.length > 1 ? answers.shift()! : answers[0]!;
      },
      async show(appId) {
        fake.calls.push(`show ${appId}`);
      },
    } as CrashesApi,
  };
  return fake;
}

async function shown(found: GameCrashes, game: GameView = steamGame, hours?: GameHours) {
  const fake = fakeWindows([found]);
  const { host, unmount } = await mount(<Crashes game={game} found={found} hours={hours} api={fake.api} />);
  return { host, unmount, fake, text: host.textContent ?? "", open: one<HTMLDetailsElement>(host, "details.crash").open };
}

describe("why a game crashed", () => {
  test("its details say when and where it happened, and what to try", async () => {
    const { host, unmount, text, open } = await shown(crashesOf(steamGame, [crash()]));
    assert.ok(open);
    assert.match(one(host, ".crash > summary").textContent!, /^Why did it crash\? ?Experimental/);
    assert.ok(text.includes(`SoupQuest.exe crashed today at ${NOON}, 42 min after it started. It happened in the graphics driver`), text);
    assert.match(one(host, ".crash > ul").textContent!, /newest driver/);
    assert.match(text, /If you had just closed the game yourself, this does not matter/);
    unmount();
  });

  test("a time that is not known is left out, and a short one is given in seconds", async (t) => {
    for (const [time, end] of [
      ["12:05", "12:05. It"],
      ["12:05 p.m.", "12:05 p.m. It"],
    ] as const) {
      const { mock } = t.mock.method(Date.prototype, "toLocaleTimeString", () => time);
      const { text, unmount } = await shown(crashesOf(steamGame, [crash({ at: noon(1), ran: null })]));
      mock.restore();
      assert.ok(text.includes(`crashed yesterday at ${end} happened`), text);
      unmount();
    }
    for (const [ran, words] of [
      [8, "8 s after it started"],
      [59, "59 s after it started"],
      [60, "1 min after it started"],
    ] as const) {
      const { text, unmount } = await shown(crashesOf(steamGame, [crash({ ran })]));
      assert.ok(text.includes(`, ${words}.`), text);
      unmount();
    }
  });

  test("every reason has words of its own and something to try", async () => {
    const reasons: Array<[Why, RegExp, RegExp]> = [
      ["stuck", /did not answer any more, so it was closed/, /give it more time/i],
      ["memory", /no memory left for it/, /Close other programs/],
      ["drive", /could not be read from its drive/, /another cable/],
      ["graphics", /in the graphics driver, or between the game and the driver/, /newest driver for your graphics card/],
      [{ overlay: "Discord" }, /in a file of Discord, which draws over games or records them/, /Switch that off in the settings of Discord\. If the game can do without Discord, you can also close it before you play\./],
      ["mods", /in a mod, or in what loads the mods/, /Take out the mod/],
      ["game", /in the game itself/, /Do you use mods\? Take them out/],
      [{ other: "Voice Changer" }, /in a file of “Voice Changer”, which is not part of the game/, /Close that program/],
      [{ other: null }, /in nvwgf2umx\.dll, which is not part of the game/, /Close that program/],
      ["unclear", /could not say in whose part/, /overlays of Discord, Steam or NVIDIA/],
    ];
    for (const [why, reason, step] of reasons) {
      const { host, text, unmount } = await shown(crashesOf(steamGame, [crash({ why, ...(why === "stuck" && { fault: null }) })]));
      const steps = one(host, ".crash > ul").textContent!;
      assert.match(text.replace(steps, ""), reason, JSON.stringify(why));
      assert.match(steps, step, JSON.stringify(why));
      unmount();
    }
  });

  test("it says whether this happened before, and at the same place", async () => {
    const says = async (count: number, extra: Partial<GameCrashes> = {}) => {
      const { text, unmount } = await shown(crashesOf(steamGame, Array.from({ length: count }, (_, i) => crash({ at: noon(i) })), extra));
      unmount();
      return text;
    };
    assert.match(await says(1), /Windows knows of no other crash of this game\. If it does not happen again, there is nothing to do\. If it does, try one thing at a time:/);
    const several = await says(3);
    assert.match(several, /Windows knows of 3 crashes of this game\. Try one thing at a time:/);
    assert.doesNotMatch(several, /same place|another place/);
    assert.match(await says(5, { same_place: 3 }), /5 crashes of this game, 3 of them at the same place\. That speaks for a mistake in a program or a damaged file, not for a fault in your PC\./);
    assert.match(await says(2, { same_place: 2 }), /2 crashes of this game, all at the same place\./);
    assert.match(await says(4, { same_place: 2 }), /2 of them at the same place\. That speaks for/);
    assert.match(await says(5, { same_place: 2 }), /5 crashes of this game, 2 of them at the same place\. Try one thing at a time:/, "most were elsewhere");
  });

  test("crashes that are at another place each time point to the PC, and that comes first", async () => {
    const { host, text, unmount } = await shown(crashesOf(steamGame, [crash(), crash(), crash(), crash(), crash()], { scattered: true, same_place: 2 }));
    assert.match(text, /5 crashes of this game, at another place each time\. Then the PC itself can be the reason\./);
    assert.doesNotMatch(text, /same place/);
    const steps = [...one(host, ".crash > ul").children].map((step) => step.textContent!);
    assert.match(steps[0]!, /memory or the processor run faster.*Set that back/);
    assert.match(steps[1]!, /Windows Memory Diagnostic.*restarts/);
    assert.match(steps[2]!, /newest driver/);
    unmount();
  });

  test("an old crash, or one that the game was played after, is there but closed", async () => {
    const game = (last: number) => played(steamGame.id, 600, { last_day: day(last) });
    for (const [ago, hours, open] of [
      [0, undefined, true],
      [30, undefined, true],
      [31, undefined, false],
      [5, game(5), true],
      [5, game(9), true],
      [5, game(4), false],
      [0, game(0), true],
    ] as const) {
      const found = await shown(crashesOf(steamGame, [crash({ at: noon(ago) })]), steamGame, hours);
      assert.equal(found.open, open, `${ago} days ago, ${hours?.last_day}`);
      found.unmount();
    }
  });

  test("the files of a game from Steam are checked by Steam, and those of another game by its store", async () => {
    const steam = await shown(crashesOf(steamGame, [crash({ why: "game" })]));
    assert.match(steam.text, /press “Open in Steam”, then choose Installed Files and Verify integrity of game files/);
    await click(withText(steam.host, "button", "Open in Steam"));
    assert.deepEqual(steam.fake.calls, [`show ${steamGame.steam_app_id}`]);
    assert.equal(one(steam.host, "[role=status]").textContent, "Asked Steam to open the game.");
    steam.unmount();

    const other = await shown(crashesOf(gogGame, [crash({ why: "game" })]), gogGame);
    assert.match(other.text, /Let its store repair it, or unpack it once more into a new folder/);
    assert.doesNotMatch(other.text, /Steam/);
    other.unmount();

    // Where nothing says so, there is no button for it either.
    const graphics = await shown(crashesOf(steamGame, [crash()]));
    assert.doesNotMatch(graphics.text, /Open in Steam/);
    graphics.unmount();
  });

  test("what Windows wrote down is there for every crash, and the newest can be copied to ask others", async () => {
    const copied: string[] = [];
    let locked = false;
    const writeText = async (text: string) => (locked ? Promise.reject("The clipboard is locked") : void copied.push(text));
    Object.defineProperty(navigator, "clipboard", { configurable: true, value: { writeText } });
    const { host, unmount } = await shown(crashesOf(steamGame, [crash(), crash({ at: noon(1), ran: 8, why: "stuck", fault: null })]));
    const notes = [...one(host, ".crash details").querySelectorAll("li")].map((note) => note.textContent!);
    const newest = "SoupQuest.exe 1.2.0.0, faulting module nvwgf2umx.dll 32.0.15.6614, exception code 0xc0000005, fault offset 0x00000000003b2c1e";
    assert.deepEqual(notes, [`today at ${NOON}: ${newest}`, `yesterday at ${NOON}: SoupQuest.exe 1.2.0.0, application hang`]);

    await click(withText(host, "button", "Copy crash details"));
    assert.deepEqual(copied, [newest]);
    assert.equal(one(host, "[role=status]").textContent, "Copied.");
    locked = true;
    await click(withText(host, "button", "Copy crash details"));
    assert.equal(one(host, "[role=alert]").textContent, "The clipboard is locked");
    unmount();
  });
});

describe("a crash on the card of a game", () => {
  const card = (host: HTMLElement, game: GameView) => one(host, `[aria-labelledby="game-${game.id}"]`);

  async function library(answers: GameCrashes[][], hours: GameHours[] = []) {
    const fake = fakeWindows(...answers);
    const games = [steamGame, gogGame];
    const { host, unmount } = await mount(
      <GameLibrary api={aLibrary(games)} catalogueApi={fakeCatalogue(games).api} crashesApi={fake.api} hours={new HoursController(fakeHours(hoursView({ games: hours })).api)} />,
    );
    await settle();
    return { host, unmount, fake };
  }

  test("it is named for thirty days, unless the game was played on a later day", () => {
    const says = (ago: number, last?: number) => describeLastCrash(crashesOf(steamGame, [crash({ at: noon(ago) }), crash({ at: noon(40) })]), last === undefined ? undefined : played("a", 5, { last_day: day(last) }));
    assert.equal(says(0), "Crashed today");
    assert.equal(says(1), "Crashed yesterday");
    assert.match(says(30)!, /^Crashed ([A-Z][a-z]{2} \d+|\d+ [A-Z][a-z]{2,3})$/);
    assert.equal(says(31), null);
    assert.equal(says(1, 1), "Crashed yesterday");
    assert.equal(says(1, 0), null);
  });

  test("the card says so, and the question on it opens the answer", async () => {
    const { host, unmount } = await library([[crashesOf(steamGame, [crash()])]]);
    assert.doesNotMatch(card(host, gogGame).textContent!, /[Cc]rash/);
    const why = withText(card(host, steamGame), ".game-meta button", "Crashed today: why?");
    const details = () => host.querySelector(`section[aria-label="Details of ${steamGame.name}"]`);
    absent(details());
    await click(why);
    await settle();
    const parts = [...details()!.children].map((part) => part.textContent ?? "");
    assert.match(parts[0]!, /^Now:/);
    assert.match(parts[1]!, /^Why did it crash\?.*crashed today/);
    await click(why);
    assert.ok(details(), "asking again leaves the answer open");
    unmount();
  });

  test("the game can be played again without a crash, and then its card is quiet", async () => {
    const { host, unmount } = await library([[crashesOf(steamGame, [crash({ at: noon(3) })])]], [played(steamGame.id, 600, { last_day: day(1) })]);
    assert.doesNotMatch(card(host, steamGame).textContent!, /[Cc]rash/);
    await click(one(host, `button[aria-label="Details of ${steamGame.name}"]`));
    await settle();
    assert.equal(one<HTMLDetailsElement>(host, "details.crash").open, false);
    unmount();
  });

  test("coming back to SUL asks Windows again, one question at a time", async () => {
    const { host, unmount, fake } = await library([[], [crashesOf(steamGame, [crash()])]]);
    assert.deepEqual(fake.calls, ["view"]);
    assert.doesNotMatch(card(host, steamGame).textContent!, /[Cc]rash/);

    let answer = () => {};
    fake.ready = new Promise((resolve) => (answer = resolve));
    const back = () => act(async () => void window.dispatchEvent(new Event("focus")));
    await back();
    await back();
    assert.equal(fake.calls.length, 2, "the last question is still open");
    answer();
    await settle();
    assert.match(card(host, steamGame).textContent!, /Crashed today/);
    await back();
    assert.equal(fake.calls.length, 3);
    unmount();
    await back();
    assert.equal(fake.calls.length, 3, "a page that is gone asks nothing");
  });

  test("without an answer the page keeps what it knew", async () => {
    const fake = fakeWindows([crashesOf(steamGame, [crash()])]);
    const { host, unmount } = await mount(<GameLibrary api={aLibrary([steamGame])} crashesApi={fake.api} />);
    await settle();
    // Nothing can open the details here, so the card only says it.
    assert.match(card(host, steamGame).textContent!, /Crashed today(?!:)/);
    fake.api.view = async () => Promise.reject("locked");
    await act(async () => void window.dispatchEvent(new Event("focus")));
    await settle();
    assert.match(card(host, steamGame).textContent!, /Crashed today/);
    unmount();
  });

  test("something new about a game that is there already is no reason to ask Windows again", async () => {
    const { host, unmount, fake } = await library([[]]);
    await click(one(host, `button[aria-label="Details of ${steamGame.name}"]`));
    await settle();
    await click(one(host, "[aria-label='Categories of this game'] input[type=checkbox]"));
    await settle();
    assert.equal(one(card(host, steamGame), ".tag-kind").textContent, "NSFW");
    assert.deepEqual(fake.calls, ["view"]);
    unmount();
  });

  test("without games there is nothing to ask", async () => {
    const fake = fakeWindows([]);
    const { unmount } = await mount(<GameLibrary api={aLibrary([])} crashesApi={fake.api} />);
    await settle();
    assert.deepEqual(fake.calls, []);
    unmount();
  });

  test("the real app is asked, and an answer in another shape is not used", async () => {
    const good = [crashesOf(steamGame, [crash()])];
    for (const [answer, named] of [
      [good, true],
      [[{ ...good[0], crashes: [] }], false],
      [[{ game_id: steamGame.id }], false],
      [[{ game_id: steamGame.id, crashes: good[0]!.crashes }], false],
      [[{ ...good[0], crashes: [{ at: 5 }] }], false],
      [{}, false],
      [null, false],
    ] as const) {
      const tauri = installTauri((cmd) => (cmd === "list_games" ? [steamGame] : cmd === "crashes_view" ? answer : cmd === "warm_view" ? { state: "idle" } : []));
      const { host, unmount } = await mount(<GameLibrary />);
      await settle();
      assert.equal(/Crashed today/.test(card(host, steamGame).textContent!), named, JSON.stringify(answer));
      unmount();
      tauri.remove();
    }
  });
});
