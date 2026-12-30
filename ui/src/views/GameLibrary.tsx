import { useEffect, useMemo, useSyncExternalStore } from "react";
import { MOCK_CAPABILITIES, STATUS_HELP, STATUS_ORDER, weakestStatus } from "../capabilities";
import { AboutGame } from "../components/AboutGame";
import { Achievements } from "../components/Achievements";
import { CategoryChips } from "../components/CategoryChips";
import { Crashes } from "../components/Crashes";
import { FastDrive } from "../components/FastDrive";
import { FoldersPanel } from "../components/FoldersPanel";
import { GameDetailPanel } from "../components/GameDetailPanel";
import { GameLibraryGrid } from "../components/GameLibraryGrid";
import { KindChips } from "../components/KindChips";
import { StatusBadge } from "../components/StatusBadge";
import { ManagedBuildsPanel } from "../components/ManagedBuildsPanel";
import { NewVersion } from "../components/NewVersion";
import { PlayPanel } from "../components/PlayPanel";
import { WarmList } from "../components/WarmList";
import { WhichProgram } from "../components/WhichProgram";
import { CatalogueController, applyCategory, categoriesAmong, categoriesOf, filterSummary, findCategory, tauriCatalogueApi, type CatalogueApi } from "../lib/catalogue";
import type { Covers } from "../lib/covers";
import { tauriCrashesApi, useCrashes, type CrashesApi } from "../lib/crashes";
import type { FastDriveApi } from "../lib/fastDrive";
import type { FoldersApi } from "../lib/folders";
import { HoursController } from "../lib/hours";
import { useKind } from "../lib/kinds";
import { LOOK_MS, LibraryController, PLAY_POLL_MS, filterGames, tauriLibraryApi, type LibraryApi } from "../lib/library";
import type { ManagerApi } from "../lib/manager";
import type { NewVersionApi } from "../lib/newVersion";
import type { PlayApi } from "../lib/playing";
import type { StorePageApi } from "../lib/storePage";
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
 * `storeApi` the one of what Steam's store says there and `crashesApi` the one of the crashes, treated the same way. `hours` and
 * `covers` are the app's one controller of the hours and its one store of the pictures; without them the cards say nothing about
 * hours and have no picture.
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
  hours,
  covers,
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
  hours?: HoursController;
  covers?: Covers;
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
  const crashed = useCrashes(windows, state.games);
  const kinds = useKind(state.games);
  const categories = useMemo(() => categoriesAmong(cat.view, kinds.shown), [cat.view, kinds.shown]);
  const category = findCategory(categories, cat.selected)?.name ?? null;
  const shown = useMemo(() => applyCategory(filterGames(kinds.shown, query), categories, category), [kinds.shown, query, categories, category]);
  const summary = state.games.length > 0 ? filterSummary(query, category, shown.length, kinds.shown.length) : null;
  const leftOut = shown.length === 0 && query.trim() !== "" && kinds.hidden.length > 0 ? " Games marked 18+ are searched only while their button is pressed." : "";

  useEffect(() => {
    void controller.load();
  }, [controller]);

  // These depend on which games the library has, so ask again when that set changes (a scan, or the first load).
  const gameIds = state.games.map((g) => g.id).join("\n");
  useEffect(() => {
    void catalogue.load();
    void warm.load();
  }, [catalogue, warm, gameIds]);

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

  return (
    <>
      <header className="page-header library-head">
        <h1>Game Library</h1>
        <WarmList games={kinds.named} warm={{ controller: warm, state: warmState }} catalogue={{ controller: catalogue, view: cat.view }} />
        <FastDrive api={fastDriveApi === undefined && api !== undefined ? null : fastDriveApi} games={state.games} />
        <FoldersPanel
          api={foldersApi === undefined && api !== undefined ? null : foldersApi}
          games={state.games}
          scanning={state.scanning}
          onChanged={(kind) => void controller.scan().then(() => kind !== undefined && kinds.choose(kind))}
        />
        <button type="button" className="btn" disabled={!controller.hasBackend || state.scanning} aria-busy={state.scanning} onClick={() => void controller.scan()}>
          {state.scanning ? "Scanning…" : "Scan for games"}
        </button>
        <p role="status">
          {!controller.hasBackend
            ? "Browser preview: scanning needs the desktop app, so no games are listed."
            : state.scanning
              ? "Scanning the registry, Steam libraries, drives and your folders…"
              : summary !== null
                ? summary + leftOut
                : (state.scanSummary ??
                  (state.loaded && state.games.length === 0
                    ? "No games yet. Scan to find the ones installed on this computer."
                    : "Scans only read: nothing is installed, moved or changed."))}
        </p>
        <KindChips {...kinds} />
        <CategoryChips view={categories} selected={category} total={kinds.shown.length} onSelect={(c) => catalogue.select(c)} />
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
        covers={covers}
        catalogue={
          catalogue.hasBackend
            ? {
                categoriesOf: (id) => categoriesOf(cat.view, id),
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
                    newVersion={<NewVersion api={newVersionApi === undefined && api !== undefined ? null : newVersionApi} game={game} hours={played.get(game.id)} />}
                    about={<AboutGame api={storeApi === undefined && api !== undefined ? null : storeApi} game={game} />}
                    achievements={<Achievements hours={time} gameId={game.id} tally={tallies[game.id]} />}
                    onNewPicture={() => covers?.again(game.id)}
                  />
                ),
              }
            : undefined
        }
      />

      <WhichProgram controller={controller} state={state} />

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
