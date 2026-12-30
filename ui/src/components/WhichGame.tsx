import { useEffect, useState } from "react";
import { ADULT } from "../lib/kinds";
import { messageOf, type GameView } from "../lib/library";
import { yearOf, type Hit, type OnlineController } from "../lib/online";

/** So many covers are fetched for one name. */
const MOST = 12;

function titleOf({ name, out, main, adult }: Hit): string {
  const more = [yearOf(out), adult && ADULT, !main && "an addition or another edition"].filter(Boolean).join(", ");
  return more === "" ? name : `${name} (${more})`;
}

interface WhichGameProps {
  online: OnlineController;
  game: GameView;
  offered?: Hit[];
  onChoose?: () => void;
  onChosen?: () => void;
}

/**
 * The owner says which game on IGDB a game is: one of `offered`, one that is found by another name, or none. `onChoose` comes before
 * SUL is told, and `onChosen` after that.
 */
export function WhichGame({ online, game, offered = [], onChoose, onChosen }: WhichGameProps) {
  const [name, setName] = useState(game.name);
  const [hits, setHits] = useState(offered);
  const [said, setSaid] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);

  const attempt = async (work: () => Promise<void>) => {
    setBusy(true);
    setError(null);
    await work().catch((e) => setError(messageOf(e)));
    setBusy(false);
  };
  const look = () =>
    attempt(async () => {
      const found = await online.search(name);
      setHits(found);
      setSaid(found.length === 0 ? `IGDB finds nothing for “${name.trim()}”.` : found.length > MOST ? "There are more. Type more of the name." : null);
    });
  const choose = (igdbId: number | null) =>
    attempt(async () => {
      onChoose?.();
      await online.choose(game.id, igdbId);
      onChosen?.();
    });

  return (
    <div className="which-game">
      {hits.length > 0 && (
        <ul className="hits" aria-label="Games on IGDB">
          {hits.slice(0, MOST).map((hit) => (
            <li key={hit.id}>
              <button type="button" className="btn btn-ghost" disabled={busy} onClick={() => void choose(hit.id)}>
                <SmallCover online={online} cover={hit.adult && !game.adult ? null : hit.cover} />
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
        <button type="button" className="btn btn-ghost" disabled={busy} onClick={() => void choose(null)}>
          It is not on IGDB
        </button>
      </form>
    </div>
  );
}

/** The name of the game stands beside it. */
function SmallCover({ online, cover }: { online: OnlineController; cover: string | null }) {
  const [url, setUrl] = useState<string | null>(null);
  useEffect(() => {
    if (cover === null) return;
    let made: string | null = null;
    let gone = false;
    const show = (file: ArrayBuffer) => {
      if (!gone) setUrl((made = URL.createObjectURL(new Blob([file]))));
    };
    online.smallCover(cover).then(show, () => {});
    return () => {
      gone = true;
      if (made !== null) URL.revokeObjectURL(made);
    };
  }, [online, cover]);
  return (
    <span className="cover" aria-hidden="true">
      {url !== null && <img src={url} alt="" />}
    </span>
  );
}
