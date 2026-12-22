use crate::alerts;
use crate::storage::{self, AppSettings, AppUsage, DayRecord, PersistedData};
use crate::tray;
use crate::win_focus::{self, ActiveApp};
use chrono::Utc;
use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tauri::AppHandle;
use tokio::time::MissedTickBehavior;

const HEARTBEAT_SAVE_INTERVAL_SECS: u64 = 30;
const TRAY_UPDATE_INTERVAL_SECS: u64 = 60;
const SLEEP_THRESHOLD_SECS: i64 = 10;
const MAX_HISTORY_DAYS: usize = 90;

pub struct AppControl {
    pub allow_exit: AtomicBool,
}

impl AppControl {
    pub fn new() -> Self {
        Self {
            allow_exit: AtomicBool::new(false),
        }
    }
}

pub struct TrackerState {
    pub data: PersistedData,
    pub paused: bool,
    pub last_tick_utc: i64,
    pub ticks_since_save: u64,
    pub ticks_since_tray_update: u64,
    pub pre_warning_sent: bool,
    pub limit_alert_sent: bool,
    pub snooze_until_utc: Option<i64>,
    pub current_app: Option<ActiveApp>,
}

pub type SharedTracker = Arc<Mutex<TrackerState>>;

#[derive(Debug, Default)]
pub struct TickOutcome {
    pub should_save: bool,
    pub should_update_tray: bool,
    pub tray_total_seconds: u64,
    pub tray_limit_minutes: u64,
    pub tray_paused: bool,
    pub pre_warning_message: Option<String>,
    pub open_popup: bool,
    pub external_alert_payload: Option<(AppSettings, u64, Vec<AppUsage>)>,
}

impl TrackerState {
    pub fn new(data: PersistedData) -> Self {
        Self {
            data,
            paused: false,
            last_tick_utc: Utc::now().timestamp(),
            ticks_since_save: 0,
            ticks_since_tray_update: 0,
            pre_warning_sent: false,
            limit_alert_sent: false,
            snooze_until_utc: None,
            current_app: None,
        }
    }

    /// Archives yesterday into `history` and resets today's counters and alert flags on date change.
    pub fn rollover_if_needed(&mut self, today_str: &str) -> bool {
        if self.data.today.date == today_str {
            return false;
        }

        if self.data.today.total_seconds > 0 || !self.data.today.apps.is_empty() {
            let old_date = self.data.today.date.clone();
            self.data.history.retain(|d| d.date != old_date);
            self.data.history.push(self.data.today.clone());
            self.data.history.sort_by(|a, b| b.date.cmp(&a.date));
            self.data.history.truncate(MAX_HISTORY_DAYS);
        }

        self.data.today = DayRecord::new(today_str.to_string());
        self.pre_warning_sent = false;
        self.limit_alert_sent = false;
        self.snooze_until_utc = None;
        self.ticks_since_save = 0;
        self.current_app = None;
        true
    }

