//! Per-computer preferences, kept outside the data file as the web app keeps them outside its data.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(default, rename_all = "camelCase")]
pub struct Prefs {
    /// "system", "light" or "dark".
    pub theme: String,
    /// "teal", "blue" or "purple".
    pub accent: String,
    /// How the play buttons start: "stopwatch" or "countdown".
    pub mode: String,
    /// Countdown length in minutes.
    pub minutes: i64,
    /// Ticking sound wanted while a timer runs.
    pub tick: bool,
    /// The guided tour was finished or skipped.
    pub tour_seen: bool,
    #[serde(skip)]
    path: PathBuf,
}

impl Default for Prefs {
    fn default() -> Self {
        Prefs {
            theme: "system".into(),
            accent: "blue".into(),
            mode: "stopwatch".into(),
            minutes: 25,
            tick: false,
            tour_seen: false,
            path: PathBuf::new(),
        }
    }
}

impl Prefs {
    pub fn load(path: &Path) -> Prefs {
        let mut p: Prefs = std::fs::read_to_string(path).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default();
        p.path = path.to_path_buf();
        p
    }

    pub fn save(&self) {
        if let Ok(s) = serde_json::to_string_pretty(self) {
            let _ = std::fs::write(&self.path, s);
        }
    }

    pub fn countdown(&self) -> bool {
        self.mode == "countdown"
    }
}
