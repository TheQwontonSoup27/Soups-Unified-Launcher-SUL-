import { OF_THE_PC, describeCount, describeCrash, describeLastCrash, explain, listCrash, quoteWindows, type CrashesApi, type GameCrashes } from "../lib/crashes";
import type { GameHours } from "../lib/hours";
import type { GameView } from "../lib/library";
import { StatusBadge } from "./StatusBadge";
import { useNotice } from "./useNotice";

const IN_STEAM = "Let Steam check the files of the game: press “Open in Steam”, then choose Installed Files and Verify integrity of game files.";
const ELSEWHERE = "A file of the game may be damaged. Let its store repair it, or unpack it once more into a new folder.";

/**
 * In the details of a game that crashed: when and where the last time was, whether that happened before, and what can help. It is
 * closed when that is a month ago or the game was played on a later day. Nothing is shown when it did not crash. `api` is the
 * backend to use, or null when there is none.
 */
export function Crashes({ game, found, hours, api }: { game: GameView; found?: GameCrashes; hours?: GameHours; api: CrashesApi | null }) {
  const [notice, tell] = useNotice();
  if (api === null || found === undefined) return null;

  const app = game.steam_app_id;
  const last = found.crashes[0]!;
  const files = app === null ? ELSEWHERE : IN_STEAM;
  const [where, help] = explain(last, files);
  const steps = found.scattered ? [...OF_THE_PC, ...help] : help;
  return (
    <details className="crash" open={describeLastCrash(found, hours) !== null}>
      <summary>
        Why did it crash? <StatusBadge status="experimental" />
      </summary>
      <p>
        {describeCrash(last)} {where}
      </p>
      <p>{describeCount(found)}</p>
      <ul>
        {steps.map((step) => (
          <li key={step}>{step}</li>
        ))}
      </ul>
      <div className="row">
        {app !== null && steps.includes(IN_STEAM) && (
          <button type="button" className="btn btn-ghost" onClick={() => tell(api.show(app), "Asked Steam to open the game.")}>
            Open in Steam
          </button>
        )}
        <button type="button" className="btn btn-ghost" onClick={() => tell(navigator.clipboard.writeText(quoteWindows(last)), "Copied.")}>
          Copy crash details
        </button>
      </div>
      {notice}
      <p className="muted">Where it happened is a good clue, but no proof. If you had just closed the game yourself, this does not matter.</p>
      <details>
        <summary>What Windows wrote down</summary>
        <ul>
          {found.crashes.map((crash, i) => (
            <li key={i}>{listCrash(crash)}</li>
          ))}
        </ul>
      </details>
    </details>
  );
}
