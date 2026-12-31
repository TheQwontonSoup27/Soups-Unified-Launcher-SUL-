import { useCallback, useEffect, useMemo, useRef, useState, type ReactNode } from "react";
import { Cover } from "./Cover";
import { Dialog } from "./Dialog";
import { FanArt } from "./FanArt";
import { Covers } from "../lib/covers";
import { ADULT } from "../lib/kinds";
import { messageOf, type GameView } from "../lib/library";
import { MOST_BYTES, type PicturesApi, type PicturesView, type Tile, type Which } from "../lib/pictures";

const CAPTIONS = { upright: "Upright", wide: "Wide", background: "Background", cover: "Cover", artwork: "Artwork", screenshot: "Screenshot" };

/** Why there are no pictures from IGDB. */
const NOTHING_ONLINE = {
  here: "",
  no_key: "With a free key for IGDB, the official pictures of this game are here, too. See Settings, Online.",
  left_out: `SUL looks games marked ${ADULT} up online only when you allow it in Settings, Online.`,
  unclear: "SUL cannot tell which game on IGDB this is. Choose it in the details of the game, and its official pictures are here.",
  nothing: "SUL knows of no pictures of this game on IGDB.",
};

const others = (n: number) => (n === 1 ? "1 file in the folder is no picture that SUL can show." : `${n} files in the folder are no pictures that SUL can show.`);

/**
 * The owner gives a game another picture: one that Steam or IGDB has, fan art, or one of their own, which they add here, paste, or put
 * into the folder of the game. `onNew` comes when the game has another one.
 */
export function ChoosePicture({ api, game, onNew, onClose }: { api: PicturesApi; game: GameView; onNew: () => void; onClose: () => void }) {
  const { id, name } = game;
  const [view, setView] = useState<PicturesView | null>(null);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const file = useRef<HTMLInputElement>(null);
  const small = useMemo(() => new Covers({ cover: (which) => api.small(id, JSON.parse(which) as Which | null) }), [api, id]);
  useEffect(() => () => small.drop(), [small]);

  /** Goes up with every change, so that an answer from before it does not count any more. */
  const changes = useRef(0);
  const changing = useRef(false);

  // The owner can have put pictures into the folder while another window was in front.
  useEffect(() => {
    const look = () => {
      if (changing.current) return;
      const before = changes.current;
      api.of(id).then(
        (now) => before === changes.current && setView(now),
        (e) => setError(messageOf(e)),
      );
    };
    look();
    window.addEventListener("focus", look);
    return () => window.removeEventListener("focus", look);
  }, [api, id]);

  const change = useCallback(
    async (work: () => Promise<PicturesView>) => {
      if (changing.current) return;
      changing.current = true;
      changes.current++;
      setBusy(true);
      setError(null);
      try {
        setView(await work());
        onNew();
      } catch (e) {
        setError(messageOf(e));
      }
      changing.current = false;
      setBusy(false);
    },
    [onNew],
  );
  const add = useCallback(
    (picture: File) =>
      change(async () => {
        if (picture.size > MOST_BYTES) throw new Error("This picture is larger than 20 MB. SUL shows none that large.");
        return api.add(id, await picture.arrayBuffer());
      }),
    [api, id, change],
  );
  useEffect(() => {
    const onPaste = (e: ClipboardEvent) => {
      const picture = [...(e.clipboardData?.files ?? [])].find((one) => one.type.startsWith("image/"));
      if (picture) void add(picture);
      else if (!(e.target instanceof HTMLInputElement)) setError("What you copied is not a picture.");
    };
    window.addEventListener("paste", onPaste);
    return () => window.removeEventListener("paste", onPaste);
  }, [add]);

  const tile = (which: Which | null, caption: string, called?: string, title?: string) => {
    const key = JSON.stringify(which);
    return (
      <button
        key={key}
        type="button"
        className="picture"
        aria-pressed={key === JSON.stringify(view?.chosen)}
        aria-label={called}
        title={title}
        disabled={busy}
        onClick={() => void change(() => api.use(id, which))}
      >
        {which === null && view?.automatic === null ? (
          <span className="cover" aria-hidden="true">
            {[...name][0]}
          </span>
        ) : (
          <Cover covers={small} gameId={key} name="?" />
        )}
        {caption && <small>{caption}</small>}
      </button>
    );
  };
  const from = (...places: Which["from"][]) => (view?.tiles ?? []).filter(({ which }) => places.includes(which.from));
  const offered = ({ which, shows }: Tile) => tile(which, shows === null ? "" : CAPTIONS[shows]);

  return (
    <Dialog
      wide
      title={`Picture of ${name}`}
      onClose={onClose}
      actions={
        <button type="button" className="btn" onClick={onClose}>
          Done
        </button>
      }
    >
      <div className="pictures">
        <div className="row">
          <button type="button" className="btn" disabled={busy} onClick={() => file.current?.click()}>
            Add a picture…
          </button>
          <button type="button" className="btn btn-ghost" onClick={() => void api.openFolder(id).catch((e) => setError(messageOf(e)))}>
            Open the folder
          </button>
          <span role="status">{busy ? "One moment…" : ""}</span>
          <input
            ref={file}
            type="file"
            accept="image/png,image/jpeg,image/webp"
            hidden
            onChange={(e) => {
              const picture = e.target.files?.[0];
              if (picture) void add(picture);
              e.target.value = "";
            }}
          />
        </div>
        {error !== null && (
          <p className="matrix-error" role="alert">
            {error}
          </p>
        )}
        <p className="muted">
          Add a PNG, JPEG or WebP picture of up to 20 MB. Or copy a picture anywhere and press Ctrl+V here, or put pictures into the folder: they are here when you come back.
          {view !== null && view.others > 0 && ` ${others(view.others)}`}
        </p>
        {view !== null && (
          <>
            <Group title="Automatic">{tile(null, view.automatic === null ? "None" : view.automatic === "steam" ? "From Steam" : "From IGDB")}</Group>
            <Group title="Yours">
              {from("own", "elsewhere").map(({ which }, n) => tile(which, "", `Your picture ${n + 1}`, which.from === "own" ? which.file : undefined))}
            </Group>
            <Group title="From Steam">{from("steam").map(offered)}</Group>
            <Group title="From IGDB">{from("igdb").map(offered)}</Group>
            {NOTHING_ONLINE[view.online] && <p className="muted">{NOTHING_ONLINE[view.online]}</p>}
            <FanArt api={api} game={game} kept={view.tiles.flatMap(({ which }) => (which.from === "fan_art" ? [which.id] : []))} tile={tile} />
          </>
        )}
      </div>
    </Dialog>
  );
}

/** Pictures from one place, or nothing when there are none. */
function Group({ title, children }: { title: string; children: ReactNode }) {
  if (Array.isArray(children) && children.length === 0) return null;
  return (
    <div role="group" aria-label={title}>
      <h4>{title}</h4>
      <div className="tiles">{children}</div>
    </div>
  );
}
