import { useState } from "react";
import { findCategory, type CatalogueController, type CatalogueView } from "../lib/catalogue";
import type { GameView } from "../lib/library";
import { WARM_LIST, isAbout, type WarmController, type WarmState } from "../lib/warm";
import { WarmUp } from "./WarmUp";

/**
 * The games that the owner ticked once, to be warmed up together with one button. It never starts by itself. SUL keeps the ticks
 * as a category. `games` are the ones this page may show; those that gain from a warm-up can be ticked.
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
  const [choosing, setChoosing] = useState(false);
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
  return (
    <section className="card warm-list" aria-label="Warm-up list">
      <div className="library-toolbar">
        <div>
          <h3>Warm-up list</h3>
          <p className="muted">
            {list.length > 0 && !choosing
              ? list.map((g) => g.name).join(", ")
              : "Tick the games you plan to play. One button then reads them all into free memory, so they do not have to wait for their drive. It never starts by itself."}
          </p>
        </div>
        <div className="row">
          {/* Not while games are being ticked: a button that comes and goes would move the boxes under the mouse. */}
          {(reading || (list.length > 0 && !choosing)) && (
            <button type="button" className="btn" onClick={() => void (reading ? warm.controller.stop() : warm.controller.start(list.map((g) => g.id)))}>
              {reading ? "Stop" : `Warm up ${list.length} ${list.length === 1 ? "game" : "games"}`}
            </button>
          )}
          <button type="button" className="btn btn-ghost" aria-expanded={choosing} onClick={() => setChoosing(!choosing)}>
            {choosing ? "Done" : list.length > 0 ? "Change" : "Choose games"}
          </button>
        </div>
      </div>
      {choosing && (
        <fieldset>
          <legend className="muted">A game on a solid drive is not listed: it is fast enough already.</legend>
          {offered.map((g) => (
            <label key={g.id} className="matrix-check">
              <input type="checkbox" checked={ticked.includes(g.id)} onChange={(e) => void catalogue.controller.tag(g.id, WARM_LIST, e.target.checked)} />
              <span>{g.name}</span>
            </label>
          ))}
        </fieldset>
      )}
      {own && <WarmUp view={own} names={new Map(games.map((g) => [g.id, g.name]))} />}
    </section>
  );
}
