import { useMemo, useState } from "react";
import { SOURCE_LABEL, type GameSource, type GameView } from "./library";

/** The kind of every game for adults, wherever it was found. They are shown only while its button is pressed. */
export const ADULT = "NSFW";

/** The other kinds say where a game comes from. What kind of game it is says a category (`lib/categories.ts`). */
export const kindOf = (game: GameView): string => (game.adult ? ADULT : SOURCE_LABEL[game.source]);

const ORDER: GameSource[] = ["folder", "steam", "gog", "registry", "drive_scan", "emulated", "manual"];

/** One of the kinds that a page can show alone. */
export interface Kind {
  label: string;
  count: number;
}

export function kindsOf(games: GameView[]): Kind[] {
  const count = (label: string) => games.filter((g) => kindOf(g) === label).length;
  return [...ORDER.map((source) => SOURCE_LABEL[source]), ADULT].map((label) => ({ label, count: count(label) })).filter((kind) => kind.count > 0);
}

/** The games of one kind, or without a kind every game that is not for adults. */
export function gamesOfKind(games: GameView[], kind: string | null): GameView[] {
  return games.filter((g) => (kind === null ? !g.adult : kindOf(g) === kind));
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
}

/** Every page starts without a kind and none is remembered, so games for adults never appear unasked. */
export function useKind(games: GameView[]): KindChoice {
  const [chosen, choose] = useState<string | null>(null);
  return useMemo(() => {
    const kinds = kindsOf(games);
    const kind = kinds.some((k) => k.label === chosen) ? chosen : null;
    const isHidden = (g: GameView) => g.adult && kind !== ADULT;
    return {
      kinds,
      kind,
      shown: gamesOfKind(games, kind),
      named: games.filter((g) => !isHidden(g)),
      hidden: games.filter(isHidden),
      choose,
    };
  }, [games, chosen]);
}
