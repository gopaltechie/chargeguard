// Typed wrappers over `invoke`. This is the only file that calls it, so every
// command the webview can use is listed here (see docs/ARCHITECTURE.md).
//
// Adding a command: write it in src-tauri/src/commands.rs, register it in
// lib.rs, add a wrapper here and a case in src/dev/mock.ts.
import { invoke } from "@tauri-apps/api/core";

export interface Settings {
  highEnabled: boolean;
  highThreshold: number;
  lowEnabled: boolean;
  lowThreshold: number;
  snoozeMinutes: number;
  checkIntervalSecs: number;
  sound: boolean;
  showStatusCard: boolean;
}

export interface BatteryStatus {
  hasBattery: boolean;
  percent: number | null;
  acOnline: boolean;
  charging: boolean;
  minutesToFull: number | null;
  minutesLeft: number | null;
  paused: boolean;
}

export type ToastKind = "high" | "low" | "snoozed" | "status";

export interface Toast {
  id: number;
  kind: ToastKind;
  percent: number | null;
  charging: boolean;
  acOnline: boolean;
  minutesToFull: number | null;
  minutesLeft: number | null;
  nextAt: string | null;
  snoozeMinutes: number;
  /** A sample shown from Settings; it changes no reminder state. */
  preview: boolean;
}

export type ToastAction = { type: "dismiss" } | { type: "snooze"; minutes: number } | { type: "openSettings" };

export interface AppInfo {
  name: string;
  version: string;
  settingsPath: string;
}

export interface AppError {
  kind: string;
  message: string;
}

/** What the settings screens offer. Rust validates the same lists (settings.rs). */
export const SNOOZE_CHOICES = [5, 10, 15, 30] as const;
export const CHECK_CHOICES = [10, 30, 60, 120, 300] as const;
export const HIGH_RANGE = { min: 60, max: 100 } as const;
export const LOW_RANGE = { min: 5, max: 50 } as const;

export function toAppError(e: unknown): AppError {
  if (e && typeof e === "object" && "kind" in e && "message" in e) return e as AppError;
  const message = e instanceof Error ? e.message : typeof e === "string" ? e : "Something went wrong.";
  return { kind: "unknown", message };
}

/** One sentence for the user. */
export function describeError(e: unknown): string {
  return toAppError(e).message || "Something went wrong.";
}

export const api = {
  appInfo: () => invoke<AppInfo>("app_info"),
  getSettings: () => invoke<Settings>("settings_get"),
  setSettings: (settings: Settings) => invoke<Settings>("settings_set", { settings }),
  batteryStatus: () => invoke<BatteryStatus>("battery_status"),
  checkNow: () => invoke<BatteryStatus>("battery_check_now"),
  toastList: () => invoke<Toast[]>("toast_list"),
  toastAction: (id: number, action: ToastAction) => invoke<void>("toast_action", { id, action }),
  toastPreview: (kind: ToastKind) => invoke<void>("toast_preview", { kind }),
  /** The page the tray asked the window to open on, once. */
  navTake: () => invoke<string | null>("nav_take"),
  autostartGet: () => invoke<boolean>("app_autostart_get"),
  autostartSet: (enabled: boolean) => invoke<boolean>("app_autostart_set", { enabled }),
  winMinimize: () => invoke<void>("win_minimize"),
  winToggleMaximize: () => invoke<void>("win_toggle_maximize"),
  winClose: () => invoke<void>("win_close"),
};
