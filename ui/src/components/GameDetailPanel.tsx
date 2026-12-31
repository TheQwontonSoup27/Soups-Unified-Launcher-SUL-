import type { ReactNode } from "react";
import { StatusBadge } from "./StatusBadge";
import type { CatalogueController, CatalogueState } from "../lib/catalogue";
import { describeTime, isFromSteam, type GameHours } from "../lib/hours";
import { BUILD_STATE_LABEL } from "../lib/manager";
import { describeLaunchState } from "../lib/playing";

/**
 * Everything SUL knows about one game (spec 1.1), opened from the game's card. What a player looks for comes first: whether it is
 * running, how long it was played, why it crashed, whether it got a new version since, what kind of game it is, its categories and its
 * achievements. Then the builds with the adapter, the weakest capability label and plain notes about what is missing.
 *
 * `onChooseProgram` asks for the program that starts it; without it, the game is one that Steam starts. `onChangePicture` opens the
 * pictures that the game can have, `onVersions` its version history.
 */
export function GameDetailPanel({
  controller,
  state,
  name,
  hours,
  running = false,
  onChooseProgram,
  crashes,
  newVersion,
  about,
  achievements,
  categories,
  onChangePicture,
  onVersions,
}: {
  controller: CatalogueController;
  state: CatalogueState;
  name: string;
  hours?: GameHours;
  /** It runs now, and is not a game of Steam. */
  running?: boolean;
  onChooseProgram?: () => void;
  crashes?: ReactNode;
  newVersion?: ReactNode;
  about?: ReactNode;
  achievements?: ReactNode;
  categories?: ReactNode;
  onChangePicture?: () => void;
  onVersions?: () => void;
}) {
  const d = state.detail;

  return (
    <section className="game-detail" aria-label={`Details of ${name}`}>
      {state.detailError && (
        <p className="matrix-error" role="alert">
          {state.detailError}
        </p>
      )}

      {d !== null && (
        <>
          <div className="row">
            <p>
              <strong>Now:</strong> {running ? "Running" : describeLaunchState(d.launch)}
            </p>
            {hours && (
              <p>
                <strong>{isFromSteam(hours) ? "Played:" : "Played since SUL counts:"}</strong> {describeTime(hours.minutes)} in all, {describeTime(hours.two_weeks)} in the last two weeks
                {isFromSteam(hours) ? ". Since SUL counts: " : ", "}
                {describeTime(hours.this_month)} this month, {describeTime(hours.this_year)} this year.
              </p>
            )}
            <div className="row">
              {onChooseProgram && (
                <button type="button" className="btn btn-ghost" onClick={onChooseProgram}>
                  Choose another program
                </button>
              )}
              {onChangePicture && (
                <button type="button" className="btn btn-ghost" onClick={onChangePicture}>
                  Change the picture
                </button>
              )}
              {onVersions && (
                <button type="button" className="btn btn-ghost" onClick={onVersions}>
                  Version history
                </button>
              )}
            </div>
          </div>
          {crashes}
          {newVersion}
          {about}
          {categories}
          {achievements}

          <div aria-label="What SUL can do with this game">
            <div aria-label="Builds of this game">
              <h4>Builds</h4>
              {d.builds.length === 0 ? (
                <p className="muted">None yet.</p>
              ) : (
                <ul className="trust-list">
                  {d.builds.map((b) => (
                    <li key={b.build_id} aria-label={`Build ${b.build_id}`}>
                      <span className="trust-title">{b.build_id}</span> <span className="tag">{b.slot}</span> <span className="tag">{b.managed ? "managed copy" : "install stays in place"}</span>{" "}
                      {b.active && <span className="tag">active</span>} <span className="tag">{BUILD_STATE_LABEL[b.state]}</span>
                    </li>
                  ))}
                </ul>
              )}
            </div>
            <p>
              <strong>Adapter:</strong> {d.adapter ? `${d.adapter.id} ${d.adapter.version}` : "none registered"}
            </p>
            <p>
              <StatusBadge status={d.capability} /> <span className="muted">Weakest label of everything that applies to this game ({d.capability_label}).</span>
            </p>
            {d.notes.length > 0 && (
              <ul className="muted" aria-label="Notes">
                {d.notes.map((n, i) => (
                  <li key={i}>{n}</li>
                ))}
              </ul>
            )}
          </div>
        </>
      )}

      <div className="row">
        <button type="button" className="btn btn-ghost" aria-label="Refresh details" onClick={() => void controller.refreshDetail()}>
          Refresh
        </button>
        <button type="button" className="btn btn-ghost" aria-label="Close details" onClick={() => controller.close()}>
          Close
        </button>
        <p className="muted" role="status" aria-live="polite">
          {d === null && state.detailError === null ? "Loading details…" : (state.notice ?? "")}
        </p>
      </div>
    </section>
  );
}
