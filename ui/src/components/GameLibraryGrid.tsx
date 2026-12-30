import { useEffect, useRef, type ReactNode } from "react";
import { CompatibilityMatrixOverlay } from "./CompatibilityMatrixOverlay";
import { Cover } from "./Cover";
import { StatusBadge } from "./StatusBadge";
import { WarmUp } from "./WarmUp";
import { describeTally, type Tallies, type Tally } from "../lib/achievements";
import type { Covers } from "../lib/covers";
import { describeLastCrash, type GameCrashes } from "../lib/crashes";
import { describeDay, describeNewVersion, describeTime, isFromSteam, type GameHours } from "../lib/hours";
import { kindOf } from "../lib/kinds";
import { WHICH } from "../lib/online";
import {
  pendingKey,
  playBlockedReason,
  type GameView,
  type LibraryActions,
  type LibraryState,
} from "../lib/library";
import { isAbout, type WarmController, type WarmState } from "../lib/warm";

/** What the card needs to show a game's categories and open its details. Absent when there is no backend for them. */
export interface CardCatalogue {
  /** What the owner said of it, and what else SUL knows from Steam or IGDB. The favorites are not among them. */
  categoriesOf(game: GameView): { own: string[]; steam: string[] };
  isFavorite(game: GameView): boolean;
  onFavorite(game: GameView, on: boolean): void;
  /** The game whose details are open, or null. */
  openId: string | null;
  onToggleDetails(game: GameView): void;
  /** The details, shown inside the card of the open game. */
  panel(game: GameView): ReactNode;
}

export interface GameLibraryGridProps {
  state: LibraryState;
  actions: LibraryActions;
  catalogue?: CardCatalogue;
  /** Absent when there is no backend for it. */
  warm?: { controller: WarmController; state: WarmState };
  /** How long the games were played, by their id. */
  hours?: Map<string, GameHours>;
  /** How far the owner is with their achievements, by their id. */
  tallies?: Tallies;
  /** The games that crashed, by their id. */
  crashed?: Map<string, GameCrashes>;
  /** The ids of the games for which the owner has to say which one on IGDB it is. */
  unclear?: string[];
  /** The pictures of the games. Absent when there is no backend for them. */
  covers?: Covers;
}

/**
 * The scanned games side by side. Each card has a Play button, a Warm up button when the game is on a drive that is slow enough
 * for that to help, and a Compatibility button that opens the game's matrix inside the card.
 */
export function GameLibraryGrid({ state, actions, catalogue, warm, hours, tallies, crashed, unclear, covers }: GameLibraryGridProps) {
  if (state.games.length === 0) return null;
  return (
    <section className="game-library-grid" aria-label="Your games">
      {state.games.map((game) => (
        <GameCard
          key={game.id}
          game={game}
          state={state}
          actions={actions}
          catalogue={catalogue}
          warm={warm}
          played={hours?.get(game.id)}
          tally={tallies?.[game.id]}
          crashes={crashed?.get(game.id)}
          asksWhich={unclear?.includes(game.id)}
          covers={covers}
        />
      ))}
    </section>
  );
}

/** So many of the owner's are on a card, which has little room, or so many with Steam's. All of them are in the details. */
const [OWN, WITH_STEAM] = [5, 3];

interface GameCardProps extends Omit<GameLibraryGridProps, "hours" | "tallies" | "crashed" | "unclear"> {
  game: GameView;
  played?: GameHours;
  tally?: Tally;
  crashes?: GameCrashes;
  asksWhich?: boolean;
}

