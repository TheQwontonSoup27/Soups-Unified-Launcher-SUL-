import { writeMonth, type Month } from "../lib/hours";
import { share } from "../lib/share";

export interface MonthColumn extends Pick<Month, "year" | "month"> {
  /** Null when it is not known, which is not the same as zero. */
  value: number | null;
}

/** A column for each month. `write` is what stands on a column, `about` what is said about it. */
export function MonthColumns({ months, write, about = write }: { months: MonthColumn[]; write: (value: number) => string; about?: (value: number) => string }) {
  const longest = Math.max(...months.map((m) => m.value ?? 0));
  return (
    <ol className="months">
      {months.map((m) => (
        <li key={`${m.year}-${m.month}`} title={`${writeMonth(m, "long")}: ${m.value === null ? "not known" : about(m.value)}`}>
          <span className="month-column">
            <span>{m.value === null ? "–" : write(m.value)}</span>
            {m.value !== null && <span className="month-bar" style={share(m.value, longest)} />}
          </span>
          <span className="muted">{writeMonth(m, "short")}</span>
        </li>
      ))}
    </ol>
  );
}
