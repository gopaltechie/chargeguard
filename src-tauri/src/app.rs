//! The one place that names this app. `scripts/new-app.ps1` renamed the
//! placeholders here; everything else reads them from this file.

/// Shown in the tray tooltip and the window title.
pub const APP_NAME: &str = "ChargeGuard";
/// The settings file inside the app config folder.
pub const SETTINGS_FILE: &str = "settings.json";
/// Passed by the Windows startup entry so the app starts in the tray, no window.
pub const AUTOSTART_ARG: &str = "--autostart";
/// Id of the tray icon, to find it again for tooltip updates.
pub const TRAY_ID: &str = "tray";
