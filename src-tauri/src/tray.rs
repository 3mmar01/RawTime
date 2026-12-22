use crate::storage;
use crate::tracker::{AppControl, SharedTracker};
use std::sync::atomic::{AtomicBool, Ordering};
use tauri::menu::{MenuBuilder, MenuItem, MenuItemBuilder};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::webview::WebviewWindowBuilder;
use tauri::{App, AppHandle, Manager, WebviewUrl, Wry};

pub const TRAY_ID: &str = "rawtime-tray";
static CREATING_MAIN: AtomicBool = AtomicBool::new(false);

pub struct TrayHandles {
    pub status_item: MenuItem<Wry>,
    pub pause_item: MenuItem<Wry>,
}

pub fn format_status_label(total_seconds: u64, daily_limit_minutes: u64, paused: bool) -> String {
    let total = storage::format_hm(total_seconds);
    let limit = storage::format_hm(daily_limit_minutes.saturating_mul(60));
    if paused {
        format!("Today: {total} / {limit} (Paused)")
    } else {
        format!("Today: {total} / {limit}")
    }
}

pub fn create_dashboard_window(app: &AppHandle) {
    if app.get_webview_window("main").is_some() {
        return;
    }

    let _ = WebviewWindowBuilder::new(app, "main", WebviewUrl::App("index.html".into()))
        .title("RawTime")
        .inner_size(960.0, 680.0)
        .min_inner_size(760.0, 560.0)
        .center()
        .focused(true)
        .build();
}

pub fn open_dashboard(app: &AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.unminimize();
        let _ = window.show();
        let _ = window.set_focus();
        return;
    }

    if CREATING_MAIN
        .compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst)
        .is_ok()
    {
        let handle = app.clone();
        std::thread::spawn(move || {
            create_dashboard_window(&handle);
            CREATING_MAIN.store(false, Ordering::SeqCst);
        });
    }
}

pub fn update_tray_menu(
    app: &AppHandle,
    total_seconds: u64,
    daily_limit_minutes: u64,
    paused: bool,
) {
    let status_text = format_status_label(total_seconds, daily_limit_minutes, paused);
    let pause_text = if paused {
        "Resume Tracking"
    } else {
        "Pause Tracking"
    };

    if let Some(handles) = app.try_state::<TrayHandles>() {
        let _ = handles.status_item.set_text(&status_text);
        let _ = handles.pause_item.set_text(pause_text);
    }

    if let Some(tray) = app.tray_by_id(TRAY_ID) {
        let _ = tray.set_tooltip(Some(format!("RawTime — {status_text}")));
    }
}

pub fn setup_tray(app: &App, state: &SharedTracker) -> tauri::Result<()> {
    let (total_seconds, daily_limit_minutes, paused) = state
        .lock()
        .map(|g| {
            (
                g.data.today.total_seconds,
                g.data.settings.daily_limit_minutes,
                g.paused,
            )
        })
        .unwrap_or((0, 240, false));

    let initial_status = format_status_label(total_seconds, daily_limit_minutes, paused);
    let initial_pause_text = if paused {
        "Resume Tracking"
    } else {
        "Pause Tracking"
    };

    let status_item = MenuItemBuilder::with_id("status", &initial_status)
        .enabled(false)
        .build(app)?;
    let open_item = MenuItemBuilder::with_id("open_dashboard", "Open Dashboard").build(app)?;
    let pause_item = MenuItemBuilder::with_id("toggle_pause", initial_pause_text).build(app)?;
    let quit_item = MenuItemBuilder::with_id("quit", "Quit").build(app)?;

    let menu = MenuBuilder::new(app)
        .item(&status_item)
        .separator()
        .item(&open_item)
        .item(&pause_item)
        .separator()
        .item(&quit_item)
        .build()?;

    app.manage(TrayHandles {
        status_item,
        pause_item,
    });

    let mut builder = TrayIconBuilder::with_id(TRAY_ID)
        .tooltip(format!("RawTime — {initial_status}"))
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                open_dashboard(tray.app_handle());
            }
        })
        .on_menu_event(|app_handle, event| match event.id().as_ref() {
            "open_dashboard" => open_dashboard(app_handle),
            "toggle_pause" => {
                if let Some(shared) = app_handle.try_state::<SharedTracker>() {
                    let snapshot = shared.lock().ok().map(|mut g| {
                        g.paused = !g.paused;
                        if g.paused {
                            g.current_app = None;
                        }
                        (
                            g.data.today.total_seconds,
                            g.data.settings.daily_limit_minutes,
                            g.paused,
                        )
                    });
                    if let Some((total, limit, is_paused)) = snapshot {
                        update_tray_menu(app_handle, total, limit, is_paused);
                    }
                }
            }
            "quit" => {
                if let Some(shared) = app_handle.try_state::<SharedTracker>() {
                    if let Ok(guard) = shared.lock() {
                        if let Err(err) = storage::save_data(&guard.data) {
                            eprintln!("[RawTime] Failed to flush state on quit: {err}");
                        }
                    }
                }
                if let Some(control) = app_handle.try_state::<AppControl>() {
                    control.allow_exit.store(true, Ordering::SeqCst);
                }
                app_handle.exit(0);
            }
            _ => {}
        });

    if let Some(icon) = app.default_window_icon() {
        builder = builder.icon(icon.clone());
    }

    let _tray = builder.build(app)?;
    Ok(())
}
