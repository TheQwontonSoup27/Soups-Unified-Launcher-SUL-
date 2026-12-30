import { invoke, isTauri } from "@tauri-apps/api/core";
import { useEffect, useState } from "react";
import { describeNews, describeTime, describeWhen, type GameHours } from "./hours";
import type { GameView } from "./library";
import { isList, notUnderstood } from "./shape";
import { showInSteam } from "./steam";

/** The likeliest reason. Mirrors `sul_launcher::crashes::Why` (serde), whose names a Rust test pins. */
export type Why = "stuck" | "memory" | "drive" | "graphics" | "mods" | "game" | "unclear" | { overlay: string } | { other: string | null };

/** Where a program failed, in Windows' own words. */
export interface Fault {
  file: string;
  version: string;
  /** Like "c0000005". */
  code: string;
  /** How far into the file. */
  place: string;
}

export interface Crash {
  /** In seconds since 1970. */
  at: number;
  /** For how many seconds the program had run. */
  ran: number | null;
  program: string;
  version: string;
  why: Why;
  /** Null when it only did not answer any more. */
  fault: Fault | null;
}

/** The crashes of one game that Windows still knows of. */
export interface GameCrashes {
  game_id: string;
  /** The newest first. */
  crashes: Crash[];
  /** How many happened at the same place as the newest one, which counts too. */
  same_place: number;
  /** At another place each time, as if the PC's memory were damaged. */
  scattered: boolean;
}

export interface CrashesApi {
  view(): Promise<GameCrashes[]>;
  /** Asks Steam to show the properties of one of its games. The owner can have its files checked there. */
  show(appId: number): Promise<void>;
}

/** The real backend, or null in a plain browser where there is none. */
export function tauriCrashesApi(): CrashesApi | null {
  if (!isTauri()) return null;
  return {
    view: async () => expectCrashes(await invoke<unknown>("crashes_view")),
    show: (appId) => showInSteam(appId, "properties"),
  };
}

function expectCrashes(answer: unknown): GameCrashes[] {
  const games = answer as GameCrashes[];
  const areCrashes = (list: unknown) => isList(list, ["at", "ran", "program", "version", "why", "fault"]) && (list as Crash[]).length > 0;
  if (!isList(answer, ["game_id", "crashes", "same_place", "scattered"]) || !games.every((game) => areCrashes(game.crashes))) throw notUnderstood("crashes");
  return games;
}

/**
 * The games that crashed, by their ids. Windows is asked when the games are known, and again whenever the owner comes back to SUL:
 * perhaps from a game that crashed.
 */
export function useCrashes(api: CrashesApi | null, games: GameView[]): Map<string, GameCrashes> {
  const [found, setFound] = useState<Map<string, GameCrashes>>(new Map());
  useEffect(() => {
    if (api === null || games.length === 0) return;
    let [wanted, asking] = [true, false];
    const ask = async () => {
      if (asking) return;
      asking = true;
      try {
        const answer = await api.view();
        if (wanted) setFound(new Map(answer.map((game) => [game.game_id, game])));
      } catch {
        // Then the page keeps what it knew. SUL's log has the reason.
      }
      asking = false;
    };
    void ask();
    window.addEventListener("focus", ask);
    return () => {
      wanted = false;
      window.removeEventListener("focus", ask);
    };
  }, [api, games]);
  return found;
}

/** The day of this time, like "2026-12-28", as this clock counts. */
const dayOf = (at: number) => new Date(at * 1000).toLocaleDateString("sv");

const when = ({ at }: Crash) => `${describeWhen(dayOf(at))} at ${new Date(at * 1000).toLocaleTimeString([], { hour: "2-digit", minute: "2-digit" })}`;

/** For the card of a game: its last crash, unless the game was played on a later day. After a month it is no news any more. */
export function describeLastCrash({ crashes: [last] }: GameCrashes, hours?: GameHours, now = new Date()): string | null {
  const day = dayOf(last!.at);
  return hours && day < hours.last_day ? null : describeNews("Crashed", day, now);
}

