import { useCallback, useEffect, useMemo, useState } from "react";
import {
  Activity,
  AppWindow,
  CalendarDays,
  Pause,
  Play,
  ShieldCheck,
} from "lucide-react";
import { api } from "../lib/api";
import {
  formatDateShort,
  formatDayAxisLabel,
  formatHM,
  formatHMS,
  formatMinutesHM,
  formatPercent,
} from "../lib/format";
import type { DashboardState, DaySummary } from "../types";

interface DashboardViewProps {
  onPauseStateChange?: (paused: boolean) => void;
}

const APP_BAR_COLORS = [
  "bg-emerald-500",
  "bg-indigo-500",
  "bg-sky-500",
  "bg-violet-500",
  "bg-amber-500",
  "bg-rose-500",
  "bg-teal-500",
];

export function DashboardView({ onPauseStateChange }: DashboardViewProps) {
  const [data, setData] = useState<DashboardState | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [selectedDate, setSelectedDate] = useState<string | null>(null);
  const [busyToggle, setBusyToggle] = useState(false);

  const fetchState = useCallback(async () => {
    try {
      const next = await api.getDashboardState();
      setData(next);
      setError(null);
      onPauseStateChange?.(next.paused);
      setSelectedDate((prev) => prev ?? next.today.date);
    } catch (err) {
      setError(
        err instanceof Error
          ? err.message
          : "Unable to connect to the RawTime Rust backend.",
      );
    }
  }, [onPauseStateChange]);

  useEffect(() => {
    void fetchState();
    const timer = window.setInterval(() => {
      void fetchState();
    }, 1000);
    return () => window.clearInterval(timer);
  }, [fetchState]);

  const handleTogglePause = async () => {
    setBusyToggle(true);
    try {
      const paused = await api.togglePause();
      onPauseStateChange?.(paused);
      setData((prev) => (prev ? { ...prev, paused } : prev));
    } catch (err) {
      setError(err instanceof Error ? err.message : "Failed to toggle tracking.");
    } finally {
      setBusyToggle(false);
    }
  };

  const limitSeconds = (data?.settings.daily_limit_minutes ?? 240) * 60;
  const todayTotal = data?.today.total_seconds ?? 0;
  const progressPct = formatPercent(todayTotal, limitSeconds);
  const isOverLimit = limitSeconds > 0 && todayTotal >= limitSeconds;
  const isWarningZone =
    !isOverLimit &&
    Boolean(data?.settings.pre_warning_enabled) &&
    limitSeconds > 0 &&
    todayTotal >=
      Math.max(0, limitSeconds - (data?.settings.pre_warning_offset_minutes ?? 0) * 60);

  const progressColor = isOverLimit
    ? "bg-rose-500"
    : isWarningZone
      ? "bg-amber-400"
      : "bg-emerald-500";

  const remainingSeconds = Math.max(0, limitSeconds - todayTotal);
  const exceededSeconds = Math.max(0, todayTotal - limitSeconds);

  const maxHistorySeconds = useMemo(() => {
    const historyMax = Math.max(
      0,
      ...(data?.history_7_days.map((d) => d.total_seconds) ?? [0]),
    );
    return Math.max(historyMax, limitSeconds, 3600);
  }, [data, limitSeconds]);

  const selectedDay: DaySummary | null = useMemo(() => {
    if (!data) return null;
    if (!selectedDate || selectedDate === data.today.date) return data.today;
    return (
      data.history_7_days.find((d) => d.date === selectedDate) ?? data.today
    );
  }, [data, selectedDate]);

  if (!data && error) {
    return (
      <div className="rounded-2xl border border-rose-500/30 bg-rose-950/20 p-6 text-sm text-rose-200">
        <p className="font-medium">Backend connection unavailable</p>
        <p className="mt-1 text-rose-300/80">{error}</p>
        <p className="mt-3 text-xs text-zinc-400">
          Launch the desktop app with <code className="text-zinc-200">npm run tauri dev</code> to
          connect to the Rust tracking daemon.
        </p>
      </div>
    );
  }

  if (!data) {
    return (
      <div className="flex h-64 items-center justify-center text-sm text-zinc-500">
        Loading RawTime…
      </div>
    );
  }

  const limitLineBottomPct = formatPercent(limitSeconds, maxHistorySeconds);

  return (
    <div className="space-y-6">
      {/* Hero Timer Card */}
      <section className="rounded-2xl border border-zinc-800/90 bg-zinc-900/60 p-6">
        <div className="flex flex-col gap-5 sm:flex-row sm:items-start sm:justify-between">
          <div>
            <div className="flex items-center gap-2 text-xs font-medium uppercase tracking-wider text-zinc-400">
              <Activity className="h-3.5 w-3.5 text-emerald-400" />
              Today&apos;s Focus Time
            </div>

            <div className="mt-2 flex items-baseline gap-3">
              <span className="tabular-nums text-5xl font-semibold tracking-tight text-zinc-50 sm:text-6xl">
                {formatHMS(todayTotal)}
              </span>
              <span className="text-sm font-medium text-zinc-400">
                / {formatMinutesHM(data.settings.daily_limit_minutes)}
              </span>
            </div>

            <div className="mt-3 flex flex-wrap items-center gap-2 text-xs">
              {data.current_app && !data.paused ? (
                <span className="inline-flex items-center gap-1.5 rounded-full border border-zinc-700/80 bg-zinc-800/70 px-2.5 py-1 text-zinc-200">
                  <AppWindow className="h-3.5 w-3.5 text-emerald-400" />
                  <span dir="auto">{data.current_app.display_name}</span>
                </span>
              ) : (
                <span className="inline-flex items-center gap-1.5 rounded-full border border-zinc-800 bg-zinc-900 px-2.5 py-1 text-zinc-500">
                  {data.paused ? "Tracking paused" : "Waiting for active window…"}
                </span>
              )}

              <span
                className={`inline-flex items-center gap-1 rounded-full px-2.5 py-1 font-medium ${
                  isOverLimit
                    ? "bg-rose-500/15 text-rose-300"
                    : isWarningZone
                      ? "bg-amber-500/15 text-amber-300"
                      : "bg-zinc-800/80 text-zinc-400"
                }`}
              >
                {isOverLimit
                  ? `${formatHM(exceededSeconds)} over daily limit`
                  : `${formatHM(remainingSeconds)} remaining`}
              </span>
            </div>
          </div>

          <button
            type="button"
            disabled={busyToggle}
            onClick={handleTogglePause}
            className={`inline-flex items-center justify-center gap-2 rounded-xl border px-4 py-2.5 text-sm font-medium transition disabled:opacity-60 ${
              data.paused
                ? "border-emerald-500/40 bg-emerald-500/15 text-emerald-200 hover:bg-emerald-500/25"
                : "border-zinc-700 bg-zinc-800/80 text-zinc-100 hover:bg-zinc-700/80"
            }`}
          >
            {data.paused ? (
              <>
                <Play className="h-4 w-4" />
                Resume Tracking
              </>
            ) : (
              <>
                <Pause className="h-4 w-4" />
                Pause Tracking
              </>
            )}
          </button>
        </div>

        {/* Daily Limit Progress Bar */}
        <div className="mt-6">
          <div className="h-2.5 w-full overflow-hidden rounded-full bg-zinc-800/90">
            <div
              className={`h-full rounded-full transition-all duration-500 ${progressColor}`}
              style={{ width: `${progressPct}%` }}
            />
          </div>
          <div className="mt-2 flex items-center justify-between text-[11px] text-zinc-500">
            <span className="inline-flex items-center gap-1">
              <ShieldCheck className="h-3.5 w-3.5 text-emerald-500/80" />
              Single-focus clock · sum(apps) = {formatHMS(todayTotal)}
            </span>
            <span className="tabular-nums">{progressPct.toFixed(0)}% of daily limit</span>
          </div>
        </div>
      </section>

      {/* Main Grid: Today's Apps Breakdown + 7-Day History */}
      <div className="grid gap-6 lg:grid-cols-12">
        {/* Today's Apps Breakdown */}
        <section className="rounded-2xl border border-zinc-800/90 bg-zinc-900/60 p-5 lg:col-span-7">
          <div className="flex items-center justify-between">
            <div>
              <h2 className="text-sm font-semibold text-zinc-100">
                Today&apos;s Apps Breakdown
              </h2>
              <p className="mt-0.5 text-xs text-zinc-500">
                Only the single focused window receives each second — zero double-counting.
              </p>
            </div>
            <span className="tabular-nums rounded-md border border-zinc-800 bg-zinc-950/60 px-2 py-1 text-xs text-zinc-400">
              {data.today.apps.length} {data.today.apps.length === 1 ? "app" : "apps"}
            </span>
          </div>

          {data.today.apps.length === 0 ? (
            <div className="mt-6 rounded-xl border border-dashed border-zinc-800 py-10 text-center text-xs text-zinc-500">
              No focused app time recorded yet today.
            </div>
          ) : (
            <ul className="mt-5 space-y-3.5">
              {data.today.apps.map((app, index) => {
                const pct = formatPercent(app.seconds, todayTotal);
                const barColor = APP_BAR_COLORS[index % APP_BAR_COLORS.length];
                const isActive =
                  !data.paused && data.current_app?.exe_name === app.exe_name;

                return (
                  <li key={app.exe_name} className="space-y-1.5">
                    <div className="flex items-center justify-between gap-3 text-sm">
                      <div className="flex min-w-0 items-center gap-2">
                        <span
                          className={`h-2 w-2 shrink-0 rounded-full ${barColor}`}
                        />
                        <span
                          dir="auto"
                          className="truncate font-medium text-zinc-100"
                        >
                          {app.display_name}
                        </span>
                        {isActive && (
                          <span className="shrink-0 rounded bg-emerald-500/15 px-1.5 py-0.5 text-[10px] font-medium text-emerald-300">
                            ACTIVE
                          </span>
                        )}
                        <span className="hidden truncate text-[11px] text-zinc-500 sm:inline">
                          {app.exe_name}
                        </span>
                      </div>
                      <div className="flex shrink-0 items-baseline gap-2.5 tabular-nums">
                        <span className="text-xs text-zinc-500">
                          {pct.toFixed(1)}%
                        </span>
                        <span className="text-xs font-medium text-zinc-200">
                          {formatHMS(app.seconds)}
                        </span>
                      </div>
                    </div>
                    <div className="h-1.5 w-full overflow-hidden rounded-full bg-zinc-800/80">
                      <div
                        className={`h-full rounded-full transition-all duration-300 ${barColor}`}
                        style={{ width: `${pct}%` }}
                      />
                    </div>
                  </li>
                );
              })}
            </ul>
          )}
        </section>

        {/* 7-Day History + Day Inspector */}
        <section className="flex flex-col rounded-2xl border border-zinc-800/90 bg-zinc-900/60 p-5 lg:col-span-5">
          <div className="flex items-center justify-between">
            <div>
              <h2 className="flex items-center gap-1.5 text-sm font-semibold text-zinc-100">
                <CalendarDays className="h-4 w-4 text-indigo-400" />
                7-Day History
              </h2>
              <p className="mt-0.5 text-xs text-zinc-500">
                Click any day to inspect its app breakdown.
              </p>
            </div>
          </div>

          {/* Vertical Bar Chart */}
          <div className="relative mt-5 flex h-44 items-end gap-2 rounded-xl border border-zinc-800/70 bg-zinc-950/50 px-3 pb-3 pt-6">
            {/* Daily Limit Reference Line */}
            {limitLineBottomPct > 0 && limitLineBottomPct <= 100 && (
              <div
                className="pointer-events-none absolute inset-x-3 border-t border-dashed border-amber-400/40"
                style={{ bottom: `calc(2.1rem + ${(limitLineBottomPct / 100) * 7.2}rem)` }}
              >
                <span className="absolute -top-4 right-0 text-[10px] text-amber-400/80">
                  Limit {formatMinutesHM(data.settings.daily_limit_minutes)}
                </span>
              </div>
            )}

            {data.history_7_days.map((day) => {
              const heightPct = formatPercent(day.total_seconds, maxHistorySeconds);
              const isSelected = selectedDay?.date === day.date;
              const isToday = day.date === data.today.date;
              const overLimit = limitSeconds > 0 && day.total_seconds >= limitSeconds;

              return (
                <button
                  key={day.date}
                  type="button"
                  onClick={() => setSelectedDate(day.date)}
                  title={`${formatDateShort(day.date, data.today.date)}: ${formatHM(day.total_seconds)}`}
                  className={`group flex flex-1 flex-col items-center gap-1.5 rounded-lg p-1 transition ${
                    isSelected ? "bg-zinc-800/70" : "hover:bg-zinc-800/40"
                  }`}
                >
                  <div className="flex h-[7.2rem] w-full items-end justify-center">
                    <div
                      className={`w-full max-w-[26px] rounded-t-md transition-all ${
                        day.total_seconds === 0
                          ? "min-h-[3px] bg-zinc-800"
                          : overLimit
                            ? isSelected
                              ? "bg-rose-400"
                              : "bg-rose-500/80 group-hover:bg-rose-400"
                            : isToday
                              ? isSelected
                                ? "bg-emerald-400"
                                : "bg-emerald-500/85 group-hover:bg-emerald-400"
                              : isSelected
                                ? "bg-indigo-400"
                                : "bg-indigo-500/75 group-hover:bg-indigo-400"
                      }`}
                      style={{
                        height:
                          day.total_seconds === 0
                            ? "3px"
                            : `${Math.max(6, heightPct)}%`,
                      }}
                    />
                  </div>
                  <span
                    className={`text-[10px] font-medium ${
                      isSelected ? "text-zinc-100" : "text-zinc-500"
                    }`}
                  >
                    {formatDayAxisLabel(day.date, data.today.date)}
                  </span>
                </button>
              );
            })}
          </div>

          {/* Selected Day Breakdown */}
          {selectedDay && (
            <div className="mt-4 flex-1 rounded-xl border border-zinc-800/80 bg-zinc-950/40 p-3.5">
              <div className="flex items-center justify-between border-b border-zinc-800/70 pb-2">
                <span className="text-xs font-medium text-zinc-200">
                  {formatDateShort(selectedDay.date, data.today.date)}
                </span>
                <span className="tabular-nums text-xs font-semibold text-emerald-400">
                  {formatHM(selectedDay.total_seconds)}
                </span>
              </div>

              {selectedDay.apps.length === 0 ? (
                <p className="py-5 text-center text-xs text-zinc-500">
                  No usage recorded on this day.
                </p>
              ) : (
                <ul className="mt-2.5 max-h-40 space-y-2 overflow-y-auto pr-1">
                  {selectedDay.apps.map((app) => {
                    const pct = formatPercent(
                      app.seconds,
                      selectedDay.total_seconds,
                    );
                    return (
                      <li
                        key={app.exe_name}
                        className="flex items-center justify-between gap-2 text-xs"
                      >
                        <span
                          dir="auto"
                          className="truncate text-zinc-300"
                        >
                          {app.display_name}
                        </span>
                        <span className="shrink-0 tabular-nums text-zinc-400">
                          {formatHM(app.seconds)}{" "}
                          <span className="text-zinc-600">
                            ({pct.toFixed(0)}%)
                          </span>
                        </span>
                      </li>
                    );
                  })}
                </ul>
              )}
            </div>
          )}
        </section>
      </div>
    </div>
  );
}
