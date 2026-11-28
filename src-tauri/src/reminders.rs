//! The reminder rules, with no Windows or Tauri in them: give it a battery
//! reading and the time, it tells you which cards should be on screen. That
//! keeps every rule below testable without a laptop or a clock.
//!
//! A reminder has a life cycle per kind (high / low):
//!
//! ```text
//!   condition becomes true --> fires once (card shown)
//!   "Got it" or X          --> quiet until the condition ends
//!   "Snooze n min"         --> quiet for n minutes, fires again if still true
//!   condition ends         --> everything resets (and a card still showing goes away)
//! ```
//!
//! "Ends" has a 2 % margin so a reading that wobbles around the threshold
//! (95, 96, 95, 96 ...) does not nag again after the user said "Got it".

use std::time::{Duration, Instant};

use chrono::{DateTime, Local};
use serde::{Deserialize, Serialize};

use crate::battery::{BatteryStatus, ChargeEstimator};
use crate::error::AppError;
use crate::settings::{SNOOZE_CHOICES, Settings};

/// How far past the threshold the battery must move before the reminder resets.
const MARGIN: u8 = 2;
/// How long the "Reminder snoozed" card stays up.
const SNOOZED_CARD_SECS: u32 = 5;
/// How long the "Current Battery Status" card stays up.
const STATUS_CARD_SECS: u32 = 8;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    High,
    Low,
}