export function describeCrash(crash: Crash): string {
  const { program, ran } = crash;
  const after = ran === null ? "" : `, ${ran < 60 ? `${ran} s` : describeTime(Math.floor(ran / 60))} after it started`;
  const said = `${program} crashed ${when(crash)}${after}`;
  // In some regions a time already ends with a full stop: "12:05 p.m."
  return said.endsWith(".") ? said : `${said}.`;
}

/** Whether this happened before, and what that says. What can be tried comes after it. */
export function describeCount({ crashes: { length: all }, same_place, scattered }: GameCrashes): string {
  if (all === 1) return "Windows knows of no other crash of this game. If it does not happen again, there is nothing to do. If it does, try one thing at a time:";
  const together = same_place > 1 ? `, ${same_place === all ? "all" : `${same_place} of them`} at the same place` : "";
  const where = scattered
    ? ", at another place each time. Then the PC itself can be the reason"
    : together && same_place * 2 >= all
      ? `${together}. That speaks for a mistake in a program or a damaged file, not for a fault in your PC`
      : together;
  return `Windows knows of ${all} crashes of this game${where}. Try one thing at a time:`;
}

/** In the words that Windows' own Event Viewer uses. Those are the ones that others have written about on the web. */
export function quoteWindows({ program, version, fault }: Crash): string {
  const what = fault ? `faulting module ${fault.file} ${fault.version}, exception code 0x${fault.code}, fault offset 0x${fault.place}` : "application hang";
  return `${program} ${version}, ${what}`;
}

export const listCrash = (crash: Crash): string => `${when(crash)}: ${quoteWindows(crash)}`;

const MODS = "Do you use mods? Take them out for a test.";
const DRIVER = "Install the newest driver for your graphics card. If this began with a new driver, go back to the one before.";

/** What to try first when the PC itself can be the reason. */
export const OF_THE_PC = [
  "Does the memory or the processor run faster than it came (XMP, EXPO, overclocking)? Set that back for a test.",
  "Let Windows test the memory: type “Windows Memory Diagnostic” into the Start menu. The PC restarts for that.",
];

/** Where it happened, in plain words, and what can help. `files` says how the files of this game can be checked. */
export function explain({ why, fault }: Crash, files: string): [where: string, steps: string[]] {
  if (typeof why === "object") {
    if ("overlay" in why) {
      const { overlay } = why;
      const off = `Switch that off in the settings of ${overlay}. If the game can do without ${overlay}, you can also close it before you play.`;
      return [`It happened in a file of ${overlay}, which draws over games or records them.`, [off, `If that helps, look for an update of ${overlay}.`]];
    }
    const file = why.other === null ? (fault?.file ?? "a file") : `a file of “${why.other}”`;
    return [`It happened in ${file}, which is not part of the game.`, ["Close that program before you play.", "If that helps, look for an update of it."]];
  }
  switch (why) {
    case "stuck":
      return ["It did not answer any more, so it was closed.", ["Was it loading? Then give it more time: Windows offers to close a game after a few seconds without an answer.", files, DRIVER]];
    case "memory":
      return [
        "Your PC had no memory left for it.",
        ["Close other programs before you play, above all the browser.", "Choose smaller textures in the game’s settings.", "Keep some space free on drive C:. Windows puts there what does not fit into memory."],
      ];
    case "drive":
      return [
        "A part of the game could not be read from its drive.",
        [files, "Is it on an external drive? Try another cable or another USB port.", "Copy what matters to you from that drive to another one: it may be failing."],
      ];
    case "graphics":
      return [
        "It happened in the graphics driver, or between the game and the driver.",
        [DRIVER, "Does the graphics card run faster than it came, or with less power? Set that back for a test.", "Turn the game’s graphics settings down, ray tracing first."],
      ];
    case "mods":
      return [
        "It happened in a mod, or in what loads the mods.",
        ["Take out the mod that you added or updated last. If that does not help, take out all of them.", "Did the game get a new version? Then its mods may need one too."],
      ];
    case "game":
      return ["It happened in the game itself.", [MODS, files, "Others may know this crash: press “Copy crash details” and paste that into a web search."]];
    case "unclear":
      return ["Windows could not say in whose part it happened.", [MODS, files, "Switch off what draws over games, such as the overlays of Discord, Steam or NVIDIA.", DRIVER]];
  }
}
