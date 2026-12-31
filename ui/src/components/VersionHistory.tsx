import { useCallback, useEffect, useState } from "react";
import { Dialog } from "./Dialog";
import { StatusBadge } from "./StatusBadge";
import { useNotice } from "./useNotice";
import { dayOf } from "../lib/achievements";
import { useAttempt } from "../lib/attempt";
import { describeDay, type GameHours } from "../lib/hours";
import { ADULT } from "../lib/kinds";
import type { GameView } from "../lib/library";
import { cameSince, describeHere, describePlayed, describeVersion, runs, timeline, type GameNews, type Line, type Post, type Version, type VersionsApi } from "../lib/versions";

const IN_THE_DETAILS = "in the details of the game, under “About this game”";

/** Why there are no notes. */
const NO_NOTES = {
  no_key: "Update notes come from Steam. With a free key for IGDB, SUL can find out whether this game is on Steam, too. See Settings, Online.",
  left_out: `SUL looks games marked ${ADULT} up online only when you allow it in Settings, Online.`,
  not_yet: `SUL has not looked this game up online yet, so it does not know whether it is on Steam, too. You can let it do that ${IN_THE_DETAILS}.`,
  not_found: `SUL cannot tell which game on IGDB this is, so it does not know whether it is on Steam, too. You can say which one it is ${IN_THE_DETAILS}.`,
  not_on_steam: "IGDB knows no page of this game on Steam, and update notes come only from there.",
};

function nothingHere(updates: Post[], posts: Post[], older: number | null): string | null {
  if (posts.length === 0) return "Its makers have written nothing about it on Steam.";
  if (updates.length > 0) return null;
  return older !== null ? "None of the newest posts is about an update. “Show older” goes further back." : "None of the posts about this game seems to be about an update. All of them are under “All news”.";
}

/**
 * What changed in a game and when: what its makers wrote about its updates on Steam, and between that when a new version came to this
 * PC. Steam is asked as soon as this is shown, and never before.
 */
export function VersionHistory({ api, game, hours, onClose }: { api: VersionsApi; game: GameView; hours?: GameHours; onClose: () => void }) {
  const { id, name, steam_app_id: app } = game;
  const { busy, error, attempt } = useAttempt();
  const [seen, setSeen] = useState<Version[] | null>(null);
  const [news, setNews] = useState<GameNews | null>(null);
  const [all, setAll] = useState(false);
  const [notice, tell] = useNotice();

  const ask = useCallback(
    (until: number | null) =>
      attempt(async () => {
        const next = await api.news(id, until);
        setNews((now) => (until !== null && now?.state === "here" && next.state === "here" ? { ...next, posts: [...now.posts, ...next.posts] } : next));
      }),
    [api, id, attempt],
  );
  useEffect(() => {
    // Without them there are still the notes.
    api.seen(id).then(setSeen, () => {});
    void ask(null);
  }, [api, id, ask]);

  const here = news?.state === "here" ? news : null;
  const posts = here?.posts ?? [];
  const updates = posts.filter((post) => post.update);
  const older = here?.older ?? null;
  const entries = timeline(all ? posts : updates, seen ?? [], older);
  const newest = entries.find((entry) => "post" in entry);
  const nothing = here && !all && nothingHere(updates, posts, older);

  return (
    <Dialog
      wide
      title={`Version history of ${name}`}
      onClose={onClose}
      actions={
        <>
          {app !== null && (
            <button type="button" className="btn btn-ghost" onClick={() => tell(api.showInSteam(app), "Asked Steam to show what is new.")}>
              Show in Steam
            </button>
          )}
          <button type="button" className="btn" onClick={onClose}>
            Done
          </button>
        </>
      }
    >
      <div className="versions">
        <div>
          <StatusBadge status="experimental" /> {seen && describeHere(game, seen)} {hours && here && describePlayed(updates, hours, older)}
        </div>
        {here?.found && <div>This is what is written about “{here.found}” on Steam. Your edition can get an update on another day.</div>}
        {news?.state === "nowhere" && <div>{NO_NOTES[news.why]}</div>}
        {posts.length > 0 && (
          <div className="row" role="group" aria-label="What to show">
            {[false, true].map((every) => (
              <button key={String(every)} type="button" className="btn btn-ghost" aria-pressed={all === every} onClick={() => setAll(every)}>
                {every ? "All news" : "Updates"}
              </button>
            ))}
          </div>
        )}
        {nothing && <div>{nothing}</div>}
        {entries.length > 0 && (
          <ol className="timeline">
            {entries.map((entry) => (
              <li key={`${entry.at} ${"post" in entry ? entry.post.title : entry.version.name}`}>
                {"post" in entry ? (
                  <PostEntry post={entry.post} open={entry === newest} isNew={hours !== undefined && cameSince(entry.post, hours.last_day)} />
                ) : (
                  <>
                    <Day at={entry.at} /> <em>{describeVersion(game, entry.version, entry.first)}</em>
                  </>
                )}
              </li>
            ))}
          </ol>
        )}
        {error !== null && (
          <div className="matrix-error" role="alert">
            {error}
          </div>
        )}
        <p className="row">
          {news === null && error !== null && (
            <button type="button" className="btn" onClick={() => void ask(null)}>
              Try again
            </button>
          )}
          {older !== null && (
            <button type="button" className="btn" disabled={busy} onClick={() => void ask(older)}>
              Show older
            </button>
          )}
          <span role="status">{busy ? "Asking Steam…" : ""}</span>
        </p>
        {notice}
        {seen !== null && seen.length > 0 && (
          <div className="muted">
            {app !== null
              ? "Steam says when an update came to this PC, and SUL writes it down. Of the time before that, only the last one is known."
              : "A version is called here as its installer, its launcher or its folder calls it. SUL writes it down when it looks through this PC, so the day can be a little late."}
          </div>
        )}
      </div>
    </Dialog>
  );
}

const Day = ({ at }: { at: number }) => <time dateTime={dayOf(at)}>{describeDay(dayOf(at))}</time>;

/** One post. Its words are drawn only while it is open: there can be a hundred, and some are as long as a short story. */
function PostEntry({ post, open, isNew }: { post: Post; open: boolean; isNew: boolean }) {
  const [shown, setShown] = useState(open);
  return (
    <details open={shown} onToggle={(e) => setShown(e.currentTarget.open)}>
      <summary>
        <Day at={post.at} /> <strong>{post.title}</strong> {isNew && <span className="tag">New</span>}
      </summary>
      {shown && (
        <div className="post">
          {post.lines.length === 0 && <p className="muted">This one has no words, only pictures or a film.</p>}
          {runs(post.lines, (line) => line.spoiler).map((run, i) =>
            run[0]!.spoiler ? (
              <details key={i}>
                <summary>This gives something of the game away. Press to read it.</summary>
                <Lines lines={run} />
              </details>
            ) : (
              <Lines key={i} lines={run} />
            ),
          )}
        </div>
      )}
    </details>
  );
}

function Lines({ lines }: { lines: Line[] }) {
  return runs(lines, (line) => line.kind === "point").map((run, i) =>
    run[0]!.kind === "point" ? (
      <ul key={i}>
        {run.map((line, n) => (
          <li key={n} style={{ marginInlineStart: line.depth * 18 }}>
            {line.text}
          </li>
        ))}
      </ul>
    ) : (
      run.map((line, n) => (line.kind === "heading" ? <h4 key={`${i} ${n}`}>{line.text}</h4> : <p key={`${i} ${n}`}>{line.text}</p>))
    ),
  );
}
