import { useMemo, useState } from "react";
import { SOURCE_LABEL, type GameView } from "./library";

/** One of the kinds of games a page can show alone: the kind of a folder the owner added, or where the games were found. */
export interface Kind {
  key: string;
  label: string;
  /** Games for adults. They are shown only while their kind is chosen. */
  adult: boolean;
  count: number;
}

export const kindOf = (game: GameView): string => game.kind ?? SOURCE_LABEL[game.source];

export const kindKey = (label: string, adult: boolean): string => `${adult ? "18+" : ""}|${label.trim().toLowerCase()}`;

const keyOf = (game: GameView): string => kindKey(kindOf(game), game.adult);

/** Places first, then the kinds the owner made up, and those for adults last. */
export function kindsOf(games: GameView[]): Kind[] {
  const found = new Map<string, Kind & { own: boolean }>();
  for (const game of games) {
    const key = keyOf(game);
    const kind = found.get(key);
    if (kind) kind.count += 1;
    else found.set(key, { key, label: kindOf(game).trim(), adult: game.adult, count: 1, own: game.kind !== null });
  }
  return [...found.values()]
    .sort((a, b) => Number(a.adult) - Number(b.adult) || Number(a.own) - Number(b.own) || a.label.localeCompare(b.label))
    .map(({ own: _, ...kind }) => kind);
}

/** The games of one kind, or without a kind every game that is not for adults. */
export function gamesOfKind(games: GameView[], kind: Kind | null): GameView[] {
  return games.filter((g) => (kind === null ? !g.adult : keyOf(g) === kind.key));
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
  kind: Kind | null;
  /** The games of the chosen kind. */
  shown: GameView[];
  /** The games for adults that nothing on the page may name now, because their kind is not chosen. */
  hidden: GameView[];
  /** All others. */
  named: GameView[];
  choose(key: string | null): void;
}

/** Every page starts without a kind and none is remembered, so games for adults never appear unasked. */
export function useKind(games: GameView[]): KindChoice {
  const [key, choose] = useState<string | null>(null);
  return useMemo(() => {
    const kinds = kindsOf(games);
    const kind = kinds.find((k) => k.key === key) ?? null;
    const isHidden = (g: GameView) => g.adult && keyOf(g) !== kind?.key;
    return {
      kinds,
      kind,
      shown: gamesOfKind(games, kind),
      named: games.filter((g) => !isHidden(g)),
      hidden: games.filter(isHidden),
      choose,
    };
  }, [games, key]);
}
