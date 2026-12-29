import { describeWarm, type WarmView } from "../lib/warm";
import { StatusBadge } from "./StatusBadge";

/** The warm-up of one game, on its card: how far it is, or how it ended. Nothing when `view` is about another game. */
export function WarmUp({ gameId, view }: { gameId: string; view: WarmView }) {
  if (view.state === "idle" || view.game_id !== gameId) return null;
  const text = describeWarm(view);
  if (view.state === "failed") {
    return (
      <p className="matrix-error" role="alert">
        {text}
      </p>
    );
  }
  const reading = view.state === "reading";
  return (
    <div className="warm-up">
      {/* A bar without a value moves back and forth: that is while SUL looks which files there are. */}
      {reading && <progress aria-label="Warm-up" value={view.total === 0 ? undefined : view.read} max={view.total || undefined} />}
      {/* Read out at the end only, not every second. */}
      <p role={reading ? undefined : "status"}>
        <StatusBadge status="experimental" /> {text}
      </p>
    </div>
  );
}
