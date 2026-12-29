import { useEffect, useMemo, useState, useSyncExternalStore, type FormEvent } from "react";
import { Dialog } from "./Dialog";
import { FoldersController, tauriFoldersApi, type FolderView, type FoldersApi } from "../lib/folders";
import { kindKey } from "../lib/kinds";
import type { GameView } from "../lib/library";

const describeGames = (n: number) => (n === 0 ? "No games found" : n === 1 ? "1 game found" : `${n} games found`);

/**
 * The folders SUL searches because the owner said so. `api` is the backend to use; `undefined` means the real one and `null`
 * means none. `games` are the games the library lists: when they change, the folders are asked for again. After a change
 * `onChanged` has to scan. It gets the kind of an added folder, whose games the owner now wants to see.
 */
export function FoldersPanel({ api, games, scanning, onChanged }: { api?: FoldersApi | null; games: GameView[]; scanning: boolean; onChanged: (kind?: string) => void }) {
  const controller = useMemo(() => new FoldersController(api === undefined ? tauriFoldersApi() : api), [api]);
  const { folders, busy, error } = useSyncExternalStore(controller.subscribe, controller.getSnapshot, controller.getSnapshot);
  const [path, setPath] = useState("");
  const [kind, setKind] = useState("");
  const [adult, setAdult] = useState(false);
  const [leaving, setLeaving] = useState<FolderView | null>(null);

  useEffect(() => {
    void controller.load();
  }, [controller, games]);

  if (!controller.hasBackend) return null;

  const fill = (folder: Pick<FolderView, "path" | "kind" | "adult">) => (setPath(folder.path), setKind(folder.kind), setAdult(folder.adult));
  const add = async (e: FormEvent) => {
    e.preventDefault();
    if (!(await controller.add(path, kind, adult))) return;
    fill({ path: "", kind: "", adult: false });
    onChanged(kindKey(kind, adult));
  };
  const takeOut = async (folder: FolderView) => {
    setLeaving(null);
    if (await controller.remove(folder.id)) onChanged();
  };

  return (
    <section className="card managed" aria-label="Folders with games">
      <details>
        <summary>{folders.length === 0 ? "Is a game missing? Add the folder it is in" : `Your folders with games (${folders.length})`}</summary>
        <p className="muted">
          SUL finds games from stores and in the usual places by itself. For games in another folder, paste the path of that folder here: in File Explorer, click the folder with the
          right mouse button and choose “Copy as path”. One folder can hold many games. SUL only reads in it.
        </p>
        {error && (
          <p className="matrix-error" role="alert">
            {error}
          </p>
        )}
        <ul className="trust-list">
          {folders.map((f) => (
            <li key={f.id}>
              <code>{f.path}</code> <span className="tag">{f.kind}</span> {f.adult && <span className="tag">18+</span>}
              <p className="muted">{describeGames(f.games)}</p>
              <div className="row">
                <button type="button" className="btn btn-ghost" aria-label={`Change ${f.path}`} onClick={() => fill(f)}>
                  Change
                </button>
                <button type="button" className="btn btn-ghost" disabled={busy || scanning} aria-label={`Take out ${f.path}`} onClick={() => setLeaving(f)}>
                  Take out…
                </button>
              </div>
            </li>
          ))}
        </ul>
        <form className="row" aria-label="Add a folder with games" onSubmit={(e) => void add(e)}>
          <label className="field">
            Folder
            <input type="text" value={path} placeholder="D:\My games" onChange={(e) => setPath(e.target.value)} />
          </label>
          <label className="field">
            Kind of games
            <input type="text" value={kind} placeholder="Puzzle games" onChange={(e) => setKind(e.target.value)} />
          </label>
          <label>
            <input type="checkbox" checked={adult} onChange={(e) => setAdult(e.target.checked)} /> For adults (18+): shown only while their button is pressed
          </label>
          <button type="submit" className="btn" disabled={busy || scanning}>
            Search this folder
          </button>
        </form>
      </details>

      {leaving && (
        <Dialog
          title="Take this folder out?"
          onClose={() => setLeaving(null)}
          actions={
            <>
              <button type="button" className="btn btn-ghost" onClick={() => setLeaving(null)}>
                Cancel
              </button>
              <button type="button" className="btn" onClick={() => void takeOut(leaving)}>
                Take out
              </button>
            </>
          }
        >
          <p>
            SUL will stop searching <code>{leaving.path}</code> and stop listing the games it found there. Nothing on the drive is deleted, moved or changed. SUL forgets what you
            ticked for these games under Compatibility.
          </p>
        </Dialog>
      )}
    </section>
  );
}
