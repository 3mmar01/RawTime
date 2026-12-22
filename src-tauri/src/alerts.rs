use crate::storage::{self, AppSettings, AppUsage, SmtpConfig, WebhookConfig};
use chrono::Utc;
use lettre::message::header::ContentType;
use lettre::message::Mailbox;
use lettre::transport::smtp::authentication::Credentials;
use lettre::{AsyncSmtpTransport, AsyncTransport, Message, Tokio1Executor};
use serde_json::json;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;
use tauri::webview::WebviewWindowBuilder;
use tauri::{AppHandle, Manager, WebviewUrl};
use tauri_plugin_notification::NotificationExt;

static CREATING_POPUP: AtomicBool = AtomicBool::new(false);

pub fn send_pre_warning(app: &AppHandle, message: &str) {
    let _ = app
        .notification()
        .builder()
        .title("RawTime — Screen Time Reminder")
        .body(message)
        .show();
}

pub fn spawn_wakeup_popup(app: &AppHandle) {
    if let Some(window) = app.get_webview_window("popup") {
        let _ = window.unminimize();
        let _ = window.show();
        let _ = window.set_always_on_top(true);
        let _ = window.set_focus();
        return;
    }

    if CREATING_POPUP
        .compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst)
        .is_ok()
    {
        let handle = app.clone();
        std::thread::spawn(move || {
            if handle.get_webview_window("popup").is_none() {
                let _ = WebviewWindowBuilder::new(
                    &handle,
                    "popup",
                    WebviewUrl::App("index.html#/popup".into()),
                )
                .title("RawTime — Time to Take a Break")
                .inner_size(480.0, 560.0)
                .resizable(false)
                .center()
                .always_on_top(true)
                .focused(true)
                .decorations(true)
                .build();
            }
            CREATING_POPUP.store(false, Ordering::SeqCst);
        });
    }
}

pub fn dispatch_external_alerts(
    settings: AppSettings,
    total_seconds: u64,
    top_apps: Vec<AppUsage>,
) {
    if settings.webhook.enabled && !settings.webhook.url.trim().is_empty() {
        let webhook_cfg = settings.webhook.clone();
        let msg = settings.limit_reached_message.clone();
        let limit_mins = settings.daily_limit_minutes;
        let apps = top_apps.clone();
        tauri::async_runtime::spawn(async move {
            if let Err(err) = send_webhook(&webhook_cfg, &msg, total_seconds, limit_mins, &apps).await
            {
                eprintln!("[RawTime] Webhook alert error: {err}");
            }
        });
    }

    if settings.smtp.enabled && !settings.smtp.host.trim().is_empty() {
        let smtp_cfg = settings.smtp.clone();
        let body = format_alert_summary(
            &settings.limit_reached_message,
            total_seconds,
            settings.daily_limit_minutes,
            &top_apps,
        );
        tauri::async_runtime::spawn(async move {
            if let Err(err) =
                send_smtp_email(&smtp_cfg, "RawTime — Daily Screen Time Limit Reached", &body).await
            {
                eprintln!("[RawTime] SMTP alert error: {err}");
            }
        });
    }
}

pub fn format_alert_summary(
    message: &str,
    total_seconds: u64,
    daily_limit_minutes: u64,
    top_apps: &[AppUsage],
) -> String {
    let total_str = storage::format_hm(total_seconds);
    let limit_str = storage::format_hm(daily_limit_minutes.saturating_mul(60));
    let mut lines = vec![
        message.to_string(),
        String::new(),
        format!("Today's screen time: {total_str} / {limit_str}"),
    ];

    if !top_apps.is_empty() {
        lines.push("Top apps today:".to_string());
        for (idx, app) in top_apps.iter().take(3).enumerate() {
            lines.push(format!(
                "  {}. {} — {}",
                idx + 1,
                app.display_name,
                storage::format_hm(app.seconds)
            ));
        }
    }

    lines.join("\n")
}

fn percent_encode(input: &str) -> String {
    let mut out = String::with_capacity(input.len() * 2);
    for byte in input.bytes() {
        if byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.' | b'~') {
            out.push(byte as char);
        } else {
            out.push_str(&format!("%{byte:02X}"));
        }
    }
    out
}

