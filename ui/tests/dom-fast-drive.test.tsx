import { absent, act, click, installTauri, mount, one, resetBrowser, settle, withText } from "./dom";
import assert from "node:assert/strict";
import { beforeEach, describe, test } from "node:test";
import { createRoot } from "react-dom/client";
import { FastDrive } from "../src/components/FastDrive";
import type { Advice, Candidate, FastDriveApi } from "../src/lib/fastDrive";
import { GB, gogGame, steamGame } from "./fixtures";

beforeEach(() => resetBrowser());

const GAMES = [steamGame, gogGame];
const game = (app_id: number, name: string, size: number, extra: Partial<Candidate> = {}): Candidate => ({ game_id: `steam-${app_id}`, app_id, name, size: size * GB, two_weeks: 0, last_day: "2026-03-05", ...extra });
const advice = (extra: Partial<Advice> = {}): Advice => ({ drive: "C:", free: 80 * GB, kept_free: 50 * GB, fits: [], too_big: [], makes_room: [], ...extra });
const quest = game(1, "Soup Quest", 12, { two_weeks: 200 });
const racer = game(2, "Ladle Racer", 1.5);
const war = game(3, "Broth of War", 92, { two_weeks: 90 });
const bay = game(4, "Bisque Bay", 40);

function fakeDrive(answer: unknown) {
  const fake = {
    calls: [] as string[],
    answer,
    /** What asking Steam ends with. */
    steam: async (): Promise<void> => {},
    api: {
      async advice(offset): Promise<Advice | null> {
        fake.calls.push(`advice ${offset}`);
        return fake.answer as Advice | null;
      },
      async show(app): Promise<void> {
        fake.calls.push(`show ${app}`);
        await fake.steam();
      },
    } as FastDriveApi,
  };
  return fake;
}

/** The panel, opened. */
async function panel(answer: Advice) {
  const fake = fakeDrive(answer);
  const { host, unmount } = await mount(<FastDrive api={fake.api} games={GAMES} />);
  await settle();
  const button = one(host, "button");
  await click(button);
  return { host, unmount, fake, button: button.textContent, text: () => host.textContent ?? "" };
}

const listed = (host: HTMLElement) => [...host.querySelectorAll(".trust-list > li")].map((li) => li.textContent);

