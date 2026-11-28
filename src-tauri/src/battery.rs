//! Battery state, interpreted. Pure: `native::read_power` does the Win32 call,
//! everything here is plain data and arithmetic so it is easy to test.

use std::collections::VecDeque;

use serde::Serialize;

use crate::native::RawPower;

/// What the UI and the monitor know about the battery right now.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BatteryStatus {
    /// False on a desktop PC, or when Windows cannot tell.
    pub has_battery: bool,
    /// 0..=100. `None` when unknown.
    pub percent: Option<u8>,
    /// The charger is plugged in (the battery may be full and not charging).
    pub ac_online: bool,
    /// The battery is taking charge right now.
    pub charging: bool,
    /// Estimated minutes until 100 %, from how fast the charge has been rising.
    pub minutes_to_full: Option<u32>,
    /// Windows' estimate of minutes left on battery.
    pub minutes_left: Option<u32>,
    /// Monitoring is paused from the tray.
    pub paused: bool,
}

impl BatteryStatus {
    /// A status for "nothing could be read".
    pub fn unknown() -> Self {
        Self {
            has_battery: false,
            percent: None,
            ac_online: false,
            charging: false,
            minutes_to_full: None,
            minutes_left: None,
            paused: false,
        }
    }
}

const FLAG_CHARGING: u8 = 8;
const FLAG_NO_BATTERY: u8 = 128;
const UNKNOWN: u8 = 255;

pub fn from_raw(raw: RawPower) -> BatteryStatus {
    // 255 = Windows cannot tell; 128 = the machine has no battery.
    let has_battery = raw.battery_flag != UNKNOWN && raw.battery_flag & FLAG_NO_BATTERY == 0;
    if !has_battery {
        return BatteryStatus { ac_online: raw.ac_line_status == 1, ..BatteryStatus::unknown() };
    }
    let charging = raw.battery_flag & FLAG_CHARGING != 0;
    // When Windows does not report the line status, a charging battery implies AC.
    let ac_online = raw.ac_line_status == 1 || (raw.ac_line_status == UNKNOWN && charging);
    BatteryStatus {
        has_battery,
        percent: (raw.percent <= 100).then_some(raw.percent),
        ac_online,
        charging,
        minutes_to_full: None,
        minutes_left: if ac_online { None } else { raw.seconds_left.map(|s| s.div_ceil(60)) },
        paused: false,
    }
}

/// One line for the tray tooltip: "78% (Charging)".
pub fn describe(s: &BatteryStatus) -> String {
    let mut out = match (s.has_battery, s.percent) {
        (false, _) => "No battery found".to_string(),
        (true, None) => "Battery level unknown".to_string(),
        (true, Some(p)) => {
            let state = if s.charging {
                "Charging"
            } else if s.ac_online {
                "Plugged in"
            } else {
                "On battery"
            };
            format!("{p}% ({state})")
        }
    };
    if s.paused {
        out.push_str(", paused");
    }
    out
}

/// Reads the live battery. Without a battery (or on failure) the status says so.
pub fn read() -> BatteryStatus {
    crate::native::read_power().map(from_raw).unwrap_or_else(BatteryStatus::unknown)
}

/// Estimates the time to a full charge from the last few minutes of readings.
/// Windows does not publish it, so this watches how fast the percentage rises.
#[derive(Debug, Default)]
pub struct ChargeEstimator {
    /// (seconds since an arbitrary start, percent)
    samples: VecDeque<(f64, u8)>,
}

/// How far back the estimate looks.
const WINDOW_SECS: f64 = 15.0 * 60.0;
/// A rate measured over less than this is too noisy to show.
const MIN_SPAN_SECS: f64 = 60.0;
/// Longer than this and the number says nothing useful.
const MAX_MINUTES: f64 = 12.0 * 60.0;

impl ChargeEstimator {
    pub fn record(&mut self, t: f64, status: &BatteryStatus) {
        let Some(p) = status.percent else {
            self.samples.clear();
            return;
        };
        if !status.charging {
            self.samples.clear();
            return;
        }
        // A drop (or the clock going backwards) means the history no longer applies.
        if self.samples.back().is_some_and(|&(lt, lp)| p < lp || t < lt) {
            self.samples.clear();
        }
        self.samples.push_back((t, p));
        while self.samples.front().is_some_and(|&(ft, _)| t - ft > WINDOW_SECS) {
            self.samples.pop_front();
        }
    }

