import { useCallback, useEffect, useMemo, useState, useSyncExternalStore } from "react";
import { MOCK_CAPABILITIES, STATUS_HELP, STATUS_ORDER, weakestStatus } from "../capabilities";
import { AboutGame } from "../components/AboutGame";
import { Achievements } from "../components/Achievements";
import { CategoryChips } from "../components/CategoryChips";
import { ChoosePicture } from "../components/ChoosePicture";
import { Crashes } from "../components/Crashes";
import { FastDrive } from "../components/FastDrive";
import { FoldersPanel } from "../components/FoldersPanel";
import { GameCategories } from "../components/GameCategories";
import { GameDetailPanel } from "../components/GameDetailPanel";
import { GameLibraryGrid } from "../components/GameLibraryGrid";
import { KindChips } from "../components/KindChips";
import { StatusBadge } from "../components/StatusBadge";
import { VersionHistory } from "../components/VersionHistory";
import { ManagedBuildsPanel } from "../components/ManagedBuildsPanel";
import { NewVersion } from "../components/NewVersion";
import { PlayPanel } from "../components/PlayPanel";
import { WarmList } from "../components/WarmList";
import { WhichProgram } from "../components/WhichProgram";
import { CatalogueController, tauriCatalogueApi, type CatalogueApi } from "../lib/catalogue";
import { FAVORITES, filterSummary, has, isCategory, isFavorites, useCategories, whoSays } from "../lib/categories";
import type { Covers } from "../lib/covers";
import { tauriCrashesApi, useCrashes, type CrashesApi } from "../lib/crashes";
import type { FastDriveApi } from "../lib/fastDrive";
import type { FoldersApi } from "../lib/folders";
import { HoursController } from "../lib/hours";
import { ADULT, isAdult, useKind } from "../lib/kinds";
import { LOOK_MS, LibraryController, PLAY_POLL_MS, filterGames, tauriLibraryApi, type GameView, type LibraryApi } from "../lib/library";
import type { ManagerApi } from "../lib/manager";
import { NewGamesController } from "../lib/newGames";
import type { NewVersionApi } from "../lib/newVersion";
import { OnlineController, type Cards } from "../lib/online";
import { tauriPicturesApi, type PicturesApi } from "../lib/pictures";
import type { PlayApi } from "../lib/playing";
import { tauriStorePageApi, type StorePageApi } from "../lib/storePage";
import { tauriVersionsApi, type VersionsApi } from "../lib/versions";
import { WARM_POLL_MS, WarmController, tauriWarmApi, type WarmApi } from "../lib/warm";
import type { Status } from "../types";

const PLANNED_GAMES = [...new Set(MOCK_CAPABILITIES.map((c) => c.game))];

/** A game's headline status is the weakest status among its capabilities (never overclaim). */
function headline(game: string): Status {
  return weakestStatus(MOCK_CAPABILITIES.filter((c) => c.game === game).map((c) => c.status));
}

/**
 * `api` is the backend to use; `undefined` means the real one, `null` means none (a plain browser,
 * or a test), in which case the page explains that scanning needs the desktop app. `query` is what is
 * typed in the sidebar's search box: only the games that match it are shown. `managerApi` is the backend of the
 * folders-and-builds panel and `playApi` the backend of the Play panel; when a test hands the page a fake library
 * backend and no manager or play backend, that panel gets none rather than reaching for the real one. `catalogueApi` is the
 * backend of the categories and the game details, `warmApi` the one of the warm-up, `fastDriveApi` the one of the advice about the
 * fast drive, `foldersApi` the one of the folders the owner added, `newVersionApi` the one of the new versions in the details,
 * `storeApi` the one of what Steam's store says, `crashesApi` the one of the crashes and `picturesApi` the one of the pictures that a
 * game can have, treated the same way. `hours`, `covers`, `online` and `newGames` are the app's one controller of the hours, its one
 * store of the pictures on the cards, its one controller for looking games up and the one that finds new games by itself; without them
 * the cards say nothing about hours and have no picture, nothing is known from the internet and only a scan finds games.
 */
