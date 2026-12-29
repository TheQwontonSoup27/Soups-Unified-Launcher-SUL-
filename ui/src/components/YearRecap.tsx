import { useMemo, useState } from "react";
import type { Tallies } from "../lib/achievements";
import type { Covers } from "../lib/covers";
import { describeTime, nameOf, writeDate, writeDayOfYear, type HoursView } from "../lib/hours";
import { recapsOf, type YearGame } from "../lib/recap";
import { Cover } from "./Cover";
import { MonthColumns } from "./MonthColumns";

const FEW = 5;

const count = (n: number) => `${n.toLocaleString()} ${n === 1 ? "achievement" : "achievements"}`;

/** One year in games: the hours as far as SUL counted them, and the achievements by the days that Steam has of them. */
export function YearRecap({ view, tallies, covers }: { view: HoursView; tallies: Tallies; covers?: Covers }) {
  const recaps = useMemo(() => recapsOf(view, tallies), [view, tallies]);
  const [chosen, setChosen] = useState<number | null>(null);
  const [all, setAll] = useState(false);
  const recap = recaps.find((r) => r.year === chosen) ?? recaps[0];
  if (recap === undefined) return null;

  const { year, counted, achievements, best, games } = recap;
  const howMany = (is: (g: YearGame) => boolean) => games.filter(is).length.toLocaleString();
  const figures: Array<[string, string]> = [
    ["Achievements", achievements.toLocaleString()],
    counted === "whole" ? ["Games played", howMany(() => true)] : ["Games with achievements", howMany((g) => g.achievements > 0)],
    ["Finished to 100%", howMany((g) => g.finished !== null)],
  ];
  if (counted !== "not") figures.unshift([counted === "whole" ? "Played" : `Played since ${writeDate(view.since!)}`, describeTime(recap.minutes)]);
  return (
    <section className="card" aria-label="Your year">
      <div className="library-toolbar">
        <h3>Your year {year}</h3>
        {recaps.length > 1 && (
          <label className="year">
            Year{" "}
            <select value={year} onChange={(e) => setChosen(Number(e.target.value))}>
              {recaps.map((r) => (
                <option key={r.year}>{r.year}</option>
              ))}
            </select>
          </label>
        )}
      </div>
      <dl className="figures">
        {figures.map(([label, value]) => (
          <div key={label}>
            <dt>{label}</dt>
            <dd>{value}</dd>
          </div>
        ))}
      </dl>
      {achievements > 0 && (
        <>
          <h4>Achievements, month by month</h4>
          <MonthColumns months={recap.months.map((value, i) => ({ year, month: i + 1, value }))} write={(n) => n.toLocaleString()} about={count} />
        </>
      )}
      {best !== null && (
        <p>
          Your best day was {writeDayOfYear(best.day, "long")}, with {count(best.achievements)}.
        </p>
      )}
      <ol className="year-games">
        {(all ? games : games.slice(0, FEW)).map((g) => (
          <li key={g.game.id}>
            {covers && <Cover covers={covers} gameId={g.game.id} name={nameOf(g.game)} />}
            <strong>{nameOf(g.game)}</strong>
            {g.achievements > 0 && <span>{count(g.achievements)}</span>}
            {g.minutes > 0 && <span>{describeTime(g.minutes)}</span>}
            {g.finished !== null && <span>100% on {writeDayOfYear(g.finished, "short")}</span>}
          </li>
        ))}
      </ol>
      {games.length > FEW && (
        <button type="button" className="btn btn-ghost" onClick={() => setAll(!all)}>
          {all ? "Show five games" : `Show all ${games.length.toLocaleString()} games`}
        </button>
      )}
      <p className="muted">
        {counted === "not" && `SUL did not count hours yet in ${year}, and Steam keeps only totals. `}
        The achievements come from Steam's files on this PC, and those do not hold every game.
      </p>
    </section>
  );
}
