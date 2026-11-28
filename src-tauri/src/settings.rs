//! The user's preferences, kept in `settings.json` in the app config folder.
//! A missing, unreadable or half-written file never stops the app: it falls
//! back to the defaults (and keeps the bad file aside for inspection).

use std::path::{Path, PathBuf};
use std::sync::Mutex;

use serde::{Deserialize, Serialize};

use crate::error::AppError;

pub const SNOOZE_CHOICES: [u32; 4] = [5, 10, 15, 30];
pub const CHECK_CHOICES: [u32; 5] = [10, 30, 60, 120, 300];
pub const HIGH_RANGE: std::ops::RangeInclusive<u8> = 60..=100;
pub const LOW_RANGE: std::ops::RangeInclusive<u8> = 5..=50;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Settings {
    pub high_enabled: bool,
    /// Remind to unplug at or above this percentage while on AC.
    pub high_threshold: u8,
    pub low_enabled: bool,
    /// Remind to plug in at or below this percentage while on battery.
    pub low_threshold: u8,
    pub snooze_minutes: u32,
    pub check_interval_secs: u32,
    /// Play the Windows notification sound with a reminder.
    pub sound: bool,
    /// Show the status card after "Check Battery Now".
    pub show_status_card: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            high_enabled: true,
            high_threshold: 96,
            low_enabled: true,
            low_threshold: 25,
            snooze_minutes: 10,
            check_interval_secs: 30,
            sound: true,
            show_status_card: true,
        }
    }
}

impl Settings {
    /// Rejects values the UI never offers. A file edited by hand can hold anything.
    pub fn validate(&self) -> Result<(), AppError> {
        if !HIGH_RANGE.contains(&self.high_threshold) {
            return Err(AppError::invalid(format!(
                "The high battery level must be between {} and {} percent.",
                HIGH_RANGE.start(),
                HIGH_RANGE.end()
            )));
        }
        if !LOW_RANGE.contains(&self.low_threshold) {
            return Err(AppError::invalid(format!(
                "The low battery level must be between {} and {} percent.",
                LOW_RANGE.start(),
                LOW_RANGE.end()
            )));
        }
        if self.low_threshold >= self.high_threshold {
            return Err(AppError::invalid("The low battery level must be below the high one."));
        }
        if !SNOOZE_CHOICES.contains(&self.snooze_minutes) {
            return Err(AppError::invalid("Snooze can be 5, 10, 15 or 30 minutes."));
        }
        if !CHECK_CHOICES.contains(&self.check_interval_secs) {
            return Err(AppError::invalid("Choose one of the listed check intervals."));
        }
        Ok(())
    }

    /// Valid values kept, anything else replaced by its default, then the
    /// thresholds forced apart. Used when loading a file we did not write.
    fn repaired(mut self) -> Self {
        let d = Self::default();
        if !HIGH_RANGE.contains(&self.high_threshold) {
            self.high_threshold = d.high_threshold;
        }
        if !LOW_RANGE.contains(&self.low_threshold) {
            self.low_threshold = d.low_threshold;
        }
        if self.low_threshold >= self.high_threshold {
            self.high_threshold = d.high_threshold;
            self.low_threshold = d.low_threshold;
        }
        if !SNOOZE_CHOICES.contains(&self.snooze_minutes) {
            self.snooze_minutes = d.snooze_minutes;
        }
        if !CHECK_CHOICES.contains(&self.check_interval_secs) {
            self.check_interval_secs = d.check_interval_secs;
        }
        self
    }
}

pub struct SettingsStore {
    path: PathBuf,
    current: Mutex<Settings>,
}

