import { useCallback, useEffect, useState } from "react";
import { Clock, LayoutDashboard, Settings } from "lucide-react";
import { api } from "./lib/api";
import { DashboardView } from "./components/DashboardView";
import { SettingsView } from "./components/SettingsView";
import { PopupView } from "./components/PopupView";

type Tab = "dashboard" | "settings";

function isPopupRoute(): boolean {
  if (typeof window === "undefined") return false;
  return (
    window.location.pathname === "/popup" ||
    window.location.hash === "#/popup" ||
    window.location.hash.startsWith("#/popup?")
  );
}

export default function App() {
  const [popupMode, setPopupMode] = useState<boolean>(() => isPopupRoute());
  const [activeTab, setActiveTab] = useState<Tab>("dashboard");
  const [paused, setPaused] = useState<boolean>(false);

  useEffect(() => {
    const syncRoute = () => setPopupMode(isPopupRoute());
    window.addEventListener("hashchange", syncRoute);
    window.addEventListener("popstate", syncRoute);
    return () => {
      window.removeEventListener("hashchange", syncRoute);
      window.removeEventListener("popstate", syncRoute);
    };
  }, []);

  const handlePauseChange = useCallback((isPaused: boolean) => {
    setPaused(isPaused);
  }, []);

  const handleTogglePauseFromHeader = useCallback(async () => {
    try {
      const next = await api.togglePause();
      setPaused(next);
    } catch {
      // Ignored outside Tauri runtime.
    }
  }, []);

  if (popupMode) {
    return <PopupView />;
  }

  return (
    <div className="flex min-h-screen flex-col bg-zinc-950 text-zinc-100">
      <header className="sticky top-0 z-20 border-b border-zinc-800/80 bg-zinc-950/90 backdrop-blur">
        <div className="mx-auto flex h-14 max-w-5xl items-center justify-between px-5">
          <div className="flex items-center gap-3">
            <div className="flex h-8 w-8 items-center justify-center rounded-lg border border-emerald-500/30 bg-emerald-500/10 text-emerald-400">
              <Clock className="h-4 w-4" />
            </div>
            <div>
              <h1 className="text-sm font-semibold tracking-tight text-zinc-100">
                RawTime
              </h1>
              <p className="text-[11px] leading-none text-zinc-500">
                Zero-double-counting focus tracker
              </p>
            </div>
          </div>

          <nav className="flex items-center gap-1 rounded-lg border border-zinc-800 bg-zinc-900/70 p-1">
            <button
              type="button"
              onClick={() => setActiveTab("dashboard")}
              className={`flex items-center gap-1.5 rounded-md px-3 py-1.5 text-xs font-medium transition ${
                activeTab === "dashboard"
                  ? "bg-zinc-800 text-zinc-100 shadow-sm"
                  : "text-zinc-400 hover:text-zinc-200"
              }`}
            >
              <LayoutDashboard className="h-3.5 w-3.5" />
              Dashboard
            </button>
            <button
              type="button"
              onClick={() => setActiveTab("settings")}
              className={`flex items-center gap-1.5 rounded-md px-3 py-1.5 text-xs font-medium transition ${
                activeTab === "settings"
                  ? "bg-zinc-800 text-zinc-100 shadow-sm"
                  : "text-zinc-400 hover:text-zinc-200"
              }`}
            >
              <Settings className="h-3.5 w-3.5" />
              Settings
            </button>
          </nav>

          <button
            type="button"
            onClick={handleTogglePauseFromHeader}
            title="Click to pause or resume tracking"
            className={`flex items-center gap-2 rounded-full border px-3 py-1 text-xs font-medium transition ${
              paused
                ? "border-amber-500/30 bg-amber-500/10 text-amber-300 hover:bg-amber-500/20"
                : "border-emerald-500/30 bg-emerald-500/10 text-emerald-300 hover:bg-emerald-500/20"
            }`}
          >
            <span
              className={`h-2 w-2 rounded-full ${
                paused ? "bg-amber-400" : "animate-pulse bg-emerald-400"
              }`}
            />
            {paused ? "Paused" : "Tracking"}
          </button>
        </div>
      </header>

      <main className="mx-auto w-full max-w-5xl flex-1 px-5 py-6">
        {activeTab === "dashboard" ? (
          <DashboardView onPauseStateChange={handlePauseChange} />
        ) : (
          <SettingsView />
        )}
      </main>
    </div>
  );
}
