import { useMemo, useState } from "react";
import { sameCategory } from "./catalogue";
import { comesFrom, SOURCE_LABEL, type GameSource, type GameView } from "./library";

/** The kind of every game for adults, wherever it was found. They are shown only while its button is pressed. */
export const ADULT = "NSFW";

/** What stands beside the box that marks a game or a folder. */
export const ADULT_MEANS = `${ADULT} (for adults): shown only while the button ${ADULT} is pressed`;

/** Whether this was typed as a category but is the mark. */
export const isAdult = (name: string): boolean => sameCategory(name, ADULT);

/** The other kinds say where a game comes from. What kind of game it is says a category (`lib/categories.ts`). */
export const kindOf = (game: GameView): string => (game.adult ? ADULT : comesFrom(game));

const labels = (...sources: GameSource[]) => sources.map((source) => SOURCE_LABEL[source]);

/** One of the kinds that a page can show alone. */
export interface Kind {
  label: string;
  count: number;
}

/** The kinds that these games have, launchers before other places. The one to `keep` is there without any, too. */
export function kindsOf(games: GameView[], keep: string | null = null): Kind[] {
  const count = (label: string) => games.filter((g) => kindOf(g) === label).length;
  const launchers = games.flatMap((g) => g.launcher ?? []).sort((a, b) => a.localeCompare(b));
  const all = new Set([...labels("folder", "steam", "gog"), ...launchers, ...labels("registry", "drive_scan", "emulated", "manual"), ADULT]);
  return [...all].map((label) => ({ label, count: count(label) })).filter((kind) => kind.count > 0 || kind.label === keep);
}

/** The games of one kind, or without a kind every game that is not for adults. Those that are `held` are among them in any case. */
export function gamesOfKind(games: GameView[], kind: string | null, held: string[] = []): GameView[] {
  return games.filter((g) => held.includes(g.id) || (kind === null ? !g.adult : kindOf(g) === kind));
}

export const NOTHING_HIDDEN: GameView[] = [];

/** What the panels that keep something about games have in common. */
interface PanelState {
  view: object | null;
  notice: string | null;
  error: string | null;
}

/** A panel's state without what is about a hidden game: its builds, mods, recipes and starts, and a message that names it. */
export function withoutGames<S extends PanelState>(state: S, hidden: GameView[]): S {
  if (hidden.length === 0) return state;
  // The ids of a game's builds begin with the id of the game. What follows it tells "game-1" from "game-12".
  const ids = new RegExp(`(${hidden.map((g) => g.id).join("|")})(?![a-z0-9])`, "i");
  const isAboutOne = (part: unknown) => ids.test(JSON.stringify(part));
  const names = (message: string | null, word: "name" | "install_dir") => message !== null && (isAboutOne(message) || hidden.some((g) => message.includes(g[word])));
  const kept = Object.entries(state.view ?? {}).map(([name, part]) => [name, Array.isArray(part) ? part.filter((entry) => !isAboutOne(entry)) : part]);
  return {
    ...state,
    view: state.view && Object.fromEntries(kept),
    notice: names(state.notice, "name") ? null : state.notice,
    error: names(state.error, "install_dir") ? null : state.error,
  };
}

export interface KindChoice {
  kinds: Kind[];
  /** Null shows every game that is not for adults. */
  kind: string | null;
  /** The games of the chosen kind. */
  shown: GameView[];
  /** The games for adults that nothing on the page may name now, because their kind is not chosen. */
  hidden: GameView[];
  /** All others. */
  named: GameView[];
  choose(kind: string | null): void;
  /** Keep this game on the page until the next choice, whether it is marked for adults or no longer: nothing vanishes under the owner's hands. */
  hold(gameId: string): void;
}

/** Every page starts without a kind and none is remembered, so games for adults never appear unasked. */
export function useKind(games: GameView[]): KindChoice {
  const [{ chosen, held }, set] = useState<{ chosen: string | null; held: string[] }>({ chosen: null, held: [] });
  return useMemo(() => {
    const kinds = kindsOf(games, held.length > 0 ? chosen : null);
    const kind = kinds.some((k) => k.label === chosen) ? chosen : null;
    const isHidden = (g: GameView) => g.adult && kind !== ADULT && !held.includes(g.id);
    return {
      kinds,
      kind,
      shown: gamesOfKind(games, kind, held),
      named: games.filter((g) => !isHidden(g)),
      hidden: games.filter(isHidden),
      choose: (next) => set({ chosen: next, held: [] }),
      // The kind that is shown, because the chosen one can have gone with a scan.
      hold: (id) => set({ chosen: kind, held: [...held, id] }),
    };
  }, [games, chosen, held]);
}