    /// Processes a single 1-second master-clock tick.
    ///
    /// Guarantees:
    /// 1. Sleep/Hibernate awareness: if wall-clock delta exceeds 10s (or goes backward), zero seconds are added.
    /// 2. Zero double-counting: each active tick adds exactly 1s to `today.total_seconds` AND 1s to the
    ///    single foreground `ActiveApp`, so `sum(app_seconds.values()) == today.total_seconds` strictly holds.
    pub fn record_tick(
        &mut self,
        now_utc: i64,
        today_str: &str,
        active_app: Option<ActiveApp>,
    ) -> TickOutcome {
        let mut outcome = TickOutcome::default();

        if self.rollover_if_needed(today_str) {
            outcome.should_save = true;
            outcome.should_update_tray = true;
        }

        let delta = now_utc - self.last_tick_utc;
        self.last_tick_utc = now_utc;

        if delta > SLEEP_THRESHOLD_SECS || delta < 0 {
            // System resumed from Sleep / Hibernate or clock jumped backwards; never log slept time.
            outcome.should_update_tray = true;
            outcome.tray_total_seconds = self.data.today.total_seconds;
            outcome.tray_limit_minutes = self.data.settings.daily_limit_minutes;
            outcome.tray_paused = self.paused;
            return outcome;
        }

        if !self.paused {
            let app = active_app.unwrap_or_else(win_focus::system_desktop);
            self.data.today.total_seconds += 1;

            let entry = self
                .data
                .today
                .apps
                .entry(app.exe_name.clone())
                .or_insert_with(|| AppUsage {
                    exe_name: app.exe_name.clone(),
                    display_name: app.display_name.clone(),
                    seconds: 0,
                });
            entry.display_name = app.display_name.clone();
            entry.seconds += 1;

            self.current_app = Some(app);
            self.ticks_since_save += 1;
            self.ticks_since_tray_update += 1;

            // Check progressive alert thresholds.
            let limit_secs = self.data.settings.daily_limit_minutes.saturating_mul(60);
            let pre_offset_secs = self
                .data
                .settings
                .pre_warning_offset_minutes
                .saturating_mul(60);

            if self.data.settings.pre_warning_enabled
                && !self.pre_warning_sent
                && limit_secs > 0
                && pre_offset_secs > 0
                && pre_offset_secs < limit_secs
            {
                let warn_at = limit_secs - pre_offset_secs;
                if self.data.today.total_seconds >= warn_at
                    && self.data.today.total_seconds < limit_secs
                {
                    self.pre_warning_sent = true;
                    outcome.pre_warning_message =
                        Some(self.data.settings.pre_warning_message.clone());
                }
            }

            if limit_secs > 0 && self.data.today.total_seconds >= limit_secs {
                if !self.limit_alert_sent {
                    self.limit_alert_sent = true;
                    self.snooze_until_utc = None;
                    outcome.open_popup = true;
                    outcome.external_alert_payload = Some((
                        self.data.settings.clone(),
                        self.data.today.total_seconds,
                        top_apps(&self.data.today, 3),
                    ));
                } else if let Some(snooze_until) = self.snooze_until_utc {
                    if now_utc >= snooze_until {
                        self.snooze_until_utc = None;
                        outcome.open_popup = true;
                    }
                }
            }

            if self.ticks_since_save >= HEARTBEAT_SAVE_INTERVAL_SECS {
                self.ticks_since_save = 0;
                outcome.should_save = true;
            }
        } else {
            self.current_app = None;
            self.ticks_since_tray_update += 1;
        }

        if self.ticks_since_tray_update >= TRAY_UPDATE_INTERVAL_SECS {
            self.ticks_since_tray_update = 0;
            outcome.should_update_tray = true;
        }

        outcome.tray_total_seconds = self.data.today.total_seconds;
        outcome.tray_limit_minutes = self.data.settings.daily_limit_minutes;
        outcome.tray_paused = self.paused;
        outcome
    }
}

/// Returns apps sorted descending by duration (then ascending by display name).
pub fn sorted_apps(day: &DayRecord) -> Vec<AppUsage> {
    let mut apps: Vec<AppUsage> = day.apps.values().cloned().collect();
    apps.sort_by(|a, b| {
        b.seconds
            .cmp(&a.seconds)
            .then_with(|| a.display_name.to_lowercase().cmp(&b.display_name.to_lowercase()))
    });
    apps
}

pub fn top_apps(day: &DayRecord, limit: usize) -> Vec<AppUsage> {
    let mut apps = sorted_apps(day);
    apps.truncate(limit);
    apps
}

