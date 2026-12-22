import { useEffect, useState } from "react";
import { AlarmClock, CheckCircle2, Flame } from "lucide-react";
import { api } from "../lib/api";
import { formatHM, formatMinutesHM, formatPercent } from "../lib/format";
import type { PopupState } from "../types";

export function PopupView() {
  const [state, setState] = useState<PopupState | null>(null);
  const [busy, setBusy] = useState(false);

  useEffect(() => {
    void api
      .getPopupState()
      .then(setState)
      .catch(() => {
        setState({
          message:
            "You've reached your daily screen time limit. Time to step away and recharge.",
          total_seconds: 0,
          daily_limit_minutes: 240,
          top_apps: [],
        });
      });
  }, []);

  const handleSnooze = async () => {
    setBusy(true);
    try {
      await api.snoozeAlert(15);
    } finally {
      setBusy(false);
    }
  };

  const handleDismiss = async () => {
    setBusy(true);
    try {
      await api.dismissPopup();
    } finally {
      setBusy(false);
    }
  };

  const totalSeconds = state?.total_seconds ?? 0;

  return (
    <div className="flex min-h-screen flex-col justify-between bg-zinc-950 p-6 text-zinc-100">
      <div className="space-y-5">
        {/* Alert Header */}
        <div className="rounded-2xl border border-rose-500/40 bg-gradient-to-br from-rose-500/15 via-zinc-900 to-amber-500/10 p-5">
          <div className="flex items-center justify-between">
            <span className="inline-flex items-center gap-1.5 rounded-full border border-rose-500/40 bg-rose-500/20 px-2.5 py-0.5 text-[11px] font-semibold uppercase tracking-wide text-rose-200">
              <Flame className="h-3.5 w-3.5" />
              Daily Limit Reached
            </span>
            <span className="tabular-nums text-xs font-medium text-zinc-300">
              {formatHM(totalSeconds)} /{" "}
              {formatMinutesHM(state?.daily_limit_minutes ?? 240)}
            </span>
          </div>

          <p
            dir="auto"
            className="mt-4 text-lg font-semibold leading-relaxed text-zinc-50"
          >
            {state?.message ?? "Loading…"}
          </p>
        </div>

        {/* Top 3 Reality Check */}
        <div className="rounded-2xl border border-zinc-800 bg-zinc-900/70 p-4">
          <h2 className="text-xs font-semibold uppercase tracking-wider text-zinc-400">
            Today&apos;s Top 3 Apps
          </h2>

          {!state || state.top_apps.length === 0 ? (
            <p className="py-5 text-center text-xs text-zinc-500">
              No app focus data recorded yet today.
            </p>
          ) : (
            <ul className="mt-3 space-y-3">
              {state.top_apps.map((app, index) => {
                const pct = formatPercent(app.seconds, totalSeconds);
                return (
                  <li key={app.exe_name} className="space-y-1">
                    <div className="flex items-center justify-between gap-2 text-sm">
                      <span className="flex min-w-0 items-center gap-2">
                        <span className="inline-flex h-5 w-5 shrink-0 items-center justify-center rounded-md bg-zinc-800 text-[11px] font-semibold text-zinc-300">
                          {index + 1}
                        </span>
                        <span dir="auto" className="truncate font-medium text-zinc-100">
                          {app.display_name}
                        </span>
                      </span>
                      <span className="shrink-0 tabular-nums text-xs font-medium text-zinc-300">
                        {formatHM(app.seconds)}
                        <span className="ml-1.5 text-zinc-500">
                          ({pct.toFixed(0)}%)
                        </span>
                      </span>
                    </div>
                    <div className="h-1.5 w-full overflow-hidden rounded-full bg-zinc-800">
                      <div
                        className={`h-full rounded-full ${
                          index === 0
                            ? "bg-rose-500"
                            : index === 1
                              ? "bg-amber-400"
                              : "bg-indigo-400"
                        }`}
                        style={{ width: `${pct}%` }}
                      />
                    </div>
                  </li>
                );
              })}
            </ul>
          )}
        </div>
      </div>

      {/* Actions */}
      <div className="mt-6 grid grid-cols-2 gap-3">
        <button
          type="button"
          disabled={busy}
          onClick={() => void handleSnooze()}
          className="inline-flex items-center justify-center gap-2 rounded-xl border border-amber-500/40 bg-amber-500/15 px-4 py-3 text-sm font-semibold text-amber-200 transition hover:bg-amber-500/25 disabled:opacity-50"
        >
          <AlarmClock className="h-4 w-4" />
          Snooze 15 min
        </button>

        <button
          type="button"
          disabled={busy}
          onClick={() => void handleDismiss()}
          className="inline-flex items-center justify-center gap-2 rounded-xl bg-zinc-100 px-4 py-3 text-sm font-semibold text-zinc-950 transition hover:bg-white disabled:opacity-50"
        >
          <CheckCircle2 className="h-4 w-4" />
          Dismiss
        </button>
      </div>
    </div>
  );
}
