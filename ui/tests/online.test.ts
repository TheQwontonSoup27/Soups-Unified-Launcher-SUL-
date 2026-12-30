// What the page keeps about looking games up online, and the words it says it in.
import assert from "node:assert/strict";
import { describe, test } from "node:test";
import { OnlineController, describeFound, describeLookUp, howManyPlay, yearOf } from "../src/lib/online";
import { fakeOnline, onlinePage, view } from "./online-fake";

const settle = () => new Promise((resolve) => setTimeout(resolve, 0));

const [soup, stew, broth] = ["soup", "stew", "broth"].map((id) => ({ id, adult: false }));

describe("the state of looking up", () => {
  test("SUL looks the games of the library up, and says once when something new was found", async () => {
    const fake = fakeOnline();
    const { online } = fake;
    assert.equal(online.getSnapshot().view, null);
    await online.lookUpNew([]);
    assert.deepEqual(fake.asked, [], "the library is not there yet");
    fake.now.progress = { state: "looking", done: 1, of: 3 };
    await online.lookUpNew([soup!, stew!]);
    assert.deepEqual(fake.asked, [["lookUp", false]]);
    assert.deepEqual(online.getSnapshot(), { view: view({ progress: { state: "looking", done: 1, of: 3 } }), busy: false, error: null, news: 0 });
    fake.now.progress = { state: "ended", at: 5 };
    await online.poll();
    assert.equal(online.getSnapshot().news, 1);
    await online.poll();
    assert.equal(online.getSnapshot().news, 1, "nothing new");
  });

  test("the same games are looked up once; a new one and a new mark are looked up at once, or after the look-up that is under way", async () => {
    const fake = fakeOnline();
    const { online } = fake;
    const asks = async (...games: Parameters<typeof online.lookUpNew>[0]) => {
      fake.asked.length = 0;
      await online.lookUpNew(games);
      return fake.asked.length;
    };
    assert.equal(await asks(soup!, stew!), 1);
    assert.equal(await asks(soup!, stew!), 0);
    assert.equal(await asks({ ...soup!, adult: true }, stew!), 1);
    fake.now.progress = { state: "looking", done: 0, of: 1 };
    await online.poll();
    assert.equal(await asks(soup!, stew!, broth!), 0);
    fake.now.progress = { state: "ended", at: 5 };
    await online.poll();
    assert.equal(await asks(soup!, stew!, broth!), 1);
  });

  test("a look-up that failed or was stopped can have found something, too", async () => {
    for (const end of [{ state: "failed", message: "no line" }, { state: "idle" }] as const) {
      const fake = fakeOnline({}, { progress: { state: "looking", done: 0, of: 1 } });
      await fake.online.poll();
      fake.now.progress = end;
      await fake.online.poll();
      assert.equal(fake.online.getSnapshot().news, 1, end.state);
    }
  });

  test("one that was over before anyone looked is told by what it found", async () => {
    const fake = fakeOnline({}, { known: 3 });
    const news = async (change: Partial<typeof fake.now>) => {
      const before = fake.online.getSnapshot().news;
      Object.assign(fake.now, change);
      await fake.online.lookUp(false);
      return fake.online.getSnapshot().news - before;
    };
    assert.equal(await news({}), 0, "how it was when SUL was opened");
    assert.equal(await news({ known: 4, progress: { state: "ended", at: 5 } }), 1);
    assert.equal(await news({ unclear: 1 }), 1);
    assert.equal(await news({ unknown: 1 }), 1);
    assert.equal(await news({}), 0);
    assert.equal(await news({ known: 5, progress: { state: "looking", done: 1, of: 2 } }), 0, "that comes when it is over");
  });

  test("whoever shows games is told when games can have changed", async () => {
    const fake = fakeOnline({ a: { state: "known", chosen: false, page: onlinePage() } }, { known: 1 });
    const { online } = fake;
    await online.poll();
    const after = async (change: Promise<unknown>) => {
      const before = online.getSnapshot().news;
      await change;
      return online.getSnapshot().news - before;
    };
    assert.equal(await after(online.choose("a", 9)), 1);
    assert.equal(await after(online.removeKey(true)), 1);
    assert.equal(await after(online.removeKey(false)), 1, "what a game says about being looked up is another thing now");
    assert.equal(await after(online.adultToo(false)), 1);
    assert.equal(await after(online.saveKey("id", "proof")), 0, "nothing was found yet");
    assert.equal(await after(online.lookUp(true)), 0);
    assert.equal(await after(online.stop()), 0);
  });

  test("a failure is said, and gone with the next thing that works", async () => {
    const fake = fakeOnline();
    const { online } = fake;
    fake.fails = "Twitch does not accept this key.";
    assert.equal(await online.saveKey("id", "proof"), false);
    assert.equal(online.getSnapshot().error, "Twitch does not accept this key.");
    assert.equal(online.getSnapshot().busy, false);
    fake.fails = null;
    assert.equal(await online.saveKey("id", "proof"), true);
    assert.equal(online.getSnapshot().error, null);
  });

  test("while something is changed, that can be seen", async () => {
    const { online } = fakeOnline();
    const change = online.lookUp(true);
    assert.equal(online.getSnapshot().busy, true);
    await change;
    assert.equal(online.getSnapshot().busy, false);
  });

  test("in a plain browser there is nobody to ask", async () => {
    const online = new OnlineController(null);
    assert.equal(online.hasBackend, false);
    await online.lookUpNew([soup!]);
    await settle();
    assert.deepEqual(online.getSnapshot(), { view: null, busy: false, error: null, news: 0 });
    assert.equal(await online.of("a"), null);
    assert.deepEqual(await online.cards(), { kinds: {}, unclear: [] });
  });
});

