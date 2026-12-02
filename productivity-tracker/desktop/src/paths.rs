//! Where the data and preference files live.

use std::path::PathBuf;

const APP_DIR: &str = "ProductivityTracker";

/// The per-user application data folder of this system.
pub fn data_dir() -> PathBuf {
    let home = std::env::var_os("HOME").or_else(|| std::env::var_os("USERPROFILE")).map(PathBuf::from).unwrap_or_else(|| PathBuf::from("."));
    if cfg!(target_os = "macos") {
        home.join("Library").join("Application Support").join(APP_DIR)
    } else if cfg!(target_os = "windows") {
        std::env::var_os("APPDATA").map(PathBuf::from).unwrap_or(home).join(APP_DIR)
    } else {
        std::env::var_os("XDG_DATA_HOME").map(PathBuf::from).unwrap_or_else(|| home.join(".local").join("share")).join(APP_DIR)
    }
}

/// The data file: `--data <file>` first, then the PRODUCTIVITY_DATA variable, then the default folder.
pub fn data_file(arg: Option<PathBuf>) -> PathBuf {
    arg.or_else(|| std::env::var_os("PRODUCTIVITY_DATA").map(PathBuf::from)).unwrap_or_else(|| data_dir().join("data.json"))
}

/// Preferences sit beside the data file, so a second data file gets its own.
pub fn prefs_file(data: &std::path::Path) -> PathBuf {
    data.with_file_name("prefs.json")
}