    pub fn minutes_to_full(&self) -> Option<u32> {
        let &(t0, p0) = self.samples.front()?;
        let &(t1, p1) = self.samples.back()?;
        if p1 >= 100 || t1 - t0 < MIN_SPAN_SECS || p1 <= p0 {
            return None;
        }
        // Multiply before dividing so whole-number rates come out exact.
        let minutes = f64::from(100 - p1) * (t1 - t0) / (f64::from(p1 - p0) * 60.0);
        (minutes <= MAX_MINUTES).then(|| minutes.ceil().max(1.0) as u32)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn raw(ac: u8, flag: u8, percent: u8, left: Option<u32>) -> RawPower {
        RawPower { ac_line_status: ac, battery_flag: flag, percent, seconds_left: left }
    }

    #[test]
    fn charging_on_ac() {
        let s = from_raw(raw(1, 8, 78, None));
        assert!(s.has_battery && s.ac_online && s.charging);
        assert_eq!(s.percent, Some(78));
        assert_eq!(s.minutes_left, None);
    }

    #[test]
    fn full_on_ac_is_online_but_not_charging() {
        let s = from_raw(raw(1, 1, 100, None));
        assert!(s.ac_online && !s.charging);
        assert_eq!(s.percent, Some(100));
    }

    #[test]
    fn on_battery_reports_time_left_rounded_up() {
        let s = from_raw(raw(0, 1, 40, Some(3601)));
        assert!(!s.ac_online && !s.charging);
        assert_eq!(s.minutes_left, Some(61));
    }

    #[test]
    fn unknown_time_left_stays_unknown() {
        assert_eq!(from_raw(raw(0, 1, 40, None)).minutes_left, None);
    }

    #[test]
    fn desktop_without_battery() {
        let s = from_raw(raw(1, 128, 255, None));
        assert!(!s.has_battery);
        assert_eq!(s.percent, None);
        assert!(s.ac_online);
    }

    #[test]
    fn unknown_flag_is_not_a_battery_reading() {
        let s = from_raw(raw(255, 255, 255, None));
        assert!(!s.has_battery);
        assert_eq!(s.percent, None);
    }

    #[test]
    fn unknown_percent_is_none() {
        assert_eq!(from_raw(raw(0, 1, 255, None)).percent, None);
    }

    #[test]
    fn unknown_line_status_while_charging_counts_as_ac() {
        assert!(from_raw(raw(255, 8, 50, None)).ac_online);
        assert!(!from_raw(raw(255, 1, 50, None)).ac_online);
    }

    #[test]
    fn describe_covers_each_state() {
        assert_eq!(describe(&from_raw(raw(1, 8, 78, None))), "78% (Charging)");
        assert_eq!(describe(&from_raw(raw(1, 1, 100, None))), "100% (Plugged in)");
        assert_eq!(describe(&from_raw(raw(0, 1, 40, None))), "40% (On battery)");
        assert_eq!(describe(&from_raw(raw(1, 128, 255, None))), "No battery found");
        assert_eq!(describe(&from_raw(raw(0, 1, 255, None))), "Battery level unknown");
        let paused = BatteryStatus { paused: true, ..from_raw(raw(0, 1, 40, None)) };
        assert_eq!(describe(&paused), "40% (On battery), paused");
    }

    fn charging(p: u8) -> BatteryStatus {
        from_raw(raw(1, 8, p, None))
    }

    #[test]
    fn estimate_from_a_steady_rise() {
        let mut e = ChargeEstimator::default();
        // 1 % a minute, 30 s readings.
        for i in 0..=8 {
            e.record(f64::from(i) * 30.0, &charging(70 + (i / 2) as u8));
        }
        // 74 % now, 26 % to go at 1 %/min.
        assert_eq!(e.minutes_to_full(), Some(26));
    }

    #[test]
    fn no_estimate_before_a_minute_of_history() {
        let mut e = ChargeEstimator::default();
        e.record(0.0, &charging(70));
        e.record(30.0, &charging(71));
        assert_eq!(e.minutes_to_full(), None);
    }

    #[test]
    fn no_estimate_when_the_percentage_is_flat() {
        let mut e = ChargeEstimator::default();
        e.record(0.0, &charging(70));
        e.record(120.0, &charging(70));
        assert_eq!(e.minutes_to_full(), None);
    }

    #[test]
    fn unplugging_clears_the_history() {
        let mut e = ChargeEstimator::default();
        e.record(0.0, &charging(70));
        e.record(120.0, &charging(72));
        e.record(150.0, &from_raw(raw(0, 1, 72, None)));
        e.record(180.0, &charging(72));
        assert_eq!(e.minutes_to_full(), None);
    }

    #[test]
    fn a_full_battery_has_no_estimate() {
        let mut e = ChargeEstimator::default();
        e.record(0.0, &charging(98));
        e.record(120.0, &charging(100));
        assert_eq!(e.minutes_to_full(), None);
    }

    #[test]
    fn a_very_slow_charge_gives_no_estimate() {
        let mut e = ChargeEstimator::default();
        e.record(0.0, &charging(10));
        e.record(900.0, &charging(11));
        // 89 % at 1 % per 15 min is about 22 h.
        assert_eq!(e.minutes_to_full(), None);
    }

    #[test]
    fn old_samples_fall_out_of_the_window() {
        let mut e = ChargeEstimator::default();
        e.record(0.0, &charging(10));
        e.record(1800.0, &charging(40));
        e.record(1860.0, &charging(41));
        // Only the last two samples count: 1 % a minute, 59 % to go.
        assert_eq!(e.minutes_to_full(), Some(59));
    }
}
