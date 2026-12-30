import { useMemo, useState } from "react";
import { categoryKey, listed, sameCategory, type CatalogueView } from "./catalogue";
import { gamesOfKind, isAdult } from "./kinds";
import type { GameView } from "./library";

/** The category that keeps the owner's favorites. It has a star on every game and a button of its own, and is not named among the others. */
export const FAVORITES = "Favorites";

export const isFavorites = (name: string): boolean => sameCategory(name, FAVORITES);

/** What has a place of its own on the page is not named among the categories: the favorites, and the mark NSFW. */
export const isCategory = (name: string): boolean => !isFavorites(name) && !isAdult(name);

/** What every game is offered, spelled as Steam's players do, so that theirs and the owner's are one category. */
export const COMMON = [
  ...["Action", "Adventure", "Casual", "Co-op", "Fighting", "Horror", "Multiplayer", "Open World", "Platformer", "Puzzle"],
  ...["Racing", "RPG", "Sandbox", "Shooter", "Simulation", "Singleplayer", "Sports", "Story Rich", "Strategy", "Survival", "Visual Novel"],
];

export const has = (names: string[], name: string): boolean => names.some((other) => sameCategory(other, name));

/** Each only once, as it is spelled first. */
const distinct = (names: string[]): string[] => {
  const seen = new Set<string>();
  return names.filter((name) => !seen.has(categoryKey(name)) && seen.add(categoryKey(name)));
};

type CategoriesOf = (game: GameView) => string[];

/** Who says what kind of game a game is. */
export interface WhoSays {
  /** What the owner gave this game. */
  given: CategoriesOf;
  /** What it is in by itself: the owner said it of its folder, or Steam does. */
  itself: CategoriesOf;
  /** What the owner said of this game or its folder. */
  own: CategoriesOf;
  /** All of these. */
  all: CategoriesOf;
}

/** `steam` has Steam's words by the game's id. */
export function whoSays(view: CatalogueView | null, steam: Record<string, string[]>): WhoSays {
  const entries = new Map(view?.entries.map((e) => [e.game_id, e.categories]));
  const given: CategoriesOf = (game) => entries.get(game.id) ?? [];
  const folder: CategoriesOf = (game) => (game.kind === null ? [] : [game.kind]);
  const itself: CategoriesOf = (game) => distinct([...folder(game), ...(steam[game.id] ?? [])]);
  return { given, itself, own: (game) => distinct([...given(game), ...folder(game)]), all: (game) => distinct([...given(game), ...itself(game)]) };
}

export interface Category {
  name: string;
  /** The ids of the games that are in it. */
  games: string[];
}

/** The categories of these games, by name. */
export function categoriesAmong(games: GameView[], of: CategoriesOf): Category[] {
  const found = new Map<string, Category>();
  for (const game of games) {
    for (const name of distinct(of(game))) {
      const category = found.get(categoryKey(name)) ?? { name, games: [] };
      category.games.push(game.id);
      found.set(categoryKey(name), category);
    }
  }
  return [...found.values()].sort((a, b) => a.name.localeCompare(b.name));
}

/** What was typed, with commas between several. One that is in use already keeps its spelling. */
export function categoriesIn(text: string, known: string[]): string[] {
  const typed = text.split(",").map((name) => name.trim());
  return distinct(typed.filter(Boolean).map((name) => known.find((other) => sameCategory(other, name)) ?? name));
}

/** What a game can be put in with one press, by name. Those that only games for adults are in stand apart. */
export function offered(games: GameView[], own: CategoriesOf): { usual: string[]; adult: string[] } {
  const names = (adult: boolean) => categoriesAmong(games.filter((g) => g.adult === adult), own).map((c) => c.name);
  const usual = distinct([...names(false), ...COMMON]).filter(isCategory);
  return { usual: usual.sort((a, b) => a.localeCompare(b)), adult: names(true).filter((name) => isCategory(name) && !has(usual, name)) };
}

// ---------------------------------------------------------------------------
// Narrowing the games down
// ---------------------------------------------------------------------------

