import { invoke, isTauri } from "@tauri-apps/api/core";
import { describeDay, describeTime } from "./hours";
import { has, isList, notUnderstood } from "./shape";
import { formatBytes } from "./size";
import { showInSteam } from "./steam";

/** A game the advice names. Mirrors `sul_launcher::fast_drive` (serde), whose names a Rust test pins. */
export interface Candidate {
  game_id: string;
  app_id: number;
  name: string;
  /** Bytes. */
  size: number;
  /** Minutes in the last two weeks. */
  two_weeks: number;
  /** Like "2026-12-28". */
  last_day: string;
}

/** Which games are worth moving to the fast drive. */
export interface Advice {
  /** Like "C:". */
  drive: string;
  free: number;
  /** How much of it stays free. */
  kept_free: number;
  /** Games on a hard disk that all fit there together, the most played first. */
  fits: Candidate[];
  /** Games that are played as well, but are too big for what is left. */
  too_big: Candidate[];
  /** Games on the fast drive that were not played for months. Without these the first of `too_big` fits. */
  makes_room: Candidate[];
}

export interface FastDriveApi {
  /** Null when there is nothing to do. */
  advice(utcOffsetMinutes: number): Promise<Advice | null>;
  /** Asks Steam to show the properties of one of its games. The owner can move it to another drive there. */
  show(appId: number): Promise<void>;
}

/** The real backend, or null in a plain browser where there is none. */
export function tauriFastDriveApi(): FastDriveApi | null {
  if (!isTauri()) return null;
  return {
    advice: async (utcOffsetMinutes) => expectAdvice(await invoke<unknown>("fast_drive", { utcOffsetMinutes })),
    show: (appId) => showInSteam(appId, "properties"),
  };
}

function expectAdvice(answer: unknown): Advice | null {
  if (answer === null) return null;
  const advice = answer as Advice;
  const areGames = (list: unknown) => isList(list, ["app_id", "name", "size", "two_weeks", "last_day"]);
  if (!has(answer, ["drive", "free", "kept_free"]) || !areGames(advice.fits) || !areGames(advice.too_big) || !areGames(advice.makes_room)) throw notUnderstood("advice");
  return advice;
}

/** How large a game is, and how lately it was played. */
export function describeCandidate({ size, two_weeks, last_day }: Candidate): string {
  return `${formatBytes(size)} · ${two_weeks > 0 ? `${describeTime(two_weeks)} in the last two weeks` : `last played ${describeDay(last_day)}`}`;
}
