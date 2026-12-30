import { invoke, isTauri } from "@tauri-apps/api/core";
import { expectSets, expectTallies, shareOf, type AchievementSet, type Tallies } from "./achievements";
import { messageOf } from "./library";
import { has, isList, notUnderstood } from "./shape";

/** One game on the hours page. Mirrors `sul_launcher::hours` (serde), whose names a Rust test pins. Times are minutes. */
export interface GameHours {
  /** The game's id in the library, also when it is not installed. */
  id: string;
  /** Null when neither the library nor Steam's lists on this PC have it, and for games marked NSFW. */
  name: string | null;
  minutes: number;
  two_weeks: number;
  /** As far as SUL knows them: only since it counts. */
  this_month: number;
  this_year: number;
  /** Like "2026-12-28". */
  last_day: string;
  /** The day its newest version came out, when that was after it was last played. Only for games that are installed. */
  new_version: string | null;
}

export interface Month {
  year: number;
  /** 1 is January. */
  month: number;
  /** Null when SUL cannot know: it was not counting yet. */
  minutes: number | null;
}

/** What was played in one year, as far as SUL knows it. */
export interface Year {
  year: number;
  /** Minutes by the games' ids. */
  games: Record<string, number>;
}

export interface HoursView {
  /** Why there are no new numbers from Steam. What SUL knew before is still here. */
  problem: string | null;
  account: string | null;
  /** The first day SUL counted. */
  since: string | null;
  games: GameHours[];
  /** Programs and tools from Steam. They can run all day, so they count nowhere else. */
  programs: GameHours[];
  /** Twelve, this month last. */
  months: Month[];
  /** Since SUL counts, this year last. */
  years: Year[];
  /** The games marked NSFW. They count nowhere else: only the card of such a game says how long it was played. */
  marked: GameHours[];
}

export interface HoursApi {
  /** Asking also writes today's totals down. */
  view(utcOffsetMinutes: number): Promise<HoursView>;
  /** Deletes everything SUL wrote down, the achievements too. */
  forget(): Promise<void>;
  /** How far the owner is with the achievements of every game. Asking also writes down what is new. */
  tallies(): Promise<Tallies>;
  /** The achievements of one game. None when Steam has no list of them on this PC. */
  achievements(gameId: string): Promise<AchievementSet[]>;
}

/** The real backend, or null in a plain browser where there is none. */
export function tauriHoursApi(): HoursApi | null {
  if (!isTauri()) return null;
  return {
    view: (utcOffsetMinutes) => invoke<HoursView>("hours_view", { utcOffsetMinutes }),
    forget: () => invoke<void>("hours_forget"),
    tallies: () => invoke<Tallies>("achievements_view"),
    achievements: (gameId) => invoke<AchievementSet[]>("achievements_of", { gameId }),
  };
}

function expectHours(v: unknown): HoursView {
  const areGames = (list: unknown) => isList(list, ["id", "minutes", "last_day", "new_version"]);
  const { games, programs, marked, months, years } = (v ?? {}) as Partial<HoursView>;
  if (!has(v, ["problem", "since"]) || ![games, programs, marked].every(areGames) || !isList(months, ["year", "month", "minutes"]) || !isList(years, ["year", "games"])) throw notUnderstood("hours");
  return v as HoursView;
}

/** SUL counts the others itself, and knows nothing of what was played before. */
export const isFromSteam = (game: GameHours): boolean => game.id.startsWith("steam-");

/** Rounded down, so it never says more than was played. */
export function describeTime(minutes: number): string {
  const hours = Math.floor(minutes / 60);
  if (hours >= 10) return `${hours.toLocaleString()} h`;
  const rest = minutes % 60;
  return [hours > 0 && `${hours} h`, (rest > 0 || hours === 0) && `${rest} min`].filter(Boolean).join(" ");
}

/** A day like "2026-12-28", as this clock counts. */
function dateOf(day: string): Date {
  const [year, month, date] = day.split("-").map(Number);
  return new Date(year!, month! - 1, date);
}

export const writeDate = (day: string): string => dateOf(day).toLocaleDateString([], { day: "numeric", month: "short", year: "numeric" });

/** When the day began that is so many days before this one. */
const daysAgo = (days: number, now: Date): number => new Date(now.getFullYear(), now.getMonth(), now.getDate() - days).getTime();

/** `write` is for the days that have no word of their own. */
export function describeDay(day: string, now = new Date(), write = writeDate): string {
  const time = dateOf(day).getTime();
  return time === daysAgo(0, now) ? "today" : time === daysAgo(1, now) ? "yesterday" : write(day);
}

