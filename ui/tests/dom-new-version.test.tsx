import { absent, click, installTauri, mount, one, resetBrowser, settle } from "./dom";
import assert from "node:assert/strict";
import { beforeEach, describe, test } from "node:test";
import { NewVersion } from "../src/components/NewVersion";
import { HoursController, describeNewVersion, type GameHours } from "../src/lib/hours";
import type { NewVersionApi, NewestHere } from "../src/lib/newVersion";
import GameLibrary from "../src/views/GameLibrary";
import { fakeCatalogue } from "./catalogue-fake";
import { GB, aLibrary, gogGame, steamGame } from "./fixtures";
import { achievement, achievementSet, fakeHours, hoursView, played } from "./hours-fake";

beforeEach(() => resetBrowser());

const updated = played(steamGame.id, 600, { last_day: "2026-03-05", new_version: "2026-03-14" });

function fakeSteam(here: NewestHere | null = null) {
  const fake = {
    calls: [] as string[],
    /** What asking Steam ends with. */
    steam: async (): Promise<void> => {},
    api: {
      async here(gameId): Promise<NewestHere | null> {
        fake.calls.push(`here ${gameId}`);
        return here;
      },
      async show(appId, page): Promise<void> {
        fake.calls.push(`${page} ${appId}`);
        await fake.steam();
      },
    } as NewVersionApi,
  };
  return fake;
}

async function shown(hours: GameHours | undefined, here: NewestHere | null = null) {
  const fake = fakeSteam(here);
  const { host, unmount } = await mount(<NewVersion game={steamGame} hours={hours} api={fake.api} />);
  await settle();
  return { host, unmount, fake, text: () => host.textContent ?? "" };
}

describe("a new version since the game was last played", () => {
  test("its details say when it came out, and what can happen now", async () => {
    const { host, unmount, fake, text } = await shown(updated);
    assert.equal(one(host, "h4").firstChild!.textContent, "New version");
    assert.match(text(), /A new version came out on (Mar 14|14 Mar),? 2026\. You last played on (Mar 5|5 Mar),? 2026\./);
    assert.match(text(), /Experimental/);
    assert.match(text(), /first start can take longer/);
    assert.match(text(), /take mods out first.*Installed Files.*Verify integrity/);
    assert.doesNotMatch(text(), /still has to load|on your PC already/, "that is not known");
    assert.deepEqual(fake.calls, [`here ${steamGame.id}`]);
    unmount();
  });

  test("it says whether the new version is on the PC, and what Steam still has to load", async () => {
    const some = await shown(updated, { waiting: 1.5 * GB });
    assert.match(some.text(), /last played on [^.]*\. Steam still has to load it: 1\.5 GB\./);
    some.unmount();
    const unknown = await shown(updated, { waiting: null });
    assert.match(unknown.text(), /last played on [^.]*\. Steam still has to load it\./);
    unknown.unmount();
    const here = await shown(updated, "installed");
    assert.match(here.text(), /last played on [^.]*\. It is on your PC already\./);
    here.unmount();
  });

  test("an update that waits is shown for a game that was never played, too", async () => {
    const { unmount, text } = await shown(undefined, { waiting: 2 * GB });
    assert.match(text(), /Steam has an update for this game: 2\.0 GB still to load\./);
    assert.doesNotMatch(text(), /came out/);
    unmount();
    const unknown = await shown(played(steamGame.id, 5), { waiting: null });
    assert.match(unknown.text(), /Steam has an update for this game\./);
    unknown.unmount();
  });

  test("without a new version there is nothing to see", async () => {
    for (const hours of [undefined, played(steamGame.id, 600)]) {
      for (const here of [null, "installed"] as const) {
        const { host, unmount, fake } = await shown(hours, here);
        assert.equal(host.innerHTML, "");
        assert.equal(fake.calls.length, 1);
        unmount();
      }
    }
  });

  test("a game from another store has nothing to ask Steam", async () => {
    const fake = fakeSteam({ waiting: 5 });
    const { host, unmount } = await mount(<NewVersion game={gogGame} api={fake.api} />);
    await settle();
    assert.equal(host.innerHTML, "");
    assert.deepEqual(fake.calls, []);
    unmount();
  });

  test("the buttons ask Steam for the news and for the game", async () => {
    const { host, unmount, fake } = await shown(updated);
    const [news, open] = [...host.querySelectorAll("button")];
    assert.deepEqual([news!.textContent, open!.textContent], ["What is new", "Open in Steam"]);
    await click(news!);
    assert.equal(one(host, "[role=status]").textContent, "Asked Steam to show what is new.");
    await click(open!);
    assert.equal(one(host, "[role=status]").textContent, "Asked Steam to open the game.");
    assert.deepEqual(fake.calls.slice(1), [`news ${steamGame.steam_app_id}`, `properties ${steamGame.steam_app_id}`]);

    fake.steam = async () => Promise.reject("Steam is not there");
    await click(news!);
    assert.equal(one(host, "[role=alert]").textContent, "Steam is not there");
    absent(host.querySelector("[role=status]"));
    unmount();
  });

  test("the app says whether it is here, and a plain browser has nobody to ask", async () => {
    for (const [answer, words] of [["installed", /on your PC already/], [{ waiting: GB }, /still has to load it: 1\.0 GB/]] as const) {
      const tauri = installTauri(() => answer);
      const { host, unmount } = await mount(<NewVersion game={steamGame} hours={updated} />);
      await settle();
      assert.match(host.textContent ?? "", words);
      unmount();
      tauri.remove();
    }
    const { host, unmount } = await mount(<NewVersion game={steamGame} hours={updated} />);
    await settle();
    assert.equal(host.innerHTML, "");
    unmount();
  });

  test("a failure or an answer in another shape leaves out only whether it is here", async () => {
    for (const answer of [5, {}, [], "here"]) {
      const tauri = installTauri(() => answer);
      const { host, unmount } = await mount(<NewVersion game={steamGame} hours={updated} />);
      await settle();
      assert.match(host.textContent ?? "", /came out/, JSON.stringify(answer));
      assert.doesNotMatch(host.textContent ?? "", /still has to load|on your PC already/, JSON.stringify(answer));
      unmount();
      tauri.remove();
    }
    const fake = fakeSteam();
    fake.api.here = async () => Promise.reject("locked");
    const { host, unmount } = await mount(<NewVersion game={steamGame} hours={updated} api={fake.api} />);
    await settle();
    assert.match(host.textContent ?? "", /came out/);
    unmount();
  });
});

