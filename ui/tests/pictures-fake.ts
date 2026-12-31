// A made-up app that keeps the pictures of one game in memory.
import type { Hit } from "../src/lib/online";
import type { FanArt, FanPicture, PicturesApi, PicturesView, Which } from "../src/lib/pictures";

/** What a game can have; what a test does not name is empty. */
export const picturesView = (about: Partial<PicturesView> = {}): PicturesView => ({ chosen: null, automatic: null, tiles: [], others: 0, online: "here", ...about });

/** Fan art that SteamGridDB has; the number of a picture says its form, too. */
export const fanArt = (ids: number[], about: Partial<Extract<FanArt, { state: "known" }>> = {}): FanArt => {
  const shows = (id: number): FanPicture["shows"] => (["square", "upright", "wide"] as const)[id % 3]!;
  return { state: "known", game: { id: 5, name: "Soup Quest", out: 1_600_000_000 }, chosen: false, pictures: ids.map((id) => ({ id, shows: shows(id) })), more: false, ...about };
};

/**
 * `now` is what the game can have, and `fan` what the next question about fan art gets. Every question is noted down. `fails` makes each
 * one fail with these words, or with `failing` only the questions with this name.
 */
export function fakePicturesApi(start: Partial<PicturesView> = {}) {
  const fake = {
    now: picturesView(start),
    fan: { state: "not_asked", why: "no_key" } as FanArt,
    hits: [] as Hit[],
    fails: null as string | null,
    failing: null as string | null,
    asked: [] as unknown[][],
  };
  let gate = Promise.resolve();
  let held: string | undefined;
  /** The answer is made when the question comes, and given when nothing holds it any longer. */
  const said = async <T>(question: unknown[], answer: () => T): Promise<T> => {
    fake.asked.push(question);
    const fails = fake.failing === null || fake.failing === question[0] ? fake.fails : null;
    const found = fails === null ? structuredClone(answer()) : null;
    if (held === undefined || held === question[0]) await gate;
    if (fails !== null) throw fails; // `invoke` rejects with a plain string
    return found as T;
  };
  const chosen = (which: Which | null) => {
    const has = fake.now.tiles.some((tile) => JSON.stringify(tile.which) === JSON.stringify(which));
    // The game keeps the fan art that it gets.
    if (which?.from === "fan_art" && !has) fake.now = { ...fake.now, tiles: [...fake.now.tiles, { which, shows: null }] };
    return (fake.now = { ...fake.now, chosen: which });
  };
  const api: PicturesApi = {
    of: (id) => said(["of", id], () => fake.now),
    small: (id, which) => said(["small", id, which], () => new ArrayBuffer(which === null ? 1 : 2)),
    use: (id, which) => said(["use", id, which], () => chosen(which)),
    add: (id, picture) =>
      said(["add", id, picture.byteLength], () => {
        const which: Which = { from: "own", file: `added-${picture.byteLength}.png` };
        fake.now = { ...fake.now, tiles: [{ which, shows: null }, ...fake.now.tiles] };
        return chosen(which);
      }),
    openFolder: (id) => said(["openFolder", id], () => undefined),
    fanArt: (id, more) => said(["fanArt", id, more], () => fake.fan),
    fanGames: (name) => said(["fanGames", name], () => fake.hits),
    chooseFanGame: (id, fanId) => said(["chooseFanGame", id, fanId], () => fake.fan),
  };
  return Object.assign(fake, {
    api,
    /** What was asked since this was called last. */
    heard: () => fake.asked.splice(0),
    /** Whatever is asked from now on, or only this question, waits until the returned function is called. */
    hold(only?: string): () => void {
      let release!: () => void;
      held = only;
      gate = new Promise<void>((resolve) => (release = resolve));
      return () => {
        gate = Promise.resolve();
        release();
      };
    },
  });
}
