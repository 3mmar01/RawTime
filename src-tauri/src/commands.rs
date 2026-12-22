use crate::alerts;
use crate::storage::{self, AppSettings, AppUsage, DayRecord, SmtpConfig, WebhookConfig};
use crate::tracker::{self, SharedTracker};
use crate::tray;
use crate::win_focus::ActiveApp;
use chrono::{Days, Local, Utc};
use serde::Serialize;
use tauri::{AppHandle, Manager, State};
use tauri_plugin_autostart::ManagerExt;

#[derive(Debug, Clone, Serialize)]
pub struct DaySummary {
    pub date: String,
    pub total_seconds: u64,
    pub apps: Vec<AppUsage>,
}

#[derive(Debug, Clone, Serialize)]
pub struct DashboardState {
    pub today: DaySummary,
    pub paused: bool,
    pub current_app: Option<ActiveApp>,
    pub settings: AppSettings,
    pub history_7_days: Vec<DaySummary>,
}

#[derive(Debug, Clone, Serialize)]
pub struct PopupState {
    pub message: String,
    pub total_seconds: u64,
    pub daily_limit_minutes: u64,
    pub top_apps: Vec<AppUsage>,
}

fn day_to_summary(day: &DayRecord) -> DaySummary {
    DaySummary {
        date: day.date.clone(),
        total_seconds: day.total_seconds,
        apps: tracker::sorted_apps(day),
    }
}

#[tauri::command]
pub fn get_dashboard_state(state: State<'_, SharedTracker>) -> Result<DashboardState, String> {
    let guard = state
        .lock()
        .map_err(|_| "Tracker state lock poisoned".to_string())?;

    let today_summary = day_to_summary(&guard.data.today);
    let today_naive = Local::now().date_naive();

    // Build a continuous 7-day timeline ending today (oldest -> newest).
    let mut history_7_days = Vec::with_capacity(7);
    for offset in (0..7).rev() {
        let day_date = today_naive
            .checked_sub_days(Days::new(offset))
            .unwrap_or(today_naive);
        let date_str = day_date.format("%Y-%m-%d").to_string();

        if date_str == guard.data.today.date {
            history_7_days.push(today_summary.clone());
        } else if let Some(record) = guard.data.history.iter().find(|r| r.date == date_str) {
            history_7_days.push(day_to_summary(record));
        } else {
            history_7_days.push(DaySummary {
                date: date_str,
                total_seconds: 0,
                apps: Vec::new(),
            });
        }
    }

    Ok(DashboardState {
        today: today_summary,
        paused: guard.paused,
        current_app: guard.current_app.clone(),
        settings: guard.data.settings.clone(),
        history_7_days,
    })
}

#[tauri::command]
pub fn toggle_pause(app: AppHandle, state: State<'_, SharedTracker>) -> Result<bool, String> {
    let (total, limit, paused) = {
        let mut guard = state
            .lock()
            .map_err(|_| "Tracker state lock poisoned".to_string())?;
        guard.paused = !guard.paused;
        if guard.paused {
            guard.current_app = None;
        }
        (
            guard.data.today.total_seconds,
            guard.data.settings.daily_limit_minutes,
            guard.paused,
        )
    };

    tray::update_tray_menu(&app, total, limit, paused);
    Ok(paused)
}

#[tauri::command]
pub fn get_settings(state: State<'_, SharedTracker>) -> Result<AppSettings, String> {
    let guard = state
        .lock()
        .map_err(|_| "Tracker state lock poisoned".to_string())?;
    Ok(guard.data.settings.clone())
}

#[tauri::command]
pub fn update_settings(
    app: AppHandle,
    state: State<'_, SharedTracker>,
    mut settings: AppSettings,
) -> Result<AppSettings, String> {
    settings.daily_limit_minutes = settings.daily_limit_minutes.max(1);

    let limit_secs = settings.daily_limit_minutes.saturating_mul(60);
    if settings.pre_warning_offset_minutes >= settings.daily_limit_minutes {
        settings.pre_warning_offset_minutes = settings.daily_limit_minutes.saturating_sub(1);
    }

    settings.webhook.url = settings.webhook.url.trim().to_string();
    settings.webhook.method = if settings.webhook.method.eq_ignore_ascii_case("GET") {
        "GET".to_string()
    } else {
        "POST".to_string()
    };
    settings.smtp.host = settings.smtp.host.trim().to_string();
    settings.smtp.from_email = settings.smtp.from_email.trim().to_string();
    settings.smtp.to_email = settings.smtp.to_email.trim().to_string();

    let (snapshot, total, limit, paused) = {
        let mut guard = state
            .lock()
            .map_err(|_| "Tracker state lock poisoned".to_string())?;

        // Re-arm alerts if the user raises the daily limit above today's current total.
        if guard.data.today.total_seconds < limit_secs {
            guard.limit_alert_sent = false;
            guard.snooze_until_utc = None;
        }

        let offset_secs = settings.pre_warning_offset_minutes.saturating_mul(60);
        if settings.pre_warning_enabled
            && offset_secs > 0
            && offset_secs < limit_secs
            && guard.data.today.total_seconds < (limit_secs - offset_secs)
        {
            guard.pre_warning_sent = false;
        }

        guard.data.settings = settings.clone();
        (
            guard.data.clone(),
            guard.data.today.total_seconds,
            guard.data.settings.daily_limit_minutes,
            guard.paused,
        )
    };

    storage::save_data(&snapshot)?;
    tray::update_tray_menu(&app, total, limit, paused);
    Ok(settings)
}

