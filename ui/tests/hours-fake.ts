// The hours, kept in memory. It is NOT the core: it only keeps the shape of the real answers. How they are counted is tested in
// `crates/sul-stats` and `crates/sul-launcher`, and the shape itself in `src-tauri/src/ipc_tests.rs`.
import type { Achievement, AchievementSet, Tallies, Tally } from "../src/lib/achievements";
import type { GameHours, HoursApi, HoursView, Month } from "../src/lib/hours";

export const played = (id: string, minutes: number, extra: Partial<GameHours> = {}): GameHours => ({
  id,
  name: null,
  minutes,
  two_weeks: 0,
  this_month: 0,
  this_year: 0,
  last_day: "2026-12-01",
  new_version: null,
  ...extra,
});

/** The twelve months of 2026. SUL knows the last ones given. */
export function months2026(...known: number[]): Month[] {
  return Array.from({ length: 12 }, (_, i) => ({ year: 2026, month: i + 1, minutes: known[i - 12 + known.length] ?? null }));
}

export const hoursView = (extra: Partial<HoursView> = {}): HoursView => ({
  problem: null,
  account: "One",
  since: "2026-12-29",
  games: [],
  programs: [],
  months: months2026(0),
  years: [{ year: 2026, games: {} }],
  left_out: 0,
  ...extra,
});

/** When a day begins on this computer, in Unix seconds. */
export const at = (year: number, month: number, day: number, hour = 12) => new Date(year, month - 1, day, hour).getTime() / 1000;

/** What is unlocked is given with its name and its time, the newest first; `open` says how many are not. */
export const tally = (unlocked: Array<[string, number | null]>, open = 0): Tally => ({
  total: unlocked.length + open,
  unlocked: unlocked.length,
  finished: open > 0 ? null : (unlocked[0]?.[1] ?? null),
  list: unlocked.map(([name, when]) => ({ name, when })),
});

export const achievement = (name: string, extra: Partial<Achievement> = {}): Achievement => ({ name, about: null, when: null, progress: null, ...extra });

export function achievementSet(extra: Partial<AchievementSet> = {}): AchievementSet {
  const set = { name: null, dlc: false, total: 0, unlocked: [], open: [], hidden: 0, gone: 0, ...extra };
  return { ...set, total: extra.total ?? set.unlocked.length + set.open.length + set.hidden + set.gone };
}

export function fakeHours(view: HoursView = hoursView()) {
  const fake = {
    calls: [] as string[],
    now: view,
    tallies: {} as Tallies,
    /** The achievements of the games, by their id. */
    sets: {} as Record<string, AchievementSet[]>,
    /** What the next question ends with instead of an answer. */
    fail: null as string | null,
    api: {
      async view(offset) {
        return fake.answer(`view ${offset}`);
      },
      async forget() {
        fake.answer("forget");
        fake.now = hoursView({ months: months2026(0) });
      },
      tallies: async (): Promise<Tallies> => fake.tallies,
      achievements: async (gameId): Promise<AchievementSet[]> => fake.sets[gameId] ?? [],
    } as HoursApi,
    answer(call: string): HoursView {
      fake.calls.push(call);
      const { fail } = fake;
      fake.fail = null;
      if (fail !== null) throw fail;
      return fake.now;
    },
  };
  return fake;
}
