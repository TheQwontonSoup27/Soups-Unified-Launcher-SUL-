import { useEffect, useId, useMemo, useState } from "react";
import { describeWhen, type GameHours } from "../lib/hours";
import type { GameView } from "../lib/library";
import { tauriNewVersionApi, type NewVersionApi, type NewestHere } from "../lib/newVersion";
import { formatBytes } from "../lib/size";
import { StatusBadge } from "./StatusBadge";
import { useNotice } from "./useNotice";

/**
 * In the details of a Steam game that got a new version since it was last played: when, whether it is on this PC, and what can help
 * if the game does not start any more. Nothing is shown when there is none. `api` is the backend to use; `undefined` means the real
 * one and `null` means none. `onWhatIsNew` shows what changed; without it, Steam does.
 */
export function NewVersion({ game, hours, api, onWhatIsNew }: { game: GameView; hours?: GameHours; api?: NewVersionApi | null; onWhatIsNew?: () => void }) {
  const { id, steam_app_id: app } = game;
  const backend = useMemo(() => (api === undefined ? tauriNewVersionApi() : api), [api]);
  const [here, setHere] = useState<NewestHere | null>(null);
  const [notice, tell] = useNotice();
  const title = useId();

  useEffect(() => {
    if (backend !== null && app !== null) backend.here(id).then(setHere, () => setHere(null));
  }, [backend, id, app]);

  const waits = here !== null && here !== "installed";
  const out = hours?.new_version ?? null;
  if (backend === null || app === null || (out === null && !waits)) return null;

  const left = waits && here.waiting !== null ? formatBytes(here.waiting) : null;
  const where = waits ? ` Steam still has to load it${left ? `: ${left}` : ""}.` : here ? " It is on your PC already." : "";
  return (
    <section className="new-version" aria-labelledby={title}>
      <h4>
        <span id={title}>New version</span> <StatusBadge status="experimental" />
      </h4>
      <p>
        {hours && out !== null
          ? `A new version came out ${describeWhen(out)}. You last played ${describeWhen(hours.last_day)}.${where}`
          : `Steam has an update for this game${left ? `: ${left} still to load` : ""}.`}
      </p>
      <div className="row">
        <button type="button" className="btn btn-ghost" onClick={onWhatIsNew ?? (() => tell(backend.show(app, "news"), "Asked Steam to show what is new."))}>
          What is new
        </button>
        <button type="button" className="btn btn-ghost" onClick={() => tell(backend.show(app, "properties"), "Asked Steam to open the game.")}>
          Open in Steam
        </button>
      </div>
      {notice}
      <p className="muted">
        The first start can take longer: some games get their graphics ready anew after an update. If the game does not start, take mods out first. Then press “Open in Steam” and choose Installed Files, then Verify integrity
        of game files.
      </p>
    </section>
  );
}
