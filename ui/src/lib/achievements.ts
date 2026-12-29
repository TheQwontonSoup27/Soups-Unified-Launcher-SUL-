import { has, isList, notUnderstood } from "./shape";

/** One achievement of a game. Mirrors `sul_launcher::registry::Achievement` (serde), whose names a Rust test pins. */
export interface Achievement {
  name: string;
  about: string | null;
  /** When it was unlocked, in Unix seconds. Null when it is not, or when Steam does not know. */
  when: number | null;
  /** How far it is, and how far it has to go. */
  progress: [number, number] | null;
}

/** The achievements of the game itself, or those that come with something else. */
export interface AchievementSet {
  name: string | null;
  /** It is sold apart from the game. */
  dlc: boolean;
  /** How many there are, as Steam counts them. */
  total: number;
  /** The newest first. */
  unlocked: Achievement[];
  /** The nearest first. */
  open: Achievement[];
  /** How many more there are that the game keeps secret. */
  hidden: number;
  /** How many more there are that nobody can get any more. */
  gone: number;
}

/** How far the owner is with one game. Mirrors `sul_launcher::achievements::Tally`. */
export interface Tally {
  /** Both as Steam counts them: with what is sold apart, and with what nobody can get any more. */
  total: number;
  unlocked: number;
  /** When the last one was unlocked, in Unix seconds. Null when some are left, or when Steam does not know all the days. */
  finished: number | null;
  /** All that are unlocked, the newest first. */
  list: Array<{ name: string; when: number | null }>;
}

/** By the games' ids in the library. Only games that have achievements. */
export type Tallies = Record<string, Tally>;

export function expectTallies(v: unknown): Tallies {
  const isTally = (t: unknown) => has(t, ["total", "unlocked", "finished", "list"]) && isList((t as Tally).list, ["name", "when"]);
  if (!has(v, []) || Array.isArray(v) || !Object.values(v as Tallies).every(isTally)) throw notUnderstood("achievements");
  return v as Tallies;
}

export function expectSets(v: unknown): AchievementSet[] {
  const areAchievements = (list: unknown) => isList(list, ["name", "about", "when", "progress"]);
  const sets = v as AchievementSet[];
  if (!isList(v, ["dlc", "total", "hidden", "gone"]) || !sets.every((set) => areAchievements(set.unlocked) && areAchievements(set.open))) throw notUnderstood("achievements");
  return sets;
}

/** "12 of 40", or "all 40". */
export function describeTally({ unlocked, total }: Pick<Tally, "unlocked" | "total">): string {
  return unlocked === total && total > 1 ? `all ${total.toLocaleString()}` : `${unlocked.toLocaleString()} of ${total.toLocaleString()}`;
}

/** The part that is unlocked, from 0 to 1. A game without achievements is behind all others. */
export const shareOf = (tally: Tally | undefined): number => (tally !== undefined && tally.total > 0 ? tally.unlocked / tally.total : -1);

/** The day of a moment on this computer, like "2026-12-28". */
export function dayOf(when: number): string {
  const date = new Date(when * 1000);
  return [date.getFullYear(), date.getMonth() + 1, date.getDate()].map((n) => String(n).padStart(2, "0")).join("-");
}
