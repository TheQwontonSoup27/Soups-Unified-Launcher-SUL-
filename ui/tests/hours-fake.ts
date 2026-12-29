// The hours, kept in memory. It is NOT the core: it only keeps the shape of the real answers. How they are counted is tested in
// `crates/sul-stats` and `crates/sul-launcher`, and the shape itself in `src-tauri/src/ipc_tests.rs`.
import type { GameHours, HoursApi, HoursView, Month } from "../src/lib/hours";

export const played = (id: string, minutes: number, extra: Partial<GameHours> = {}): GameHours => ({
  id,
  name: null,
  minutes,
  two_weeks: 0,
  this_month: 0,
  this_year: 0,
  last_day: "2026-12-01",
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
  left_out: 0,
  ...extra,
});

export function fakeHours(view: HoursView = hoursView()) {
  const fake = {
    calls: [] as string[],
    now: view,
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