describe("which games are worth the fast drive", () => {
  test("the button counts them, and the panel says which they are and why", async () => {
    const { host, unmount, fake, button, text } = await panel(advice({ fits: [quest, racer] }));
    assert.equal(button, "Faster drive (2)");
    assert.equal(one(host, "section").getAttribute("aria-label"), "Games that would load faster from C:");
    assert.match(text(), /Experimental/);
    assert.match(text(), /You play these games now, and they are on a hard disk\. C: is much faster and has room for all of them: 80 GB are free, and at least 50 GB stay free/);
    const [first, second] = listed(host);
    assert.match(first!, /Soup Quest 12 GB · 3 h 20 min in the last two weeks$/);
    assert.match(second!, /Ladle Racer 1\.5 GB · last played (5 Mar|Mar 5),? 2026$/);
    assert.doesNotMatch(text(), /No room|would fit/);
    assert.deepEqual(fake.calls, [`advice ${-new Date().getTimezoneOffset() + 0}`]);
    unmount();
  });

  test("with one game it speaks of one", async () => {
    const { unmount, button, text } = await panel(advice({ fits: [quest] }));
    assert.equal(button, "Faster drive (1)");
    assert.match(text(), /You play this game now, and it is on a hard disk\. C: is much faster and has room for it: 80 GB/);
    unmount();
  });

  test("it says how to move a game, and that Steam does it", async () => {
    const { host, unmount } = await panel(advice({ fits: [quest] }));
    const steps = [...host.querySelectorAll("ol li")].map((li) => li.textContent);
    assert.equal(steps.length, 3);
    assert.match(steps[0]!, /Open in Steam.*right mouse button.*Properties/);
    assert.equal(steps[1], "Choose Installed Files, then Move install folder, then C:.");
    assert.match(steps[2]!, /Scan for games/);
    assert.match(host.textContent ?? "", /SUL moves nothing/);
    unmount();
  });

  test("the button of a game asks Steam to open it", async () => {
    const { host, unmount, fake, text } = await panel(advice({ fits: [quest, racer] }));
    const open = one(host, "button[aria-label='Open Ladle Racer in Steam']");
    assert.equal(open.textContent, "Open in Steam");
    await click(open);
    assert.equal(fake.calls.at(-1), "show 2");
    assert.equal(one(host, "[role=status]").textContent, "Asked Steam to open Ladle Racer.");

    fake.steam = async () => Promise.reject("Steam is not there");
    await click(one(host, "button[aria-label='Open Soup Quest in Steam']"));
    assert.equal(one(host, "[role=alert]").textContent, "Steam is not there");
    absent(host.querySelector("[role=status]"));
    fake.steam = async () => {};
    await click(open);
    absent(host.querySelector("[role=alert]"));
    assert.match(text(), /Asked Steam to open Ladle Racer/);
    unmount();
  });

  test("games that do not fit are named, with what helps them instead", async () => {
    const { host, unmount, button, text } = await panel(advice({ fits: [racer], too_big: [war, bay] }));
    assert.equal(button, "Faster drive (1)");
    assert.match(text(), /No room on C: for Broth of War \(92 GB\), Bisque Bay \(40 GB\)\. The warm-up list can help where they are\./);
    assert.equal(listed(host).length, 1, "only what can be moved has a button");
    unmount();
  });

  test("it says what would make room for the first that does not fit", async () => {
    const { host, unmount, button, text } = await panel(advice({ fits: [racer], too_big: [war, quest], makes_room: [bay, game(5, "Old Stew", 30)] }));
    assert.equal(button, "Faster drive (1)", "the number is of games that load faster, not of those that leave");
    assert.match(text(), /Broth of War \(92 GB\) would fit too if these left C:\. You have not played them for three months\./);
    assert.match(text(), /then C:, or another drive for a game that makes room\./);
    assert.match(text(), /No room on C: for Soup Quest \(12 GB\)\. The warm-up list can help where it is\./, "the first is not named twice");
    assert.deepEqual(
      [...host.querySelectorAll("button[aria-label]")].map((b) => b.getAttribute("aria-label")),
      ["Open Ladle Racer in Steam", "Open Bisque Bay in Steam", "Open Old Stew in Steam"],
    );
    unmount();
  });

  test("without a game that fits, the button has no number and the panel begins with the room", async () => {
    const { host, unmount, button, text } = await panel(advice({ too_big: [war], makes_room: [bay] }));
    assert.equal(button, "Faster drive");
    assert.doesNotMatch(text(), /has room for/);
    assert.equal(host.querySelectorAll("ul").length, 1, "one list: what makes room");
    assert.match(text(), /You play Broth of War \(92 GB\) now, and it is on a hard disk\. C: is much faster, and it would fit there if this left\. You have not played it for three months\./);
    assert.doesNotMatch(text(), /No room on/);
    unmount();
  });

  test("when there is nothing to do, nothing is shown", async () => {
    const fake = fakeDrive(null);
    const { host, unmount } = await mount(<FastDrive api={fake.api} games={GAMES} />);
    await settle();
    assert.equal(host.innerHTML, "");
    assert.equal(fake.calls.length, 1);
    unmount();
    for (const [api, games] of [[null, GAMES], [fake.api, []]] as const) {
      const none = await mount(<FastDrive api={api} games={[...games]} />);
      await settle();
      assert.equal(none.host.innerHTML, "");
      none.unmount();
    }
    assert.equal(fake.calls.length, 1, "without games there is nothing to ask");
  });

  test("a failure or an answer in another shape shows nothing and does not break the page", async () => {
    const right = advice({ fits: [quest] });
    for (const wrong of [5, {}, { ...right, fits: null }, { ...right, too_big: [{}] }, { ...right, makes_room: [null] }, { ...right, free: undefined }]) {
      const answer = JSON.parse(JSON.stringify(wrong));
      const tauri = installTauri(() => answer);
      const { host, unmount } = await mount(<FastDrive games={GAMES} />);
      await settle();
      assert.equal(host.innerHTML, "", JSON.stringify(wrong));
      unmount();
      tauri.remove();
    }
    const fake = fakeDrive(null);
    fake.api.advice = async () => Promise.reject("locked");
    const { host, unmount } = await mount(<FastDrive api={fake.api} games={GAMES} />);
    await settle();
    assert.equal(host.innerHTML, "");
    unmount();
  });

  test("it is asked again after a scan, and a late answer does not replace a newer one", async () => {
    const fake = fakeDrive(null);
    const answers: Array<(advice: Advice | null) => void> = [];
    fake.api.advice = () => new Promise((answer) => answers.push(answer));
    const root = createRoot(document.body.appendChild(document.createElement("div")));
    await act(() => root.render(<FastDrive api={fake.api} games={GAMES} />));
    await act(() => root.render(<FastDrive api={fake.api} games={[...GAMES]} />));
    assert.equal(answers.length, 2);
    await act(async () => {
      answers[1]!(advice({ fits: [quest, racer] }));
      await Promise.resolve();
      answers[0]!(advice({ fits: [quest] }));
    });
    await settle();
    assert.ok(withText(document.body, "button", "Faster drive (2)"));
    void act(() => root.unmount());
  });
});
