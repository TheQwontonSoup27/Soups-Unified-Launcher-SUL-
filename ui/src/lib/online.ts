import { invoke, isTauri } from "@tauri-apps/api/core";
import { useEffect, useSyncExternalStore } from "react";
import { endSentence, writeTime } from "./hours";
import { messageOf, type GameView } from "./library";
import { has, isList, notUnderstood } from "./shape";

export type LookUp = { state: "idle" } | { state: "looking"; done: number; of: number } | { state: "ended"; at: number } | { state: "failed"; message: string };

/** How things stand with looking games up online. Mirrors `sul_net::OnlineView` (serde). */
export interface OnlineView {
  /** Whether SUL has a key for IGDB. */
  key: boolean;
  /** Whether it has one for SteamGridDB, where the fan art comes from. */
  fan_key: boolean;
  /** Whether games for adults are looked up, too. */
  adult_too: boolean;
  known: number;
  /** Games for which the owner has to say which one it is. */
  unclear: number;
  unknown: number;
  progress: LookUp;
  /** Why SUL cannot say whether it has a key. */
  problem: string | null;
}

/** How many can play on a PC; 0 when IGDB does not say it. */
export interface Players {
  online: number;
  online_coop: number;
  /** At one PC. */
  offline: number;
  offline_coop: number;
  lan_coop: boolean;
  split_screen: boolean;
  campaign_coop: boolean;
  drop_in: boolean;
}

/** What IGDB says about a game. What it does not say is empty. */
export interface OnlinePage {
  id: number;
  name: string;
  main: boolean;
  /** IGDB calls it erotic. */
  adult: boolean;
  about: string;
  /** In seconds since 1970. */
  out: number | null;
  kinds: string[];
  modes: string[];
  developers: string[];
  publishers: string[];
  players: Players;
  /** IGDB's names for its pictures. */
  cover: string | null;
  artworks: string[];
  screenshots: string[];
}

/** A game that IGDB or SteamGridDB offers for a name. */
export interface Hit {
  id: number;
  name: string;
  other_names: string[];
  out: number | null;
  main: boolean;
  /** It is there for a PC. */
  pc: boolean;
  /** IGDB calls it erotic. */
  adult: boolean;
  cover: string | null;
}

/** What the cards of the games show. */
export interface Cards {
  /** What kind of games they are, by their ids. */
  kinds: Record<string, string[]>;
  /** The games for which the owner has to say which one it is. */
  unclear: string[];
}

export type OnlineGame =
  | { state: "not_asked"; why: "no_key" | "left_out" | "not_yet" }
  | { state: "known"; page: OnlinePage; chosen: boolean }
  | { state: "several"; hits: Hit[] }
  | { state: "unknown" }
  | { state: "none_of_these" };

export interface OnlineApi {
  view(): Promise<OnlineView>;
  /** `proof` is the secret half of the key. It never comes back. */
  saveKey(id: string, proof: string): Promise<OnlineView>;
  /** With `forget`, everything that was found is gone, too. */
  removeKey(forget: boolean): Promise<OnlineView>;
  adultToo(too: boolean): Promise<OnlineView>;
  /** The games that SUL does not know yet, or with `again` all of them. */
  lookUp(again: boolean): Promise<OnlineView>;
  stop(): Promise<OnlineView>;
  of(gameId: string): Promise<OnlineGame>;
  search(name: string): Promise<Hit[]>;
  smallCover(cover: string): Promise<ArrayBuffer>;
  /** Which game on IGDB it is; null when it is not there. */
  choose(gameId: string, igdbId: number | null): Promise<OnlineGame>;
  cards(): Promise<Cards>;
  /** The key for SteamGridDB. It never comes back. */
  saveFanKey(key: string): Promise<OnlineView>;
  removeFanKey(): Promise<OnlineView>;
}

/** The real backend, or null in a plain browser where there is none. */
export function tauriOnlineApi(): OnlineApi | null {
  if (!isTauri()) return null;
  const view = async (command: string, args?: Record<string, unknown>) => expectView(await invoke<unknown>(command, args));
  return {
    view: () => view("online_view"),
    saveKey: (id, proof) => view("online_save_key", { id, proof }),
    removeKey: (forget) => view("online_remove_key", { forget }),
    adultToo: (too) => view("online_adult_too", { too }),
    lookUp: (again) => view("online_look_up", { again }),
    stop: () => view("online_stop"),
    of: async (gameId) => expectGame(await invoke<unknown>("online_of", { gameId })),
    search: async (name) => expectHits(await invoke<unknown>("online_search", { name })),
    smallCover: (cover) => invoke<ArrayBuffer>("online_small_cover", { cover }),
    choose: async (gameId, igdbId) => expectGame(await invoke<unknown>("online_choose", { gameId, igdbId })),
    cards: async () => expectCards(await invoke<unknown>("online_cards")),
    saveFanKey: (key) => view("fan_art_save_key", { key }),
    removeFanKey: () => view("fan_art_remove_key"),
  };
}

