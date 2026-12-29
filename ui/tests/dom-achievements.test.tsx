import { absent, act, click, mount, one, resetBrowser, settle, withText } from "./dom";
import assert from "node:assert/strict";
import { beforeEach, describe, test } from "node:test";
import { createRoot } from "react-dom/client";
import { Achievements } from "../src/components/Achievements";
import type { AchievementSet, Tally } from "../src/lib/achievements";
import { HoursController } from "../src/lib/hours";
import GameLibrary from "../src/views/GameLibrary";
import PlaytimeTracker from "../src/views/PlaytimeTracker";
import { fakeCatalogue } from "./catalogue-fake";
import { aLibrary, gogGame, steamGame } from "./fixtures";
import { achievement, achievementSet, at, fakeHours, hoursView, played, tally } from "./hours-fake";

beforeEach(() => resetBrowser());

const names = (n: number, name: string) => Array.from({ length: n }, (_, i) => `${name} ${i + 1}`);
const items = (list: Element) => [...list.querySelectorAll("li")].map((li) => [...li.children].map((c) => c.textContent).filter(Boolean));

describe("the achievements in the details of a game", () => {
  async function details(sets: AchievementSet[], known?: Tally) {
    const fake = fakeHours();
    fake.sets = { "steam-1": sets };
    const { host, unmount } = await mount(<Achievements hours={new HoursController(fake.api)} gameId="steam-1" tally={known} />);
    await settle();
    return { host, unmount, fake };
  }
  const list = (host: HTMLElement, label: string) => one(host, `ul[aria-label='${label}']`);

  test("what is unlocked, what is still to get, and how far that is", async () => {
    const set = achievementSet({
      unlocked: [achievement("Night Soup", { about: "Eat at night.", when: at(2025, 10, 9) }), achievement("First Spoon")],
      open: [achievement("Ten Soups", { about: "Eat ten soups.", progress: [8, 10] }), achievement("Chef")],
      hidden: 3,
    });
    const { host, unmount } = await details([set]);
    assert.match(host.textContent ?? "", /2 of 7 unlocked/);
    assert.equal(one(host, ".share-bar").style.getPropertyValue("--share"), String(2 / 7));
    const [night, spoon] = items(list(host, "Unlocked"));
    assert.deepEqual(night!.slice(0, 2), ["Night Soup", "Eat at night."]);
    assert.match(night![2]!, /^(9 Oct|Oct 9),? 2025$/);
    assert.deepEqual(spoon, ["First Spoon"], "Steam does not know when");
    assert.deepEqual(items(list(host, "Still to get")), [["Ten Soups", "Eat ten soups.", "8 of 10"], ["Chef"]]);
    assert.match(host.textContent ?? "", /3 more are hidden until you unlock them\./);
    assert.doesNotMatch(host.textContent ?? "", /gone/);
    absent(host.querySelector("button, h5"), "all of them are shown, and there is only the game itself");
    unmount();
  });

  test("long lists begin with five each and show the others when asked", async () => {
    const set = achievementSet({ unlocked: names(7, "Got").map((n) => achievement(n)), open: names(6, "Open").map((n) => achievement(n)) });
    const { host, unmount } = await details([set]);
    const shown = () => [items(list(host, "Unlocked")).length, items(list(host, "Still to get")).length];
    assert.deepEqual(shown(), [5, 5]);
    await click(withText(host, "button", "Show all 13"));
    assert.deepEqual(shown(), [7, 6]);
    await click(withText(host, "button", "Show fewer"));
    assert.deepEqual(shown(), [5, 5]);
    unmount();
    const five = await details([achievementSet({ unlocked: names(5, "Got").map((n) => achievement(n)) })]);
    absent(five.host.querySelector("button"), "there are no others");
    five.unmount();
  });

  test("a game with everything unlocked says so and has nothing to get", async () => {
    const { host, unmount } = await details([achievementSet({ unlocked: [achievement("A"), achievement("B")] })]);
    assert.match(host.textContent ?? "", /all 2 unlocked/);
    assert.doesNotMatch(host.textContent ?? "", /Still to get|hidden/);
    unmount();
    const one_ = await details([achievementSet({ open: [achievement("A")], hidden: 1 })]);
    assert.match(one_.host.textContent ?? "", /0 of 2 unlocked/);
    absent(one_.host.querySelector("ul[aria-label=Unlocked]"));
    assert.match(one_.host.textContent ?? "", /1 more is hidden until you unlock it\./);
    one_.unmount();
  });

  test("what nobody can get any more counts, as in Steam, and the page says so", async () => {
    const { host, unmount } = await details([achievementSet({ unlocked: [achievement("A")], hidden: 1, gone: 4 })]);
    assert.match(host.textContent ?? "", /1 of 6 unlocked/);
    assert.match(host.textContent ?? "", /4 more are gone: nobody can get them any more\./);
    unmount();
    const one_ = await details([achievementSet({ unlocked: [achievement("A")], gone: 1 })]);
    assert.match(one_.host.textContent ?? "", /1 more is gone: nobody can get it any more\./);
    assert.doesNotMatch(one_.host.textContent ?? "", /hidden/);
    one_.unmount();
  });

  test("what is sold apart is named, with its own count", async () => {
    const { host, unmount } = await details([
      achievementSet({ unlocked: [achievement("A")] }),
      achievementSet({ name: "Season One", open: [achievement("B")] }),
      achievementSet({ name: "The Hot Pack", dlc: true, open: [achievement("C"), achievement("D")] }),
    ]);
    const heads = [...host.querySelectorAll("h5")].map((h) => h.textContent?.trim());
    assert.deepEqual(heads, ["The game itself", "Season One", "The Hot Pack DLC"]);
    assert.deepEqual(host.textContent?.match(/\d of \d unlocked/g), ["1 of 1 unlocked", "0 of 1 unlocked", "0 of 2 unlocked"]);
    unmount();
  });

  test("when Steam has thrown its list away, the page shows what SUL wrote down", async () => {
    const { host, unmount } = await details([], tally([["Spoon", at(2024, 5, 1)]], 4));
    assert.match(host.textContent ?? "", /1 of 5 unlocked/);
    assert.equal(items(list(host, "Unlocked"))[0]![0], "Spoon");
    assert.match(host.textContent ?? "", /Steam has no list for this game on this PC any more/);
    unmount();
  });

  test("they are read again when they were counted again, and a late answer does not replace a newer one", async () => {
    const fake = fakeHours();
    const answers: Array<(sets: AchievementSet[]) => void> = [];
    fake.api.achievements = () => new Promise((answer) => answers.push(answer));
    const hours = new HoursController(fake.api);
    const root = createRoot(document.body.appendChild(document.createElement("div")));
    await act(() => root.render(<Achievements hours={hours} gameId="steam-1" tally={tally([])} />));
    await act(() => root.render(<Achievements hours={hours} gameId="steam-1" tally={tally([["Spoon", 5]])} />));
    assert.equal(answers.length, 2);
    await act(async () => {
      answers[1]!([achievementSet({ unlocked: [achievement("New")] })]);
      await Promise.resolve();
      answers[0]!([achievementSet({ unlocked: [achievement("Old")] })]);
    });
    assert.match(document.body.textContent ?? "", /New/);
    await act(() => root.unmount());
  });

  test("a game without achievements has no such part, and a failure is said", async () => {
    const { host, unmount } = await details([]);
    assert.equal(host.textContent, "");
    unmount();
    const fake = fakeHours();
    fake.api.achievements = async () => Promise.reject("the disk is gone");
    const failed = await mount(<Achievements hours={new HoursController(fake.api)} gameId="steam-1" />);
    await settle();
    assert.equal(one(failed.host, "[role=alert]").textContent, "the disk is gone");
    failed.unmount();
  });
});

