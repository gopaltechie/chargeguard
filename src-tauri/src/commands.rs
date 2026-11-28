//! Everything the webview may ask for. React calls these through the typed
//! wrappers in src/lib/api.ts and never touches the system directly.
//!
//! Commands that can create a window are `async`: building a window inside a
//! synchronous command on the main thread can deadlock on Windows.

use std::sync::Arc;

use serde::Serialize;
use tauri::{AppHandle, State, WebviewWindow};
use tauri_plugin_autostart::ManagerExt;

use crate::app::APP_NAME;
use crate::battery::BatteryStatus;
use crate::error::AppError;
use crate::reminders::{Toast, ToastAction, ToastKind};
use crate::service::Service;
use crate::settings::Settings;

type Svc<'a> = State<'a, Arc<Service>>;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AppInfo {
    pub name: &'static str,
    pub version: &'static str,
    pub settings_path: String,
}

#[tauri::command]
pub fn app_info(svc: Svc<'_>) -> AppInfo {
    AppInfo { name: APP_NAME, version: env!("CARGO_PKG_VERSION"), settings_path: svc.settings_path() }
}

#[tauri::command]
pub fn settings_get(svc: Svc<'_>) -> Settings {
    svc.settings()
}

#[tauri::command]
pub fn settings_set(svc: Svc<'_>, settings: Settings) -> Result<Settings, AppError> {
    svc.set_settings(settings)
}

#[tauri::command]
pub fn battery_status(svc: Svc<'_>) -> BatteryStatus {
    svc.status()
}

#[tauri::command]
pub fn battery_check_now(svc: Svc<'_>) -> BatteryStatus {
    svc.check_now();
    svc.status()
}

#[tauri::command]
pub fn toast_list(svc: Svc<'_>) -> Vec<Toast> {
    svc.toasts()
}

#[tauri::command]
pub async fn toast_action(svc: Svc<'_>, id: u64, action: ToastAction) -> Result<(), AppError> {
    svc.toast_action(id, action)
}

#[tauri::command]
pub fn toast_preview(svc: Svc<'_>, kind: ToastKind) {
    svc.preview(kind);
}

/// The page the settings window was asked to open on (tray "About"), once.
#[tauri::command]
pub fn nav_take(svc: Svc<'_>) -> Option<String> {
    svc.take_nav()
}

#[tauri::command]
pub async fn app_autostart_get(app: AppHandle) -> Result<bool, AppError> {
    app.autolaunch().is_enabled().map_err(|e| AppError::io(e.to_string()))
}

#[tauri::command]
pub async fn app_autostart_set(app: AppHandle, enabled: bool) -> Result<bool, AppError> {
    let launch = app.autolaunch();
    let result = if enabled { launch.enable() } else { launch.disable() };
    result.map_err(|e| AppError::io(format!("Could not change the Windows startup entry: {e}")))?;
    launch.is_enabled().map_err(|e| AppError::io(e.to_string()))
}

// The settings window has no native title bar, so its buttons come here.

#[tauri::command]
pub fn win_minimize(window: WebviewWindow) {
    let _ = window.minimize();
}

#[tauri::command]
pub fn win_toggle_maximize(window: WebviewWindow) {
    if window.is_maximized().unwrap_or(false) {
        let _ = window.unmaximize();
    } else {
        let _ = window.maximize();
    }
}

#[tauri::command]
pub fn win_close(window: WebviewWindow) {
    let _ = window.close();
}
