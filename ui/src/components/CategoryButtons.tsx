import { has } from "../lib/categories";
import { isAdult } from "../lib/kinds";

/** One small button for each category, or for the mark NSFW. Those that are chosen are pressed. One of the `fixed` ones cannot be changed here. */
export function CategoryButtons({ names, chosen, fixed = [], onPress }: { names: string[]; chosen: string[]; fixed?: string[]; onPress: (name: string, on: boolean) => void }) {
  if (names.length === 0) return null;
  return (
    <ul className="tag-list">
      {names.map((name) => {
        const [on, stays] = [has(chosen, name), has(fixed, name)];
        return (
          <li key={name}>
            <button
              type="button"
              className={`btn btn-ghost${isAdult(name) ? " btn-kind" : ""}`}
              aria-pressed={on || stays}
              disabled={stays}
              title={stays ? "Steam or its folder says so" : undefined}
              onClick={() => onPress(name, !on)}
            >
              {name}
            </button>
          </li>
        );
      })}
    </ul>
  );
}
