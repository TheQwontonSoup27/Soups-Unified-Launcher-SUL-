import { useEffect, useState } from "react";
import { useAttempt } from "../lib/attempt";
import { ADULT } from "../lib/kinds";
import type { GameView } from "../lib/library";
import { yearOf, type Hit } from "../lib/online";

/** So many covers are fetched for one name. */
const MOST = 12;

function titleOf({ name, out, main, adult }: Hit): string {
  const more = [yearOf(out), adult && ADULT, !main && "an addition or another edition"].filter(Boolean).join(", ");
  return more === "" ? name : `${name} (${more})`;
}

type Load = (cover: string) => Promise<ArrayBuffer>;

interface WhichGameProps {
  /** Who has the games: IGDB or SteamGridDB. */
  place: string;
  game: Pick<GameView, "name" | "adult">;
  offered?: Hit[];
  search: (name: string) => Promise<Hit[]>;
  /** Null when the owner pressed the button that says `none`. */
  choose: (id: number | null) => Promise<void>;
  none?: string;
  /** Gets a small cover, where the place has one for each game. */
  cover?: Load;
}

/** The owner says which game in another place a game is: one of `offered`, or one that is found by another name. */
export function WhichGame({ place, game, offered = [], search, choose, none, cover }: WhichGameProps) {
  const [name, setName] = useState(game.name);
  const [hits, setHits] = useState(offered);
  const [said, setSaid] = useState<string | null>(null);
  const { busy, error, attempt } = useAttempt();

  const look = () =>
    attempt(async () => {
      const found = await search(name);
      setHits(found);
      setSaid(found.length === 0 ? `${place} finds nothing for “${name.trim()}”.` : found.length > MOST ? "There are more. Type more of the name." : null);
    });
  const pick = (id: number | null) => void attempt(() => choose(id));

  return (
    <div className="which-game">
      {hits.length > 0 && (
        <ul className="hits" aria-label={`Games on ${place}`}>
          {hits.slice(0, MOST).map((hit) => (
            <li key={hit.id}>
              <button type="button" className="btn btn-ghost" disabled={busy} onClick={() => pick(hit.id)}>
                {cover && <SmallCover load={cover} cover={hit.adult && !game.adult ? null : hit.cover} />}
                <span>{titleOf(hit)}</span>
              </button>
            </li>
          ))}
        </ul>
      )}
      {said !== null && <p className="muted">{said}</p>}
      {error !== null && (
        <p className="matrix-error" role="alert">
          {error}
        </p>
      )}
      <form
        className="row"
        onSubmit={(e) => {
          e.preventDefault();
          void look();
        }}
      >
        <label className="field">
          Another name for it
          <input type="text" value={name} onChange={(e) => setName(e.target.value)} />
        </label>
        <button type="submit" className="btn" disabled={busy || name.trim() === ""}>
          Look for it
        </button>
        {none !== undefined && (
          <button type="button" className="btn btn-ghost" disabled={busy} onClick={() => pick(null)}>
            {none}
          </button>
        )}
      </form>
    </div>
  );
}

/** The name of the game stands beside it. */
function SmallCover({ load, cover }: { load: Load; cover: string | null }) {
  const [url, setUrl] = useState<string | null>(null);
  useEffect(() => {
    if (cover === null) return;
    let made: string | null = null;
    let gone = false;
    const show = (file: ArrayBuffer) => {
      if (!gone) setUrl((made = URL.createObjectURL(new Blob([file]))));
    };
    load(cover).then(show, () => {});
    return () => {
      gone = true;
      if (made !== null) URL.revokeObjectURL(made);
    };
  }, [load, cover]);
  return (
    <span className="cover" aria-hidden="true">
      {url !== null && <img src={url} alt="" />}
    </span>
  );
}