function expectView(answer: unknown): OnlineView {
  if (has(answer, ["key", "fan_key", "adult_too", "known", "unclear", "unknown", "progress", "problem"]) && has((answer as OnlineView).progress, ["state"])) return answer as OnlineView;
  throw notUnderstood("state of looking games up");
}

const HIT = ["id", "name", "other_names", "out", "main", "pc", "adult", "cover"];
const LISTS = ["kinds", "modes", "developers", "publishers", "artworks", "screenshots"] as const;

export function expectHits(answer: unknown): Hit[] {
  if (isList(answer, HIT)) return answer as Hit[];
  throw notUnderstood("games that were found");
}

function expectGame(answer: unknown): OnlineGame {
  const game = answer as OnlineGame;
  if (!has(answer, ["state"])) throw notUnderstood("answer about a game");
  if (game.state === "several") expectHits(game.hits);
  if (game.state === "known") {
    const whole = has(game.page, ["id", "name", "adult", "about", "out", "players", "cover"]) && LISTS.every((list) => Array.isArray(game.page[list]));
    if (!whole) throw notUnderstood("page of a game");
  }
  return game;
}

function expectCards(answer: unknown): Cards {
  const isWords = (list: unknown) => Array.isArray(list) && list.every((word) => typeof word === "string");
  const { kinds, unclear } = has(answer, ["kinds", "unclear"]) ? (answer as Cards) : { kinds: null, unclear: null };
  if (!has(kinds, []) || !Object.values(kinds as object).every(isWords) || !isWords(unclear)) throw notUnderstood("kinds of games");
  return answer as Cards;
}

// ---------------------------------------------------------------------------
// Words
// ---------------------------------------------------------------------------

/** What stands on the card of a game for which SUL cannot tell. */
export const WHICH = "Which game is it?";

const games = (n: number) => (n === 1 ? "1 game" : `${n} games`);

export function describeLookUp(now: LookUp): string {
  switch (now.state) {
    case "idle":
      return "";
    case "looking":
      return now.done < now.of ? `Looking games up: ${now.done} of ${now.of}.` : "Fetching pictures.";
    case "ended":
      return endSentence(`Done at ${writeTime(now.at)}`);
    case "failed":
      return `SUL stopped looking: ${now.message}`;
  }
}

export function describeFound({ known, unclear, unknown }: OnlineView): string {
  if (known + unclear + unknown === 0) return "SUL knows nothing from IGDB yet.";
  return [
    known > 0 && `Found ${games(known)}.`,
    unclear > 0 && `For ${unclear} you have to say which game it is: press “${WHICH}” on ${unclear === 1 ? "its card" : "their cards"} in the library.`,
    unknown > 0 && `IGDB does not know ${unknown}.`,
  ]
    .filter(Boolean)
    .join(" ");
}

/** The year in which a game came out. IGDB gives the moment when that day began in London. */
export const yearOf = (out: number | null): string => (out === null ? "" : String(new Date(out * 1000).getUTCFullYear()));

/** How somebody else calls a game, with the year in which it came out. */
export const called = ({ name, out }: { name: string; out: number | null }): string => (out === null ? `“${name}”` : `“${name}” (${yearOf(out)})`);

/** How many can play, as IGDB says it. Empty when it says nothing. */
export function howManyPlay(p: Players): string {
  const many = (all: number, coop: number, where: string) => {
    if (coop < 2) return all > 1 && `up to ${all} ${where}`;
    return all > coop ? `up to ${all} ${where}, ${coop} of them in co-op` : `up to ${coop} ${where} in co-op`;
  };
  const words = [
    many(p.online, p.online_coop, "online"),
    many(p.offline, p.offline_coop, "at one PC"),
    p.split_screen && "split screen",
    p.lan_coop && "LAN co-op",
    p.campaign_coop && "the story can be played together",
    p.drop_in && "friends can join at any time",
  ].filter(Boolean);
  const all = words.join(", ");
  return all.charAt(0).toUpperCase() + all.slice(1);
}

// ---------------------------------------------------------------------------
// State
// ---------------------------------------------------------------------------

export interface OnlineState {
  view: OnlineView | null;
  /** Something is being changed. */
  busy: boolean;
  error: string | null;
  /** Goes up when games can have changed, so that whoever shows them asks again. */
  news: number;
}

