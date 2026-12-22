export interface ActiveApp {
  exe_name: string;
  display_name: string;
}

export interface AppUsage {
  exe_name: string;
  display_name: string;
  seconds: number;
}

export interface DaySummary {
  date: string;
  total_seconds: number;
  apps: AppUsage[];
}

export interface WebhookConfig {
  enabled: boolean;
  url: string;
  method: "POST" | "GET";
}

export interface SmtpConfig {
  enabled: boolean;
  host: string;
  port: number;
  username: string;
  password: string;
  from_email: string;
  to_email: string;
  use_starttls: boolean;
}

export interface AppSettings {
  daily_limit_minutes: number;
  pre_warning_enabled: boolean;
  pre_warning_offset_minutes: number;
  pre_warning_message: string;
  limit_reached_message: string;
  webhook: WebhookConfig;
  smtp: SmtpConfig;
}

export interface DashboardState {
  today: DaySummary;
  paused: boolean;
  current_app: ActiveApp | null;
  settings: AppSettings;
  history_7_days: DaySummary[];
}

export interface PopupState {
  message: string;
  total_seconds: number;
  daily_limit_minutes: number;
  top_apps: AppUsage[];
}
