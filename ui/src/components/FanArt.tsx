import { useCallback, useEffect, useState, type ReactNode } from "react";
import { WhichGame } from "./WhichGame";
import { useAttempt } from "../lib/attempt";
import type { GameView } from "../lib/library";
import { called, type Hit } from "../lib/online";
import type { FanArt as Answer, PicturesApi, Which } from "../lib/pictures";

const CAPTIONS = { square: "Square", upright: "Upright", wide: "Wide" };

type Known = Extract<Answer, { state: "known" }>;
/** What SteamGridDB said last, with every picture since the list began, and whether the last answer had nothing new. */
type Shown = Exclude<Answer, Known> | (Known & { nothingNew?: boolean });

const howFound = ({ game, chosen }: Known): string => {
  if (game === null) return "SteamGridDB knows this game by its number in Steam.";
  return chosen ? `You chose ${called(game)} on SteamGridDB.` : `SteamGridDB calls this game ${called(game)}.`;
};

function joined(before: Known, next: Answer): Shown {
  if (next.state !== "known") return next;
  const fresh = next.pictures.filter(({ id }) => !before.pictures.some((one) => one.id === id));
  return { ...next, pictures: [...before.pictures, ...fresh], nothingNew: fresh.length === 0 };
}

interface FanArtProps {
  api: PicturesApi;
  game: GameView;
  /** The numbers of the fan art that the game had once. SUL has the files. */
  kept: number[];
  tile: (which: Which, caption: string, called?: string) => ReactNode;
}

/** The pictures that people made for a game and put on SteamGridDB. SUL asks there as soon as this is shown. */
export function FanArt({ api, game, kept, tile }: FanArtProps) {
  const { id } = game;
  const { busy, error, attempt } = useAttempt();
  const [art, setArt] = useState<Shown | null>(null);
  /** What the game had when the list began comes first. What it gets now stays where it is. */
  const [first, setFirst] = useState(kept);
  const [asks, setAsks] = useState(false);

  const look = useCallback(() => attempt(async () => setArt(await api.fanArt(id, false))), [api, id, attempt]);
  useEffect(() => void look(), [look]);

  const more = (before: Known) =>
    attempt(async () => {
      const next = await api.fanArt(id, true);
      // Unless the owner said meanwhile that it is another game.
      setArt((now) => (now === before ? joined(before, next) : now));
    });
  const choose = async (fanId: number | null) => {
    setArt(await api.chooseFanGame(id, fanId));
    setFirst(kept);
    setAsks(false);
  };

  const known = art?.state === "known" ? art : null;
  const captions = new Map(known?.pictures.map((one) => [one.id, CAPTIONS[one.shows]]));
  const ids = [...new Set([...first, ...captions.keys(), ...kept])];
  if (art?.state === "not_asked" && art.why === "left_out" && ids.length === 0) return null;

  const which = (offered?: Hit[], none?: string) => <WhichGame key={art?.state} place="SteamGridDB" game={game} offered={offered} search={api.fanGames} choose={choose} none={none} />;
  const about = (): ReactNode => {
    switch (art?.state) {
      case "not_asked":
        return art.why === "no_key" && <p className="muted">With a free key for SteamGridDB, pictures that fans made for this game are here, too. See Settings, Online.</p>;
      case "several":
        return (
          <>
            <p>{art.hits.length === 1 ? "SteamGridDB has one game that this can be. Is it this one?" : "SteamGridDB has more than one game that this can be. Which one is it?"}</p>
            {which(art.hits)}
          </>
        );
      case "unknown":
        return (
          <>
            <p>SteamGridDB does not know this game. Try another name for it, or add a picture of your own at the top.</p>
            {which()}
          </>
        );
      case "known":
        return (
          <>
            <p className="muted">
              {howFound(art)} SUL leaves out what is marked there as adult or as a joke.{" "}
              <button type="button" className="btn btn-ghost" aria-expanded={asks} disabled={busy} onClick={() => setAsks(!asks)}>
                Not this game?
              </button>
            </p>
            {asks && which(undefined, art.chosen ? "Let SUL find it" : undefined)}
            {ids.length === 0 && !art.more && <p>There is no fan art for this game yet.</p>}
          </>
        );
    }
    return null;
  };

  return (
    <div role="group" aria-label="Fan art" className="fan-art">
      <h4>Fan art</h4>
      {about()}
      {ids.length > 0 && (
        <div className="tiles">
          {ids.map((one, n) => {
            const caption = captions.get(one);
            return tile({ from: "fan_art", id: one }, caption ?? "", caption === undefined ? `Fan art ${n + 1}` : undefined);
          })}
        </div>
      )}
      {error !== null && (
        <p className="matrix-error" role="alert">
          {error}
        </p>
      )}
      <p className="row">
        {known?.more && (
          <button type="button" className="btn" disabled={busy} onClick={() => void more(known)}>
            More
          </button>
        )}
        {art === null && error !== null && (
          <button type="button" className="btn" onClick={() => void look()}>
            Try again
          </button>
        )}
        <span role="status">{busy ? "Asking SteamGridDB…" : known?.nothingNew ? (known.more ? "Nothing new there yet." : "There are no more.") : ""}</span>
      </p>
    </div>
  );
}
