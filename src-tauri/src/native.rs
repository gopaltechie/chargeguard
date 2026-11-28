//! Windows-only calls live here, behind safe functions. `unsafe` stays in this
//! file, each block with a `SAFETY:` comment.

/// What `GetSystemPowerStatus` says, unprocessed. `battery::from_raw` interprets it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RawPower {
    /// 0 = on battery, 1 = on AC, 255 = unknown.
    pub ac_line_status: u8,
    /// Bit flags: 1 high, 2 low, 4 critical, 8 charging, 128 no battery, 255 unknown.
    pub battery_flag: u8,
    /// 0..=100, or 255 when unknown.
    pub percent: u8,
    /// Seconds of battery left while discharging; `None` when Windows does not know.
    pub seconds_left: Option<u32>,
}

#[cfg(windows)]
pub fn read_power() -> Option<RawPower> {
    use windows_sys::Win32::System::Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS};

    let mut s = SYSTEM_POWER_STATUS {
        ACLineStatus: 255,
        BatteryFlag: 255,
        BatteryLifePercent: 255,
        SystemStatusFlag: 0,
        BatteryLifeTime: 0,
        BatteryFullLifeTime: 0,
    };
    // SAFETY: `s` is a valid SYSTEM_POWER_STATUS for the call to fill in.
    if unsafe { GetSystemPowerStatus(&mut s) } == 0 {
        return None;
    }
    Some(RawPower {
        ac_line_status: s.ACLineStatus,
        battery_flag: s.BatteryFlag,
        percent: s.BatteryLifePercent,
        // 0xFFFFFFFF means "unknown" (always the case while on AC).
        seconds_left: (s.BatteryLifeTime != u32::MAX).then_some(s.BatteryLifeTime),
    })
}

#[cfg(not(windows))]
pub fn read_power() -> Option<RawPower> {
    None
}

/// The standard Windows notification sound. Fire and forget.
#[cfg(windows)]
pub fn beep() {
    use windows_sys::Win32::System::Diagnostics::Debug::MessageBeep;
    use windows_sys::Win32::UI::WindowsAndMessaging::MB_ICONASTERISK;
    // SAFETY: MessageBeep takes a plain flag value and has no pointers.
    unsafe {
        MessageBeep(MB_ICONASTERISK);
    }
}

#[cfg(not(windows))]
pub fn beep() {}

/// Show a window that is already positioned without taking keyboard focus
/// from whatever the user is typing in. `hwnd` is the native window handle.
#[cfg(windows)]
pub fn show_without_focus(hwnd: isize) {
    use windows_sys::Win32::UI::WindowsAndMessaging::{SW_SHOWNOACTIVATE, ShowWindow};
    // SAFETY: `hwnd` comes from a live Tauri window; a stale handle only makes the call fail.
    unsafe {
        ShowWindow(hwnd as _, SW_SHOWNOACTIVATE);
    }
}

#[cfg(not(windows))]
pub fn show_without_focus(_hwnd: isize) {}

#[cfg(test)]
mod tests {
    #[test]
    fn read_power_does_not_panic() {
        // The value depends on the machine; only the call must be safe.
        let _ = super::read_power();
    }
}
