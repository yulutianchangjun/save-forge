// Prevents an extra console window on Windows in release builds.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    // WebView2 caches its profile under %LOCALAPPDATA% by default, i.e. on the
    // system drive. Prefer a folder next to the executable (portable behaviour,
    // nothing written to C:); fall back to the system default when that folder
    // is not writable, e.g. an install under Program Files.
    if std::env::var_os("WEBVIEW2_USER_DATA_FOLDER").is_none() {
        if let Ok(exe) = std::env::current_exe() {
            if let Some(dir) = exe.parent() {
                let data = dir.join("webview-data");
                if std::fs::create_dir_all(&data).is_ok() {
                    std::env::set_var("WEBVIEW2_USER_DATA_FOLDER", &data);
                }
            }
        }
    }
    mhw_save_forge_lib::run()
}
