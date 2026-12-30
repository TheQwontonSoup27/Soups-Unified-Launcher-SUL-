import { useMemo, useState } from "react";
import { CategoryButtons } from "./CategoryButtons";
import { CategoryField } from "./CategoryField";
import { Drawer } from "./Drawer";
import { categoriesAmong, categoriesIn, has, isCategory, offered, type CategoryChoice, type WhoSays } from "../lib/categories";
import { ADULT, ADULT_MEANS } from "../lib/kinds";
import type { GameView } from "../lib/library";

/** So many stand in the row: one line of a big window. Steam alone names up to twenty for a game. */
const FIRST = 8;

/**
 * One button per category, with how many of the games shown are in it, and one for every game. Several can be pressed: a game must be in
 * all of them, and match what is typed in the sidebar's search box. The last button opens a list to put many games in a category.
 */
export function CategoryChips({ choice, ...list }: { choice: CategoryChoice } & ManyGames) {
  const [all, setAll] = useState(false);
  const { row, chosen, total, press } = choice;
  const buttons = all ? [...row].sort((a, b) => a.name.localeCompare(b.name)) : row.filter((c, i) => i < FIRST || c.pressed);
  return (
    <section className="card" aria-label="Filter by category">
      <h3>Categories</h3>
      <div className="row">
        {row.length > 0 && (
          <button type="button" className="btn btn-ghost" aria-pressed={chosen.length === 0} onClick={() => press(null)}>
            All games ({total})
          </button>
        )}
        {buttons.map((c) => (
          <button key={c.name} type="button" className="btn btn-ghost" aria-pressed={c.pressed} disabled={c.left === 0 && !c.pressed} onClick={() => press(c.name)}>
            {c.name} ({c.left})
          </button>
        ))}
        {row.length > FIRST && (
          <button type="button" className="btn btn-ghost" aria-expanded={all} onClick={() => setAll(!all)}>
            {all ? "Fewer categories" : `All ${row.length} categories`}
          </button>
        )}
        <Drawer label="Edit categories" title="Put games in a category">
          <CategoryOfMany {...list} />
        </Drawer>
      </div>
    </section>
  );
}

interface ManyGames {
  /** The games that get a box. */
  games: GameView[];
  /** The games that this page may name now. */
  named: GameView[];
  who: WhoSays;
  onChange: (gameId: string, category: string, on: boolean) => void;
}

/** One category, picked or typed, or the mark NSFW, and a box for each game. */
function CategoryOfMany({ games, named, who, onChange }: ManyGames) {
  const [category, setCategory] = useState<string | null>(null);
  const { usual, adult } = useMemo(() => offered(named, who.own), [named, who]);
  const known = useMemo(() => categoriesAmong(named, who.all).map((c) => c.name).filter(isCategory), [named, who]);
  const enter = (text: string) => {
    const [name] = categoriesIn(text, [ADULT, ...usual, ...adult, ...known]);
    if (name !== undefined) setCategory(name);
    return name !== undefined;
  };
  const picked = category === null ? [] : [category];
  const isMark = category === ADULT;
  return (
    <>
      <p className="muted">
        Press {ADULT} or a category, or type a new one, then tick its games. Where a box cannot be changed, SUL knows by itself that the game is in the category.
      </p>
      <CategoryButtons names={[ADULT]} chosen={picked} onPress={setCategory} />
      <CategoryButtons names={adult} chosen={picked} onPress={setCategory} />
      <CategoryButtons names={usual} chosen={picked} onPress={setCategory} />
      <CategoryField label="Another one" button="Choose its games" known={known} onEnter={enter} />
      {category !== null && (
        <fieldset>
          <legend>{isMark ? ADULT_MEANS : `Games in “${category}”`}</legend>
          {games.map((g) => {
            const fixed = !isMark && has(who.itself(g), category);
            const ticked = isMark ? g.adult : fixed || has(who.given(g), category);
            return (
              <label key={g.id} className="matrix-check">
                <input type="checkbox" checked={ticked} disabled={fixed} onChange={(e) => onChange(g.id, category, e.target.checked)} />
                <span>{g.name}</span>
              </label>
            );
          })}
        </fieldset>
      )}
    </>
  );
}