export default function GameLibrary({
  api,
  managerApi,
  playApi,
  catalogueApi,
  warmApi,
  fastDriveApi,
  foldersApi,
  newVersionApi,
  storeApi,
  crashesApi,
  picturesApi,
  versionsApi,
  hours,
  covers,
  online,
  newGames,
  query = "",
}: {
  api?: LibraryApi | null;
  managerApi?: ManagerApi | null;
  playApi?: PlayApi | null;
  catalogueApi?: CatalogueApi | null;
  warmApi?: WarmApi | null;
  fastDriveApi?: FastDriveApi | null;
  foldersApi?: FoldersApi | null;
  newVersionApi?: NewVersionApi | null;
  storeApi?: StorePageApi | null;
  crashesApi?: CrashesApi | null;
  picturesApi?: PicturesApi | null;
  versionsApi?: VersionsApi | null;
  hours?: HoursController;
  covers?: Covers;
  online?: OnlineController;
  newGames?: NewGamesController;
  query?: string;
}) {
  const controller = useMemo(() => new LibraryController(api === undefined ? tauriLibraryApi() : api), [api]);
  const state = useSyncExternalStore(controller.subscribe, controller.getSnapshot, controller.getSnapshot);
  const catalogue = useMemo(() => new CatalogueController(catalogueApi === undefined ? (api === undefined ? tauriCatalogueApi() : null) : catalogueApi), [catalogueApi, api]);
  const cat = useSyncExternalStore(catalogue.subscribe, catalogue.getSnapshot, catalogue.getSnapshot);
  const warm = useMemo(() => new WarmController(warmApi === undefined ? (api === undefined ? tauriWarmApi() : null) : warmApi), [warmApi, api]);
  const warmState = useSyncExternalStore(warm.subscribe, warm.getSnapshot, warm.getSnapshot);
  const time = useMemo(() => hours ?? new HoursController(null), [hours]);
  const { view: timeView, tallies } = useSyncExternalStore(time.subscribe, time.getSnapshot, time.getSnapshot);
  const played = useMemo(() => new Map(timeView && [...timeView.games, ...timeView.programs, ...timeView.marked].map((g) => [g.id, g])), [timeView]);
  const windows = useMemo(() => (crashesApi === undefined ? (api === undefined ? tauriCrashesApi() : null) : crashesApi), [crashesApi, api]);
  // What depends only on which games there are is asked for again when that changes: with a scan, or the first load.
  const gameIds = state.games.map((g) => g.id).join("\n");
  const crashed = useCrashes(windows, gameIds);
  const store = useMemo(() => (storeApi === undefined ? (api === undefined ? tauriStorePageApi() : null) : storeApi), [storeApi, api]);
  const pictures = useMemo(() => (picturesApi === undefined ? (api === undefined ? tauriPicturesApi() : null) : picturesApi), [picturesApi, api]);
  /** The game that gets another picture. */
  const [pictured, setPictured] = useState<GameView | null>(null);
  const closePictures = useCallback(() => setPictured(null), []);
  const newPicture = useCallback(() => pictured && covers?.again(pictured.id), [covers, pictured]);
  const history = useMemo(() => (versionsApi === undefined ? (api === undefined ? tauriVersionsApi() : null) : versionsApi), [versionsApi, api]);
  /** The game whose version history is open. */
  const [told, setTold] = useState<GameView | null>(null);
  const closeHistory = useCallback(() => setTold(null), []);
  const [steam, setSteam] = useState<Record<string, string[]>>({});
  const internet = useMemo(() => online ?? new OnlineController(null), [online]);
  const { news } = useSyncExternalStore(internet.subscribe, internet.getSnapshot, internet.getSnapshot);
  const [igdb, setIgdb] = useState<Cards>({ kinds: {}, unclear: [] });
  const who = useMemo(() => {
    // What Steam's players call a game is known better than what IGDB calls it. But they did not name each one.
    const named = Object.entries(steam).filter(([, words]) => words.length > 0);
    return whoSays(cat.view, { ...igdb.kinds, ...Object.fromEntries(named) });
  }, [cat.view, igdb, steam]);
  const kinds = useKind(state.games);
  const choice = useCategories(kinds.shown, who, kinds.kind);
  const shown = useMemo(() => filterGames(choice.shown, query, who.all), [choice.shown, query, who]);
  const summary = state.games.length > 0 ? filterSummary(query, choice.chosen, shown.length, kinds.shown.length) : null;
  const leftOut = shown.length === 0 && query.trim() !== "" && kinds.hidden.length > 0 ? " Games marked NSFW are searched only while their button is pressed." : "";

  useEffect(() => {
    void controller.load();
  }, [controller]);

  const finder = useMemo(() => newGames ?? new NewGamesController(null), [newGames]);
  const look = useSyncExternalStore(finder.subscribe, finder.getSnapshot, finder.getSnapshot);
  useEffect(() => {
    if (look.news > 0) void controller.renew(finder.take());
  }, [controller, finder, look.news]);

  useEffect(() => {
    void catalogue.load();
    void warm.load();
    // Without Steam's words there are still the owner's.
    void store?.tags().then(setSteam, () => {});
  }, [catalogue, warm, store, gameIds]);

  // What SUL found can make a game one for adults. The page has to know that before it says what kind of game it is.
  useEffect(() => {
    const listed = news > 0 ? controller.freshen() : Promise.resolve();
    void listed.then(internet.cards).then(setIgdb, () => {});
  }, [controller, internet, news]);

  // The list is read again after each look-up, so what came into it meanwhile is looked up then.
  useEffect(() => void internet.lookUpNew(state.games), [internet, state.games]);

  // A scan can also have changed what a game is called and whether it is for adults. And a game that has ended was played.
  useEffect(() => {
    if (state.loaded) void time.load();
  }, [time, state.loaded, state.games, state.running]);

  // A game can also be started without SUL.
  const playing = state.running.length > 0;
  useEffect(() => {
    const look = () => void controller.poll();
    const timer = setInterval(look, playing ? PLAY_POLL_MS : LOOK_MS);
    window.addEventListener("focus", look);
    return () => {
      clearInterval(timer);
      window.removeEventListener("focus", look);
    };
  }, [controller, playing]);

  const warming = warmState.now.state === "reading";
  useEffect(() => {
    if (!warming) return;
    const timer = setInterval(() => void warm.poll(), WARM_POLL_MS);
    return () => clearInterval(timer);
  }, [warm, warming]);

  /** Put a game in a category or take it out, or mark it as NSFW or no longer. The game stays on the page until the next button. */
  const change = (gameId: string, name: string, on: boolean) => {
    choice.hold(gameId);
    if (isAdult(name)) {
      kinds.hold(gameId);
      void controller.markAdult(gameId, on);
    } else void catalogue.tag(gameId, [name], on);
  };
  const add = async (gameId: string, names: string[]) => {
    const others = names.filter((name) => !isAdult(name));
    const marks = others.length < names.length;
    if (marks) change(gameId, ADULT, true);
    return (marks && others.length === 0) || catalogue.add(others);
  };
  const press = (name: string | null) => {
    kinds.choose(kinds.kind);
    choice.press(name);
  };

  return (
    <>
      <header className="page-header library-head">
        <h1>Game Library</h1>
        {catalogue.hasBackend && state.games.length > 0 && (
          <button type="button" className="btn btn-ghost star" aria-pressed={choice.favorites.pressed} onClick={() => press(FAVORITES)}>
            Favorites ({choice.favorites.left})
          </button>
        )}
        <WarmList games={kinds.named} warm={{ controller: warm, state: warmState }} catalogue={{ controller: catalogue, view: cat.view }} />
        <FastDrive api={fastDriveApi === undefined && api !== undefined ? null : fastDriveApi} games={state.games} />
        <p role="status">
          {!controller.hasBackend
            ? "Browser preview: scanning needs the desktop app, so no games are listed."
            : state.scanning
              ? "Scanning the registry, Steam libraries, drives and your folders…"
              : summary !== null
                ? summary + leftOut
                : look.slow
                  ? state.games.length === 0
                    ? "Looking for the games on this computer…"
                    : "Looking for new games…"
                  : (state.scanSummary ??
                    (state.loaded && state.games.length === 0
                      ? "No games yet. Scan to find the ones installed on this computer."
                      : "Scans only read: nothing is installed, moved or changed."))}
        </p>
        <FoldersPanel
          api={foldersApi === undefined && api !== undefined ? null : foldersApi}
          games={state.games}
          scanning={state.scanning}
          finder={finder}
          onChanged={(added) =>
            void controller.scan().then(() => {
              if (!added) return;
              kinds.choose(added.adult ? ADULT : null);
              choice.only(added.kind);
            })
          }
        />
        <button type="button" className="btn" disabled={!controller.hasBackend || state.scanning} aria-busy={state.scanning} onClick={() => void controller.scan()}>
          {state.scanning ? "Scanning…" : "Scan for games"}
        </button>
        <KindChips
          {...kinds}
          choose={(kind) => {
            kinds.choose(kind);
            if (kind === null) choice.press(null);
          }}
        />
        {catalogue.hasBackend && state.games.length > 0 && (
          <CategoryChips
            key={kinds.kind}
            choice={{ ...choice, press }}
            games={filterGames(kinds.shown, query, who.all)}
            named={kinds.named}
            who={who}
            onChange={change}
          />
        )}
      </header>
      {state.error && (
        <p className="card matrix-error" role="alert">
          {state.error}
        </p>
      )}

      {cat.error && (
        <p className="card matrix-error" role="alert">
          {cat.error}
        </p>
      )}

      <GameLibraryGrid
        state={{ ...state, games: shown }}
        actions={controller}
        warm={{ controller: warm, state: warmState }}
        hours={played}
        tallies={tallies}
        crashed={crashed}
        unclear={igdb.unclear}
        covers={covers}
        catalogue={
          catalogue.hasBackend
            ? {
                categoriesOf: (game) => {
                  const own = who.own(game);
                  return { own: own.filter(isCategory), steam: who.itself(game).filter((name) => !has(own, name)) };
                },
                isFavorite: (game) => who.given(game).some(isFavorites),
                onFavorite: (game, on) => change(game.id, FAVORITES, on),
                openId: cat.openId,
                onToggleDetails: (game) => void catalogue.open(game.id),
                panel: (game) => (
                  <GameDetailPanel
                    key={game.id}
                    controller={catalogue}
                    state={cat}
                    name={game.name}
                    hours={played.get(game.id)}
                    running={state.running.includes(game.id)}
                    onChooseProgram={game.present && game.steam_app_id === null ? () => controller.choose(game) : undefined}
                    crashes={<Crashes api={windows} game={game} found={crashed.get(game.id)} hours={played.get(game.id)} />}
                    newVersion={
                      <NewVersion api={newVersionApi === undefined && api !== undefined ? null : newVersionApi} game={game} hours={played.get(game.id)} onWhatIsNew={history ? () => setTold(game) : undefined} />
                    }
                    about={
                      <AboutGame
                        api={store}
                        game={game}
                        online={internet}
                        onChoose={() => {
                          choice.hold(game.id);
                          kinds.hold(game.id);
                        }}
                      />
                    }
                    achievements={<Achievements hours={time} gameId={game.id} tally={tallies[game.id]} />}
                    categories={
                      <GameCategories
                        game={game}
                        given={cat.detail?.categories ?? []}
                        games={kinds.named}
                        who={who}
                        onAdd={(names) => add(game.id, names)}
                        onPress={(name, on) => change(game.id, name, on)}
                      />
                    }
                    onChangePicture={pictures ? () => setPictured(game) : undefined}
                    onVersions={history ? () => setTold(game) : undefined}
                  />
                ),
              }
            : undefined
        }
      />

      <WhichProgram controller={controller} state={state} />
      {pictures && pictured && <ChoosePicture api={pictures} game={pictured} onNew={newPicture} onClose={closePictures} />}
      {history && told && <VersionHistory api={history} game={told} hours={played.get(told.id)} onClose={closeHistory} />}

      <section className="card">
        <p className="eyebrow">Your library, builds and mods</p>
        <h2>Keep every game version under control.</h2>
        <p className="muted">Original installs stay untouched. Changes are isolated, logged and reversible.</p>
        <p className="muted">One interface; game-specific capabilities are clearly labelled. Emulated game profiles and the news feed are not built yet.</p>
      </section>

      <ManagedBuildsPanel api={managerApi === undefined && api !== undefined ? null : managerApi} games={kinds.named} hidden={kinds.hidden} />

      <PlayPanel api={playApi === undefined && api !== undefined ? null : playApi} games={kinds.named} hidden={kinds.hidden} />

      <section className="card">
        <h3>Planned game adapters</h3>
        <p className="muted">Development data: nothing has been tested yet.</p>
        <div className="game-grid">
          {PLANNED_GAMES.map((g) => (
            <article className="card game" key={g}>
              <h3>{g}</h3>
              <StatusBadge status={headline(g)} />
            </article>
          ))}
        </div>
      </section>

      <section className="card">
        <h3>Capability status</h3>
        <dl className="legend">
          {STATUS_ORDER.map((s) => (
            <div key={s}>
              <dt>
                <StatusBadge status={s} />
              </dt>
              <dd>{STATUS_HELP[s]}</dd>
            </div>
          ))}
        </dl>
      </section>
    </>
  );
}
