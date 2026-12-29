import { describeGame, describeWarm, together, type WarmRun } from "../lib/warm";
import { StatusBadge } from "./StatusBadge";

/**
 * How far a warm-up is, or how it ended. When it is about several games, `names` says what they are called and each gets a line.
 * A game without a name there is one that this page does not show, so it is not mentioned.
 */
export function WarmUp({ view, names }: { view: WarmRun; names?: Map<string, string> }) {
  const text = describeWarm(view);
  if (view.state === "failed") {
    return (
      <p className="matrix-error" role="alert">
        {text}
      </p>
    );
  }
  const reading = view.state === "reading";
  const { read, total, left_out } = together(view.games);
  const named = view.games.length > 1 && total + left_out > 0 ? view.games.filter((g) => names?.has(g.game_id)) : [];
  return (
    <div className="warm-up">
      {/* A bar without a value moves back and forth: that is while SUL looks which files there are. */}
      {reading && <progress aria-label="Warm-up" value={total === 0 ? undefined : read} max={total || undefined} />}
      {/* Read out at the end only, not every second. */}
      <p role={reading ? undefined : "status"}>
        <StatusBadge status="experimental" /> {text}
      </p>
      {named.length > 0 && (
        <ul>
          {named.map((g) => (
            <li key={g.game_id}>
              {names?.get(g.game_id)}: {describeGame(g)}
            </li>
          ))}
        </ul>
      )}
    </div>
  );
}
