import { findCategory, type CatalogueController, type CatalogueView } from "../lib/catalogue";
import type { GameView } from "../lib/library";
import { WARM_LIST, isAbout, type WarmController, type WarmState } from "../lib/warm";
import { Drawer } from "./Drawer";
import { WarmUp } from "./WarmUp";

/**
 * For the head of the library: one button that warms up the games the owner ticked once, and the list to tick them in. It never
 * starts by itself. SUL keeps the ticks as a category. `games` are the ones this page may show; those that gain from a warm-up can
 * be ticked.
 */
export function WarmList({
  games,
  warm,
  catalogue,
}: {
  games: GameView[];
  warm: { controller: WarmController; state: WarmState };
  catalogue: { controller: CatalogueController; view: CatalogueView | null };
}) {
  const offered = games.filter((g) => warm.state.games.includes(g.id));
  if (offered.length === 0 || catalogue.view === null) return null;

  const ticked = findCategory(catalogue.view, WARM_LIST)?.game_ids ?? [];
  const list = offered.filter((g) => ticked.includes(g.id));
  // A game that is warmed up from its own card says so there.
  const { now } = warm.state;
  const its = now.state !== "idle" && (now.games.length > 1 || (list.length === 1 && isAbout(now, list[0]!.id))) ? now : null;
  // A failure can tell the folder of a game that this page must not show.
  const own = its?.state === "failed" && !its.games.every((g) => games.some((shown) => shown.id === g.game_id)) ? null : its;
  const reading = own?.state === "reading";
  const nothing = !reading && list.length === 0;
  const start = (
    <button
      type="button"
      className="btn"
      disabled={nothing}
      title={list.map((g) => g.name).join(", ")}
      onClick={() => void (reading ? warm.controller.stop() : warm.controller.start(list.map((g) => g.id)))}
    >
      {reading ? "Stop" : `Warm up ${list.length} ${list.length === 1 ? "game" : "games"}`}
    </button>
  );
  return (
    <>
      <Drawer label="Warm-up list" title="Warm-up list" whileClosed={!nothing && start}>
        <p className="muted">
          Tick the games you plan to play. One button then reads them all into free memory, so they do not have to wait for their drive. It never starts by itself. A game on a solid
          drive is not listed: it is fast enough already.
        </p>
        {/* Above the boxes, so that it is in view however many there are. Always there, so that no box moves under the mouse. */}
        {start}
        <fieldset>
          <legend>Games to warm up</legend>
          {offered.map((g) => (
            <label key={g.id} className="matrix-check">
              <input type="checkbox" checked={ticked.includes(g.id)} onChange={(e) => void catalogue.controller.tag(g.id, [WARM_LIST], e.target.checked)} />
              <span>{g.name}</span>
            </label>
          ))}
        </fieldset>
      </Drawer>
      {own && <WarmUp view={own} names={new Map(games.map((g) => [g.id, g.name]))} />}
    </>
  );
}
