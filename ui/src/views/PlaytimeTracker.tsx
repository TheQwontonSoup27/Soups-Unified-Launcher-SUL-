import { useEffect, useState, useSyncExternalStore, type CSSProperties } from "react";
import { PageHeader } from "../components/PageHeader";
import { describeTally, shareOf, type Tallies } from "../lib/achievements";
import { describeDay, describeTime, nameOf, sortGames, writeDate, writeMonth, type GameHours, type HoursController, type HoursView, type Month, type SortBy } from "../lib/hours";

const FEW = 10;
const COLUMNS: Array<[SortBy, string]> = [
  ["minutes", "In all"],
  ["two_weeks", "Last two weeks"],
  ["last_day", "Last played"],
  ["achievements", "Achievements"],
];

/** How long a bar is, as a part of the longest one. */
const share = (part: number, longest: number) => ({ "--share": longest === 0 ? 0 : part / longest }) as CSSProperties;
const sum = (numbers: number[]) => numbers.reduce((all, n) => all + n, 0);

/** How long the games were played. `hours` is the one controller of the whole app. */
export default function PlaytimeTracker({ hours }: { hours: HoursController }) {
  const { view, tallies, error } = useSyncExternalStore(hours.subscribe, hours.getSnapshot, hours.getSnapshot);

  useEffect(() => {
    void hours.load();
  }, [hours]);

  const problem = error ?? view?.problem ?? null;
  const some = view !== null && view.games.length > 0;
  return (
    <>
      <PageHeader title="General Playtime Tracker" subtitle="How long you played, game by game and month by month." />
      {!hours.hasBackend && (
        <section className="card">
          <p className="muted">Browser preview: only the desktop app can read how long you played.</p>
        </section>
      )}
      {problem !== null && (
        <p className="card matrix-error" role="alert">
          {problem}
          {some && " These are the last hours SUL knows."}
        </p>
      )}
      {view !== null && !some && problem === null && (
        <section className="card">
          <p className="muted">Steam has not counted any play yet. Your hours show here after you played a game from Steam.</p>
        </section>
      )}
      {some && (
        <>
          <Totals view={view} />
          <Months view={view} />
          <Games games={view.games} tallies={tallies} programs={view.programs} leftOut={view.left_out} />
        </>
      )}
      {view !== null && view.since !== null && <Kept onDelete={() => void hours.forget()} />}
    </>
  );
}

function Totals({ view }: { view: HoursView }) {
  const month = view.months.at(-1);
  const first = month && `${month.year}-${String(month.month).padStart(2, "0")}-01`;
  const wholeMonth = first === undefined || view.since === null || view.since <= first;
  const figures: Array<[string, string]> = [
    ["In all", describeTime(sum(view.games.map((g) => g.minutes)))],
    ["Last two weeks", describeTime(sum(view.games.map((g) => g.two_weeks)))],
    [wholeMonth ? "This month" : `Since ${writeDate(view.since!)}`, describeTime(month?.minutes ?? 0)],
    ["Games played", view.games.length.toLocaleString()],
  ];
  return (
    <section className="card" aria-label="Your hours">
      <dl className="figures">
        {figures.map(([label, value]) => (
          <div key={label}>
            <dt>{label}</dt>
            <dd>{value}</dd>
          </div>
        ))}
      </dl>
      <p className="muted">
        Counted by Steam{view.account !== null && ` for the account ${view.account}`} and read from its files on this PC. Games that do not come from Steam are not counted yet.
      </p>
    </section>
  );
}

