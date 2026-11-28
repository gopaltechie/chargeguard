//! The running app: reads the battery on a timer, feeds the rules in
//! `reminders.rs`, and turns what they decide into windows, events, the tray
//! tooltip and a sound. All locking and all side effects are here; the rules
//! themselves stay pure.

use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};

use chrono::Local;
use tauri::menu::MenuItem;
use tauri::{AppHandle, Emitter, Wry};
use tokio::sync::Notify;

use crate::app::{APP_NAME, TRAY_ID};
use crate::battery::{self, BatteryStatus};
use crate::error::AppError;
use crate::reminders::{Core, Toast, ToastAction, ToastKind};
use crate::settings::{Settings, SettingsStore};
use crate::{native, windows};

pub struct Service {
    app: AppHandle,
    core: Mutex<Core>,
    store: SettingsStore,
    /// Wakes the monitor loop for an immediate reading.
    wake: Notify,
    /// Serializes window changes so a slow window build cannot be overtaken.
    ui: tokio::sync::Mutex<()>,
    pause_item: MenuItem<Wry>,
    /// A page the settings window should open on, for a window that is still loading.
    pending_nav: Mutex<Option<String>>,
    started: Instant,
}

impl Service {
    pub fn new(app: AppHandle, store: SettingsStore, pause_item: MenuItem<Wry>) -> Arc<Self> {
        let core = Core::new(store.get());
        Arc::new(Self {
            app,
            core: Mutex::new(core),
            store,
            wake: Notify::new(),
            ui: tokio::sync::Mutex::new(()),
            pause_item,
            pending_nav: Mutex::new(None),
            started: Instant::now(),
        })
    }

    fn lock(&self) -> MutexGuard<'_, Core> {
        // A panic while holding the lock must not take the whole app down with it.
        self.core.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Run `f` on the rules, then show whatever changed.
    fn update<R>(self: &Arc<Self>, f: impl FnOnce(&mut Core) -> R) -> R {
        let mut core = self.lock();
        let before = core.version();
        let result = f(&mut core);
        let toasts = (core.version() != before).then(|| core.toasts().to_vec());
        let status = core.status();
        let timers = core.drain_timers();
        let sound = core.take_alert_shown() && core.settings().sound;
        drop(core);
        self.publish(&status, toasts, timers, sound);
        result
    }

    fn publish(self: &Arc<Self>, status: &BatteryStatus, toasts: Option<Vec<Toast>>, timers: Vec<(u64, u32)>, sound: bool) {
        let _ = self.app.emit("battery:changed", status);
        if let Some(tray) = self.app.tray_by_id(TRAY_ID) {
            let _ = tray.set_tooltip(Some(format!("{APP_NAME}: {}", battery::describe(status))));
        }
        let _ = self
            .pause_item
            .set_text(if status.paused { "Resume Monitoring" } else { "Pause Monitoring" });

        if let Some(toasts) = toasts {
            let _ = self.app.emit("toasts:changed", &toasts);
            let svc = self.clone();
            tauri::async_runtime::spawn(async move {
                let _ui = svc.ui.lock().await;
                // Read the cards again under the lock: the newest list wins.
                let current = svc.lock().toasts().to_vec();
                windows::sync_toasts(&svc.app, &current);
            });
        }
        for (id, secs) in timers {
            let svc = self.clone();
            tauri::async_runtime::spawn(async move {
                tokio::time::sleep(Duration::from_secs(u64::from(secs))).await;
                svc.update(|c| c.remove(id));
            });
        }
        if sound {
            native::beep();
        }
    }

    /// The monitor loop: a reading now, then every `check_interval_secs`, or
    /// sooner when something asks for one.
    pub async fn run(self: Arc<Self>) {
        loop {
            self.tick();
            let secs = u64::from(self.lock().settings().check_interval_secs);
            tokio::select! {
                _ = tokio::time::sleep(Duration::from_secs(secs)) => {}
                _ = self.wake.notified() => {}
            }
        }
    }

    fn tick(self: &Arc<Self>) {
        let (status, now, t) = (battery::read(), Instant::now(), self.started.elapsed().as_secs_f64());
        self.update(|c| c.on_reading(status, t, now));
    }

    // ---- what the webview and the tray ask for -------------------------

    pub fn settings(&self) -> Settings {
        self.store.get()
    }

    pub fn settings_path(&self) -> String {
        self.store.path().display().to_string()
    }

    pub fn set_settings(self: &Arc<Self>, new: Settings) -> Result<Settings, AppError> {
        let saved = self.store.set(new)?;
        self.update(|c| c.set_settings(saved.clone()));
        self.wake.notify_one();
        Ok(saved)
    }

    pub fn status(&self) -> BatteryStatus {
        self.lock().status()
    }

    pub fn toasts(&self) -> Vec<Toast> {
        self.lock().toasts().to_vec()
    }

    pub fn check_now(self: &Arc<Self>) {
        let (status, now, t) = (battery::read(), Instant::now(), self.started.elapsed().as_secs_f64());
        self.update(|c| c.check_now(status, t, now));
    }

    pub fn snooze_all(self: &Arc<Self>, minutes: u32) -> Result<(), AppError> {
        let (now, wall) = (Instant::now(), Local::now());
        self.update(|c| c.snooze_all(minutes, now, wall))
    }

    pub fn toggle_pause(self: &Arc<Self>) {
        let pause = !self.lock().paused();
        self.update(|c| c.set_paused(pause));
        if !pause {
            self.wake.notify_one();
        }
    }

    pub fn preview(self: &Arc<Self>, kind: ToastKind) {
        self.update(|c| c.preview(kind));
    }

    pub fn toast_action(self: &Arc<Self>, id: u64, action: ToastAction) -> Result<(), AppError> {
        let (now, wall) = (Instant::now(), Local::now());
        self.update(|c| c.toast_action(id, action, now, wall))?;
        if action == ToastAction::OpenSettings {
            self.open_main(Some("general"));
        }
        Ok(())
    }

    /// Open the settings window, on `page` if given.
    pub fn open_main(&self, page: Option<&str>) {
        if let Some(page) = page {
            *self.pending_nav.lock().unwrap_or_else(|e| e.into_inner()) = Some(page.to_string());
        }
        windows::show_main(&self.app);
        let _ = self.app.emit("nav", ());
    }

    /// Like `open_main`, for callers on the event-loop thread (tray clicks).
    /// Building a WebView2 window there can deadlock, so it runs on the async runtime.
    pub fn open_main_later(self: &Arc<Self>, page: Option<&'static str>) {
        let svc = Arc::clone(self);
        tauri::async_runtime::spawn(async move { svc.open_main(page) });
    }

    pub fn take_nav(&self) -> Option<String> {
        self.pending_nav.lock().unwrap_or_else(|e| e.into_inner()).take()
    }
}
