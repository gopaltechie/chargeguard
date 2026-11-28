import type { BatteryStatus } from "./api";

/** "Charging", "Plugged in" or "On battery". */
export function powerState(s: Pick<BatteryStatus, "charging" | "acOnline">): string {
  if (s.charging) return "Charging";
  if (s.acOnline) return "Plugged in";
  return "On battery";
}

/** "~22 min", "~1 h", "~1 h 5 min". */
export function formatMinutes(total: number): string {
  if (total < 60) return `~${total} min`;
  const h = Math.floor(total / 60);
  const m = total % 60;
  return m === 0 ? `~${h} h` : `~${h} h ${m} min`;
}

/** The status bar text: "Battery: 78% (Charging)". */
export function describeBattery(s: BatteryStatus | null): string {
  if (!s) return "Reading the battery...";
  if (!s.hasBattery) return "No battery found";
  if (s.percent === null) return "Battery level unknown";
  const paused = s.paused ? ", monitoring paused" : "";
  return `Battery: ${s.percent}% (${powerState(s)})${paused}`;
}

export function checkLabel(secs: number): string {
  if (secs < 60) return `${secs} seconds`;
  const m = secs / 60;
  return m === 1 ? "1 minute" : `${m} minutes`;
}