/** What the owner did to the buttons. */
export interface Choice {
  /** The categories that were pressed. */
  pressed: string[];
  /** The games that were changed since then stay, with what was chosen for this kind of games: nothing vanishes under the owner's hands. */
  held: { kind: string | null; ids: string[]; chosen: string[] } | null;
}

export interface CategoryButton {
  name: string;
  pressed: boolean;
  /** How many games there are when it is pressed, too. */
  left: number;
}

/**
 * The games that are in every chosen category, and what its buttons say. `games` are those of the chosen `kind`, with those that only
 * stay until the next button. The numbers leave these out: they say what the next button will show.
 */
export function narrow(games: GameView[], who: WhoSays, { pressed, held }: Choice, kind: string | null) {
  const ofKind = gamesOfKind(games, kind);
  const among = categoriesAmong(games, who.all);
  const find = (name: string) => among.find((c) => sameCategory(c.name, name));
  const stays = held?.kind === kind ? held : null;
  // What none of these games is in can be one of a game for adults. It is not named, and narrows nothing down.
  const names = stays ? stays.chosen : pressed.filter((name) => isFavorites(name) || find(name));
  const chosen = names.map((name) => find(name)?.name ?? name);
  const each = chosen.map((name) => new Set(find(name)?.games));
  const matches = new Set(ofKind.map((g) => g.id).filter((id) => each.every((ids) => ids.has(id))));
  const left = (category: Category | undefined) => category?.games.filter((id) => matches.has(id)).length ?? 0;

  const lost = chosen.filter((name) => !find(name)).map((name): Category => ({ name, games: [] }));
  const own = new Set([...categoriesAmong(games, who.own), ...lost].map((c) => categoryKey(c.name)));
  const isOwn = (c: Category) => Number(own.has(categoryKey(c.name)));
  return {
    row: [...among, ...lost]
      .filter((c) => isCategory(c.name))
      .sort((a, b) => isOwn(b) - isOwn(a) || b.games.length - a.games.length)
      .map((c): CategoryButton => ({ name: c.name, pressed: chosen.includes(c.name), left: left(c) })),
    favorites: { pressed: chosen.some(isFavorites), left: left(find(FAVORITES)) },
    total: ofKind.length,
    chosen,
    shown: games.filter((g) => matches.has(g.id) || stays?.ids.includes(g.id)),
  };
}

export interface CategoryChoice extends ReturnType<typeof narrow> {
  /** Press the button of a category, or with null the one for all games. */
  press(name: string | null): void;
  /** Choose this one and no other. */
  only(name: string): void;
  /** Keep this game in the list until the next press, whatever becomes of its categories. */
  hold(gameId: string): void;
}

/** Every page starts with nothing pressed. */
export function useCategories(games: GameView[], who: WhoSays, kind: string | null): CategoryChoice {
  const [choice, choose] = useState<Choice>({ pressed: [], held: null });
  return useMemo(() => {
    const now = narrow(games, who, choice, kind);
    const { chosen } = now;
    const others = (name: string) => chosen.filter((other) => !sameCategory(other, name));
    return {
      ...now,
      press: (name) => choose({ held: null, pressed: name === null ? [] : has(chosen, name) ? others(name) : [...chosen, name] }),
      only: (name) => choose({ held: null, pressed: [name] }),
      hold: (id) => choose(({ pressed, held }) => ({ pressed, held: { kind, chosen, ids: [...(held?.kind === kind ? held.ids : []), id] } })),
    };
  }, [games, who, choice, kind]);
}

/** The sentence above the games while something narrows them down, or null when nothing does. */
export function filterSummary(query: string, chosen: string[], shown: number, total: number): string | null {
  const q = query.trim();
  if (q === "" && chosen.length === 0) return null;
  if (q === "" && shown === 0 && chosen.every(isFavorites)) return "None of these games is a favorite yet. The star on a game makes it one.";
  const where = chosen.length === 0 ? "" : ` in ${listed(chosen.map((name) => (isFavorites(name) ? "your favorites" : `“${name}”`)))}`;
  if (shown === 0) return q === "" ? `No games are${where}.` : `No games match “${q}”${where}.`;
  return `Showing ${shown} of ${total} games${q === "" ? "" : ` matching “${q}”`}${where}.`;
}
