import { describe, expect, it } from "vitest";
import type { BatteryStatus } from "./api";
import { checkLabel, describeBattery, formatMinutes, powerState } from "./format";

const base: BatteryStatus = {
  hasBattery: true,
  percent: 78,
  acOnline: true,
  charging: true,
  minutesToFull: null,
  minutesLeft: null,
  paused: false,
};

describe("format", () => {
  it("names the power state", () => {
    expect(powerState({ charging: true, acOnline: true })).toBe("Charging");
    expect(powerState({ charging: false, acOnline: true })).toBe("Plugged in");
    expect(powerState({ charging: false, acOnline: false })).toBe("On battery");
  });

  it.each([
    [1, "~1 min"],
    [22, "~22 min"],
    [60, "~1 h"],
    [65, "~1 h 5 min"],
    [190, "~3 h 10 min"],
  ])("formats %i minutes as %s", (m, text) => {
    expect(formatMinutes(m)).toBe(text);
  });

  it("describes the battery for the status bar", () => {
    expect(describeBattery(base)).toBe("Battery: 78% (Charging)");
    expect(describeBattery({ ...base, charging: false, acOnline: false, percent: 40 })).toBe("Battery: 40% (On battery)");
    expect(describeBattery({ ...base, paused: true })).toBe("Battery: 78% (Charging), monitoring paused");
    expect(describeBattery({ ...base, hasBattery: false, percent: null })).toBe("No battery found");
    expect(describeBattery({ ...base, percent: null })).toBe("Battery level unknown");
    expect(describeBattery(null)).toBe("Reading the battery...");
  });

  it("labels check intervals", () => {
    expect(checkLabel(10)).toBe("10 seconds");
    expect(checkLabel(30)).toBe("30 seconds");
    expect(checkLabel(60)).toBe("1 minute");
    expect(checkLabel(300)).toBe("5 minutes");
  });
});
