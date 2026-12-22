use serde::{Deserialize, Serialize};

pub const SYSTEM_DESKTOP_KEY: &str = "system_desktop";
pub const SYSTEM_DESKTOP_NAME: &str = "System / Desktop";

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ActiveApp {
    pub exe_name: String,
    pub display_name: String,
}

pub fn system_desktop() -> ActiveApp {
    ActiveApp {
        exe_name: SYSTEM_DESKTOP_KEY.to_string(),
        display_name: SYSTEM_DESKTOP_NAME.to_string(),
    }
}

/// Maps an executable filename (e.g. `chrome.exe`, `Code.exe`) to a clean display name.
pub fn friendly_display_name(exe_name: &str) -> String {
    let trimmed = exe_name.trim();
    if trimmed.is_empty() {
        return SYSTEM_DESKTOP_NAME.to_string();
    }

    let without_ext = if trimmed.len() >= 4 && trimmed[trimmed.len() - 4..].eq_ignore_ascii_case(".exe")
    {
        &trimmed[..trimmed.len() - 4]
    } else {
        trimmed
    };

    let key = without_ext.to_ascii_lowercase();
    let mapped = match key.as_str() {
        "chrome" => Some("Google Chrome"),
        "code" => Some("VS Code"),
        "code - insiders" => Some("VS Code Insiders"),
        "msedge" => Some("Microsoft Edge"),
        "explorer" => Some("File Explorer"),
        "firefox" => Some("Mozilla Firefox"),
        "brave" => Some("Brave Browser"),
        "opera" => Some("Opera"),
        "discord" => Some("Discord"),
        "slack" => Some("Slack"),
        "teams" | "ms-teams" => Some("Microsoft Teams"),
        "spotify" => Some("Spotify"),
        "whatsapp" => Some("WhatsApp"),
        "telegram" => Some("Telegram"),
        "notion" => Some("Notion"),
        "obsidian" => Some("Obsidian"),
        "windowsterminal" | "wt" => Some("Windows Terminal"),
        "powershell" | "pwsh" => Some("PowerShell"),
        "cmd" => Some("Command Prompt"),
        "winword" => Some("Microsoft Word"),
        "excel" => Some("Microsoft Excel"),
        "powerpnt" => Some("Microsoft PowerPoint"),
        "outlook" => Some("Microsoft Outlook"),
        "onenote" => Some("OneNote"),
        "steam" => Some("Steam"),
        "vlc" => Some("VLC Media Player"),
        "figma" => Some("Figma"),
        "photoshop" => Some("Adobe Photoshop"),
        "devenv" => Some("Visual Studio"),
        "idea64" => Some("IntelliJ IDEA"),
        "cursor" => Some("Cursor"),
        "rawtime" => Some("RawTime"),
        "notepad" => Some("Notepad"),
        "notepad++" => Some("Notepad++"),
        "taskmgr" => Some("Task Manager"),
        "systemsettings" => Some("Windows Settings"),
        _ => None,
    };

    if let Some(name) = mapped {
        return name.to_string();
    }

    let cleaned = without_ext.replace(['_', '-', '.'], " ");
    let title_cased: Vec<String> = cleaned
        .split_whitespace()
        .map(|word| {
            let mut chars = word.chars();
            match chars.next() {
                None => String::new(),
                Some(first) => {
                    let mut out = first.to_uppercase().to_string();
                    out.push_str(chars.as_str());
                    out
                }
            }
        })
        .collect();

    if title_cased.is_empty() {
        SYSTEM_DESKTOP_NAME.to_string()
    } else {
        title_cased.join(" ")
    }
}

