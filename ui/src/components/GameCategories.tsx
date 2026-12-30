import { useMemo, useState } from "react";
import { CategoryButtons } from "./CategoryButtons";
import { CategoryField } from "./CategoryField";
import { categoriesAmong, categoriesIn, isCategory, offered, type WhoSays } from "../lib/categories";
import { ADULT, ADULT_MEANS } from "../lib/kinds";
import type { GameView } from "../lib/library";

/**
 * What kind of game a game is, in its details: a box for the mark NSFW, a button for each category there is, and a field for new ones.
 * `given` is what the owner put it in. `games` are those this page may name now. Those for adults are among them only while the page
 * shows no others.
 */
export function GameCategories({
  game,
  given,
  games,
  who,
  onAdd,
  onPress,
}: {
  game: GameView;
  given: string[];
  games: GameView[];
  who: WhoSays;
  onAdd: (names: string[]) => Promise<boolean>;
  onPress: (name: string, on: boolean) => void;
}) {
  // One that no game is in any more could not be pressed again.
  const [taken, setTaken] = useState<string[]>([]);
  const { usual, adult } = useMemo(() => offered(games, (g) => (g.id === game.id ? [...taken, ...who.own(g)] : who.own(g))), [games, who, taken, game.id]);
  const itself = who.itself(game);
  const known = useMemo(() => categoriesAmong(games, who.all).map((c) => c.name).filter(isCategory), [games, who]);
  const buttons = (names: string[]) => (
    <CategoryButtons
      names={names}
      chosen={given}
      fixed={itself}
      onPress={(name, on) => {
        if (!on) setTaken([...taken, name]);
        onPress(name, on);
      }}
    />
  );

  return (
    <div className="game-categories" aria-label="Categories of this game">
      <h4>Categories</h4>
      <p className="muted">
        What kind of game is it? Press what fits.{itself.length > 0 && " What Steam or its folder says is pressed already."} SUL keeps your choice on this computer and changes nothing in the game.
      </p>
      <label className="matrix-check">
        <input type="checkbox" checked={game.adult} onChange={(e) => onPress(ADULT, e.target.checked)} />
        <span>
          {ADULT_MEANS} {game.adult && !game.adult_by_owner && <span className="muted">Steam or its folder says so.</span>}
        </span>
      </label>
      {buttons(adult)}
      {buttons(usual)}
      <CategoryField label="Others (commas between several)" button="Add" known={known} onEnter={(text) => onAdd(categoriesIn(text, [...usual, ...adult, ...known]))} />
    </div>
  );
}
