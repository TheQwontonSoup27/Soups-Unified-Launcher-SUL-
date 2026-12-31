import { useEffect, useMemo, useState, useSyncExternalStore, type FormEvent } from "react";
import { Dialog } from "./Dialog";
import { Drawer } from "./Drawer";
import { FoldersController, tauriFoldersApi, type FolderView, type FoldersApi } from "../lib/folders";
import { ADULT, ADULT_MEANS } from "../lib/kinds";
import type { GameView } from "../lib/library";
import type { NewGamesController } from "../lib/newGames";

const describeGames = (n: number) => (n === 0 ? "No games found" : n === 1 ? "1 game found" : `${n} games found`);

/**
 * For the head of the library: the folders SUL searches because the owner said so. `api` is the backend to use; `undefined` means
 * the real one and `null` means none. `games` are the games the library lists: when they change, the folders are asked for again.
 * `finder` finds new games by itself, unless the owner says no here.
 * After a change `onChanged` has to scan. It gets the category of an added folder and whether it is for adults: the owner now wants to
 * see the games in it.
 */
export function FoldersPanel({
  api,
  games,
  scanning,
  finder,
  onChanged,
}: {
  api?: FoldersApi | null;
  games: GameView[];
  scanning: boolean;
  finder: NewGamesController;
  onChanged: (added?: Pick<FolderView, "kind" | "adult">) => void;
}) {
  const controller = useMemo(() => new FoldersController(api === undefined ? tauriFoldersApi() : api), [api]);
  const { folders, busy, error } = useSyncExternalStore(controller.subscribe, controller.getSnapshot, controller.getSnapshot);
  const { wanted } = useSyncExternalStore(finder.subscribe, finder.getSnapshot, finder.getSnapshot);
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
    onChanged({ kind, adult });
  };
  const takeOut = async (folder: FolderView) => {
    setLeaving(null);
    if (await controller.remove(folder.id)) onChanged();
  };

  return (
    <>
      <Drawer label={folders.length === 0 ? "Add a folder" : `Your folders (${folders.length})`} title="Folders with games">
        <p className="muted">
          Is a game missing? SUL finds games from stores and in the usual places by itself. For games in another folder, paste the path of that folder here: in File Explorer, click the folder with the
          right mouse button and choose “Copy as path”. One folder can hold many games. SUL only reads in it.
        </p>
        {finder.hasBackend && (
          <label>
            <input type="checkbox" checked={wanted} onChange={(e) => finder.want(e.target.checked)} /> Look for new games by itself, when SUL opens and when you come back to it
          </label>
        )}
        {error && (
          <p className="matrix-error" role="alert">
            {error}
          </p>
        )}
        <ul className="trust-list">
          {folders.map((f) => (
            <li key={f.id}>
              <code>{f.path}</code> <span className="tag">{f.kind}</span> {f.adult && <span className="tag tag-kind">{ADULT}</span>}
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
            Category of these games
            <input type="text" value={kind} placeholder="Puzzle games" onChange={(e) => setKind(e.target.value)} />
          </label>
          <label>
            <input type="checkbox" checked={adult} onChange={(e) => setAdult(e.target.checked)} /> {ADULT_MEANS}
          </label>
          <button type="submit" className="btn" disabled={busy || scanning}>
            Search this folder
          </button>
        </form>
      </Drawer>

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
    </>
  );
}