pub async fn send_webhook(
    cfg: &WebhookConfig,
    message: &str,
    total_seconds: u64,
    daily_limit_minutes: u64,
    top_apps: &[AppUsage],
) -> Result<String, String> {
    let raw_url = cfg.url.trim();
    if raw_url.is_empty() {
        return Err("Webhook URL cannot be empty.".to_string());
    }

    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(10))
        .build()
        .map_err(|e| format!("Failed to build HTTP client: {e}"))?;

    let total_formatted = storage::format_hm(total_seconds);
    let summary = format_alert_summary(message, total_seconds, daily_limit_minutes, top_apps);

    let response = if cfg.method.eq_ignore_ascii_case("GET") {
        let has_placeholder = raw_url.contains("{message}") || raw_url.contains("{total}");
        let mut target_url = raw_url
            .replace("{message}", &percent_encode(message))
            .replace("{total}", &percent_encode(&total_formatted));

        if !has_placeholder {
            let sep = if target_url.contains('?') { '&' } else { '?' };
            target_url.push(sep);
            target_url.push_str("text=");
            target_url.push_str(&percent_encode(&summary));
        }

        client
            .get(&target_url)
            .send()
            .await
            .map_err(|e| format!("Webhook GET request failed: {e}"))?
    } else {
        let payload = json!({
            "app": "RawTime",
            "message": message,
            "content": summary, // Discord webhook compatible
            "text": summary,    // Slack / generic webhook compatible
            "total_seconds": total_seconds,
            "total_formatted": total_formatted,
            "daily_limit_minutes": daily_limit_minutes,
            "top_apps": top_apps,
            "timestamp": Utc::now().to_rfc3339(),
        });

        client
            .post(raw_url)
            .json(&payload)
            .send()
            .await
            .map_err(|e| format!("Webhook POST request failed: {e}"))?
    };

    let status = response.status();
    if status.is_success() {
        Ok(format!("Webhook delivered (HTTP {status})."))
    } else {
        let body = response.text().await.unwrap_or_default();
        let snippet: String = body.chars().take(180).collect();
        Err(format!("Webhook returned HTTP {status}: {snippet}"))
    }
}

pub async fn send_smtp_email(
    cfg: &SmtpConfig,
    subject: &str,
    body: &str,
) -> Result<String, String> {
    let host = cfg.host.trim();
    let from = cfg.from_email.trim();
    let to = cfg.to_email.trim();

    if host.is_empty() {
        return Err("SMTP host cannot be empty.".to_string());
    }
    if from.is_empty() || to.is_empty() {
        return Err("From and To email addresses are required.".to_string());
    }

    let from_mailbox: Mailbox = from
        .parse()
        .map_err(|e| format!("Invalid From email address: {e}"))?;
    let to_mailbox: Mailbox = to
        .parse()
        .map_err(|e| format!("Invalid To email address: {e}"))?;

    let email = Message::builder()
        .from(from_mailbox)
        .to(to_mailbox)
        .subject(subject)
        .header(ContentType::TEXT_PLAIN)
        .body(body.to_string())
        .map_err(|e| format!("Failed to construct email message: {e}"))?;

    let mut builder = if cfg.use_starttls {
        AsyncSmtpTransport::<Tokio1Executor>::starttls_relay(host)
            .map_err(|e| format!("Failed to configure STARTTLS SMTP relay: {e}"))?
    } else {
        AsyncSmtpTransport::<Tokio1Executor>::relay(host)
            .map_err(|e| format!("Failed to configure SMTPS relay: {e}"))?
    }
    .port(cfg.port);

    if !cfg.username.trim().is_empty() {
        builder = builder.credentials(Credentials::new(
            cfg.username.clone(),
            cfg.password.clone(),
        ));
    }

    let mailer = builder.build();
    mailer
        .send(email)
        .await
        .map_err(|e| format!("SMTP send failed: {e}"))?;

    Ok("Email sent successfully.".to_string())
}
