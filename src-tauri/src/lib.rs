mod app;
mod battery;
mod commands;
mod error;
mod native;
mod reminders;
mod service;
mod settings;
mod windows;

use std::sync::Arc;

use tauri::{
    Manager, Wry,
    menu::{IsMenuItem, Menu, MenuItem, PredefinedMenuItem, Submenu},
    tray::{MouseButton, TrayIconBuilder, TrayIconEvent},
};
use tauri_plugin_autostart::MacosLauncher;

use crate::service::Service;
use crate::settings::{SNOOZE_CHOICES, SettingsStore};

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        // Must be registered first so a second launch opens the running app.
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            windows::show_main(app);
        }))
        // Windows starts us with --autostart at sign-in: stay in the tray then.
        .plugin(tauri_plugin_autostart::init(
            MacosLauncher::LaunchAgent,
            Some(vec![app::AUTOSTART_ARG]),
        ))
        .setup(|app| {
            let store = SettingsStore::load(app.path().app_config_dir()?.join(app::SETTINGS_FILE));

            // The tray menu, as in the design: check, snooze, pause, settings, about, exit.
            let check = MenuItem::with_id(app, "check", "Check Battery Now", true, None::<&str>)?;
            let snoozes = SNOOZE_CHOICES
                .iter()
                .map(|m| MenuItem::with_id(app, format!("snooze-{m}"), format!("{m} minutes"), true, None::<&str>))
                .collect::<Result<Vec<MenuItem<Wry>>, _>>()?;
            let snooze_refs: Vec<&dyn IsMenuItem<Wry>> = snoozes.iter().map(|i| i as &dyn IsMenuItem<Wry>).collect();
            let snooze = Submenu::with_items(app, "Snooze Reminders", true, &snooze_refs)?;
            let pause = MenuItem::with_id(app, "pause", "Pause Monitoring", true, None::<&str>)?;
            let settings = MenuItem::with_id(app, "settings", "Settings...", true, None::<&str>)?;
            let about = MenuItem::with_id(app, "about", format!("About {}", app::APP_NAME), true, None::<&str>)?;
            let exit = MenuItem::with_id(app, "exit", "Exit", true, None::<&str>)?;
            let (sep1, sep2) = (PredefinedMenuItem::separator(app)?, PredefinedMenuItem::separator(app)?);
            let menu = Menu::with_items(app, &[&check, &snooze, &pause, &settings, &sep1, &about, &sep2, &exit])?;

            let service = Service::new(app.handle().clone(), store, pause);
            app.manage(service.clone());

            let mut tray = TrayIconBuilder::with_id(app::TRAY_ID)
                .tooltip(app::APP_NAME)
                .menu(&menu)
                // The menu opens on right-click only, so a double-click can open
                // the settings instead of the first click of it popping the menu up.
                .show_menu_on_left_click(false)
                .on_tray_icon_event(|tray, event| {
                    if let TrayIconEvent::DoubleClick { button: MouseButton::Left, .. } = event {
                        tray.app_handle().state::<Arc<Service>>().inner().open_main_later(None);
                    }
                })
                .on_menu_event(|app, event| {
                    let svc = app.state::<Arc<Service>>().inner().clone();
                    match event.id().as_ref() {
                        "check" => svc.check_now(),
                        "pause" => svc.toggle_pause(),
                        "settings" => svc.open_main_later(Some("general")),
                        "about" => svc.open_main_later(Some("about")),
                        "exit" => app.exit(0),
                        id => {
                            if let Some(m) = id.strip_prefix("snooze-").and_then(|m| m.parse().ok()) {
                                let _ = svc.snooze_all(m);
                            }
                        }
                    }
                });
            if let Some(icon) = app.default_window_icon() {
                tray = tray.icon(icon.clone());
            }
            tray.build(app)?;

            tauri::async_runtime::spawn(service.run());
            if !std::env::args().any(|a| a == app::AUTOSTART_ARG) {
                windows::show_main(app.handle());
            }
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::app_info,
            commands::settings_get,
            commands::settings_set,
            commands::battery_status,
            commands::battery_check_now,
            commands::toast_list,
            commands::toast_action,
            commands::toast_preview,
            commands::nav_take,
            commands::app_autostart_get,
            commands::app_autostart_set,
            commands::win_minimize,
            commands::win_toggle_maximize,
            commands::win_close,
        ])
        .build(tauri::generate_context!())
        .expect("error while building tauri application")
        .run(|_app, event| {
            // The settings window can be closed (destroyed) while the app lives on
            // in the tray; only the tray's Exit really quits.
            if let tauri::RunEvent::ExitRequested { api, code, .. } = event
                && code.is_none()
            {
                api.prevent_exit();
            }
        });
}

#[cfg(test)]
mod tests {
    use serde_json::Value;

    fn conf() -> Value {
        serde_json::from_str(include_str!("../tauri.conf.json")).expect("valid tauri.conf.json")
    }

    fn directive<'a>(csp: &'a str, name: &str) -> Option<&'a str> {
        csp.split(';')
            .map(str::trim)
            .find_map(|d| d.strip_prefix(name).map(str::trim))
    }

    /// The webview must never make network calls: this app has no server at all.
    #[test]
    fn csp_connect_src_allows_ipc_only() {
        let conf = conf();
        let csp = conf["app"]["security"]["csp"].as_str().expect("csp set");
        let connect = directive(csp, "connect-src").expect("connect-src present");
        for source in connect.split_whitespace() {
            assert!(
                source == "ipc:" || source == "http://ipc.localhost",
                "unexpected connect-src source: {source}"
            );
        }
    }

    #[test]
    fn csp_forbids_remote_script_and_default_sources() {
        let conf = conf();
        let csp = conf["app"]["security"]["csp"].as_str().expect("csp set");
        assert_eq!(directive(csp, "default-src"), Some("'self'"));
        assert_eq!(directive(csp, "script-src"), Some("'self'"));
        assert!(!csp.contains("https://"), "csp must not allow remote hosts");
        assert_eq!(csp.matches("http://").count(), 1, "only ipc.localhost may use http://");
    }

    #[test]
    fn product_name_matches_the_app_name() {
        assert_eq!(conf()["productName"], crate::app::APP_NAME);
    }

    #[test]
    fn every_window_is_granted_a_capability() {
        let caps: Value = serde_json::from_str(include_str!("../capabilities/default.json")).unwrap();
        let granted: Vec<&str> = caps["windows"].as_array().unwrap().iter().filter_map(Value::as_str).collect();
        for w in conf()["app"]["windows"].as_array().unwrap() {
            let label = w["label"].as_str().unwrap();
            assert!(granted.contains(&label), "window `{label}` has no capability");
        }
    }

    /// The monitor must keep running with no window open, and the reminder cards
    /// must never take focus: both are properties of the window config.
    #[test]
    fn no_window_exists_at_startup_and_the_toast_cannot_take_focus() {
        let conf = conf();
        let windows = conf["app"]["windows"].as_array().unwrap();
        for w in windows {
            assert_eq!(w["create"], false, "{} must be created on demand", w["label"]);
        }
        let toast = windows.iter().find(|w| w["label"] == "toast").expect("toast window");
        assert_eq!(toast["focus"], false);
        assert_eq!(toast["alwaysOnTop"], true);
        assert_eq!(toast["skipTaskbar"], true);
        assert_eq!(toast["decorations"], false);
    }
}
