# RawTime

Minimalist Windows PC screen time tracker built with **Tauri v2**, **Rust**, **React**, **TypeScript**, and **Tailwind CSS** — featuring strict zero-double-counting per-app attribution and ultra-low background RAM usage.

## Key Features
- **Zero-double-counting tracking (`tracker.rs` & `win_focus.rs`):** A single 1-second Tokio master clock queries only the single focused foreground window via Win32 (`GetForegroundWindow` -> `GetWindowThreadProcessId` -> `OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION)` -> `QueryFullProcessImageNameW`), closing every `HANDLE` via RAII `Drop`. Guarantees `sum(app_seconds.values()) == today_total_seconds`.
- **Ultra-low background RAM:** Supports silent tray boot (`--minimized`) with zero initial WebViews and destroys the WebView window on close while keeping the Rust daemon alive.
- **Crash-proof atomic persistence (`storage.rs`):** Saves to `%APPDATA%/RawTime/data.json` every 30 seconds and on exit via `data.json.tmp` -> `sync_all()` -> rename.
- **Sleep/Hibernate & midnight rollover aware:** Ignores wall-clock gaps > 10s and archives completed days into 90-day history at midnight.
- **Progressive alerts (`alerts.rs`):** Native Windows toast pre-warning, always-on-top `/popup` wake-up window (with Arabic RTL & English UTF-8 support, top 3 apps, Snooze 15 min, Dismiss), plus optional off-by-default Webhook (`POST`/`GET`) and SMTP (`lettre`) integrations.
- **System tray (`tray.rs`):** Read-only live status (`Today: 01h 45m / 04h 00m`), Open Dashboard, Pause/Resume Tracking, and atomic-flush Quit.

## Architecture
- `src-tauri/src/main.rs` — Windows desktop entry point (`windows_subsystem = "windows"` in release).
- `src-tauri/src/lib.rs` — Tauri v2 builder, plugins (`single-instance`, `autostart`, `notification`), WebView-destroy lifecycle.
- `src-tauri/src/win_focus.rs` — Safe Win32 foreground window detection & friendly executable name mapping.
- `src-tauri/src/tracker.rs` — Single 1s Tokio loop, sleep awareness, midnight rollover, alert triggers.
- `src-tauri/src/storage.rs` — Atomic JSON persistence and formatting helpers.
- `src-tauri/src/alerts.rs` — Native toast, `/popup` window spawner, optional `reqwest` webhook & `lettre` SMTP senders.
- `src-tauri/src/tray.rs` — System tray builder, left-click dashboard launch, dynamic menu updates.
- `src-tauri/src/commands.rs` — Tauri IPC commands for Dashboard, Settings, Pop-up, Autostart, and integration tests.

## Commands (Windows Prerequisites: Node.js, Rust, Visual Studio C++ Build Tools, WebView2)

```bash
# 1. Install frontend dependencies
npm install

# 2. Verify Rust backend compilation & unit tests
cargo check --manifest-path src-tauri/Cargo.toml
cargo test --manifest-path src-tauri/Cargo.toml

# 3. Verify frontend TypeScript & Vite build
npx tsc --noEmit && npm run build

# 4. Run in development mode
npm run tauri dev

# 5. Build Windows release installer & executable
npm run tauri build
```
# RawTime