describe("its words", () => {
  test("how far it is", () => {
    const say = (progress: Parameters<typeof describeLookUp>[0]) => describeLookUp(progress);
    assert.equal(say({ state: "idle" }), "");
    assert.equal(say({ state: "looking", done: 3, of: 12 }), "Looking games up: 3 of 12.");
    assert.equal(say({ state: "looking", done: 12, of: 12 }), "Fetching pictures.");
    assert.equal(say({ state: "looking", done: 0, of: 0 }), "Fetching pictures.");
    assert.equal(say({ state: "failed", message: "api.igdb.com cannot be reached. Is this PC online?" }), "SUL stopped looking: api.igdb.com cannot be reached. Is this PC online?");
  });

  test("when it was done, with one full stop, however this computer writes a time", (t) => {
    for (const [time, end] of [
      ["14:05", "14:05."],
      ["02:05 PM", "02:05 PM."],
      ["02:05 p.m.", "02:05 p.m."],
    ] as const) {
      const { mock } = t.mock.method(Date.prototype, "toLocaleTimeString", () => time);
      const said = describeLookUp({ state: "ended", at: 0 });
      mock.restore();
      assert.equal(said, `Done at ${end}`);
    }
  });

  test("what it found", () => {
    assert.equal(describeFound(view()), "SUL knows nothing from IGDB yet.");
    assert.equal(describeFound(view({ known: 1 })), "Found 1 game.");
    assert.equal(describeFound(view({ known: 40, unclear: 2, unknown: 5 })), "Found 40 games. For 2 you have to say which game it is: press “Which game is it?” on their cards in the library. IGDB does not know 5.");
    assert.equal(describeFound(view({ unclear: 1 })), "For 1 you have to say which game it is: press “Which game is it?” on its card in the library.");
    assert.equal(describeFound(view({ unknown: 1 })), "IGDB does not know 1.");
  });

  test("the year in which a game came out is the same everywhere", () => {
    const said = ["America/Los_Angeles", "Asia/Tokyo"].map((place) => {
      process.env.TZ = place;
      return [yearOf(Date.UTC(2021, 0, 1) / 1000), yearOf(Date.UTC(2020, 11, 31) / 1000)];
    });
    delete process.env.TZ;
    assert.deepEqual(said, [["2021", "2020"], ["2021", "2020"]]);
    assert.equal(yearOf(null), "");
  });

  test("how many can play", () => {
    const say = (players: object) => howManyPlay(onlinePage({ players: players as never }).players);
    assert.equal(say({}), "");
    assert.equal(say({ online_coop: 4 }), "Up to 4 online in co-op");
    assert.equal(say({ online: 32, online_coop: 4 }), "Up to 32 online, 4 of them in co-op");
    assert.equal(say({ online: 4, online_coop: 4 }), "Up to 4 online in co-op");
    assert.equal(say({ online: 2, online_coop: 4 }), "Up to 4 online in co-op");
    assert.equal(say({ online: 8, offline_coop: 2 }), "Up to 8 online, up to 2 at one PC in co-op");
    assert.equal(say({ offline: 4 }), "Up to 4 at one PC");
    // One alone is no number of players that says anything.
    assert.equal(say({ online: 1, offline: 1 }), "");
    assert.equal(say({ online: 8, online_coop: 1 }), "Up to 8 online");
    assert.equal(say({ online_coop: 4, campaign_coop: true, drop_in: true }), "Up to 4 online in co-op, the story can be played together, friends can join at any time");
    assert.equal(say({ split_screen: true, lan_coop: true }), "Split screen, LAN co-op");
  });
});
