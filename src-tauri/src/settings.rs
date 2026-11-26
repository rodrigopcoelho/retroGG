//! User settings, stored as JSON in retroGG/Metadata/settings.json.

use crate::error::Result;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::Path;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Settings {
    /// "smoke" (default), "oled" (true black), "label" (light).
    pub theme: String,
    /// "grid" or "list".
    pub default_view: String,
    /// Scan the ROM folders for new files every time retroGG opens.
    pub scan_on_launch: bool,
    /// "copy" or "move" for imported ROMs.
    pub import_mode: String,
    /// Put imported ROMs into ROMs/<Family>/<Console>/ automatically.
    pub auto_organize: bool,
    /// Extra folders to scan in place (never moved).
    pub scan_dirs: Vec<String>,
    pub fetch_covers: bool,
    /// "boxart", "title" or "snap" (libretro thumbnail kinds).
    pub cover_kind: String,
    pub reduce_motion: bool,
    pub sound: bool,
    pub retroarch: RetroArchSettings,
    pub achievements: AchievementSettings,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct RetroArchSettings {
    /// Custom executable; None means auto-detect.
    pub executable: Option<String>,
    /// Custom cores folder; None means the detected one.
    pub cores_dir: Option<String>,
    /// console id -> core basename.
    pub preferred_cores: HashMap<String, String>,
    /// Point RetroArch's save and state folders at retroGG/Saves and retroGG/States.
    pub manage_save_dirs: bool,
    pub fullscreen: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct AchievementSettings {
    pub username: Option<String>,
    pub hardcore: bool,
    pub sync_on_launch: bool,
    /// Pass the RetroAchievements login to RetroArch at launch.
    pub share_with_retroarch: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            theme: "smoke".into(),
            default_view: "grid".into(),
            scan_on_launch: true,
            import_mode: "copy".into(),
            auto_organize: true,
            scan_dirs: vec![],
            fetch_covers: true,
            cover_kind: "boxart".into(),
            reduce_motion: false,
            sound: false,
            retroarch: RetroArchSettings::default(),
            achievements: AchievementSettings::default(),
        }
    }
}

impl Default for RetroArchSettings {
    fn default() -> Self {
        RetroArchSettings {
            executable: None,
            cores_dir: None,
            preferred_cores: HashMap::new(),
            manage_save_dirs: true,
            fullscreen: true,
        }
    }
}

impl Default for AchievementSettings {
    fn default() -> Self {
        AchievementSettings {
            username: None,
            hardcore: false,
            sync_on_launch: true,
            share_with_retroarch: true,
        }
    }
}

impl Settings {
    pub fn load(path: &Path) -> Settings {
        std::fs::read_to_string(path)
            .ok()
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default()
    }

    /// Atomic write: temp file then rename, so a crash never leaves half a settings file.
    pub fn save(&self, path: &Path) -> Result<()> {
        let tmp = path.with_extension("json.tmp");
        std::fs::write(&tmp, serde_json::to_vec_pretty(self)?)?;
        std::fs::rename(tmp, path)?;
        Ok(())
    }
}
