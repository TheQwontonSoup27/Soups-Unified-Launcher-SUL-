import { useEffect, useState, type CSSProperties } from "react";
import { dayOf, describeTally, type Achievement, type AchievementSet, type Tally } from "../lib/achievements";
import { describeDay, type HoursController } from "../lib/hours";
import { messageOf } from "../lib/library";

const FEW = 5;

/** What SUL wrote down, for a game of which Steam has thrown its own list away. */
const asKept = ({ list, total }: Tally): AchievementSet => ({
  name: null,
  dlc: false,
  total,
  unlocked: list.map((one) => ({ ...one, about: null, progress: null })),
  open: [],
  hidden: 0,
  gone: 0,
});

/** The achievements of one game, in its details: how many, the newest ones, and what is still to get. */
export function Achievements({ hours, gameId, tally }: { hours: HoursController; gameId: string; tally?: Tally }) {
  const [sets, setSets] = useState<AchievementSet[] | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [all, setAll] = useState(false);

  // Also when they were counted again.
  useEffect(() => {
    let wanted = true;
    hours.achievementsOf(gameId).then(
      (answer) => wanted && setSets(answer),
      (e) => wanted && setError(messageOf(e)),
    );
    return () => {
      wanted = false;
    };
  }, [hours, gameId, tally]);

  if (error !== null)
    return (
      <p className="matrix-error" role="alert">
        {error}
      </p>
    );
  const thrownAway = sets?.length === 0 && tally !== undefined;
  const shown = thrownAway ? [asKept(tally)] : (sets ?? []);
  if (shown.length === 0) return null;
  const count = shown.reduce((n, set) => n + set.unlocked.length + set.open.length, 0);
  const more = shown.some((set) => Math.max(set.unlocked.length, set.open.length) > FEW);
  return (
    <div className="achievements" aria-label="Achievements of this game">
      <h4>Achievements</h4>
      {shown.map((set, i) => (
        <OneSet key={i} set={set} title={shown.length > 1} all={all} />
      ))}
      {thrownAway && <p className="muted">Steam has no list for this game on this PC any more. This is what SUL wrote down.</p>}
      {more && (
        <button type="button" className="btn btn-ghost" onClick={() => setAll(!all)}>
          {all ? "Show fewer" : `Show all ${count.toLocaleString()}`}
        </button>
      )}
    </div>
  );
}

function OneSet({ set, title, all }: { set: AchievementSet; title: boolean; all: boolean }) {
  const { total, unlocked, open, hidden, gone } = set;
  return (
    <>
      {title && (
        <h5>
          {set.name ?? "The game itself"} {set.dlc && <span className="tag">DLC</span>}
        </h5>
      )}
      <p>
        {describeTally({ unlocked: unlocked.length, total })} unlocked
        <span className="share-bar" style={{ "--share": unlocked.length / total } as CSSProperties} />
      </p>
      <List label="Unlocked" of={unlocked} all={all} />
      <List label="Still to get" of={open} all={all} />
      {hidden > 0 && (
        <p className="muted">
          {hidden.toLocaleString()} more {hidden === 1 ? "is hidden until you unlock it." : "are hidden until you unlock them."}
        </p>
      )}
      {gone > 0 && (
        <p className="muted">
          {gone.toLocaleString()} more {gone === 1 ? "is gone: nobody can get it any more." : "are gone: nobody can get them any more."}
        </p>
      )}
    </>
  );
}

function List({ label, of, all }: { label: string; of: Achievement[]; all: boolean }) {
  if (of.length === 0) return null;
  return (
    <div>
      <p className="muted">{label}</p>
      <ul aria-label={label}>
        {(all ? of : of.slice(0, FEW)).map(({ name, about, when, progress }, i) => (
          <li key={i}>
            <strong>{name}</strong>
            {about !== null && <span className="achievement-about muted">{about}</span>}
            <span className="achievement-side muted">{when !== null ? describeDay(dayOf(when)) : progress?.map((n) => n.toLocaleString()).join(" of ")}</span>
          </li>
        ))}
      </ul>
    </div>
  );
}