/// Queries the single currently focused foreground window on Windows.
/// Every Win32 `HANDLE` acquired via `OpenProcess` is unconditionally closed
/// on drop via `HandleGuard` so there are zero handle leaks.
#[cfg(windows)]
pub fn get_foreground_app() -> ActiveApp {
    use std::ffi::OsString;
    use std::os::windows::ffi::OsStringExt;
    use std::path::Path;
    use windows::core::PWSTR;
    use windows::Win32::Foundation::{CloseHandle, HANDLE, HWND};
    use windows::Win32::System::Threading::{
        OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_WIN32,
        PROCESS_QUERY_LIMITED_INFORMATION,
    };
    use windows::Win32::UI::WindowsAndMessaging::{
        GetClassNameW, GetForegroundWindow, GetWindowThreadProcessId,
    };

    struct HandleGuard(HANDLE);

    impl Drop for HandleGuard {
        fn drop(&mut self) {
            if !self.0.is_invalid() {
                unsafe {
                    let _ = CloseHandle(self.0);
                }
            }
        }
    }

    fn get_window_class(hwnd: HWND) -> String {
        let mut class_buf = [0u16; 256];
        let len = unsafe { GetClassNameW(hwnd, &mut class_buf) };
        if len <= 0 {
            return String::new();
        }
        String::from_utf16_lossy(&class_buf[..len as usize])
    }

    fn query_image_path(handle: HANDLE) -> Option<String> {
        // Fast stack buffer for normal Win32 paths.
        let mut stack_buf = [0u16; 1024];
        let mut size = stack_buf.len() as u32;
        let result = unsafe {
            QueryFullProcessImageNameW(
                handle,
                PROCESS_NAME_WIN32,
                PWSTR(stack_buf.as_mut_ptr()),
                &mut size,
            )
        };
        if result.is_ok() && size > 0 {
            return OsString::from_wide(&stack_buf[..size as usize])
                .into_string()
                .ok();
        }

        // Fallback for extended-length Windows paths (up to 32,768 UTF-16 code units).
        let mut heap_buf = vec![0u16; 32768];
        let mut heap_size = heap_buf.len() as u32;
        let fallback = unsafe {
            QueryFullProcessImageNameW(
                handle,
                PROCESS_NAME_WIN32,
                PWSTR(heap_buf.as_mut_ptr()),
                &mut heap_size,
            )
        };
        if fallback.is_ok() && heap_size > 0 {
            return OsString::from_wide(&heap_buf[..heap_size as usize])
                .into_string()
                .ok();
        }

        None
    }

    let hwnd = unsafe { GetForegroundWindow() };
    if hwnd.is_invalid() {
        return system_desktop();
    }

    let class_name = get_window_class(hwnd);

    let mut pid: u32 = 0;
    unsafe {
        GetWindowThreadProcessId(hwnd, Some(&mut pid));
    }
    if pid == 0 {
        return system_desktop();
    }

    let handle = match unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) } {
        Ok(h) if !h.is_invalid() => h,
        _ => return system_desktop(),
    };

    // Guarantees CloseHandle runs on every exit path.
    let guard = HandleGuard(handle);

    let Some(full_path) = query_image_path(guard.0) else {
        return system_desktop();
    };

    let Some(raw_file_name) = Path::new(&full_path)
        .file_name()
        .and_then(|n| n.to_str())
    else {
        return system_desktop();
    };

    let exe_key = raw_file_name.to_ascii_lowercase();

    // Only credit explorer.exe when it is an actual File Explorer folder window;
    // Desktop, Taskbar, Alt-Tab, and shell overlays count as System / Desktop.
    if exe_key == "explorer.exe"
        && class_name != "CabinetWClass"
        && class_name != "ExploreWClass"
    {
        return system_desktop();
    }

    if matches!(
        exe_key.as_str(),
        "lockapp.exe"
            | "logonui.exe"
            | "shellexperiencehost.exe"
            | "startmenuexperiencehost.exe"
            | "searchhost.exe"
            | "searchapp.exe"
    ) {
        return system_desktop();
    }

    ActiveApp {
        exe_name: exe_key,
        display_name: friendly_display_name(raw_file_name),
    }
}

/// Non-Windows fallback so the crate compiles cleanly during cross-platform development.
#[cfg(not(windows))]
pub fn get_foreground_app() -> ActiveApp {
    system_desktop()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn maps_common_friendly_names() {
        assert_eq!(friendly_display_name("chrome.exe"), "Google Chrome");
        assert_eq!(friendly_display_name("Code.exe"), "VS Code");
        assert_eq!(friendly_display_name("msedge.EXE"), "Microsoft Edge");
        assert_eq!(friendly_display_name("explorer.exe"), "File Explorer");
        assert_eq!(friendly_display_name("Discord.exe"), "Discord");
        assert_eq!(friendly_display_name("notepad++.exe"), "Notepad++");
    }

    #[test]
    fn title_cases_unknown_executables() {
        assert_eq!(friendly_display_name("my_cool-app.exe"), "My Cool App");
        assert_eq!(friendly_display_name("blender.exe"), "Blender");
        assert_eq!(friendly_display_name(""), SYSTEM_DESKTOP_NAME);
    }
}