function Months({ view: { months, since } }: { view: HoursView }) {
  const longest = Math.max(...months.map((m) => m.minutes ?? 0));
  const text = (m: Month) => (m.minutes === null ? "not known" : describeTime(m.minutes));
  return (
    <section className="card" aria-label="Month by month">
      <h3>Month by month</h3>
      <ol className="months">
        {months.map((m) => (
          <li key={`${m.year}-${m.month}`} title={`${writeMonth(m, "long")}: ${text(m)}`}>
            <span className="month-column">
              <span>{m.minutes === null ? "–" : text(m)}</span>
              {m.minutes !== null && <span className="month-bar" style={share(m.minutes, longest)} />}
            </span>
            <span className="muted">{writeMonth(m, "short")}</span>
          </li>
        ))}
      </ol>
      {since !== null && months.some((m) => m.minutes === null) && (
        <p className="muted">SUL has counted since {writeDate(since)}. Steam keeps only totals, so what you played in the months before (–) cannot be told apart.</p>
      )}
    </section>
  );
}

function Games({ games, tallies, programs, leftOut }: { games: GameHours[]; tallies: Tallies; programs: GameHours[]; leftOut: number }) {
  const [by, setBy] = useState<SortBy>("minutes");
  const [all, setAll] = useState(false);
  // A date has no length, so then the bars stay those of all the time.
  const drawn = (g: GameHours) => (by === "achievements" ? Math.max(0, shareOf(tallies[g.id])) : by === "two_weeks" ? g.two_weeks : g.minutes);
  const longest = by === "achievements" ? 1 : Math.max(...games.map(drawn));
  const sorted = sortGames(games, by, tallies);
  return (
    <section className="card" aria-label="Games">
      <h3>Games</h3>
      <table className="hours-table">
        <thead>
          <tr>
            <th scope="col">Game</th>
            {COLUMNS.map(([key, label]) => (
              <th key={key} scope="col" aria-sort={key === by ? "descending" : undefined}>
                <button type="button" onClick={() => setBy(key)}>
                  {label}
                </button>
              </th>
            ))}
          </tr>
        </thead>
        <tbody>
          {(all ? sorted : sorted.slice(0, FEW)).map((g) => (
            <tr key={g.id}>
              <th scope="row">
                {nameOf(g)}
                <span className="share-bar" style={share(drawn(g), longest)} />
              </th>
              <td>{describeTime(g.minutes)}</td>
              <td>{g.two_weeks > 0 && describeTime(g.two_weeks)}</td>
              <td>{describeDay(g.last_day)}</td>
              <td>{(tallies[g.id]?.total ?? 0) > 0 && describeTally(tallies[g.id]!)}</td>
            </tr>
          ))}
        </tbody>
      </table>
      {games.length > FEW && (
        <button type="button" className="btn btn-ghost" onClick={() => setAll(!all)}>
          {all ? "Show ten games" : `Show all ${games.length.toLocaleString()} games`}
        </button>
      )}
      {programs.length > 0 && <p className="muted">Programs are not counted as games: {programs.map((p) => `${nameOf(p)} (${describeTime(p.minutes)})`).join(", ")}.</p>}
      {leftOut > 0 && (
        <p className="muted">
          {leftOut} {leftOut === 1 ? "game marked 18+ is" : "games marked 18+ are"} not counted here.
        </p>
      )}
    </section>
  );
}

function Kept({ onDelete }: { onDelete: () => void }) {
  const [asking, setAsking] = useState(false);
  return (
    <section className="card" aria-label="What SUL keeps">
      <h3>What SUL keeps</h3>
      <p className="muted">
        Every day that it runs, SUL writes down how long each game was played in all and which achievements you unlocked, in its own folder on this PC. That is how it tells the months apart, and how it
        still knows what Steam throws away. Nothing is sent anywhere, and Steam's own files are only read.
      </p>
      {asking ? (
        <div className="row">
          <p>Delete it? The months begin anew today. What is in Steam's own files stays, and SUL reads it again.</p>
          <button
            type="button"
            className="btn"
            onClick={() => {
              setAsking(false);
              onDelete();
            }}
          >
            Yes, delete it
          </button>
          <button type="button" className="btn btn-ghost" onClick={() => setAsking(false)}>
            Keep it
          </button>
        </div>
      ) : (
        <button type="button" className="btn btn-ghost" onClick={() => setAsking(true)}>
          Delete what SUL counted
        </button>
      )}
    </section>
  );
}
