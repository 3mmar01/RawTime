import { invoke } from "@tauri-apps/api/core";
import type {
  AppSettings,
  DashboardState,
  PopupState,
  SmtpConfig,
  WebhookConfig,
} from "../types";

export const api = {
  getDashboardState: () => invoke<DashboardState>("get_dashboard_state"),
  togglePause: () => invoke<boolean>("toggle_pause"),
  getSettings: () => invoke<AppSettings>("get_settings"),
  updateSettings: (settings: AppSettings) =>
    invoke<AppSettings>("update_settings", { settings }),
  getPopupState: () => invoke<PopupState>("get_popup_state"),
  snoozeAlert: (minutes: number) => invoke<void>("snooze_alert", { minutes }),
  dismissPopup: () => invoke<void>("dismiss_popup"),
  previewPopup: () => invoke<void>("preview_popup"),
  getAutostartEnabled: () => invoke<boolean>("get_autostart_enabled"),
  setAutostartEnabled: (enabled: boolean) =>
    invoke<boolean>("set_autostart_enabled", { enabled }),
  testWebhook: (config: WebhookConfig) => invoke<string>("test_webhook", { config }),
  testSmtp: (config: SmtpConfig) => invoke<string>("test_smtp", { config }),
};