/// Spawns the single 1-second master tracking loop on the Tokio runtime.
pub fn spawn_tracker(app: AppHandle, state: SharedTracker) {
    tauri::async_runtime::spawn(async move {
        let mut interval = tokio::time::interval(Duration::from_secs(1));
        interval.set_missed_tick_behavior(MissedTickBehavior::Skip);
        // Consume the immediate initial tick so the first counted second happens after ~1s.
        interval.tick().await;

        loop {
            interval.tick().await;

            // Query Win32 focus outside the mutex so OS calls never contend with UI IPC reads.
            let is_paused = state.lock().map(|g| g.paused).unwrap_or(false);
            let active_app = if is_paused {
                None
            } else {
                Some(win_focus::get_foreground_app())
            };

            let now_utc = Utc::now().timestamp();
            let today_str = storage::local_today_str();

            let (outcome, snapshot_for_save) = match state.lock() {
                Ok(mut guard) => {
                    let outcome = guard.record_tick(now_utc, &today_str, active_app);
                    let snapshot = if outcome.should_save {
                        Some(guard.data.clone())
                    } else {
                        None
                    };
                    (outcome, snapshot)
                }
                Err(_) => continue,
            };

            if let Some(data) = snapshot_for_save {
                if let Err(err) = storage::save_data(&data) {
                    eprintln!("[RawTime] Heartbeat save error: {err}");
                }
            }

            if outcome.should_update_tray {
                tray::update_tray_menu(
                    &app,
                    outcome.tray_total_seconds,
                    outcome.tray_limit_minutes,
                    outcome.tray_paused,
                );
            }

            if let Some(msg) = outcome.pre_warning_message {
                alerts::send_pre_warning(&app, &msg);
            }

            if outcome.open_popup {
                alerts::spawn_wakeup_popup(&app);
            }

            if let Some((settings, total_secs, top)) = outcome.external_alert_payload {
                alerts::dispatch_external_alerts(settings, total_secs, top);
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn app(exe: &str, display: &str) -> ActiveApp {
        ActiveApp {
            exe_name: exe.to_string(),
            display_name: display.to_string(),
        }
    }

    #[test]
    fn enforces_zero_double_counting_invariant() {
        let mut data = PersistedData::new_today();
        data.today.date = "2026-12-22".to_string();
        let mut state = TrackerState::new(data);
        state.last_tick_utc = 1_000;

        // 45 ticks focused on Chrome, 15 ticks focused on Discord = exactly 60s total.
        for i in 1..=45 {
            state.record_tick(1_000 + i, "2026-12-22", Some(app("chrome.exe", "Google Chrome")));
        }
        for i in 46..=60 {
            state.record_tick(1_000 + i, "2026-12-22", Some(app("discord.exe", "Discord")));
        }

        let app_sum: u64 = state.data.today.apps.values().map(|a| a.seconds).sum();
        assert_eq!(state.data.today.total_seconds, 60);
        assert_eq!(app_sum, 60);
        assert_eq!(state.data.today.apps["chrome.exe"].seconds, 45);
        assert_eq!(state.data.today.apps["discord.exe"].seconds, 15);
    }

    #[test]
    fn ignores_sleep_hibernate_gaps() {
        let mut data = PersistedData::new_today();
        data.today.date = "2026-12-22".to_string();
        let mut state = TrackerState::new(data);
        state.last_tick_utc = 1_000;

        state.record_tick(1_001, "2026-12-22", Some(app("code.exe", "VS Code")));
        // Simulate 2-hour Windows sleep.
        state.record_tick(1_001 + 7_200, "2026-12-22", Some(app("code.exe", "VS Code")));
        assert_eq!(state.data.today.total_seconds, 1);
        assert_eq!(state.data.today.apps["code.exe"].seconds, 1);
    }

    #[test]
    fn rolls_over_at_midnight_and_resets_alerts() {
        let mut data = PersistedData::new_today();
        data.today.date = "2026-12-21".to_string();
        let mut state = TrackerState::new(data);
        state.last_tick_utc = 1_000;
        state.pre_warning_sent = true;
        state.limit_alert_sent = true;
        state.snooze_until_utc = Some(9_999);

        state.record_tick(1_001, "2026-12-21", Some(app("code.exe", "VS Code")));
        let outcome = state.record_tick(1_002, "2026-12-22", Some(app("chrome.exe", "Google Chrome")));

        assert!(outcome.should_save);
        assert_eq!(state.data.history.len(), 1);
        assert_eq!(state.data.history[0].date, "2026-12-21");
        assert_eq!(state.data.history[0].total_seconds, 1);
        assert_eq!(state.data.today.date, "2026-12-22");
        assert_eq!(state.data.today.total_seconds, 1);
        assert!(!state.pre_warning_sent);
        assert!(!state.limit_alert_sent);
        assert!(state.snooze_until_utc.is_none());
    }
}