impl SettingsStore {
    pub fn load(path: PathBuf) -> Self {
        let current = match std::fs::read_to_string(&path) {
            Ok(text) => match serde_json::from_str::<Settings>(&text) {
                Ok(s) => s.repaired(),
                Err(e) => {
                    eprintln!("settings file is unreadable ({e}); using defaults");
                    let _ = std::fs::rename(&path, path.with_extension("json.bad"));
                    Settings::default()
                }
            },
            Err(_) => Settings::default(),
        };
        Self { path, current: Mutex::new(current) }
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn get(&self) -> Settings {
        self.current.lock().unwrap_or_else(|e| e.into_inner()).clone()
    }

    /// Validates, writes to disk, then makes the new values current. If the
    /// write fails the old values stay, so what the UI shows is what is saved.
    pub fn set(&self, new: Settings) -> Result<Settings, AppError> {
        new.validate()?;
        self.write(&new)?;
        *self.current.lock().unwrap_or_else(|e| e.into_inner()) = new.clone();
        Ok(new)
    }

    fn write(&self, s: &Settings) -> Result<(), AppError> {
        let io = |e: std::io::Error| AppError::io(format!("Could not save your settings: {e}"));
        if let Some(dir) = self.path.parent() {
            std::fs::create_dir_all(dir).map_err(io)?;
        }
        let text = serde_json::to_string_pretty(s).map_err(|e| AppError::io(e.to_string()))?;
        // Write beside the file, then rename: a crash never leaves half a file.
        let tmp = self.path.with_extension("json.tmp");
        std::fs::write(&tmp, text).map_err(io)?;
        std::fs::rename(&tmp, &self.path).map_err(io)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn store() -> (tempfile::TempDir, SettingsStore) {
        let dir = tempfile::tempdir().unwrap();
        let s = SettingsStore::load(dir.path().join("settings.json"));
        (dir, s)
    }

    #[test]
    fn defaults_match_the_product_spec() {
        let d = Settings::default();
        assert_eq!((d.high_threshold, d.low_threshold), (96, 25));
        assert!(d.high_enabled && d.low_enabled);
        assert_eq!(d.snooze_minutes, 10);
        assert_eq!(d.check_interval_secs, 30);
        assert!(d.validate().is_ok());
    }

    #[test]
    fn a_missing_file_gives_defaults() {
        let (_d, s) = store();
        assert_eq!(s.get(), Settings::default());
    }

    #[test]
    fn saved_settings_survive_a_restart() {
        let (dir, s) = store();
        let new = Settings { high_threshold: 90, low_threshold: 15, snooze_minutes: 30, sound: false, ..Settings::default() };
        s.set(new.clone()).unwrap();
        let again = SettingsStore::load(dir.path().join("settings.json"));
        assert_eq!(again.get(), new);
    }

    #[test]
    fn invalid_values_are_rejected_and_not_saved() {
        let (dir, s) = store();
        for bad in [
            Settings { high_threshold: 101, ..Settings::default() },
            Settings { high_threshold: 59, ..Settings::default() },
            Settings { low_threshold: 4, ..Settings::default() },
            Settings { low_threshold: 51, high_threshold: 100, ..Settings::default() },
            Settings { low_threshold: 50, high_threshold: 50, ..Settings::default() },
            Settings { snooze_minutes: 7, ..Settings::default() },
            Settings { check_interval_secs: 1, ..Settings::default() },
        ] {
            assert_eq!(s.set(bad).unwrap_err().kind, "invalid");
        }
        assert_eq!(s.get(), Settings::default());
        assert!(!dir.path().join("settings.json").exists());
    }

    #[test]
    fn a_corrupt_file_falls_back_and_is_kept_aside() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settings.json");
        std::fs::write(&path, "{ not json").unwrap();
        let s = SettingsStore::load(path.clone());
        assert_eq!(s.get(), Settings::default());
        assert!(dir.path().join("settings.json.bad").exists());
    }

    #[test]
    fn an_older_file_with_fewer_fields_gets_defaults_for_the_rest() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settings.json");
        std::fs::write(&path, r#"{"highThreshold": 90}"#).unwrap();
        let s = SettingsStore::load(path).get();
        assert_eq!(s.high_threshold, 90);
        assert_eq!(s.low_threshold, 25);
        assert!(s.sound);
    }

    #[test]
    fn out_of_range_values_in_a_hand_edited_file_are_repaired() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settings.json");
        std::fs::write(&path, r#"{"highThreshold": 500, "lowThreshold": 0, "snoozeMinutes": 3, "checkIntervalSecs": 1}"#).unwrap();
        assert_eq!(SettingsStore::load(path).get(), Settings::default());
    }

    #[test]
    fn crossed_thresholds_in_a_file_are_repaired() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settings.json");
        std::fs::write(&path, r#"{"highThreshold": 40, "lowThreshold": 50}"#).unwrap();
        let s = SettingsStore::load(path).get();
        assert!(s.validate().is_ok());
    }

    #[test]
    fn a_failed_write_keeps_the_old_values() {
        let dir = tempfile::tempdir().unwrap();
        // The settings path is a directory, so the rename must fail.
        let path = dir.path().join("settings.json");
        std::fs::create_dir(&path).unwrap();
        let s = SettingsStore::load(path);
        let err = s.set(Settings { high_threshold: 90, ..Settings::default() }).unwrap_err();
        assert_eq!(err.kind, "io");
        assert_eq!(s.get(), Settings::default());
    }
}
