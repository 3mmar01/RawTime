mod alerts;
mod commands;
mod storage;
mod tracker;
mod tray;
mod win_focus;

use std::sync::atomic::Ordering;
use std::sync::{Arc, Mutex};
use tauri::{Manager, RunEvent, WindowEvent};
use tracker::{AppControl, SharedTracker, TrackerState};

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let initial_data = storage::load_data();
    let shared_state: SharedTracker = Arc::new(Mutex::new(TrackerState::new(initial_data)));
    let setup_state = shared_state.clone();

    let app = tauri::Builder::default()
        // Single instance must be registered first so secondary launches are intercepted immediately.
        .plugin(tauri_plugin_single_instance::init(|app, args, _cwd| {
            if !args.iter().any(|arg| arg == "--minimized") {
                tray::open_dashboard(app);
            }
        }))
        .plugin(tauri_plugin_autostart::init(
            tauri_plugin_autostart::MacosLauncher::LaunchAgent,
            Some(vec!["--minimized"]),
        ))
        .plugin(tauri_plugin_notification::init())
        .manage(shared_state)
        .manage(AppControl::new())
        .on_window_event(|window, event| {
            // Let Tauri natively destroy the WebView on close so only the tiny Rust daemon stays
            // in memory (RunEvent::ExitRequested prevents process exit). Flush state off-thread.
            if let WindowEvent::CloseRequested { .. } = event {
                if let Some(shared) = window.app_handle().try_state::<SharedTracker>() {
                    if let Ok(guard) = shared.lock() {
                        let snapshot = guard.data.clone();
                        std::thread::spawn(move || {
                            if let Err(err) = storage::save_data(&snapshot) {
                                eprintln!("[RawTime] Save on window close error: {err}");
                            }
                        });
                    }
                }
            }
        })
        .setup(move |app| {
            tray::setup_tray(app, &setup_state)?;
            tracker::spawn_tracker(app.handle().clone(), setup_state.clone());

            // Silent tray startup when launched with `--minimized` (e.g., Windows boot autostart).
            let start_minimized = std::env::args().any(|arg| arg == "--minimized");
            if !start_minimized {
                tray::create_dashboard_window(app.handle());
            }

            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::get_dashboard_state,
            commands::toggle_pause,
            commands::get_settings,
            commands::update_settings,
            commands::get_popup_state,
            commands::snooze_alert,
            commands::dismiss_popup,
            commands::preview_popup,
            commands::get_autostart_enabled,
            commands::set_autostart_enabled,
            commands::test_webhook,
            commands::test_smtp,
        ])
        .build(tauri::generate_context!())
        .expect("error while building RawTime application");

    app.run(|app_handle, event| match event {
        RunEvent::ExitRequested { api, code, .. } => {
            let allow_exit = app_handle
                .try_state::<AppControl>()
                .map(|c| c.allow_exit.load(Ordering::SeqCst))
                .unwrap_or(false);

            if !allow_exit && code.is_none() {
                api.prevent_exit();
            } else if let Some(shared) = app_handle.try_state::<SharedTracker>() {
                if let Ok(guard) = shared.lock() {
                    let _ = storage::save_data(&guard.data);
                }
            }
        }
        RunEvent::Exit => {
            if let Some(shared) = app_handle.try_state::<SharedTracker>() {
                if let Ok(guard) = shared.lock() {
                    let _ = storage::save_data(&guard.data);
                }
            }
        }
        _ => {}
    });
}