function GameCard({ game, state, actions, catalogue, warm, played, tally, crashes, asksWhich, covers }: GameCardProps) {
  const open = state.expanded[game.id] === true;
  const detailsOpen = catalogue !== undefined && catalogue.openId === game.id;
  const detailsId = `details-${game.id}`;
  const { own, steam } = catalogue?.categoriesOf(game) ?? { own: [], steam: [] };
  const some = own.length > OWN + 1 ? own.slice(0, OWN) : own;
  const favorite = catalogue?.isFavorite(game);
  const matrixId = `matrix-${game.id}`;
  const blocked = playBlockedReason(game);
  const starting = state.pending[pendingKey(game.id, "play")] === true;
  const running = state.running.includes(game.id);
  const error = state.gameErrors[game.id];
  const notice = state.notices[game.id];
  const newVersion = played && describeNewVersion(played);
  const crash = crashes && describeLastCrash(crashes, played);
  const warmUp = warm && isAbout(warm.state.now, game.id) ? warm.state.now : null;
  const warming = warmUp?.state === "reading";

  /** A question on the card whose answer is in the details. */
  const answer = (question: string) => (
    <button type="button" className="tag" onClick={() => detailsOpen || catalogue?.onToggleDetails(game)}>
      {question}
    </button>
  );

  // What a card opens is below its row and can be long. So opening brings the card to the top of the window, and closing brings it
  // back into the window, unless another game was opened. A card that comes back opened, after a search, moves nothing.
  const box = useRef<HTMLDivElement>(null);
  const opened = open || detailsOpen;
  const another = !opened && catalogue?.openId != null;
  const was = useRef(opened);
  useEffect(() => {
    if (opened !== was.current && !another) box.current?.scrollIntoView({ block: opened ? "start" : "nearest" });
    was.current = opened;
  }, [opened, another]);

  return (
    <article className="game-entry" aria-labelledby={`game-${game.id}`}>
      <div className={`card game-card${game.present ? "" : " game-card-missing"}${opened ? " game-card-open" : ""}`} ref={box}>
        <div className="game-card-top">
          {covers && <Cover covers={covers} gameId={game.id} name={game.name} />}
          <div className="game-card-about">
            <div className="game-card-head">
              <h3 id={`game-${game.id}`}>{game.name}</h3>
              {catalogue && (
                <button
                  type="button"
                  className="btn btn-ghost star"
                  aria-label={`Favorite: ${game.name}`}
                  aria-pressed={favorite}
                  title={favorite ? "Take it off your favorites" : "Make it a favorite"}
                  onClick={() => catalogue.onFavorite(game, !favorite)}
                />
              )}
            </div>
            <p className="game-meta">
              <StatusBadge status={game.headline} />
              <span className="tag tag-kind">{kindOf(game)}</span>
              {crash && (catalogue ? answer(`${crash}: why?`) : <span className="tag">{crash}</span>)}
              {asksWhich && catalogue && answer(WHICH)}
              {newVersion && <span className="tag">{newVersion}</span>}
              {game.publisher && <span className="muted">{game.publisher}</span>}
              {!game.present && <span className="tag tag-warn">Not found on the last scan</span>}
              {some.map((c) => (
                <span key={c} className="tag" title="One of your categories">
                  {c}
                </span>
              ))}
              {some.length < own.length && (
                <span className="muted" title={own.slice(OWN).join(", ")}>
                  +{own.length - OWN} more
                </span>
              )}
              {steam.slice(0, Math.max(0, WITH_STEAM - own.length)).map((c) => (
                <span key={c} className="tag" title="SUL knows this by itself">
                  {c}
                </span>
              ))}
            </p>
            <p className="game-path muted" title={game.install_dir}>
              {game.install_dir}
            </p>
            {played && (
              <p className="game-hint muted" title={isFromSteam(played) ? undefined : "SUL counts this game itself, while SUL is open. What you played before SUL counted is not known."}>
                {describeTime(played.minutes)} played · last played {describeDay(played.last_day)}
              </p>
            )}
            {tally && tally.unlocked > 0 && <p className="game-hint muted">{describeTally(tally)} achievements</p>}
          </div>
        </div>

        <div className="game-actions">
          <button
            type="button"
            className="btn"
            disabled={blocked !== null || starting || running}
            aria-describedby={blocked !== null ? `play-hint-${game.id}` : undefined}
            onClick={() => actions.play(game)}
          >
            {starting ? "Starting…" : running ? "Running" : "Play"}
          </button>
          {warm?.state.games.includes(game.id) && (
            <button
              type="button"
              className="btn btn-ghost"
              aria-label={`${warming ? "Stop warming up" : "Warm up"} ${game.name}`}
              title={warming ? undefined : "Reads the game into free memory before you play, so it does not have to wait for its drive. It changes no file."}
              onClick={() => void (warming ? warm.controller.stop() : warm.controller.start([game.id]))}
            >
              {warming ? "Stop" : "Warm up"}
            </button>
          )}
          <button
            type="button"
            className="btn btn-ghost"
            aria-expanded={open}
            aria-controls={matrixId}
            onClick={() => actions.toggleExpanded(game.id)}
          >
            Compatibility
          </button>
          {catalogue && (
            <button type="button" className="btn btn-ghost" aria-expanded={detailsOpen} aria-controls={detailsId} aria-label={`Details of ${game.name}`} onClick={() => catalogue.onToggleDetails(game)}>
              Details
            </button>
          )}
        </div>
        {blocked !== null && (
          <p className="game-hint muted" id={`play-hint-${game.id}`}>
            {blocked}
          </p>
        )}
        {warmUp && <WarmUp view={warmUp} />}
        {notice && (
          <p className="game-notice" role="status">
            {notice}
          </p>
        )}
        {error && !open && (
          <p className="matrix-error" role="alert">
            {error}
          </p>
        )}
      </div>

      {opened && (
        <div className="card game-open">
          {open && (
            <CompatibilityMatrixOverlay
              id={matrixId}
              gameName={game.name}
              matrix={state.matrices[game.id] ?? null}
              error={error}
              isPending={(feature) => state.pending[pendingKey(game.id, feature)] === true}
              onToggle={(feature, enabled) => actions.setTick(game.id, feature, enabled)}
            />
          )}
          {detailsOpen && catalogue && <div id={detailsId}>{catalogue.panel(game)}</div>}
        </div>
      )}
    </article>
  );
}
