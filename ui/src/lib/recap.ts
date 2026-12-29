import { dayOf, type Tallies } from "./achievements";
import type { GameHours, HoursView } from "./hours";

/** What one game gave in one year. */
export interface YearGame {
  game: GameHours;
  /** As far as SUL counted. */
  minutes: number;
  achievements: number;
  /** The day since which nothing is left to get, when it was in this year. */
  finished: string | null;
}

/** One year, worked out from what SUL counted and from the days on which achievements were unlocked. */
export interface Recap {
  year: number;
  /** How much of the year SUL counted hours in. The achievements have their days from Steam, also before that. */
  counted: "whole" | "part" | "not";
  minutes: number;
  achievements: number;
  /** Achievements of each month, January first. */
  months: number[];
  /** The first day with the most achievements, when that is more than one. */
  best: { day: string; achievements: number } | null;
  /** The most played first when SUL counted the whole year, and otherwise those with the most achievements. */
  games: YearGame[];
}

interface Unlocked {
  game: string;
  /** Like "2026-12-28". */
  day: string;
}

const yearOf = (day: string) => Number(day.slice(0, 4));
const sum = (numbers: number[]) => numbers.reduce((all, n) => all + n, 0);

/** Every year in which something was played or unlocked, the newest first. */
export function recapsOf(view: HoursView, tallies: Tallies): Recap[] {
  const unlocked = view.games.flatMap(({ id }) => {
    const known = (tallies[id]?.list ?? []).flatMap(({ when }) => when ?? []);
    return known.map((when) => ({ game: id, day: dayOf(when) }));
  });
  const played = view.years.filter((y) => Object.keys(y.games).length > 0);
  const years = new Set([...unlocked.map((u) => yearOf(u.day)), ...played.map((y) => y.year)]);
  return [...years].sort((a, b) => b - a).map((year) => recapOf(year, view, tallies, unlocked.filter((u) => yearOf(u.day) === year)));
}

function recapOf(year: number, view: HoursView, tallies: Tallies, unlocked: Unlocked[]): Recap {
  const counted = view.since === null || yearOf(view.since) > year ? "not" : view.since <= `${year}-01-01` ? "whole" : "part";
  const minutes = view.years.find((y) => y.year === year)?.games ?? {};
  const [byGame, byDay] = [countEach(unlocked.map((u) => u.game)), countEach(unlocked.map((u) => u.day))];

  const games = view.games
    .map((game): YearGame => {
      const finished = tallies[game.id]?.finished ?? null;
      const day = finished === null ? null : dayOf(finished);
      return { game, minutes: minutes[game.id] ?? 0, achievements: byGame.get(game.id) ?? 0, finished: day !== null && yearOf(day) === year ? day : null };
    })
    .filter((g) => g.minutes > 0 || g.achievements > 0);
  const [first, second] = counted === "whole" ? (["minutes", "achievements"] as const) : (["achievements", "minutes"] as const);
  games.sort((a, b) => b[first] - a[first] || b[second] - a[second]);

  const most = Math.max(...byDay.values());
  const [bestDay] = [...byDay.keys()].filter((day) => byDay.get(day) === most).sort();
  return {
    year,
    counted,
    minutes: sum(games.map((g) => g.minutes)),
    achievements: unlocked.length,
    months: Array.from({ length: 12 }, (_, month) => unlocked.filter((u) => Number(u.day.slice(5, 7)) === month + 1).length),
    best: bestDay !== undefined && most > 1 ? { day: bestDay, achievements: most } : null,
    games,
  };
}

/** How often each of them is there. */
function countEach(names: string[]): Map<string, number> {
  const counts = new Map<string, number>();
  for (const name of names) counts.set(name, (counts.get(name) ?? 0) + 1);
  return counts;
}
