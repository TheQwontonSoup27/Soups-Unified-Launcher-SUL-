import { useEffect, useId, useMemo, useState } from "react";
import type { GameView } from "../lib/library";
import { factsOf, tauriStorePageApi, type StorePage, type StorePageApi } from "../lib/storePage";
import { StatusBadge } from "./StatusBadge";

/**
 * In the details of a Steam game: what its page in Steam says about it, such as whether one can play it together. Nothing is shown
 * when Steam's files do not know the game. `api` is the backend to use; `undefined` means the real one and `null` means none.
 */
export function AboutGame({ game, api }: { game: GameView; api?: StorePageApi | null }) {
  const { id, steam_app_id: app } = game;
  const backend = useMemo(() => (api === undefined ? tauriStorePageApi() : api), [api]);
  const [page, setPage] = useState<StorePage | null>(null);
  const title = useId();

  useEffect(() => {
    if (backend !== null && app !== null) backend.of(id).then(setPage, () => setPage(null));
  }, [backend, id, app]);

  if (page === null) return null;
  const { about, tags } = page;
  const facts = factsOf(page);
  if (about === null && tags.length === 0 && facts.length === 0) return null;
  return (
    <section className="about-game" aria-labelledby={title}>
      <h4>
        <span id={title}>About this game</span> <StatusBadge status="experimental" />
      </h4>
      {about !== null && <p>{about}</p>}
      {tags.length > 0 && (
        <ul className="tag-list" aria-label="What kind of game it is">
          {tags.map((tag) => (
            <li key={tag} className="tag">
              {tag}
            </li>
          ))}
        </ul>
      )}
      <dl>
        {facts.map(([name, what]) => (
          <div key={name}>
            <dt>{name}</dt>
            <dd>{what}</dd>
          </div>
        ))}
      </dl>
      <p className="muted">
        This is what Steam keeps on this PC. Steam itself does not say how many can play.
        {about === null && " Open the game’s page in your Steam library once: then its description is here, too, and the number of players if that names one."}
      </p>
    </section>
  );
}
