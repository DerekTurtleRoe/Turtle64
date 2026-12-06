//! Persistent UI/session settings, stored as JSON in the per-user app data
//! directory. Everything is best-effort: a missing or corrupt file simply
//! yields defaults.

use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

const MAX_RECENT: usize = 10;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum ThemeMode {
    #[default]
    System,
    Light,
    Dark,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum Scheme {
    #[default]
    Turtle,
    Ocean,
    Sunset,
    Grape,
    Mono,
    Custom,
}

impl Scheme {
    pub const ALL: [Scheme; 6] = [Scheme::Turtle, Scheme::Ocean, Scheme::Sunset, Scheme::Grape, Scheme::Mono, Scheme::Custom];

    pub fn name(self) -> &'static str {
        match self {
            Scheme::Turtle => "Turtle",
            Scheme::Ocean => "Ocean",
            Scheme::Sunset => "Sunset",
            Scheme::Grape => "Grape",
            Scheme::Mono => "Mono",
            Scheme::Custom => "Custom",
        }
    }

    pub fn rgb(self, custom: [u8; 3]) -> [u8; 3] {
        match self {
            Scheme::Turtle => [0x3D, 0xB8, 0x6A],
            Scheme::Ocean => [0x2F, 0x8F, 0xE0],
            Scheme::Sunset => [0xE0, 0x7A, 0x2F],
            Scheme::Grape => [0x8E, 0x5B, 0xD0],
            Scheme::Mono => [0x80, 0x88, 0x90],
            Scheme::Custom => custom,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Settings {
    /// DAT files that were loaded last session; re-validated at startup.
    pub dat_paths: Vec<PathBuf>,
    pub recent_folders: Vec<PathBuf>,
    pub recent_roms: Vec<PathBuf>,
    pub use_native_hashes: bool,
    pub fix_crc_on_patch: bool,
    pub batch_same_as_source: bool,
    pub batch_output_dir: Option<PathBuf>,
    /// One of "z64", "v64", "n64".
    pub batch_target_ext: String,
    pub single_target_ext: String,
    pub last_tab: String,
    /// Opt-in: check GitHub Releases for a newer version at startup.
    pub check_updates: bool,
    pub theme_mode: ThemeMode,
    pub theme_scheme: Scheme,
    pub theme_custom: [u8; 3],
    /// Language code from `i18n::LANGUAGES`, or "auto" to follow the OS.
    pub language: String,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            dat_paths: Vec::new(),
            recent_folders: Vec::new(),
            recent_roms: Vec::new(),
            use_native_hashes: true,
            fix_crc_on_patch: true,
            batch_same_as_source: true,
            batch_output_dir: None,
            batch_target_ext: "z64".to_string(),
            single_target_ext: "z64".to_string(),
            last_tab: "single".to_string(),
            check_updates: false,
            theme_mode: Default::default(),
            theme_scheme: Default::default(),
            theme_custom: [0x3D, 0xB8, 0x6A],
            language: "auto".to_string(),
        }
    }
}

pub fn settings_path() -> PathBuf {
    crate::logging::app_data_dir().join("settings.json")
}

/// Moves `item` to the front of `list`, dropping duplicates and capping length.
pub fn push_recent(list: &mut Vec<PathBuf>, item: &Path) {
    list.retain(|p| p != item);
    list.insert(0, item.to_path_buf());
    list.truncate(MAX_RECENT);
}

impl Settings {
    pub fn load() -> Self {
        Self::load_from(&settings_path())
    }

    /// Loads settings or defaults if the file cannot be read or parsed.
    /// Parse failures are logged; fields omitted from valid JSON use defaults.
    pub fn load_from(path: &Path) -> Self {
        match std::fs::read_to_string(path) {
            Ok(text) => serde_json::from_str(&text).unwrap_or_else(|e| {
                crate::logging::error(&format!("settings file {} is unreadable ({e}); using defaults", path.display()));
                Self::default()
            }),
            Err(_) => Self::default(),
        }
    }

    pub fn save(&self) {
        if let Err(e) = self.save_to(&settings_path()) {
            crate::logging::error(&format!("could not save settings: {e}"));
        }
    }

    /// Writes a temporary JSON file beside `path`, then renames it into place.
    /// Unlike [`Self::save`], this returns I/O errors to the caller.
    pub fn save_to(&self, path: &Path) -> std::io::Result<()> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let json = serde_json::to_string_pretty(self).map_err(std::io::Error::other)?;
        // Write-then-rename so a crash mid-write can't leave a truncated file.
        let tmp = path.with_extension("json.tmp");
        std::fs::write(&tmp, json)?;
        std::fs::rename(&tmp, path)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trips_and_tolerates_missing_fields() {
        let dir = std::env::temp_dir().join(format!("turtle64_settings_test_{}", std::process::id()));
        let path = dir.join("settings.json");
        let s = Settings { dat_paths: vec![PathBuf::from("a.dat")], check_updates: true, ..Default::default() };
        s.save_to(&path).unwrap();
        assert_eq!(Settings::load_from(&path), s);

        std::fs::write(&path, r#"{"check_updates": true}"#).unwrap();
        let partial = Settings::load_from(&path);
        assert!(partial.check_updates && partial.use_native_hashes);

        std::fs::write(&path, "not json").unwrap();
        assert_eq!(Settings::load_from(&path), Settings::default());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn recent_list_dedups_and_caps() {
        let mut v = Vec::new();
        for i in 0..15 {
            push_recent(&mut v, Path::new(&format!("f{i}")));
        }
        push_recent(&mut v, Path::new("f10"));
        assert_eq!(v.len(), MAX_RECENT);
        assert_eq!(v[0], PathBuf::from("f10"));
        assert_eq!(v.iter().filter(|p| p.as_path() == Path::new("f10")).count(), 1);
    }
}
