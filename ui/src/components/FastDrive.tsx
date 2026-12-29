import { useEffect, useMemo, useState } from "react";
import { describeCandidate, tauriFastDriveApi, type Advice, type Candidate, type FastDriveApi } from "../lib/fastDrive";
import type { GameView } from "../lib/library";
import { formatBytes } from "../lib/size";
import { Drawer } from "./Drawer";
import { StatusBadge } from "./StatusBadge";
import { useNotice } from "./useNotice";

const withSize = ({ name, size }: Candidate) => `${name} (${formatBytes(size)})`;

/**
 * Which games the owner plays now would load faster from the fast drive. Steam does the moving, because the files are Steam's.
 * Nothing is shown when there is nothing to do. `api` is the backend to use; `undefined` means the real one and `null` means none.
 * `games` are the games the library lists: when they change, the advice is asked for again.
 */
export function FastDrive({ api, games }: { api?: FastDriveApi | null; games: GameView[] }) {
  const backend = useMemo(() => (api === undefined ? tauriFastDriveApi() : api), [api]);
  const [advice, setAdvice] = useState<Advice | null>(null);
  const [notice, tell] = useNotice();

  useEffect(() => {
    if (backend === null || games.length === 0) return;
    let wanted = true;
    backend.advice(-new Date().getTimezoneOffset() + 0).then(
      (answer) => wanted && setAdvice(answer),
      () => wanted && setAdvice(null),
    );
    return () => {
      wanted = false;
    };
  }, [backend, games]);

  if (backend === null || advice === null) return null;

  const { drive, free, kept_free, fits, too_big, makes_room } = advice;
  const several = fits.length > 1;
  const [this_, it] = makes_room.length > 1 ? ["these", "them"] : ["this", "it"];
  const first = makes_room.length > 0 ? too_big[0] : undefined;
  const others = first ? too_big.slice(1) : too_big;
  const open = ({ app_id, name }: Candidate) => tell(backend.show(app_id), `Asked Steam to open ${name}.`);
  return (
    <Drawer label={fits.length > 0 ? `Faster drive (${fits.length})` : "Faster drive"} title={`Games that would load faster from ${drive}`}>
      <StatusBadge status="experimental" />
      {fits.length > 0 && (
        <>
          <p className="muted">
            You play {several ? "these games now, and they are" : "this game now, and it is"} on a hard disk. {drive} is much faster and has room for {several ? "all of them" : "it"}:{" "}
            {formatBytes(free)} are free, and at least {formatBytes(kept_free)} stay free for Windows and for updates.
          </p>
          <Games of={fits} open={open} />
        </>
      )}
      {first && (
        <>
          <p className="muted">
            {fits.length > 0
              ? `${withSize(first)} would fit too if ${this_} left ${drive}.`
              : `You play ${withSize(first)} now, and it is on a hard disk. ${drive} is much faster, and it would fit there if ${this_} left.`}{" "}
            You have not played {it} for three months.
          </p>
          <Games of={makes_room} open={open} />
        </>
      )}
      {notice}
      <ol>
        <li>Press “Open in Steam”. If nothing opens, click the game in Steam with the right mouse button and choose Properties.</li>
        <li>
          Choose Installed Files, then Move install folder, then {drive}
          {first && `, or another drive for a game that makes room`}.
        </li>
        <li>When Steam is done, press “Scan for games” here. SUL moves nothing itself.</li>
      </ol>
      {others.length > 0 && (
        <p className="muted">
          No room on {drive} for {others.map(withSize).join(", ")}. The warm-up list can help where {others.length > 1 ? "they are" : "it is"}.
        </p>
      )}
    </Drawer>
  );
}

function Games({ of, open }: { of: Candidate[]; open: (game: Candidate) => void }) {
  return (
    <ul className="trust-list">
      {of.map((game) => (
        <li key={game.game_id} className="row">
          <button type="button" className="btn btn-ghost" aria-label={`Open ${game.name} in Steam`} onClick={() => open(game)}>
            Open in Steam
          </button>
          <strong>{game.name}</strong> <span className="muted">{describeCandidate(game)}</span>
        </li>
      ))}
    </ul>
  );
}
