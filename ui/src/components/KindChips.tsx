import { ADULT, type KindChoice } from "../lib/kinds";

/** One button per kind of games, and one for every game that is not for adults. The page shows the kind that is pressed. */
export function KindChips({ kinds, kind, choose }: Pick<KindChoice, "kinds" | "kind" | "choose">) {
  if (kinds.length < 2 && kinds[0]?.label !== ADULT) return null;
  const all = kinds.reduce((sum, k) => sum + (k.label === ADULT ? 0 : k.count), 0);
  return (
    <section className="card" aria-label="Filter by kind">
      <h3>Kinds of games</h3>
      <div className="row">
        <button type="button" className="btn btn-ghost btn-kind" aria-pressed={kind === null} onClick={() => choose(null)}>
          All games ({all})
        </button>
        {kinds.map((k) => (
          <button key={k.label} type="button" className="btn btn-ghost btn-kind" aria-pressed={k.label === kind} onClick={() => choose(k.label)}>
            {k.label} ({k.count})
          </button>
        ))}
      </div>
    </section>
  );
}
