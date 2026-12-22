import { useEffect, useState } from "react";
import {
  Bell,
  Check,
  Eye,
  Mail,
  Power,
  Save,
  Send,
  Webhook,
} from "lucide-react";
import { api } from "../lib/api";
import type { AppSettings } from "../types";

interface Feedback {
  ok: boolean;
  text: string;
}

function Toggle({
  checked,
  onChange,
  disabled,
}: {
  checked: boolean;
  onChange: (next: boolean) => void;
  disabled?: boolean;
}) {
  return (
    <button
      type="button"
      role="switch"
      aria-checked={checked}
      disabled={disabled}
      onClick={() => onChange(!checked)}
      className={`relative inline-flex h-6 w-11 shrink-0 cursor-pointer items-center rounded-full border transition disabled:opacity-50 ${
        checked
          ? "border-emerald-500/60 bg-emerald-500/80"
          : "border-zinc-700 bg-zinc-800"
      }`}
    >
      <span
        className={`inline-block h-4 w-4 transform rounded-full bg-white shadow transition ${
          checked ? "translate-x-5.5" : "translate-x-1"
        }`}
      />
    </button>
  );
}

export function SettingsView() {
  const [settings, setSettings] = useState<AppSettings | null>(null);
  const [savedSnapshot, setSavedSnapshot] = useState<string>("");
  const [autostart, setAutostart] = useState<boolean>(false);
  const [autostartBusy, setAutostartBusy] = useState<boolean>(false);
  const [saving, setSaving] = useState<boolean>(false);
  const [saveFeedback, setSaveFeedback] = useState<Feedback | null>(null);
  const [webhookFeedback, setWebhookFeedback] = useState<Feedback | null>(null);
  const [webhookTesting, setWebhookTesting] = useState<boolean>(false);
  const [smtpFeedback, setSmtpFeedback] = useState<Feedback | null>(null);
  const [smtpTesting, setSmtpTesting] = useState<boolean>(false);

  useEffect(() => {
    let active = true;
    (async () => {
      try {
        const s = await api.getSettings();
        if (!active) return;
        setSettings(s);
        setSavedSnapshot(JSON.stringify(s));
      } catch (err) {
        if (!active) return;
        setSaveFeedback({
          ok: false,
          text: err instanceof Error ? err.message : "Failed to load settings.",
        });
      }

      try {
        const enabled = await api.getAutostartEnabled();
        if (active) setAutostart(enabled);
      } catch {
        // Autostart query may be unavailable outside desktop OS targets.
      }
    })();

    return () => {
      active = false;
    };
  }, []);

  if (!settings) {
    return (
      <div className="flex h-64 items-center justify-center text-sm text-zinc-500">
        {saveFeedback ? saveFeedback.text : "Loading settings…"}
      </div>
    );
  }

  const limitHours = Math.floor(settings.daily_limit_minutes / 60);
  const limitMins = settings.daily_limit_minutes % 60;
  const isDirty = JSON.stringify(settings) !== savedSnapshot;

  const updateLimit = (hours: number, mins: number) => {
    const safeH = Math.max(0, Math.min(23, Number.isFinite(hours) ? hours : 0));
    const safeM = Math.max(0, Math.min(59, Number.isFinite(mins) ? mins : 0));
    const total = Math.max(1, safeH * 60 + safeM);
    setSettings({ ...settings, daily_limit_minutes: total });
  };

  const handleSave = async () => {
    setSaving(true);
    setSaveFeedback(null);
    try {
      const updated = await api.updateSettings(settings);
      setSettings(updated);
      setSavedSnapshot(JSON.stringify(updated));
      setSaveFeedback({ ok: true, text: "Settings saved." });
    } catch (err) {
      setSaveFeedback({
        ok: false,
        text: err instanceof Error ? err.message : "Failed to save settings.",
      });
    } finally {
      setSaving(false);
    }
  };

  const handleAutostartToggle = async (next: boolean) => {
    setAutostartBusy(true);
    try {
      const confirmed = await api.setAutostartEnabled(next);
      setAutostart(confirmed);
    } catch (err) {
      setSaveFeedback({
        ok: false,
        text: err instanceof Error ? err.message : "Failed to update autostart.",
      });
    } finally {
      setAutostartBusy(false);
    }
  };

  const handleTestWebhook = async () => {
    setWebhookTesting(true);
    setWebhookFeedback(null);
    try {
      const msg = await api.testWebhook(settings.webhook);
      setWebhookFeedback({ ok: true, text: msg });
    } catch (err) {
      setWebhookFeedback({
        ok: false,
        text: err instanceof Error ? err.message : String(err),
      });
    } finally {
      setWebhookTesting(false);
    }
  };

  const handleTestSmtp = async () => {
    setSmtpTesting(true);
    setSmtpFeedback(null);
    try {
      const msg = await api.testSmtp(settings.smtp);
      setSmtpFeedback({ ok: true, text: msg });
    } catch (err) {
      setSmtpFeedback({
        ok: false,
        text: err instanceof Error ? err.message : String(err),
      });
    } finally {
      setSmtpTesting(false);
    }
  };

  return (
    <div className="space-y-6 pb-8">
      {/* Daily Limit & Progressive Alerts */}
      <section className="rounded-2xl border border-zinc-800/90 bg-zinc-900/60 p-6">
        <div className="flex flex-wrap items-start justify-between gap-4">
          <div>
            <h2 className="flex items-center gap-2 text-sm font-semibold text-zinc-100">
              <Bell className="h-4 w-4 text-emerald-400" />
              Daily Limit &amp; Progressive Alerts
            </h2>
            <p className="mt-0.5 text-xs text-zinc-500">
              Receive a gentle native toast before your limit and an always-on-top wake-up pop-up when reached.
            </p>
          </div>
          <button
            type="button"
            onClick={() => void api.previewPopup()}
            className="inline-flex items-center gap-1.5 rounded-lg border border-zinc-700 bg-zinc-800/80 px-3 py-1.5 text-xs font-medium text-zinc-200 transition hover:bg-zinc-700"
          >
            <Eye className="h-3.5 w-3.5" />
            Preview Wake-Up Pop-up
          </button>
        </div>

        <div className="mt-5 grid gap-5 sm:grid-cols-2">
          <div>
            <label className="block text-xs font-medium text-zinc-300">
              Daily Screen Time Limit
            </label>
            <div className="mt-2 flex items-center gap-2">
              <div className="flex items-center gap-1.5">
                <input
                  type="number"
                  min={0}
                  max={23}
                  value={limitHours}
                  onChange={(e) => updateLimit(Number(e.target.value), limitMins)}
                  className="w-20 rounded-lg border border-zinc-700 bg-zinc-950 px-3 py-2 text-sm text-zinc-100 tabular-nums focus:border-emerald-500 focus:outline-none"
                />
                <span className="text-xs text-zinc-500">hrs</span>
              </div>
              <div className="flex items-center gap-1.5">
                <input
                  type="number"
                  min={0}
                  max={59}
                  value={limitMins}
                  onChange={(e) => updateLimit(limitHours, Number(e.target.value))}
                  className="w-20 rounded-lg border border-zinc-700 bg-zinc-950 px-3 py-2 text-sm text-zinc-100 tabular-nums focus:border-emerald-500 focus:outline-none"
                />
                <span className="text-xs text-zinc-500">min</span>
              </div>
            </div>
          </div>

          <div>
            <div className="flex items-center justify-between">
              <label className="text-xs font-medium text-zinc-300">
                Pre-Warning Toast Notification
              </label>
              <Toggle
                checked={settings.pre_warning_enabled}
                onChange={(checked) =>
                  setSettings({ ...settings, pre_warning_enabled: checked })
                }
              />
            </div>
            <div className="mt-2 flex items-center gap-2">
              <input
                type="number"
                min={1}
                max={Math.max(1, settings.daily_limit_minutes - 1)}
                disabled={!settings.pre_warning_enabled}
                value={settings.pre_warning_offset_minutes}
                onChange={(e) =>
                  setSettings({
                    ...settings,
                    pre_warning_offset_minutes: Math.max(0, Number(e.target.value) || 0),
                  })
                }
                className="w-24 rounded-lg border border-zinc-700 bg-zinc-950 px-3 py-2 text-sm text-zinc-100 tabular-nums focus:border-emerald-500 focus:outline-none disabled:opacity-50"
              />
              <span className="text-xs text-zinc-500">minutes before limit</span>
            </div>
          </div>
        </div>

        <div className="mt-5 grid gap-4 sm:grid-cols-2">
          <div>
            <label className="block text-xs font-medium text-zinc-300">
              Pre-Warning Message{" "}
              <span className="text-zinc-500">(Arabic / English UTF-8)</span>
            </label>
            <textarea
              dir="auto"
              rows={3}
              value={settings.pre_warning_message}
              onChange={(e) =>
                setSettings({ ...settings, pre_warning_message: e.target.value })
              }
              className="mt-2 w-full rounded-lg border border-zinc-700 bg-zinc-950 px-3 py-2 text-sm text-zinc-100 placeholder-zinc-600 focus:border-emerald-500 focus:outline-none"
            />
          </div>

          <div>
            <label className="block text-xs font-medium text-zinc-300">
              Limit Reached Wake-Up Message{" "}
              <span className="text-zinc-500">(Arabic / English UTF-8)</span>
            </label>
            <textarea
              dir="auto"
              rows={3}
              value={settings.limit_reached_message}
              onChange={(e) =>
                setSettings({ ...settings, limit_reached_message: e.target.value })
              }
              className="mt-2 w-full rounded-lg border border-zinc-700 bg-zinc-950 px-3 py-2 text-sm text-zinc-100 placeholder-zinc-600 focus:border-emerald-500 focus:outline-none"
            />
          </div>
        </div>
      </section>

      {/* System / Startup */}
      <section className="rounded-2xl border border-zinc-800/90 bg-zinc-900/60 p-6">
        <div className="flex items-center justify-between gap-4">
          <div>
            <h2 className="flex items-center gap-2 text-sm font-semibold text-zinc-100">
              <Power className="h-4 w-4 text-indigo-400" />
              Windows Startup
            </h2>
            <p className="mt-0.5 text-xs text-zinc-500">
              Launch silently in the System Tray on OS boot (<code className="text-zinc-400">--minimized</code>) with zero WebView RAM overhead.
            </p>
          </div>
          <Toggle
            checked={autostart}
            disabled={autostartBusy}
            onChange={(next) => void handleAutostartToggle(next)}
          />
        </div>
      </section>

      {/* Optional External Integrations (Off by Default) */}
      <section className="space-y-5 rounded-2xl border border-zinc-800/90 bg-zinc-900/60 p-6">
        <div>
          <h2 className="text-sm font-semibold text-zinc-100">
            Integrations{" "}
            <span className="ml-1 rounded bg-zinc-800 px-1.5 py-0.5 text-[10px] font-medium text-zinc-400">
              OPTIONAL · OFF BY DEFAULT
            </span>
          </h2>
          <p className="mt-0.5 text-xs text-zinc-500">
            RawTime works 100% offline. Enable webhooks or email only if you want remote alerts when your daily limit is reached.
          </p>
        </div>

        {/* Webhook */}
        <div className="rounded-xl border border-zinc-800 bg-zinc-950/50 p-4">
          <div className="flex items-center justify-between gap-3">
            <div className="flex items-center gap-2">
              <Webhook className="h-4 w-4 text-sky-400" />
              <div>
                <h3 className="text-xs font-semibold text-zinc-200">
                  Webhook URL (HTTP POST / GET)
                </h3>
                <p className="text-[11px] text-zinc-500">
                  Supports Discord, Telegram, Slack, or CallMeBot WhatsApp gateways.
                </p>
              </div>
            </div>
            <Toggle
              checked={settings.webhook.enabled}
              onChange={(checked) =>
                setSettings({
                  ...settings,
                  webhook: { ...settings.webhook, enabled: checked },
                })
              }
            />
          </div>

          <div className="mt-4 grid gap-3 sm:grid-cols-12">
            <div className="sm:col-span-3">
              <label className="block text-[11px] text-zinc-400">Method</label>
              <select
                value={settings.webhook.method}
                onChange={(e) =>
                  setSettings({
                    ...settings,
                    webhook: {
                      ...settings.webhook,
                      method: e.target.value === "GET" ? "GET" : "POST",
                    },
                  })
                }
                className="mt-1 w-full rounded-lg border border-zinc-700 bg-zinc-900 px-3 py-2 text-xs text-zinc-100 focus:border-emerald-500 focus:outline-none"
              >
                <option value="POST">POST (JSON)</option>
                <option value="GET">GET (Query)</option>
              </select>
            </div>
            <div className="sm:col-span-9">
              <label className="block text-[11px] text-zinc-400">
                Endpoint URL{" "}
                {settings.webhook.method === "GET" && (
                  <span className="text-zinc-500">
                    — supports <code>{"{message}"}</code> &amp; <code>{"{total}"}</code>
                  </span>
                )}
              </label>
              <input
                type="url"
                placeholder={
                  settings.webhook.method === "GET"
                    ? "https://api.callmebot.com/whatsapp.php?phone=...&text={message}&apikey=..."
                    : "https://discord.com/api/webhooks/..."
                }
                value={settings.webhook.url}
                onChange={(e) =>
                  setSettings({
                    ...settings,
                    webhook: { ...settings.webhook, url: e.target.value },
                  })
                }
                className="mt-1 w-full rounded-lg border border-zinc-700 bg-zinc-900 px-3 py-2 text-xs text-zinc-100 placeholder-zinc-600 focus:border-emerald-500 focus:outline-none"
              />
            </div>
          </div>

          <div className="mt-3 flex flex-wrap items-center justify-between gap-2">
            <button
              type="button"
              disabled={webhookTesting || !settings.webhook.url.trim()}
              onClick={() => void handleTestWebhook()}
              className="inline-flex items-center gap-1.5 rounded-lg border border-zinc-700 bg-zinc-800 px-3 py-1.5 text-xs font-medium text-zinc-200 transition hover:bg-zinc-700 disabled:opacity-50"
            >
              <Send className="h-3.5 w-3.5" />
              {webhookTesting ? "Testing…" : "Test Webhook"}
            </button>
            {webhookFeedback && (
              <span
                className={`text-xs ${
                  webhookFeedback.ok ? "text-emerald-400" : "text-rose-400"
                }`}
              >
                {webhookFeedback.text}
              </span>
            )}
          </div>
        </div>

        {/* SMTP Email */}
        <div className="rounded-xl border border-zinc-800 bg-zinc-950/50 p-4">
          <div className="flex items-center justify-between gap-3">
            <div className="flex items-center gap-2">
              <Mail className="h-4 w-4 text-amber-400" />
              <div>
                <h3 className="text-xs font-semibold text-zinc-200">
                  Email (SMTP via lettre)
                </h3>
                <p className="text-[11px] text-zinc-500">
                  Send a daily limit summary email using STARTTLS or SMTPS.
                </p>
              </div>
            </div>
            <Toggle
              checked={settings.smtp.enabled}
              onChange={(checked) =>
                setSettings({
                  ...settings,
                  smtp: { ...settings.smtp, enabled: checked },
                })
              }
            />
          </div>

          <div className="mt-4 grid gap-3 sm:grid-cols-12">
            <div className="sm:col-span-6">
              <label className="block text-[11px] text-zinc-400">SMTP Host</label>
              <input
                type="text"
                placeholder="smtp.gmail.com"
                value={settings.smtp.host}
                onChange={(e) =>
                  setSettings({
                    ...settings,
                    smtp: { ...settings.smtp, host: e.target.value },
                  })
                }
                className="mt-1 w-full rounded-lg border border-zinc-700 bg-zinc-900 px-3 py-2 text-xs text-zinc-100 placeholder-zinc-600 focus:border-emerald-500 focus:outline-none"
              />
            </div>
            <div className="sm:col-span-3">
              <label className="block text-[11px] text-zinc-400">Port</label>
              <input
                type="number"
                min={1}
                max={65535}
                value={settings.smtp.port}
                onChange={(e) =>
                  setSettings({
                    ...settings,
                    smtp: { ...settings.smtp, port: Number(e.target.value) || 587 },
                  })
                }
                className="mt-1 w-full rounded-lg border border-zinc-700 bg-zinc-900 px-3 py-2 text-xs text-zinc-100 tabular-nums focus:border-emerald-500 focus:outline-none"
              />
            </div>
            <div className="flex items-end pb-1.5 sm:col-span-3">
              <label className="inline-flex cursor-pointer items-center gap-2 text-xs text-zinc-300">
                <input
                  type="checkbox"
                  checked={settings.smtp.use_starttls}
                  onChange={(e) =>
                    setSettings({
                      ...settings,
                      smtp: { ...settings.smtp, use_starttls: e.target.checked },
                    })
                  }
                  className="h-4 w-4 rounded border-zinc-600 bg-zinc-900 accent-emerald-500"
                />
                Use STARTTLS
              </label>
            </div>

            <div className="sm:col-span-6">
              <label className="block text-[11px] text-zinc-400">Username</label>
              <input
                type="text"
                placeholder="you@example.com"
                value={settings.smtp.username}
                onChange={(e) =>
                  setSettings({
                    ...settings,
                    smtp: { ...settings.smtp, username: e.target.value },
                  })
                }
                className="mt-1 w-full rounded-lg border border-zinc-700 bg-zinc-900 px-3 py-2 text-xs text-zinc-100 placeholder-zinc-600 focus:border-emerald-500 focus:outline-none"
              />
            </div>
            <div className="sm:col-span-6">
              <label className="block text-[11px] text-zinc-400">
                Password / App Password
              </label>
              <input
                type="password"
                placeholder="••••••••••••"
                value={settings.smtp.password}
                onChange={(e) =>
                  setSettings({
                    ...settings,
                    smtp: { ...settings.smtp, password: e.target.value },
                  })
                }
                className="mt-1 w-full rounded-lg border border-zinc-700 bg-zinc-900 px-3 py-2 text-xs text-zinc-100 placeholder-zinc-600 focus:border-emerald-500 focus:outline-none"
              />
            </div>

            <div className="sm:col-span-6">
              <label className="block text-[11px] text-zinc-400">From Email</label>
              <input
                type="email"
                placeholder="rawtime@example.com"
                value={settings.smtp.from_email}
                onChange={(e) =>
                  setSettings({
                    ...settings,
                    smtp: { ...settings.smtp, from_email: e.target.value },
                  })
                }
                className="mt-1 w-full rounded-lg border border-zinc-700 bg-zinc-900 px-3 py-2 text-xs text-zinc-100 placeholder-zinc-600 focus:border-emerald-500 focus:outline-none"
              />
            </div>
            <div className="sm:col-span-6">
              <label className="block text-[11px] text-zinc-400">To Email</label>
              <input
                type="email"
                placeholder="you@example.com"
                value={settings.smtp.to_email}
                onChange={(e) =>
                  setSettings({
                    ...settings,
                    smtp: { ...settings.smtp, to_email: e.target.value },
                  })
                }
                className="mt-1 w-full rounded-lg border border-zinc-700 bg-zinc-900 px-3 py-2 text-xs text-zinc-100 placeholder-zinc-600 focus:border-emerald-500 focus:outline-none"
              />
            </div>
          </div>

          <div className="mt-3 flex flex-wrap items-center justify-between gap-2">
            <button
              type="button"
              disabled={smtpTesting || !settings.smtp.host.trim()}
              onClick={() => void handleTestSmtp()}
              className="inline-flex items-center gap-1.5 rounded-lg border border-zinc-700 bg-zinc-800 px-3 py-1.5 text-xs font-medium text-zinc-200 transition hover:bg-zinc-700 disabled:opacity-50"
            >
              <Send className="h-3.5 w-3.5" />
              {smtpTesting ? "Sending…" : "Test Email"}
            </button>
            {smtpFeedback && (
              <span
                className={`text-xs ${
                  smtpFeedback.ok ? "text-emerald-400" : "text-rose-400"
                }`}
              >
                {smtpFeedback.text}
              </span>
            )}
          </div>
        </div>
      </section>

      {/* Sticky Save Bar */}
      <div className="flex items-center justify-between rounded-2xl border border-zinc-800 bg-zinc-900/80 px-5 py-3.5">
        <div className="text-xs">
          {saveFeedback ? (
            <span
              className={`inline-flex items-center gap-1.5 ${
                saveFeedback.ok ? "text-emerald-400" : "text-rose-400"
              }`}
            >
              {saveFeedback.ok && <Check className="h-3.5 w-3.5" />}
              {saveFeedback.text}
            </span>
          ) : isDirty ? (
            <span className="text-amber-300">You have unsaved changes.</span>
          ) : (
            <span className="text-zinc-500">All changes saved locally.</span>
          )}
        </div>

        <button
          type="button"
          disabled={saving || !isDirty}
          onClick={() => void handleSave()}
          className="inline-flex items-center gap-2 rounded-xl bg-emerald-500 px-4 py-2 text-xs font-semibold text-zinc-950 transition hover:bg-emerald-400 disabled:cursor-not-allowed disabled:opacity-45"
        >
          <Save className="h-3.5 w-3.5" />
          {saving ? "Saving…" : "Save Settings"}
        </button>
      </div>
    </div>
  );
}