/** As a part of a sentence: "today", or "on 14 Mar 2026". */
export const describeWhen = (day: string): string => describeDay(day, undefined, (day) => `on ${writeDate(day)}`);

/** The time of day, as this computer writes it: "14:05", "02:05 PM" or, in some regions, "02:05 p.m.". */
export const writeTime = (at: number): string => new Date(at * 1000).toLocaleTimeString([], { hour: "2-digit", minute: "2-digit" });

/** With a full stop, unless a time at its end has brought one. */
export const endSentence = (said: string): string => (said.endsWith(".") ? said : `${said}.`);

/** Without the year, for where that is said already. */
export const writeDayOfYear = (day: string, month: "long" | "short"): string => dateOf(day).toLocaleDateString([], { day: "numeric", month });

/** For the card of a game: what happened to it on this day. After a month it is no news any more. */
export function describeNews(what: string, day: string, now: Date): string | null {
  return dateOf(day).getTime() < daysAgo(30, now) ? null : `${what} ${describeDay(day, now, (day) => writeDayOfYear(day, "short"))}`;
}

/** For the card of a game: a version it got since it was last played. */
export function describeNewVersion({ new_version: day }: GameHours, now = new Date()): string | null {
  return day === null ? null : describeNews("New version", day, now);
}

export function writeMonth({ year, month }: Pick<Month, "year" | "month">, style: "long" | "short"): string {
  return new Date(year, month - 1).toLocaleDateString([], style === "long" ? { month: "long", year: "numeric" } : { month: "short" });
}

export const nameOf = (game: GameHours): string => game.name ?? `Steam game ${game.id.replace(/^steam-/, "")}`;

export type SortBy = "minutes" | "two_weeks" | "last_day" | "achievements";

/** The largest first. Games that are the same there keep their order, which is the most played first. */
export function sortGames(games: GameHours[], by: SortBy, tallies: Tallies = {}): GameHours[] {
  const value = (game: GameHours) => (by === "achievements" ? shareOf(tallies[game.id]) : game[by]);
  return [...games].sort((a, b) => (value(a) < value(b) ? 1 : value(a) > value(b) ? -1 : 0));
}

export interface HoursState {
  view: HoursView | null;
  /** The achievements of the games. They come after the hours, which do not wait for them. */
  tallies: Tallies;
  error: string | null;
}

/** SUL counts whole minutes. */
const STALE_MS = 60_000;

/** One for the whole app, so the hours are there at once on every page that shows them. */
export class HoursController {
  private state: HoursState = { view: null, tallies: {}, error: null };
  private readonly listeners = new Set<() => void>();
  /** The last question. The next one waits for it. */
  private asked: Promise<void> = Promise.resolve();
  private askedAt: number | null = null;

  /** `api` is null when there is no backend (a plain browser). */
  constructor(
    private readonly api: HoursApi | null,
    private readonly clock: () => number = Date.now,
  ) {}

  get hasBackend(): boolean {
    return this.api !== null;
  }

  subscribe = (listener: () => void): (() => void) => {
    this.listeners.add(listener);
    return () => this.listeners.delete(listener);
  };

  getSnapshot = (): HoursState => this.state;

  load = (): Promise<void> => this.ask(async (api) => this.look(api));

  /** Ask again when the last answer is old. */
  freshen = async (): Promise<void> => {
    if (this.askedAt !== null && this.clock() - this.askedAt >= STALE_MS) await this.load();
  };

  forget = (): Promise<void> =>
    this.ask(async (api) => {
      await api.forget();
      await this.look(api);
    });

  achievementsOf = async (gameId: string): Promise<AchievementSet[]> => (this.api === null ? [] : expectSets(await this.api.achievements(gameId)));

  private async look(api: HoursApi): Promise<void> {
    this.askedAt = this.clock();
    const view = expectHours(await api.view(-new Date().getTimezoneOffset() + 0));
    this.set({ view, error: null });
    this.set({ tallies: expectTallies(await api.tallies()) });
  }

  private ask(question: (api: HoursApi) => Promise<void>): Promise<void> {
    this.asked = this.asked.then(async () => {
      if (this.api === null) return;
      try {
        await question(this.api);
      } catch (e) {
        this.set({ error: messageOf(e) });
      }
    });
    return this.asked;
  }

  private set(change: Partial<HoursState>): void {
    this.state = { ...this.state, ...change };
    for (const listener of this.listeners) listener();
  }
}
