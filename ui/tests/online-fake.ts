// A made-up app that looks games up online, kept in memory.
import { OnlineController, type Hit, type OnlineApi, type OnlineGame, type OnlinePage, type OnlineView } from "../src/lib/online";

/** What IGDB says about a game; what a test does not name is empty. */
export const onlinePage = (about: Partial<OnlinePage> = {}): OnlinePage => ({
  id: 7,
  name: "Soup Quest",
  main: true,
  adult: false,
  about: "",
  out: null,
  kinds: [],
  modes: [],
  developers: [],
  publishers: [],
  cover: null,
  artworks: [],
  screenshots: [],
  ...about,
  players: { online: 0, online_coop: 0, offline: 0, offline_coop: 0, lan_coop: false, split_screen: false, campaign_coop: false, drop_in: false, ...about.players },
});

export const hit = (id: number, about: Partial<Hit> = {}): Hit => ({ id, name: `Soup ${id}`, other_names: [], out: null, main: true, pc: true, adult: false, cover: null, ...about });

export const view = (about: Partial<OnlineView> = {}): OnlineView => ({
  key: true,
  fan_key: false,
  adult_too: true,
  known: 0,
  unclear: 0,
  unknown: 0,
  progress: { state: "idle" },
  problem: null,
  ...about,
});

/** `games` says what is known about each game. Every question is noted down. `fails` makes each one fail with these words. */
export function fakeOnline(games: Record<string, OnlineGame> = {}, start: Partial<OnlineView> = {}) {
  const fake = { now: view(start), games, hits: [] as Hit[], fails: null as string | null, asked: [] as unknown[][] };
  const said = async <T>(question: unknown[], answer: () => T): Promise<T> => {
    fake.asked.push(question);
    if (fake.fails !== null) throw fake.fails;
    return JSON.parse(JSON.stringify(answer())) as T;
  };
  const change = (question: unknown[], change: Partial<OnlineView> = {}) => said(question, () => (fake.now = { ...fake.now, ...change }));
  const api: OnlineApi = {
    view: () => said(["view"], () => fake.now),
    saveKey: (id, proof) => change(["saveKey", id, proof], { key: true }),
    removeKey: (forget) => change(["removeKey", forget], { key: false, ...(forget && { known: 0, unclear: 0, unknown: 0 }) }),
    adultToo: (too) => change(["adultToo", too], { adult_too: too }),
    lookUp: (again) => change(["lookUp", again]),
    stop: () => change(["stop"], { progress: { state: "idle" } }),
    of: (gameId) => said(["of", gameId], () => fake.games[gameId] ?? { state: "not_asked", why: "no_key" }),
    search: (name) => said(["search", name], () => fake.hits),
    smallCover: async (cover) => (fake.asked.push(["smallCover", cover]), new ArrayBuffer(cover.length)),
    choose: (gameId, igdbId) =>
      said(["choose", gameId, igdbId], () => (fake.games[gameId] = igdbId === null ? { state: "none_of_these" } : { state: "known", chosen: true, page: onlinePage({ id: igdbId, name: `Soup ${igdbId}` }) })),
    saveFanKey: (key) => change(["saveFanKey", key], { fan_key: true }),
    removeFanKey: () => change(["removeFanKey"], { fan_key: false }),
    cards: () =>
      said(["cards"], () => {
        const all = Object.entries(fake.games);
        const kinds = Object.fromEntries(all.flatMap(([id, game]) => (game.state === "known" ? [[id, game.page.kinds]] : [])));
        return { kinds, unclear: all.flatMap(([id, game]) => (game.state === "several" ? [id] : [])) };
      }),
  };
  return Object.assign(fake, { api, online: new OnlineController(api) });
}
