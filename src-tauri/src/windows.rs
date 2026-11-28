//! Window management. Every window is a WebView2 renderer, which is most of
//! the app's memory, so there is none while nothing needs showing:
//!
//! - `main` (settings) is created on demand and destroyed when closed. The app
//!   keeps monitoring from the tray.
//! - `toast` (the reminder cards) is created when the first card appears,
//!   resized as cards come and go, and destroyed when the last one is gone.
//! - Started by Windows at sign-in (`--autostart`): no window at all.

use tauri::{AppHandle, Manager, PhysicalPosition, PhysicalSize, WebviewWindow, WebviewWindowBuilder};

use crate::reminders::Toast;

pub const MAIN: &str = "main";
pub const TOAST: &str = "toast";

// The card geometry, in logical pixels. Keep equal to the `--toast-*` tokens in
// src/styles/tokens.css: a test below fails when they drift apart.
pub const TOAST_WIDTH: f64 = 460.0;
/// Room around the stack so the cards' shadows are not clipped.
pub const TOAST_PAD: f64 = 12.0;
pub const TOAST_GAP: f64 = 10.0;
/// Reminder cards (with action buttons).
pub const TOAST_ALERT_H: f64 = 156.0;
/// Snoozed and status cards.
pub const TOAST_INFO_H: f64 = 104.0;
/// Distance of the stack from the screen's work area edge.
const SCREEN_MARGIN: f64 = 4.0;

/// Height of the window that holds these cards.
pub fn stack_height(toasts: &[Toast]) -> f64 {
    if toasts.is_empty() {
        return 0.0;
    }
    let cards: f64 = toasts
        .iter()
        .map(|t| if t.kind.is_alert() { TOAST_ALERT_H } else { TOAST_INFO_H })
        .sum();
    cards + TOAST_GAP * (toasts.len() - 1) as f64 + TOAST_PAD * 2.0
}

fn window(app: &AppHandle, label: &str) -> Option<WebviewWindow> {
    app.get_webview_window(label)
}

/// The window with this label, creating it from tauri.conf.json if it does not exist.
fn ensure(app: &AppHandle, label: &str) -> Option<WebviewWindow> {
    if let Some(w) = window(app, label) {
        return Some(w);
    }
    let config = app.config().app.windows.iter().find(|c| c.label == label)?.clone();
    match WebviewWindowBuilder::from_config(app, &config).and_then(|b| b.build()) {
        Ok(w) => Some(w),
        Err(e) => {
            eprintln!("could not create the {label} window: {e}");
            None
        }
    }
}

pub fn show_main(app: &AppHandle) {
    if let Some(w) = ensure(app, MAIN) {
        let _ = w.show();
        let _ = w.unminimize();
        let _ = w.set_focus();
    }
}

/// Make the toast window match the cards: create it, resize it, or destroy it.
pub fn sync_toasts(app: &AppHandle, toasts: &[Toast]) {
    let existing = window(app, TOAST);
    if toasts.is_empty() {
        if let Some(w) = existing {
            let _ = w.destroy();
        }
        return;
    }
    let height = stack_height(toasts);
    match existing {
        Some(w) => place(app, &w, height),
        None => {
            // Created hidden, placed, then shown without taking focus: a
            // reminder must never steal the keystrokes the user is typing.
            if let Some(w) = ensure(app, TOAST) {
                place(app, &w, height);
                #[cfg(windows)]
                if let Ok(hwnd) = w.hwnd() {
                    crate::native::show_without_focus(hwnd.0 as isize);
                    return;
                }
                let _ = w.show();
            }
        }
    }
}

/// Bottom-right of the primary monitor's work area (above the taskbar), like
/// a native notification, with the window `height` logical pixels tall.
fn place(app: &AppHandle, w: &WebviewWindow, height: f64) {
    let Ok(Some(monitor)) = app.primary_monitor().or_else(|_| w.current_monitor()) else {
        return;
    };
    let scale = monitor.scale_factor();
    let size = PhysicalSize::new((TOAST_WIDTH * scale).round() as u32, (height * scale).round() as u32);
    let work = monitor.work_area();
    let margin = (SCREEN_MARGIN * scale).round() as i32;
    let x = work.position.x + work.size.width as i32 - size.width as i32 - margin;
    let y = work.position.y + work.size.height as i32 - size.height as i32 - margin;
    let _ = w.set_size(size);
    let _ = w.set_position(PhysicalPosition::new(x, y));
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::reminders::ToastKind;

    fn toast(kind: ToastKind) -> Toast {
        Toast {
            id: 1,
            kind,
            percent: Some(50),
            charging: false,
            ac_online: false,
            minutes_to_full: None,
            minutes_left: None,
            next_at: None,
            snooze_minutes: 10,
            preview: false,
        }
    }

    /// `--name: 123px;` from tokens.css.
    fn token(name: &str) -> f64 {
        let css = include_str!("../../src/styles/tokens.css");
        let line = css
            .lines()
            .find_map(|l| l.trim().strip_prefix(&format!("--{name}:")))
            .unwrap_or_else(|| panic!("tokens.css lacks --{name}"));
        line.trim().trim_end_matches(';').trim_end_matches("px").trim().parse().expect("a px value")
    }

    #[test]
    fn card_geometry_matches_the_stylesheet() {
        assert_eq!(token("toast-w"), TOAST_WIDTH);
        assert_eq!(token("toast-pad"), TOAST_PAD);
        assert_eq!(token("toast-gap"), TOAST_GAP);
        assert_eq!(token("toast-alert-h"), TOAST_ALERT_H);
        assert_eq!(token("toast-info-h"), TOAST_INFO_H);
    }

    #[test]
    fn stack_height_adds_cards_gaps_and_padding() {
        assert_eq!(stack_height(&[]), 0.0);
        assert_eq!(stack_height(&[toast(ToastKind::High)]), TOAST_ALERT_H + 2.0 * TOAST_PAD);
        assert_eq!(
            stack_height(&[toast(ToastKind::High), toast(ToastKind::Snoozed), toast(ToastKind::Status)]),
            TOAST_ALERT_H + 2.0 * TOAST_INFO_H + 2.0 * TOAST_GAP + 2.0 * TOAST_PAD
        );
    }
}