/** There is one for the whole app: a look-up goes on while another page is open. */
export class OnlineController {
  private state: OnlineState = { view: null, busy: false, error: null, news: 0 };
  /** The games that were looked up last, and whether they are for adults. */
  private lookedUp = "";
  private readonly listeners = new Set<() => void>();

  /** `api` is null when there is no backend (a plain browser). */
  constructor(private readonly api: OnlineApi | null) {}

  get hasBackend(): boolean {
    return this.api !== null;
  }

  subscribe = (listener: () => void): (() => void) => {
    this.listeners.add(listener);
    return () => this.listeners.delete(listener);
  };

  getSnapshot = (): OnlineState => this.state;

  /**
   * These are the games of the library: look up what SUL does not know yet. The same ones are looked up only once. When one is marked for
   * adults, or no longer, it can have to be forgotten or looked up.
   */
  lookUpNew = async (games: Pick<GameView, "id" | "adult">[]): Promise<void> => {
    const these = games.map(({ id, adult }) => `${id} ${adult}`).join();
    if (these === this.lookedUp || this.state.view?.progress.state === "looking") return;
    this.lookedUp = these;
    await this.lookUp(false);
  };

  /** Ask how far it is. The app calls this on a timer while games are looked up. */
  poll = async (): Promise<void> => {
    try {
      if (this.api) this.take(await this.api.view());
    } catch (e) {
      this.set({ error: messageOf(e) });
    }
  };

  lookUp = (again: boolean): Promise<boolean> => this.change((api) => api.lookUp(again));
  stop = (): Promise<boolean> => this.change((api) => api.stop());
  saveKey = (id: string, proof: string): Promise<boolean> => this.change((api) => api.saveKey(id, proof));
  removeKey = (forget: boolean): Promise<boolean> => this.change((api) => api.removeKey(forget), true);
  adultToo = (too: boolean): Promise<boolean> => this.change((api) => api.adultToo(too), true);

  /** What goes wrong with this key is no news for everybody: whoever asks hears it. */
  saveFanKey = async (key: string): Promise<void> => {
    if (this.api) this.take(await this.api.saveFanKey(key));
  };
  removeFanKey = async (): Promise<void> => {
    if (this.api) this.take(await this.api.removeFanKey());
  };

  /** Null in a plain browser. */
  of = async (gameId: string): Promise<OnlineGame | null> => (this.api ? this.api.of(gameId) : null);
  search = async (name: string): Promise<Hit[]> => (this.api ? this.api.search(name) : []);
  smallCover = async (cover: string): Promise<ArrayBuffer> => (this.api ? this.api.smallCover(cover) : new ArrayBuffer(0));
  cards = async (): Promise<Cards> => (this.api ? this.api.cards() : { kinds: {}, unclear: [] });

  choose = async (gameId: string, igdbId: number | null): Promise<void> => {
    if (!this.api) return;
    await this.api.choose(gameId, igdbId);
    this.set({ news: this.state.news + 1 });
  };

  /** Says whether it worked. With `news`, games have changed right away. */
  private async change(question: (api: OnlineApi) => Promise<OnlineView>, news = false): Promise<boolean> {
    if (!this.api) return false;
    this.set({ busy: true, error: null });
    try {
      this.take(await question(this.api), news);
      return true;
    } catch (e) {
      this.set({ error: messageOf(e) });
      return false;
    } finally {
      this.set({ busy: false });
    }
  }

  /** While SUL is looking, what it finds is no news yet: whoever shows games asks again when that is over. */
  private take(view: OnlineView, news = false): void {
    const looks = (v: OnlineView) => v.progress.state === "looking";
    const found = (v: OnlineView) => [v.known, v.unclear, v.unknown].join();
    const before = this.state.view;
    const over = before !== null && !looks(view) && (looks(before) || found(before) !== found(view));
    this.set({ view, news: this.state.news + Number(news || over) });
  }

  private set(change: Partial<OnlineState>): void {
    this.state = { ...this.state, ...change };
    for (const listener of this.listeners) listener();
  }
}

const POLL_MS = 1000;

/** For the app itself: follow how far a look-up is, and say `onNews` when games can have changed. */
export function useLookUps(online: OnlineController, onNews: () => void): void {
  const { view, news } = useSyncExternalStore(online.subscribe, online.getSnapshot, online.getSnapshot);
  const looking = view?.progress.state === "looking";
  useEffect(() => {
    if (!looking) return;
    const timer = setInterval(() => void online.poll(), POLL_MS);
    return () => clearInterval(timer);
  }, [online, looking]);
  useEffect(() => {
    if (news > 0) onNews();
  }, [news, onNews]);
}