impl Kind {
    fn toast(self) -> ToastKind {
        match self {
            Kind::High => ToastKind::High,
            Kind::Low => ToastKind::Low,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ToastKind {
    High,
    Low,
    Snoozed,
    Status,
}

impl ToastKind {
    pub fn is_alert(self) -> bool {
        matches!(self, ToastKind::High | ToastKind::Low)
    }
    fn alert_kind(self) -> Option<Kind> {
        match self {
            ToastKind::High => Some(Kind::High),
            ToastKind::Low => Some(Kind::Low),
            _ => None,
        }
    }
}

/// One card. The webview turns this into text and a battery picture.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Toast {
    pub id: u64,
    pub kind: ToastKind,
    pub percent: Option<u8>,
    pub charging: bool,
    pub ac_online: bool,
    pub minutes_to_full: Option<u32>,
    pub minutes_left: Option<u32>,
    /// "11:25 AM", on the snoozed card.
    pub next_at: Option<String>,
    /// What the Snooze button on an alert card does.
    pub snooze_minutes: u32,
    /// Shown from Settings > Notifications to see the card; it changes no reminder state.
    pub preview: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum ToastAction {
    /// "Got it" and the X.
    Dismiss,
    Snooze { minutes: u32 },
    /// The Settings button: the shell opens the window, the card is dismissed.
    OpenSettings,
}

#[derive(Debug, Default, Clone, Copy)]
struct KindState {
    acked: bool,
    showing: bool,
    snoozed_until: Option<Instant>,
}

enum Step {
    Idle,
    Fire,
    /// The condition ended while a card was showing.
    Cleared,
}

impl KindState {
    /// `strict`: the condition holds. `loose`: it has not clearly ended.
    fn step(&mut self, strict: bool, loose: bool, now: Instant) -> Step {
        if !loose {
            let was_showing = self.showing;
            *self = Self::default();
            return if was_showing { Step::Cleared } else { Step::Idle };
        }
        if !strict || self.acked || self.showing {
            return Step::Idle;
        }
        if self.snoozed_until.is_some_and(|t| now < t) {
            return Step::Idle;
        }
        self.snoozed_until = None;
        self.showing = true;
        Step::Fire
    }
}

#[derive(Debug, Default)]
struct Monitor {
    high: KindState,
    low: KindState,
}

impl Monitor {
    fn state(&mut self, k: Kind) -> &mut KindState {
        match k {
            Kind::High => &mut self.high,
            Kind::Low => &mut self.low,
        }
    }

    fn reset(&mut self) {
        *self = Self::default();
    }

    /// Returns (kinds that should fire now, kinds whose showing card should go away).
    fn evaluate(&mut self, st: &BatteryStatus, s: &Settings, now: Instant) -> (Vec<Kind>, Vec<Kind>) {
        let (mut fire, mut clear) = (vec![], vec![]);
        // Without a battery nothing applies; with an unreadable percentage keep what we know.
        let readable = st.has_battery.then_some(st.percent).flatten();
        for kind in [Kind::High, Kind::Low] {
            let (applies, t) = match kind {
                Kind::High => (s.high_enabled && st.ac_online, s.high_threshold),
                Kind::Low => (s.low_enabled && !st.ac_online, s.low_threshold),
            };
            let (strict, loose) = match (readable, applies) {
                (Some(p), true) => match kind {
                    Kind::High => (p >= t, p + MARGIN >= t),
                    Kind::Low => (p <= t, p <= t + MARGIN),
                },
                (Some(_), false) => (false, false),
                (None, _) if !st.has_battery => (false, false),
                // A battery whose percentage cannot be read right now: change nothing.
                (None, _) => continue,
            };
            match self.state(kind).step(strict, loose, now) {
                Step::Fire => fire.push(kind),
                Step::Cleared => clear.push(kind),
                Step::Idle => {}
            }
        }
        (fire, clear)
    }
}

pub struct Core {
    settings: Settings,
    monitor: Monitor,
    estimator: ChargeEstimator,
    last: BatteryStatus,
    paused: bool,
    toasts: Vec<Toast>,
    next_id: u64,
    /// Bumps whenever the list of cards changes; the shell compares it.
    version: u64,
    /// (card id, seconds) for cards that remove themselves; the shell drains this.
    timers: Vec<(u64, u32)>,
    /// A real reminder card appeared: the shell may play a sound.
    alert_shown: bool,
}

impl Core {
    pub fn new(settings: Settings) -> Self {
        Self {
            settings,
            monitor: Monitor::default(),
            estimator: ChargeEstimator::default(),
            last: BatteryStatus::unknown(),
            paused: false,
            toasts: vec![],
            next_id: 1,
            version: 0,
            timers: vec![],
            alert_shown: false,
        }
    }

    // ---- reading state -------------------------------------------------

    pub fn settings(&self) -> &Settings {
        &self.settings
    }

    pub fn status(&self) -> BatteryStatus {
        BatteryStatus { paused: self.paused, ..self.last.clone() }
    }

    pub fn toasts(&self) -> &[Toast] {
        &self.toasts
    }

    pub fn version(&self) -> u64 {
        self.version
    }

    pub fn paused(&self) -> bool {
        self.paused
    }

    pub fn drain_timers(&mut self) -> Vec<(u64, u32)> {
        std::mem::take(&mut self.timers)
    }

    /// True once after a real reminder card appeared.
    pub fn take_alert_shown(&mut self) -> bool {
        std::mem::take(&mut self.alert_shown)
    }

    // ---- inputs --------------------------------------------------------

    /// A new battery reading. `t_secs` is any steady clock in seconds (for the charge estimate).
    pub fn on_reading(&mut self, mut st: BatteryStatus, t_secs: f64, now: Instant) {
        self.estimator.record(t_secs, &st);
        st.minutes_to_full = self.estimator.minutes_to_full();
        self.last = st;
        if self.paused {
            return;
        }
        let (fire, clear) = self.monitor.evaluate(&self.last, &self.settings, now);
        for kind in clear {
            self.remove_real_alert(kind.toast());
        }
        for kind in fire {
            self.push(kind.toast(), false, None);
            self.alert_shown = true;
        }
    }

    /// "Check Battery Now": a fresh reading, and the status card if the user wants it.
    pub fn check_now(&mut self, st: BatteryStatus, t_secs: f64, now: Instant) {
        self.on_reading(st, t_secs, now);
        if self.settings.show_status_card {
            self.push(ToastKind::Status, false, None);
        }
    }

    pub fn set_settings(&mut self, settings: Settings) {
        self.settings = settings;
        // New thresholds mean a fresh start: cards for the old ones go away and
        // the next reading decides again.
        self.monitor.reset();
        self.remove_where(|t| t.kind.is_alert() && !t.preview);
    }

    pub fn set_paused(&mut self, paused: bool) {
        if self.paused == paused {
            return;
        }
        self.paused = paused;
        self.monitor.reset();
        if paused {
            self.remove_where(|t| t.kind.is_alert() && !t.preview);
        }
    }

    /// The tray's "Snooze Reminders": both kinds go quiet for `minutes`.
    pub fn snooze_all(&mut self, minutes: u32, now: Instant, wall: DateTime<Local>) -> Result<(), AppError> {
        check_snooze(minutes)?;
        let until = now + Duration::from_secs(u64::from(minutes) * 60);
        for kind in [Kind::High, Kind::Low] {
            let s = self.monitor.state(kind);
            s.showing = false;
            s.snoozed_until = Some(until);
        }
        self.remove_where(|t| t.kind.is_alert() && !t.preview);
        self.push_snoozed(minutes, wall);
        Ok(())
    }

    /// Show a sample card (Settings > Notifications). Changes no reminder state.
    pub fn preview(&mut self, kind: ToastKind) {
        let (percent, charging) = match kind {
            ToastKind::High => (self.settings.high_threshold, true),
            ToastKind::Low => (self.settings.low_threshold, false),
            _ => (self.last.percent.unwrap_or(78), self.last.charging),
        };
        let mut t = self.make(kind, true, None);
        t.percent = Some(percent);
        t.charging = charging;
        t.ac_online = charging;
        self.insert(t);
    }

    pub fn toast_action(
        &mut self,
        id: u64,
        action: ToastAction,
        now: Instant,
        wall: DateTime<Local>,
    ) -> Result<(), AppError> {
        let toast = self
            .toasts
            .iter()
            .find(|t| t.id == id)
            .cloned()
            .ok_or_else(|| AppError::not_found("That card is already gone."))?;
        let real_alert = toast.kind.alert_kind().filter(|_| !toast.preview);
        match action {
            ToastAction::Dismiss | ToastAction::OpenSettings => {
                if let Some(kind) = real_alert {
                    let s = self.monitor.state(kind);
                    s.acked = true;
                    s.showing = false;
                }
                self.remove(id);
            }
            ToastAction::Snooze { minutes } => {
                check_snooze(minutes)?;
                if let Some(kind) = real_alert {
                    let s = self.monitor.state(kind);
                    s.showing = false;
                    s.snoozed_until = Some(now + Duration::from_secs(u64::from(minutes) * 60));
                }
                self.remove(id);
                self.push_snoozed(minutes, wall);
            }
        }
        Ok(())
    }

    /// An auto-hide timer ran out. A card that is already gone is fine.
    pub fn remove(&mut self, id: u64) {
        self.remove_where(|t| t.id == id);
    }

    // ---- cards ---------------------------------------------------------

    fn make(&mut self, kind: ToastKind, preview: bool, next_at: Option<String>) -> Toast {
        let id = self.next_id;
        self.next_id += 1;
        Toast {
            id,
            kind,
            percent: self.last.percent,
            charging: self.last.charging,
            ac_online: self.last.ac_online,
            minutes_to_full: self.last.minutes_to_full,
            minutes_left: self.last.minutes_left,
            next_at,
            snooze_minutes: self.settings.snooze_minutes,
            preview,
        }
    }

    fn push(&mut self, kind: ToastKind, preview: bool, next_at: Option<String>) {
        let t = self.make(kind, preview, next_at);
        self.insert(t);
    }

    fn push_snoozed(&mut self, minutes: u32, wall: DateTime<Local>) {
        let at = wall + chrono::Duration::minutes(i64::from(minutes));
        self.push(ToastKind::Snoozed, false, Some(at.format("%-I:%M %p").to_string()));
    }

    /// One card per kind: a new one replaces the old.
    fn insert(&mut self, t: Toast) {
        self.toasts.retain(|o| o.kind != t.kind);
        match t.kind {
            ToastKind::Snoozed => self.timers.push((t.id, SNOOZED_CARD_SECS)),
            ToastKind::Status => self.timers.push((t.id, STATUS_CARD_SECS)),
            // A sample alert would otherwise sit there until clicked.
            _ if t.preview => self.timers.push((t.id, 20)),
            _ => {}
        }
        self.toasts.push(t);
        self.version += 1;
    }

    fn remove_real_alert(&mut self, kind: ToastKind) {
        self.remove_where(|t| t.kind == kind && !t.preview);
    }

    fn remove_where(&mut self, f: impl Fn(&Toast) -> bool) {
        let before = self.toasts.len();
        self.toasts.retain(|t| !f(t));
        if self.toasts.len() != before {
            self.version += 1;
        }
    }
}

fn check_snooze(minutes: u32) -> Result<(), AppError> {
    if SNOOZE_CHOICES.contains(&minutes) {
        Ok(())
    } else {
        Err(AppError::invalid("Snooze can be 5, 10, 15 or 30 minutes."))
    }
}

#[cfg(test)]
mod tests {
    use chrono::TimeZone;

    use super::*;

    struct Clock {
        base: Instant,
        secs: u64,
    }

    impl Clock {
        fn new() -> Self {
            Self { base: Instant::now(), secs: 0 }
        }
        fn at(&mut self, secs: u64) -> Instant {
            self.secs = secs;
            self.base + Duration::from_secs(secs)
        }
    }

    fn wall() -> DateTime<Local> {
        Local.with_ymd_and_hms(2026, 11, 27, 11, 15, 0).unwrap()
    }

    fn status(percent: u8, ac: bool) -> BatteryStatus {
        BatteryStatus {
            has_battery: true,
            percent: Some(percent),
            ac_online: ac,
            charging: ac && percent < 100,
            minutes_to_full: None,
            minutes_left: None,
            paused: false,
        }
    }

    fn feed(core: &mut Core, clock: &mut Clock, secs: u64, percent: u8, ac: bool) {
        let now = clock.at(secs);
        core.on_reading(status(percent, ac), secs as f64, now);
    }

    fn kinds(core: &Core) -> Vec<ToastKind> {
        core.toasts().iter().map(|t| t.kind).collect()
    }

    fn id_of(core: &Core, kind: ToastKind) -> u64 {
        core.toasts().iter().find(|t| t.kind == kind).expect("card").id
    }

    fn dismiss(core: &mut Core, clock: &mut Clock, kind: ToastKind) {
        let id = id_of(core, kind);
        let now = clock.at(clock.secs);
        core.toast_action(id, ToastAction::Dismiss, now, wall()).unwrap();
    }

    #[test]
    fn high_fires_once_on_ac_at_the_threshold() {
        let (mut c, mut k) = (Core::new(Settings::default()), Clock::new());
        feed(&mut c, &mut k, 0, 95, true);
        assert!(kinds(&c).is_empty());
        feed(&mut c, &mut k, 30, 96, true);
        assert_eq!(kinds(&c), [ToastKind::High]);
        assert!(c.take_alert_shown());
        let v = c.version();
        feed(&mut c, &mut k, 60, 97, true);
        feed(&mut c, &mut k, 90, 98, true);
        assert_eq!(c.version(), v, "the same reminder must not be shown again");
        assert!(!c.take_alert_shown());
    }

    #[test]
    fn the_card_carries_the_reading() {
        let (mut c, mut k) = (Core::new(Settings::default()), Clock::new());
        feed(&mut c, &mut k, 0, 96, true);
        let t = &c.toasts()[0];
        assert_eq!(t.percent, Some(96));
        assert!(t.charging && t.ac_online && !t.preview);
        assert_eq!(t.snooze_minutes, 10);
    }

    #[test]
    fn high_does_not_fire_on_battery() {
        let (mut c, mut k) = (Core::new(Settings::default()), Clock::new());
        feed(&mut c, &mut k, 0, 98, false);
        assert!(kinds(&c).is_empty());
    }

    #[test]
    fn low_fires_once_on_battery_at_the_threshold() {
        let (mut c, mut k) = (Core::new(Settings::default()), Clock::new());
        feed(&mut c, &mut k, 0, 26, false);
        assert!(kinds(&c).is_empty());
        feed(&mut c, &mut k, 30, 25, false);
        assert_eq!(kinds(&c), [ToastKind::Low]);
        feed(&mut c, &mut k, 60, 24, false);
        assert_eq!(kinds(&c), [ToastKind::Low]);
        assert_eq!(c.toasts().len(), 1);
    }

    #[test]
    fn low_does_not_fire_while_charging() {
        let (mut c, mut k) = (Core::new(Settings::default()), Clock::new());
        feed(&mut c, &mut k, 0, 10, true);
        assert!(kinds(&c).is_empty());
    }

    #[test]
    fn got_it_keeps_it_quiet_until_the_charger_comes_off() {
        let (mut c, mut k) = (Core::new(Settings::default()), Clock::new());
        feed(&mut c, &mut k, 0, 96, true);
        dismiss(&mut c, &mut k, ToastKind::High);
        assert!(kinds(&c).is_empty());
        feed(&mut c, &mut k, 30, 97, true);
        feed(&mut c, &mut k, 3600, 100, true);
        assert!(kinds(&c).is_empty(), "acknowledged means quiet");
        // Unplug, use the laptop, plug in again and charge up again.
        feed(&mut c, &mut k, 3630, 99, false);
        feed(&mut c, &mut k, 7200, 80, false);
        feed(&mut c, &mut k, 7230, 80, true);
        feed(&mut c, &mut k, 9000, 96, true);
        assert_eq!(kinds(&c), [ToastKind::High]);
    }

    #[test]
    fn a_reading_that_wobbles_around_the_threshold_does_not_nag() {
        let (mut c, mut k) = (Core::new(Settings::default()), Clock::new());
        feed(&mut c, &mut k, 0, 96, true);
        dismiss(&mut c, &mut k, ToastKind::High);
        feed(&mut c, &mut k, 30, 95, true);
        feed(&mut c, &mut k, 60, 96, true);
        feed(&mut c, &mut k, 90, 94, true);
        feed(&mut c, &mut k, 120, 96, true);
        assert!(kinds(&c).is_empty());
        // Clearly below (93 < 94): the reminder resets.
        feed(&mut c, &mut k, 150, 93, true);
        feed(&mut c, &mut k, 180, 96, true);
        assert_eq!(kinds(&c), [ToastKind::High]);
    }

    #[test]
    fn snooze_waits_then_fires_again_if_still_true() {
        let (mut c, mut k) = (Core::new(Settings::default()), Clock::new());
        feed(&mut c, &mut k, 0, 96, true);
        let id = id_of(&c, ToastKind::High);
        let now = k.at(0);
        c.toast_action(id, ToastAction::Snooze { minutes: 10 }, now, wall()).unwrap();
        // The alert is replaced by the "snoozed" card with the time of the next one.
        assert_eq!(kinds(&c), [ToastKind::Snoozed]);
        assert_eq!(c.toasts()[0].next_at.as_deref(), Some("11:25 AM"));
        feed(&mut c, &mut k, 599, 97, true);
        assert_eq!(kinds(&c), [ToastKind::Snoozed]);
        feed(&mut c, &mut k, 600, 97, true);
        assert_eq!(kinds(&c), [ToastKind::Snoozed, ToastKind::High]);
    }

    #[test]
    fn unplugging_during_a_snooze_cancels_the_reminder() {
        let (mut c, mut k) = (Core::new(Settings::default()), Clock::new());
        feed(&mut c, &mut k, 0, 96, true);
        let id = id_of(&c, ToastKind::High);
        let now = k.at(0);
        c.toast_action(id, ToastAction::Snooze { minutes: 5 }, now, wall()).unwrap();
        feed(&mut c, &mut k, 60, 96, false);
        feed(&mut c, &mut k, 400, 96, true);
        assert!(kinds(&c).contains(&ToastKind::High), "a new charging session is a new reminder");
    }

    #[test]
    fn snooze_only_accepts_the_offered_durations() {
        let (mut c, mut k) = (Core::new(Settings::default()), Clock::new());
        feed(&mut c, &mut k, 0, 96, true);
        let id = id_of(&c, ToastKind::High);
        let now = k.at(0);
        let err = c.toast_action(id, ToastAction::Snooze { minutes: 7 }, now, wall()).unwrap_err();
        assert_eq!(err.kind, "invalid");
        assert_eq!(kinds(&c), [ToastKind::High], "a rejected snooze changes nothing");
        assert_eq!(c.snooze_all(0, now, wall()).unwrap_err().kind, "invalid");
    }

    #[test]
    fn acting_on_a_card_that_is_gone_is_not_found() {
        let (mut c, mut k) = (Core::new(Settings::default()), Clock::new());
        let now = k.at(0);
        assert_eq!(c.toast_action(99, ToastAction::Dismiss, now, wall()).unwrap_err().kind, "not_found");
    }

    #[test]
    fn plugging_in_removes_the_low_card() {
        let (mut c, mut k) = (Core::new(Settings::default()), Clock::new());
        feed(&mut c, &mut k, 0, 20, false);
        assert_eq!(kinds(&c), [ToastKind::Low]);
        feed(&mut c, &mut k, 30, 20, true);
        assert!(kinds(&c).is_empty());
    }

    #[test]
    fn unplugging_removes_the_high_card() {
        let (mut c, mut k) = (Core::new(Settings::default()), Clock::new());
        feed(&mut c, &mut k, 0, 97, true);
        feed(&mut c, &mut k, 30, 97, false);
        assert!(kinds(&c).is_empty());
    }

    #[test]
    fn disabled_reminders_stay_quiet() {
        let s = Settings { high_enabled: false, low_enabled: false, ..Settings::default() };
        let (mut c, mut k) = (Core::new(s), Clock::new());
        feed(&mut c, &mut k, 0, 99, true);
        feed(&mut c, &mut k, 30, 5, false);
        assert!(kinds(&c).is_empty());
    }

    #[test]
    fn pausing_stops_reminders_and_clears_cards() {
        let (mut c, mut k) = (Core::new(Settings::default()), Clock::new());
        feed(&mut c, &mut k, 0, 96, true);
        c.set_paused(true);
        assert!(kinds(&c).is_empty());
        assert!(c.status().paused);
        feed(&mut c, &mut k, 30, 97, true);
        assert!(kinds(&c).is_empty());
        assert_eq!(c.status().percent, Some(97), "the display keeps updating while paused");
        c.set_paused(false);
        feed(&mut c, &mut k, 60, 97, true);
        assert_eq!(kinds(&c), [ToastKind::High]);
    }

    #[test]
    fn a_pc_without_a_battery_never_reminds() {
        let (mut c, mut k) = (Core::new(Settings::default()), Clock::new());
        let now = k.at(0);
        c.on_reading(BatteryStatus { ac_online: true, ..BatteryStatus::unknown() }, 0.0, now);
        assert!(kinds(&c).is_empty());
        assert!(!c.status().has_battery);
    }

    #[test]
    fn an_unreadable_percentage_changes_nothing() {
        let (mut c, mut k) = (Core::new(Settings::default()), Clock::new());
        feed(&mut c, &mut k, 0, 96, true);
        dismiss(&mut c, &mut k, ToastKind::High);
        let now = k.at(30);
        c.on_reading(BatteryStatus { percent: None, ..status(96, true) }, 30.0, now);
        feed(&mut c, &mut k, 60, 96, true);
        assert!(kinds(&c).is_empty(), "a glitch must not reset an acknowledged reminder");
    }

    #[test]
    fn changing_thresholds_starts_over() {
        let (mut c, mut k) = (Core::new(Settings::default()), Clock::new());
        feed(&mut c, &mut k, 0, 96, true);
        assert_eq!(kinds(&c), [ToastKind::High]);
        c.set_settings(Settings { high_threshold: 99, ..Settings::default() });
        assert!(kinds(&c).is_empty(), "the card for the old level goes away");
        feed(&mut c, &mut k, 30, 96, true);
        assert!(kinds(&c).is_empty());
        feed(&mut c, &mut k, 60, 99, true);
        assert_eq!(kinds(&c), [ToastKind::High]);
    }

    #[test]
    fn lowering_the_threshold_below_the_current_level_fires_at_once() {
        let (mut c, mut k) = (Core::new(Settings::default()), Clock::new());
        feed(&mut c, &mut k, 0, 90, true);
        assert!(kinds(&c).is_empty());
        c.set_settings(Settings { high_threshold: 85, ..Settings::default() });
        feed(&mut c, &mut k, 30, 90, true);
        assert_eq!(kinds(&c), [ToastKind::High]);
    }

    #[test]
    fn check_now_shows_the_status_card_when_asked() {
        let (mut c, mut k) = (Core::new(Settings::default()), Clock::new());
        let now = k.at(0);
        c.check_now(status(78, true), 0.0, now);
        assert_eq!(kinds(&c), [ToastKind::Status]);
        assert_eq!(c.toasts()[0].percent, Some(78));
        // Checking twice shows one card, not two.
        c.check_now(status(79, true), 30.0, now);
        assert_eq!(kinds(&c), [ToastKind::Status]);
        assert_eq!(c.toasts()[0].percent, Some(79));
    }

    #[test]
    fn check_now_without_the_status_card_setting_only_updates() {
        let (mut c, mut k) = (Core::new(Settings { show_status_card: false, ..Settings::default() }), Clock::new());
        let now = k.at(0);
        c.check_now(status(78, true), 0.0, now);
        assert!(kinds(&c).is_empty());
        assert_eq!(c.status().percent, Some(78));
    }

    #[test]
    fn check_now_still_raises_a_due_reminder() {
        let (mut c, mut k) = (Core::new(Settings::default()), Clock::new());
        let now = k.at(0);
        c.check_now(status(97, true), 0.0, now);
        assert_eq!(kinds(&c), [ToastKind::High, ToastKind::Status]);
    }

    #[test]
    fn snooze_all_from_the_tray_quiets_both_kinds() {
        let (mut c, mut k) = (Core::new(Settings::default()), Clock::new());
        feed(&mut c, &mut k, 0, 96, true);
        let now = k.at(0);
        c.snooze_all(15, now, wall()).unwrap();
        assert_eq!(kinds(&c), [ToastKind::Snoozed]);
        assert_eq!(c.toasts()[0].next_at.as_deref(), Some("11:30 AM"));
        feed(&mut c, &mut k, 899, 97, true);
        assert_eq!(kinds(&c), [ToastKind::Snoozed]);
        // A low reminder is quiet too, even though it never showed.
        feed(&mut c, &mut k, 900, 97, true);
        assert!(kinds(&c).contains(&ToastKind::High));
    }

    #[test]
    fn snooze_all_also_holds_back_a_reminder_that_has_not_fired_yet() {
        let (mut c, mut k) = (Core::new(Settings::default()), Clock::new());
        let now = k.at(0);
        c.snooze_all(5, now, wall()).unwrap();
        feed(&mut c, &mut k, 60, 20, false);
        assert_eq!(kinds(&c), [ToastKind::Snoozed]);
        feed(&mut c, &mut k, 300, 20, false);
        assert_eq!(kinds(&c), [ToastKind::Snoozed, ToastKind::Low]);
    }

    #[test]
    fn preview_cards_change_no_reminder_state() {
        let (mut c, mut k) = (Core::new(Settings::default()), Clock::new());
        c.preview(ToastKind::High);
        assert_eq!(c.toasts()[0].percent, Some(96));
        assert!(c.toasts()[0].preview);
        dismiss(&mut c, &mut k, ToastKind::High);
        // Dismissing a sample must not silence the real reminder.
        feed(&mut c, &mut k, 0, 97, true);
        assert_eq!(kinds(&c), [ToastKind::High]);
        assert!(!c.toasts()[0].preview);
    }

    #[test]
    fn a_sample_low_card_shows_the_low_level_on_battery() {
        let mut c = Core::new(Settings::default());
        c.preview(ToastKind::Low);
        let t = &c.toasts()[0];
        assert_eq!(t.percent, Some(25));
        assert!(!t.charging && !t.ac_online);
    }

    #[test]
    fn info_cards_hide_themselves_and_alerts_do_not() {
        let (mut c, mut k) = (Core::new(Settings::default()), Clock::new());
        feed(&mut c, &mut k, 0, 96, true);
        let now = k.at(0);
        c.check_now(status(96, true), 1.0, now);
        let timers = c.drain_timers();
        assert_eq!(timers.len(), 1);
        assert_eq!(timers[0].0, id_of(&c, ToastKind::Status));
        assert!(c.drain_timers().is_empty());
        c.remove(timers[0].0);
        c.remove(timers[0].0);
        assert_eq!(kinds(&c), [ToastKind::High]);
    }

    #[test]
    fn the_version_only_moves_when_the_cards_change() {
        let (mut c, mut k) = (Core::new(Settings::default()), Clock::new());
        let v = c.version();
        feed(&mut c, &mut k, 0, 50, false);
        assert_eq!(c.version(), v);
        feed(&mut c, &mut k, 30, 96, true);
        assert_eq!(c.version(), v + 1);
        c.remove(12345);
        assert_eq!(c.version(), v + 1);
    }

    #[test]
    fn the_estimate_reaches_the_status() {
        let (mut c, mut k) = (Core::new(Settings::default()), Clock::new());
        for i in 0..=8u64 {
            feed(&mut c, &mut k, i * 30, 50 + (i / 2) as u8, true);
        }
        assert_eq!(c.status().minutes_to_full, Some(46));
    }
}