#[tauri::command]
pub fn get_popup_state(state: State<'_, SharedTracker>) -> Result<PopupState, String> {
    let guard = state
        .lock()
        .map_err(|_| "Tracker state lock poisoned".to_string())?;
    Ok(PopupState {
        message: guard.data.settings.limit_reached_message.clone(),
        total_seconds: guard.data.today.total_seconds,
        daily_limit_minutes: guard.data.settings.daily_limit_minutes,
        top_apps: tracker::top_apps(&guard.data.today, 3),
    })
}

#[tauri::command]
pub fn snooze_alert(
    app: AppHandle,
    state: State<'_, SharedTracker>,
    minutes: u64,
) -> Result<(), String> {
    let snooze_secs = (minutes.max(1) * 60) as i64;
    {
        let mut guard = state
            .lock()
            .map_err(|_| "Tracker state lock poisoned".to_string())?;
        guard.snooze_until_utc = Some(Utc::now().timestamp() + snooze_secs);
    }

    if let Some(window) = app.get_webview_window("popup") {
        let _ = window.destroy();
    }
    Ok(())
}

#[tauri::command]
pub fn dismiss_popup(app: AppHandle, state: State<'_, SharedTracker>) -> Result<(), String> {
    {
        let mut guard = state
            .lock()
            .map_err(|_| "Tracker state lock poisoned".to_string())?;
        guard.snooze_until_utc = None;
    }

    if let Some(window) = app.get_webview_window("popup") {
        let _ = window.destroy();
    }
    Ok(())
}

#[tauri::command]
pub async fn preview_popup(app: AppHandle) -> Result<(), String> {
    alerts::spawn_wakeup_popup(&app);
    Ok(())
}

#[tauri::command]
pub fn get_autostart_enabled(app: AppHandle) -> Result<bool, String> {
    app.autolaunch()
        .is_enabled()
        .map_err(|e| format!("Failed to read autostart status: {e}"))
}

#[tauri::command]
pub fn set_autostart_enabled(app: AppHandle, enabled: bool) -> Result<bool, String> {
    let manager = app.autolaunch();
    if enabled {
        manager
            .enable()
            .map_err(|e| format!("Failed to enable autostart: {e}"))?;
    } else {
        manager
            .disable()
            .map_err(|e| format!("Failed to disable autostart: {e}"))?;
    }
    manager
        .is_enabled()
        .map_err(|e| format!("Failed to confirm autostart status: {e}"))
}

#[tauri::command]
pub async fn test_webhook(
    config: WebhookConfig,
    state: State<'_, SharedTracker>,
) -> Result<String, String> {
    let (total_secs, limit_mins, top) = {
        let guard = state
            .lock()
            .map_err(|_| "Tracker state lock poisoned".to_string())?;
        (
            guard.data.today.total_seconds,
            guard.data.settings.daily_limit_minutes,
            tracker::top_apps(&guard.data.today, 3),
        )
    };

    alerts::send_webhook(
        &config,
        "RawTime test alert: your webhook integration is working.",
        total_secs,
        limit_mins,
        &top,
    )
    .await
}

#[tauri::command]
pub async fn test_smtp(
    config: SmtpConfig,
    state: State<'_, SharedTracker>,
) -> Result<String, String> {
    let (total_secs, limit_mins, top) = {
        let guard = state
            .lock()
            .map_err(|_| "Tracker state lock poisoned".to_string())?;
        (
            guard.data.today.total_seconds,
            guard.data.settings.daily_limit_minutes,
            tracker::top_apps(&guard.data.today, 3),
        )
    };

    let body = alerts::format_alert_summary(
        "RawTime test email: your SMTP integration is working.",
        total_secs,
        limit_mins,
        &top,
    );

    alerts::send_smtp_email(&config, "RawTime — Test Alert", &body).await
}
