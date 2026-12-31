import { useCallback, useEffect, useMemo, useState } from "react";
import { BackgroundLayer } from "./components/BackgroundLayer";
import { Splash } from "./components/Splash";
import Sidebar from "./components/Sidebar";
import { TitleBar } from "./components/TitleBar";
import { getAppInfo, type AppInfo } from "./lib/backend";
import { Covers, tauriCoversApi } from "./lib/covers";
import { HoursController, tauriHoursApi } from "./lib/hours";
import { NewGamesController, tauriNewGamesApi } from "./lib/newGames";
import { OnlineController, tauriOnlineApi, useLookUps } from "./lib/online";
import { DensityProvider } from "./densityContext";
import { renderModule } from "./modules/registry";
import type { ViewId } from "./nav";
import { PresenceProvider } from "./presence";
import { SettingsProvider } from "./settings";
import DiagnosticsView from "./views/DiagnosticsView";
import GameLibrary from "./views/GameLibrary";
import ModsView from "./views/ModsView";
import PlaytimeTracker from "./views/PlaytimeTracker";
import SettingsView from "./views/SettingsView";

function renderView(view: ViewId, query: string, hours: HoursController, covers: Covers | undefined, online: OnlineController, newGames: NewGamesController) {
  if (view === "library") return <GameLibrary query={query} hours={hours} covers={covers} online={online} newGames={newGames} />;
  if (view === "settings") return <SettingsView online={online} />;
  if (view === "playtime") return <PlaytimeTracker hours={hours} covers={covers} />;
  if (view === "module:diagnostics") return <DiagnosticsView />;
  if (view === "module:mods") return <ModsView />;
  return renderModule(view.slice("module:".length));
}

function Shell({ splashMs }: { splashMs: number }) {
  const [view, setView] = useState<ViewId>("library");
  const [query, setQuery] = useState("");
  const [info, setInfo] = useState<AppInfo | null>(null);
  const [splash, setSplash] = useState(splashMs > 0);
  const done = useCallback(() => setSplash(false), []);

  // The search looks through the games, which only the library lists: typing anywhere else goes there.
  const search = useCallback((text: string) => {
    setQuery(text);
    if (text.trim() !== "") setView("library");
  }, []);

  useEffect(() => {
    getAppInfo().then(setInfo).catch(console.error);
  }, []);

  // SUL can stay open for days. The owner comes back to it after a game, and then the hours are counted again.
  const hours = useMemo(() => new HoursController(tauriHoursApi()), []);
  useEffect(() => {
    const freshen = () => void hours.freshen();
    window.addEventListener("focus", freshen);
    return () => window.removeEventListener("focus", freshen);
  }, [hours]);

  // A game can be installed while SUL is open. The library is there meanwhile, because a look can be slow.
  const newGames = useMemo(() => new NewGamesController(tauriNewGamesApi()), []);
  useEffect(() => {
    void newGames.look();
    window.addEventListener("focus", newGames.look);
    return () => window.removeEventListener("focus", newGames.look);
  }, [newGames]);

  const covers = useMemo(() => {
    const api = tauriCoversApi();
    return api ? new Covers(api) : undefined;
  }, []);

  const online = useMemo(() => new OnlineController(tauriOnlineApi()), []);
  useLookUps(online, useCallback(() => covers?.freshen(), [covers]));

  // The page is made behind the opening picture, so the games are already there when it leaves.
  return (
    <>
      {splash && <Splash ms={splashMs} onDone={done} />}
      <BackgroundLayer />
      <div className="shell" inert={splash}>
        <TitleBar />
        <Sidebar active={view} onSelect={setView} query={query} onSearch={search} />
        {/* A new `main` for each page: it opens at its top, not as far down as the page before it. */}
        <main className="content" key={view}>
          {renderView(view, query, hours, covers, online, newGames)}
          <footer className="status">
            {info
              ? `v${info.version} · ${info.install_mode} install · ${info.app_root}`
              : "Browser preview: no Tauri backend connected"}
          </footer>
        </main>
      </div>
    </>
  );
}

/** `splashMs` is how long the opening picture stays: just longer than its logo takes to come up. */
export function App({ splashMs = 800 }: { splashMs?: number }) {
  return (
    <SettingsProvider>
      <DensityProvider>
        <PresenceProvider>
          <Shell splashMs={splashMs} />
        </PresenceProvider>
      </DensityProvider>
    </SettingsProvider>
  );
}

export default App;
