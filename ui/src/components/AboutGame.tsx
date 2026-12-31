import { useEffect, useId, useMemo, useState, useSyncExternalStore, type ReactNode } from "react";
import { WhichGame } from "./WhichGame";
import type { GameView } from "../lib/library";
import { OnlineController, called, describeLookUp, type OnlineGame } from "../lib/online";
import { factsOf, tauriStorePageApi, type StorePage, type StorePageApi } from "../lib/storePage";
import { StatusBadge } from "./StatusBadge";

/** A page on which Steam says nothing is as good as none. */
const something = (page: StorePage | null): StorePage | null => (page !== null && (page.about !== null || page.tags.length > 0 || factsOf(page).length > 0) ? page : null);

/**
 * In the details of a game: what kind of game it is, whether and how many can play it together, and so on. A game of Steam has a page in
 * Steam, of which Steam keeps a copy on this PC; `api` is the backend for that (`undefined` means the real one and `null` means none).
 * What that does not say is what IGDB says, if the owner lets SUL ask there: that is `online`, the app's one controller for it.
 * `onChoose` comes when the owner says which game on IGDB it is. It can turn out to be for adults then.
 */
export function AboutGame({ game, api, online, onChoose }: { game: GameView; api?: StorePageApi | null; online?: OnlineController; onChoose?: () => void }) {
  const { id, steam_app_id: app } = game;
  const backend = useMemo(() => (api === undefined ? tauriStorePageApi() : api), [api]);
  const internet = useMemo(() => online ?? new OnlineController(null), [online]);
  const { view, news } = useSyncExternalStore(internet.subscribe, internet.getSnapshot, internet.getSnapshot);
  const [steam, setSteam] = useState<StorePage | null>(null);
  const [found, setFound] = useState<OnlineGame | null>(null);
  const [asks, setAsks] = useState(false);
  const title = useId();

  // Without an answer the page keeps what it knew.
  useEffect(() => {
    if (backend !== null && app !== null)
      backend.of(id).then(
        (page) => setSteam(something(page)),
        () => {},
      );
  }, [backend, id, app]);
  useEffect(() => {
    internet.of(id).then(setFound, () => {});
  }, [internet, id, news]);

  const igdb = found?.state === "known" ? found.page : null;
  const why = found?.state === "not_asked" ? found.why : null;
  if (steam === null && (found === null || why === "left_out")) return null;

  const about = steam?.about ?? igdb?.about;
  const tags = steam && steam.tags.length > 0 ? steam.tags : (igdb?.kinds ?? []);
  const facts = factsOf(steam, igdb);
  const offered = found?.state === "several" ? found.hits : [];
  const choose = async (igdbId: number | null) => {
    onChoose?.();
    await internet.choose(id, igdbId);
    setAsks(false);
  };
  const which = <WhichGame place="IGDB" game={game} offered={offered} search={internet.search} choose={choose} none="It is not on IGDB" cover={internet.smallCover} />;

  const source = [
    igdb && `This is ${steam ? "what Steam keeps on this PC, and " : ""}what IGDB says about ${called(igdb)}.`,
    steam && !igdb && "This is what Steam keeps on this PC. Steam itself does not say how many can play.",
    steam && !about && "Open the game’s page in your Steam library once: then its description is here, too, and the number of players if that names one.",
    why === "no_key" &&
      (steam
        ? "SUL can look that up on the internet: see Settings, Online."
        : "SUL can look this game up on the internet: how many can play it, what kind of game it is, a few sentences and pictures. See Settings, Online."),
  ].filter(Boolean);

  /** What there is to do about IGDB. */
  const toDo = (): ReactNode => {
    if (asks) return which;
    switch (found?.state) {
      case "known":
        return <Button label="Not this game?" onPress={() => setAsks(true)} />;
      case "several":
        return (
          <>
            <p>{offered.length === 1 ? "IGDB has one game that this can be. Is it this one?" : "IGDB has more than one game that this can be. Which one is it?"}</p>
            {which}
          </>
        );
      case "unknown":
        return (
          <>
            <p className="muted">IGDB does not know a game with this name.</p>
            {which}
          </>
        );
      case "none_of_these":
        return (
          <>
            <p className="muted">You said that this game is not on IGDB.</p>
            <Button label="Look for it again" onPress={() => setAsks(true)} />
          </>
        );
    }
    if (why !== "not_yet") return null;
    return (
      <>
        <p className="muted">SUL has not looked this game up yet. {describeLookUp(view?.progress ?? { state: "idle" })}</p>
        {view?.progress.state !== "looking" && <Button label="Look it up now" onPress={() => void internet.lookUp(false)} />}
      </>
    );
  };

  return (
    <section className="about-game" aria-labelledby={title}>
      <h4>
        <span id={title}>About this game</span> <StatusBadge status="experimental" />
      </h4>
      {about && <p>{about}</p>}
      {tags.length > 0 && (
        <ul className="tag-list" aria-label="What kind of game it is">
          {tags.map((tag) => (
            <li key={tag} className="tag">
              {tag}
            </li>
          ))}
        </ul>
      )}
      {facts.length > 0 && (
        <dl>
          {facts.map(([name, what]) => (
            <div key={name}>
              <dt>{name}</dt>
              <dd>{what}</dd>
            </div>
          ))}
        </dl>
      )}
      {source.length > 0 && <p className="muted">{source.join(" ")}</p>}
      {toDo()}
    </section>
  );
}

function Button({ label, onPress }: { label: string; onPress: () => void }) {
  return (
    <button type="button" className="btn btn-ghost" onClick={onPress}>
      {label}
    </button>
  );
}
