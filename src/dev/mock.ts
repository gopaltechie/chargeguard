// Dev only: fake Rust for design work in a plain browser.
//   npm run dev  ->  http://localhost:1420/?mock=app     (settings window)
//                    http://localhost:1420/?w=toast&mock=toast   (the four reminder cards)
// Every command in src/lib/api.ts needs a case here.
import { mockIPC } from "@tauri-apps/api/mocks";
import { emit } from "@tauri-apps/api/event";
import type { BatteryStatus, Settings, Toast } from "../lib/api";

const DEFAULTS: Settings = {
  highEnabled: true,
  highThreshold: 96,
  lowEnabled: true,
  lowThreshold: 25,
  snoozeMinutes: 10,
  checkIntervalSecs: 30,
  sound: true,
  showStatusCard: true,
};

const CHARGING: BatteryStatus = {
  hasBattery: true,
  percent: 78,
  acOnline: true,
  charging: true,
  minutesToFull: 22,
  minutesLeft: null,
  paused: false,
};

function sampleToasts(): Toast[] {
  const base = { minutesToFull: null, minutesLeft: null, nextAt: null, snoozeMinutes: 10, preview: false };
  return [
    { ...base, id: 1, kind: "high", percent: 96, charging: true, acOnline: true },
    { ...base, id: 2, kind: "low", percent: 25, charging: false, acOnline: false },
    { ...base, id: 3, kind: "snoozed", percent: 96, charging: true, acOnline: true, nextAt: "11:25 AM" },
    { ...base, id: 4, kind: "status", percent: 78, charging: true, acOnline: true, minutesToFull: 22 },
  ];
}

export function installMock(mode: string) {
  let settings = { ...DEFAULTS };
  let autostart = false;
  let toasts = mode === "toast" ? sampleToasts() : [];
  let nextId = 100;
  const push = () => void emit("toasts:changed", toasts);

  mockIPC(
    (cmd, args) => {
      const a = (args ?? {}) as Record<string, unknown>;
      switch (cmd) {
        case "app_info":
          return { name: "ChargeGuard", version: "0.1.0", settingsPath: "C:\\Users\\you\\AppData\\Roaming\\com.chargeguard.desktop\\settings.json" };
        case "settings_get":
          return settings;
        case "settings_set":
          settings = a.settings as Settings;
          return settings;
        case "battery_status":
        case "battery_check_now":
          return CHARGING;
        case "toast_list":
          return toasts;
        case "toast_action": {
          const action = a.action as { type: string; minutes?: number };
          toasts = toasts.filter((t) => t.id !== a.id);
          if (action.type === "snooze") {
            toasts.push({ ...sampleToasts()[2], id: nextId++ });
          }
          push();
          return null;
        }
        case "toast_preview": {
          const kind = a.kind as Toast["kind"];
          const sample = sampleToasts().find((t) => t.kind === kind);
          if (sample) toasts = [...toasts.filter((t) => t.kind !== kind), { ...sample, id: nextId++, preview: true }];
          push();
          return null;
        }
        case "nav_take":
          return null;
        case "app_autostart_get":
          return autostart;
        case "app_autostart_set":
          autostart = a.enabled as boolean;
          return autostart;
        case "win_minimize":
        case "win_toggle_maximize":
        case "win_close":
          return null;
        default:
          throw { kind: "unknown", message: `mock: no handler for ${cmd}` };
      }
    },
    { shouldMockEvents: true },
  );
}