describe("the achievements in the library", () => {
  const card = (host: HTMLElement, name: string) => withText(one(host, "[aria-label='Your games']"), "article h3", name).closest("article")!;
  async function shelf(known: Tally, hours = [played(steamGame.id, 6000, { last_day: "2024-05-01" })]) {
    const fake = fakeHours(hoursView({ games: hours }));
    fake.tallies = { [steamGame.id]: known };
    fake.sets = { [steamGame.id]: [achievementSet({ unlocked: [achievement("Spoon")] })] };
    const { host, unmount } = await mount(<GameLibrary api={aLibrary([steamGame, gogGame])} catalogueApi={fakeCatalogue([steamGame, gogGame]).api} hours={new HoursController(fake.api)} />);
    await settle();
    return { host, unmount };
  }

  test("a card says how many are unlocked, and the details which", async () => {
    const { host, unmount } = await shelf(tally([["Spoon", 5]], 2));
    const [time, unlocked] = [...card(host, steamGame.name).querySelectorAll(".game-hint")].map((line) => line.textContent);
    assert.match(time!, /^100 h played · last played .*2024$/);
    assert.equal(unlocked, "1 of 3 achievements");
    assert.doesNotMatch(card(host, gogGame.name).textContent ?? "", /achievements/);
    await click(withText(card(host, steamGame.name), "button", "Details"));
    await settle();
    assert.match(one(host, ".game-detail").textContent ?? "", /Achievements.*Spoon/);
    unmount();
  });

  test("a card says nothing before there is one, and needs no hours for them", async () => {
    const nothing = await shelf(tally([], 3));
    assert.doesNotMatch(card(nothing.host, steamGame.name).textContent ?? "", /achievements/);
    nothing.unmount();
    const only = await shelf(tally([["Spoon", 5]]), []);
    assert.match(card(only.host, steamGame.name).textContent ?? "", /1 of 1 achievements/);
    assert.doesNotMatch(card(only.host, steamGame.name).textContent ?? "", /played/);
    only.unmount();
  });
});

describe("the achievements on the page with the hours", () => {
  test("each game says how many, and the list can begin with the game that is nearest to all", async () => {
    const fake = fakeHours(hoursView({ games: [played("a", 500, { name: "A" }), played("b", 400, { name: "B" }), played("c", 300, { name: "C" }), played("d", 200, { name: "D" })] }));
    fake.tallies = { a: tally([["x", 1]], 3), b: tally([]), c: tally([["x", 1], ["y", 2]], 2), d: tally([], 9) };
    const { host, unmount } = await mount(<PlaytimeTracker hours={new HoursController(fake.api)} />);
    await settle();
    const table = one(host, ".hours-table");
    const rows = () => [...table.querySelectorAll("tbody tr")].map((tr) => [tr.children[0]!.textContent, tr.children[4]!.textContent]);
    assert.deepEqual(rows(), [["A", "1 of 4"], ["B", ""], ["C", "2 of 4"], ["D", "0 of 9"]]);
    await click(withText(table, "th button", "Achievements"));
    assert.deepEqual(rows().map((r) => r[0]), ["C", "A", "D", "B"]);
    const bars = [...table.querySelectorAll<HTMLElement>(".share-bar")].map((bar) => bar.style.getPropertyValue("--share"));
    assert.deepEqual(bars, ["0.5", "0.25", "0", "0"], "the bars show how much is unlocked");
    unmount();
  });
});
