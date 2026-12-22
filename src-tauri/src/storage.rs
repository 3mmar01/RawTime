use chrono::Local;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs::{self, File};
use std::io::Write;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct AppUsage {
    pub exe_name: String,
    pub display_name: String,
    pub seconds: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DayRecord {
    pub date: String,
    pub total_seconds: u64,
    #[serde(default)]
    pub apps: HashMap<String, AppUsage>,
}

impl DayRecord {
    pub fn new(date: String) -> Self {
        Self {
            date,
            total_seconds: 0,
            apps: HashMap::new(),
        }
    }

    /// Ensures the zero-double-counting invariant: `total_seconds == sum(apps.values().seconds)`.
    pub fn reconcile_total(&mut self) {
        self.total_seconds = self.apps.values().map(|app| app.seconds).sum();
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct WebhookConfig {
    pub enabled: bool,
    pub url: String,
    pub method: String,
}

impl Default for WebhookConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            url: String::new(),
            method: "POST".to_string(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct SmtpConfig {
    pub enabled: bool,
    pub host: String,
    pub port: u16,
    pub username: String,
    pub password: String,
    pub from_email: String,
    pub to_email: String,
    pub use_starttls: bool,
}

impl Default for SmtpConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            host: String::new(),
            port: 587,
            username: String::new(),
            password: String::new(),
            from_email: String::new(),
            to_email: String::new(),
            use_starttls: true,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct AppSettings {
    pub daily_limit_minutes: u64,
    pub pre_warning_enabled: bool,
    pub pre_warning_offset_minutes: u64,
    pub pre_warning_message: String,
    pub limit_reached_message: String,
    pub webhook: WebhookConfig,
    pub smtp: SmtpConfig,
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            daily_limit_minutes: 240, // 4 hours
            pre_warning_enabled: true,
            pre_warning_offset_minutes: 60, // 1 hour before limit
            pre_warning_message: "Heads up: 1 hour left before your daily screen time limit."
                .to_string(),
            limit_reached_message:
                "You've reached your daily screen time limit. Time to step away and recharge."
                    .to_string(),
            webhook: WebhookConfig::default(),
            smtp: SmtpConfig::default(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PersistedData {
    #[serde(default)]
    pub settings: AppSettings,
    pub today: DayRecord,
    #[serde(default)]
    pub history: Vec<DayRecord>,
}

impl PersistedData {
    pub fn new_today() -> Self {
        Self {
            settings: AppSettings::default(),
            today: DayRecord::new(local_today_str()),
            history: Vec::new(),
        }
    }
}

pub fn local_today_str() -> String {
    Local::now().date_naive().format("%Y-%m-%d").to_string()
}

pub fn format_hm(seconds: u64) -> String {
    let hours = seconds / 3600;
    let minutes = (seconds % 3600) / 60;
    format!("{hours:02}h {minutes:02}m")
}

#[allow(dead_code)]
pub fn format_hms(seconds: u64) -> String {
    let hours = seconds / 3600;
    let minutes = (seconds % 3600) / 60;
    let secs = seconds % 60;
    format!("{hours:02}:{minutes:02}:{secs:02}")
}

pub fn data_file_path() -> PathBuf {
    #[cfg(windows)]
    {
        if let Some(appdata) = std::env::var_os("APPDATA") {
            return PathBuf::from(appdata).join("RawTime").join("data.json");
        }
    }

    #[cfg(not(windows))]
    {
        if let Some(xdg) = std::env::var_os("XDG_CONFIG_HOME") {
            return PathBuf::from(xdg).join("RawTime").join("data.json");
        }
        if let Some(home) = std::env::var_os("HOME") {
            return PathBuf::from(home)
                .join(".config")
                .join("RawTime")
                .join("data.json");
        }
    }

    PathBuf::from("RawTime").join("data.json")
}

pub fn load_data() -> PersistedData {
    load_data_from_path(&data_file_path())
}

pub fn load_data_from_path(path: &Path) -> PersistedData {
    let Ok(contents) = fs::read_to_string(path) else {
        return PersistedData::new_today();
    };

    let Ok(mut data) = serde_json::from_str::<PersistedData>(&contents) else {
        return PersistedData::new_today();
    };

    // Keep totals strictly consistent with per-app sums after any external/manual file edit.
    data.today.reconcile_total();
    for day in &mut data.history {
        day.reconcile_total();
    }

    let today_str = local_today_str();
    if data.today.date != today_str {
        if data.today.total_seconds > 0 || !data.today.apps.is_empty() {
            let old_date = data.today.date.clone();
            data.history.retain(|d| d.date != old_date);
            data.history.push(data.today);
            data.history.sort_by(|a, b| b.date.cmp(&a.date));
            data.history.truncate(90);
        }
        data.today = DayRecord::new(today_str);
    }

    data
}

pub fn save_data(data: &PersistedData) -> Result<(), String> {
    save_data_to_path(&data_file_path(), data)
}

/// Atomically writes JSON state using `data.json.tmp` -> `sync_all()` -> rename to `data.json`.
pub fn save_data_to_path(path: &Path, data: &PersistedData) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)
            .map_err(|e| format!("Failed to create data directory {}: {e}", parent.display()))?;
    }

    let mut tmp_name = path
        .file_name()
        .map(|n| n.to_os_string())
        .unwrap_or_else(|| "data.json".into());
    tmp_name.push(".tmp");
    let tmp_path = path.with_file_name(tmp_name);

    let json = serde_json::to_vec_pretty(data)
        .map_err(|e| format!("Failed to serialize RawTime state: {e}"))?;

    {
        let mut file = File::create(&tmp_path)
            .map_err(|e| format!("Failed to create temp file {}: {e}", tmp_path.display()))?;
        file.write_all(&json)
            .map_err(|e| format!("Failed to write temp file {}: {e}", tmp_path.display()))?;
        file.sync_all()
            .map_err(|e| format!("Failed to fsync temp file {}: {e}", tmp_path.display()))?;
    }

    if let Err(first_err) = fs::rename(&tmp_path, path) {
        // On Windows, handle transient overwrite errors by removing the target and retrying once.
        let _ = fs::remove_file(path);
        fs::rename(&tmp_path, path).map_err(|second_err| {
            format!(
                "Failed to atomically rename {} -> {}: {first_err}; retry failed: {second_err}",
                tmp_path.display(),
                path.display()
            )
        })?;
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_durations() {
        assert_eq!(format_hm(0), "00h 00m");
        assert_eq!(format_hm(6300), "01h 45m");
        assert_eq!(format_hm(14400), "04h 00m");
        assert_eq!(format_hms(6309), "01:45:09");
    }

    #[test]
    fn atomic_save_and_load_roundtrip() {
        let dir = std::env::temp_dir().join(format!("rawtime_test_{}", std::process::id()));
        let path = dir.join("data.json");

        let mut data = PersistedData::new_today();
        data.today.apps.insert(
            "chrome.exe".to_string(),
            AppUsage {
                exe_name: "chrome.exe".to_string(),
                display_name: "Google Chrome".to_string(),
                seconds: 120,
            },
        );
        data.today.reconcile_total();

        save_data_to_path(&path, &data).expect("atomic save succeeds");
        assert!(path.exists());
        assert!(!path.with_file_name("data.json.tmp").exists());

        let loaded = load_data_from_path(&path);
        assert_eq!(loaded.today.total_seconds, 120);
        assert_eq!(loaded.today.apps["chrome.exe"].display_name, "Google Chrome");

        let _ = fs::remove_dir_all(&dir);
    }
}