describe("a new version on the card of a game", () => {
  const now = new Date(2026, 2, 20, 12);
  const says = (new_version: string | null) => describeNewVersion(played("a", 5, { new_version }), now);

  test("it is named for thirty days", () => {
    assert.equal(says("2026-03-20"), "New version today");
    assert.equal(says("2026-03-19"), "New version yesterday");
    assert.match(says("2026-03-14")!, /^New version (Mar 14|14 Mar)$/);
    assert.match(says("2026-02-18")!, /^New version (Feb 18|18 Feb)$/);
    assert.equal(says("2026-02-17"), null);
    assert.equal(says(null), null);
  });

  test("the card has it as a tag, and the details of the game begin with it", async () => {
    const day = (ago: number) => new Date(Date.now() - ago * 86_400_000).toLocaleDateString("sv");
    const view = hoursView({ games: [played(steamGame.id, 600, { last_day: day(9), new_version: day(1) }), played(gogGame.id, 50)] });
    const fake = fakeHours(view);
    fake.sets = { [steamGame.id]: [achievementSet({ unlocked: [achievement("Spoon")] })] };
    const { host, unmount } = await mount(<GameLibrary api={aLibrary([steamGame, gogGame])} catalogueApi={fakeCatalogue([steamGame, gogGame]).api} newVersionApi={fakeSteam({ waiting: GB }).api} hours={new HoursController(fake.api)} />);
    await settle();
    const tags = (id: string) => [...one(host, `[aria-labelledby="game-${id}"]`).querySelectorAll(".game-meta .tag")].map((tag) => tag.textContent);
    assert.ok(tags(steamGame.id).includes("New version yesterday"), tags(steamGame.id).join());
    assert.doesNotMatch(tags(gogGame.id).join(), /New version/);

    await click(one(host, `button[aria-label="Details of ${steamGame.name}"]`));
    await settle();
    const details = one(host, `section[aria-label="Details of ${steamGame.name}"]`);
    const parts = [...details.children].map((part) => part.textContent ?? "");
    assert.match(parts[0]!, /^Now:/);
    assert.match(parts[1]!, /^New version.*came out yesterday.*still has to load it: 1\.0 GB/);
    assert.match(parts[2]!, /^Categories/);
    assert.match(parts[3]!, /^Achievements/);
    unmount();
  });
});
