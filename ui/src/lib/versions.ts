import { invoke, isTauri } from "@tauri-apps/api/core";
import { dayOf } from "./achievements";
import { describeWhen, type GameHours } from "./hours";
import type { GameView } from "./library";
import { has, isList, notUnderstood } from "./shape";
import { showInSteam } from "./steam";

// Wire types. They mirror `sul_launcher::versions::Version`, `sul_net::GameNews` and `sul_net::Post`, and `src-tauri/src/ipc_tests.rs`
// pins them from the Rust side. Times are seconds since 1970.

/** A version of a game that was on this PC. */
export interface Version {
  /** As its installer, its launcher or its folder calls it. For a game from Steam it is a number that means nothing to people. */
  name: string;
  /** When Steam says that it came. For every other game when SUL saw it first. */
  since: number;
}

export interface Line {
  kind: "heading" | "text" | "point";
  /** For a point: in how many other points it lies. */
  depth: number;
  /** It tells something that not everybody wants to know before they play. */
  spoiler: boolean;
  text: string;
}

/** What the makers of a game wrote about it on Steam. */
export interface Post {
  at: number;
  title: string;
  /** It is about an update, as far as SUL can see. */
  update: boolean;
  /** None when it has only pictures or a film. */
  lines: Line[];
}

export type GameNews =
  | {
      state: "here";
      /** The number of the game in Steam's shop. */
      app: number;
      /** What IGDB calls the game that SUL found there with its help. Null for a game from Steam. */
      found: string | null;
      /** The newest first. */
      posts: Post[];
      /** With this, older ones can be asked for. */
      older: number | null;
    }
  | { state: "nowhere"; why: "no_key" | "left_out" | "not_yet" | "not_found" | "not_on_steam" };

export interface VersionsApi {
  /** The versions that were on this PC, the oldest first. SUL wrote them down itself. */
  seen(gameId: string): Promise<Version[]>;
  /** Asks Steam for the newest posts about the game, or with `until` for older ones. */
  news(gameId: string, until: number | null): Promise<GameNews>;
  showInSteam(appId: number): Promise<void>;
}

/** The real backend, or null in a plain browser where there is none. */
export function tauriVersionsApi(): VersionsApi | null {
  if (!isTauri()) return null;
  return {
    seen: async (gameId) => {
      const seen = await invoke<unknown>("game_versions", { gameId });
      if (isList(seen, ["name", "since"])) return seen as Version[];
      throw notUnderstood("versions");
    },
    news: async (gameId, until) => expectNews(await invoke<unknown>("online_news", { gameId, until })),
    showInSteam: (appId) => showInSteam(appId, "news"),
  };
}

function expectNews(answer: unknown): GameNews {
  const news = answer as GameNews;
  const isPost = (post: Post) => isList(post.lines, ["kind", "depth", "spoiler", "text"]);
  const whole =
    has(answer, ["state"]) &&
    (news.state === "nowhere" ? has(news, ["why"]) : has(news, ["app", "found", "older"]) && isList(news.posts, ["at", "title", "update", "lines"]) && news.posts.every(isPost));
  if (whole) return news;
  throw notUnderstood("update notes");
}

// ---------------------------------------------------------------------------
// What happened when
// ---------------------------------------------------------------------------

/** A post, or a version that came to this PC; `first` is the first one that SUL knows. */
export type Entry = { at: number } & ({ post: Post } | { version: Version; first: boolean });

/** Everything that happened to a game, the newest first. With `older` posts to come, the versions from before them wait, too. */
export function timeline(posts: Post[], versions: Version[], older: number | null): Entry[] {
  const seen = versions.map((version, n): Entry => ({ at: version.since, version, first: n === 0 }));
  return [...posts.map((post): Entry => ({ at: post.at, post })), ...seen.filter(({ at }) => older === null || at > older)].sort((a, b) => b.at - a.at);
}

export const cameSince = (post: Post, day: string): boolean => post.update && dayOf(post.at) > day;

/**
 * When the game was played last, and about how many updates its makers wrote after that day. There can be `older` ones. Of makers who
 * never write about updates nothing is said: the game can have got some.
 */
export function describePlayed(updates: Post[], { last_day: day }: GameHours, older: number | null): string {
  const played = `You last played ${describeWhen(day)}.`;
  if (updates.length === 0) return played;
  const since = updates.filter((post) => cameSince(post, day)).length;
  const least = older !== null && since === updates.length ? "at least " : "";
  return `${played} Since then its makers wrote about ${least}${since || "no"} ${since > 1 ? "updates" : "update"}.`;
}

/** Without the sign for "version" that some put before the number. */
const called = ({ name }: Version): string => `Version ${name.replace(/^v(?=\d)/i, "")}`;

export function describeVersion({ steam_app_id: app }: GameView, version: Version, first: boolean): string {
  if (app !== null) return `${first ? "Installed or updated" : "Updated"} on this PC`;
  return `${called(version)} on this PC${first ? ", as SUL saw it first" : ""}`;
}

/** Which version of a game is on this PC now. Null when that is no question: Steam keeps its games up to date. */
export function describeHere({ steam_app_id: app, present }: GameView, versions: Version[]): string | null {
  if (app !== null || !present) return null;
  const now = versions.at(-1);
  return now ? `${called(now)} is on this PC.` : "Neither the files of this game nor its folder say which version is on this PC.";
}

/** The list in pieces, each with neighbours for which `key` says the same. */
export function runs<T>(list: T[], key: (one: T) => unknown): T[][] {
  const all: T[][] = [];
  for (const one of list) {
    const run = all.at(-1);
    if (run && key(run[0]!) === key(one)) run.push(one);
    else all.push([one]);
  }
  return all;
}
