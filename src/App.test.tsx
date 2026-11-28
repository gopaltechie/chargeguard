import { render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { listen } from "@tauri-apps/api/event";
import { describe, expect, it, vi } from "vitest";
import App from "./App";
import type { BatteryStatus, Settings } from "./lib/api";
import { appError, mockInvoke } from "./test/tauri";

const SETTINGS: Settings = {
  highEnabled: true,
  highThreshold: 96,
  lowEnabled: true,
  lowThreshold: 25,
  snoozeMinutes: 10,
  checkIntervalSecs: 30,
  sound: true,
  showStatusCard: true,
};

const STATUS: BatteryStatus = {
  hasBattery: true,
  percent: 78,
  acOnline: true,
  charging: true,
  minutesToFull: 22,
  minutesLeft: null,
  paused: false,
};

function backend(extra: Record<string, unknown> = {}, settings: Settings = SETTINGS) {
  return mockInvoke({
    settings_get: settings,
    settings_set: (a: Record<string, unknown> | undefined) => a?.settings,
    battery_status: STATUS,
    battery_check_now: { ...STATUS, percent: 80 },
    nav_take: null,
    app_info: { name: "ChargeGuard", version: "0.1.0", settingsPath: "C:\\cfg\\settings.json" },
    app_autostart_get: false,
    app_autostart_set: (a: Record<string, unknown> | undefined) => a?.enabled,
    toast_preview: null,
    win_minimize: null,
    win_toggle_maximize: null,
    win_close: null,
    ...extra,
  });
}

async function open() {
  render(<App />);
  await screen.findByRole("heading", { name: "General" });
}

describe("General page", () => {
  it("shows both reminders, the timings and the live battery", async () => {
    backend();
    await open();
    expect(screen.getByRole("heading", { name: "High Battery Reminder" })).toBeInTheDocument();
    expect(screen.getByRole("heading", { name: "Low Battery Reminder" })).toBeInTheDocument();
    expect(screen.getByLabelText("High battery threshold")).toHaveValue("96");
    expect(screen.getByLabelText("Low battery threshold")).toHaveValue("25");
    expect(screen.getByLabelText("Snooze duration")).toHaveValue("10");
    expect(screen.getByLabelText("Check interval")).toHaveValue("30");
    expect(await screen.findByText("Battery: 78% (Charging)")).toBeInTheDocument();
  });

  it("saves a switched-off reminder and greys out its threshold", async () => {
    const calls = backend();
    const user = userEvent.setup();
    await open();
    await user.click(screen.getByRole("switch", { name: "High battery reminder" }));
    await waitFor(() => expect(screen.getByRole("switch", { name: "High battery reminder" })).toHaveAttribute("aria-checked", "false"));
    expect(calls.find((c) => c.cmd === "settings_set")?.args).toEqual({ settings: { ...SETTINGS, highEnabled: false } });
    expect(screen.getByLabelText("High battery threshold")).toBeDisabled();
  });

  it("saves a new threshold", async () => {
    const calls = backend();
    const user = userEvent.setup();
    await open();
    await user.selectOptions(screen.getByLabelText("High battery threshold"), "90");
    await waitFor(() => expect(screen.getByLabelText("High battery threshold")).toHaveValue("90"));
    expect(calls.find((c) => c.cmd === "settings_set")?.args).toEqual({ settings: { ...SETTINGS, highThreshold: 90 } });
  });

  it("saves snooze and check interval choices", async () => {
    const calls = backend();
    const user = userEvent.setup();
    await open();
    await user.selectOptions(screen.getByLabelText("Snooze duration"), "30");
    await user.selectOptions(screen.getByLabelText("Check interval"), "120");
    await waitFor(() => expect(screen.getByLabelText("Check interval")).toHaveValue("120"));
    const sets = calls.filter((c) => c.cmd === "settings_set");
    const last = sets[sets.length - 1].args as { settings: Settings };
    expect(last.settings).toMatchObject({ snoozeMinutes: 30, checkIntervalSecs: 120 });
  });

  it("does not offer levels that would cross the other threshold", async () => {
    backend({}, { ...SETTINGS, highThreshold: 40, lowThreshold: 25 });
    await open();
    const low = within(screen.getByLabelText("Low battery threshold"));
    expect(low.getByRole("option", { name: "39%" })).not.toBeDisabled();
    expect(low.getByRole("option", { name: "40%" })).toBeDisabled();
    expect(low.getByRole("option", { name: "50%" })).toBeDisabled();
    const high = within(screen.getByLabelText("High battery threshold"));
    expect(high.getByRole("option", { name: "100%" })).not.toBeDisabled();
  });

  it("shows Rust's reason when a change is refused, and keeps the old value", async () => {
    backend({
      settings_set: () => {
        throw appError("invalid", "The low battery level must be below the high one.");
      },
    });
    const user = userEvent.setup();
    await open();
    await user.selectOptions(screen.getByLabelText("High battery threshold"), "90");
    expect(await screen.findByRole("alert")).toHaveTextContent("The low battery level must be below the high one.");
    expect(screen.getByLabelText("High battery threshold")).toHaveValue("96");
  });

  it("Check Battery Now reads again and shows the result", async () => {
    const calls = backend();
    const user = userEvent.setup();
    await open();
    await user.click(screen.getByRole("button", { name: "Check Battery Now" }));
    expect(await screen.findByText("Battery: 80% (Charging)")).toBeInTheDocument();
    expect(calls.some((c) => c.cmd === "battery_check_now")).toBe(true);
  });

  it("follows the battery:changed event", async () => {
    const listeners: Record<string, (e: { payload: unknown }) => void> = {};
    vi.mocked(listen).mockImplementation(async (name, cb) => {
      listeners[name] = cb as (e: { payload: unknown }) => void;
      return () => {};
    });
    backend();
    await open();
    await screen.findByText("Battery: 78% (Charging)");
    listeners["battery:changed"]({ payload: { ...STATUS, percent: 40, charging: false, acOnline: false } });
    expect(await screen.findByText("Battery: 40% (On battery)")).toBeInTheDocument();
  });
});

describe("other pages", () => {
  it("Notifications saves the sound switch and previews cards", async () => {
    const calls = backend();
    const user = userEvent.setup();
    await open();
    await user.click(screen.getByRole("button", { name: "Notifications" }));
    await user.click(screen.getByRole("switch", { name: "Play a sound" }));
    await waitFor(() => expect(screen.getByRole("switch", { name: "Play a sound" })).toHaveAttribute("aria-checked", "false"));
    await user.click(screen.getByRole("button", { name: "Preview high battery" }));
    await user.click(screen.getByRole("button", { name: "Preview low battery" }));
    expect(calls.filter((c) => c.cmd === "toast_preview").map((c) => c.args)).toEqual([{ kind: "high" }, { kind: "low" }]);
  });

  it("Startup changes the Windows startup entry", async () => {
    const calls = backend();
    const user = userEvent.setup();
    await open();
    await user.click(screen.getByRole("button", { name: "Startup" }));
    const sw = await screen.findByRole("switch", { name: "Start with Windows" });
    await waitFor(() => expect(sw).toBeEnabled());
    await user.click(sw);
    await waitFor(() => expect(sw).toHaveAttribute("aria-checked", "true"));
    expect(calls.find((c) => c.cmd === "app_autostart_set")?.args).toEqual({ enabled: true });
  });

  it("Startup shows why the entry could not be changed", async () => {
    backend({
      app_autostart_set: () => {
        throw appError("io", "Could not change the Windows startup entry: access denied");
      },
    });
    const user = userEvent.setup();
    await open();
    await user.click(screen.getByRole("button", { name: "Startup" }));
    const sw = await screen.findByRole("switch", { name: "Start with Windows" });
    await waitFor(() => expect(sw).toBeEnabled());
    await user.click(sw);
    expect(await screen.findByRole("alert")).toHaveTextContent("access denied");
    expect(sw).toHaveAttribute("aria-checked", "false");
  });

  it("About shows the version and where the settings live", async () => {
    backend();
    const user = userEvent.setup();
    await open();
    await user.click(screen.getByRole("button", { name: "About" }));
    expect(await screen.findByText("Version 0.1.0")).toBeInTheDocument();
    expect(screen.getByText("C:\\cfg\\settings.json")).toBeInTheDocument();
    expect(screen.getByText(/No cloud account/)).toBeInTheDocument();
  });

  it("opens on the page the tray asked for", async () => {
    backend({ nav_take: "about" });
    render(<App />);
    expect(await screen.findByRole("heading", { name: "About" })).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "About" })).toHaveAttribute("aria-current", "page");
  });

  it("ignores a page name it does not know", async () => {
    backend({ nav_take: "bogus" });
    await open();
    expect(screen.getByRole("button", { name: "General" })).toHaveAttribute("aria-current", "page");
  });
});

describe("title bar", () => {
  it("minimizes, maximizes and closes through Rust", async () => {
    const calls = backend();
    const user = userEvent.setup();
    await open();
    await user.click(screen.getByRole("button", { name: "Minimize" }));
    await user.click(screen.getByRole("button", { name: "Maximize" }));
    await user.click(screen.getByRole("button", { name: "Close" }));
    expect(calls.map((c) => c.cmd).filter((c) => c.startsWith("win_"))).toEqual([
      "win_minimize",
      "win_toggle_maximize",
      "win_close",
    ]);
  });

  it("names the app", async () => {
    backend();
    await open();
    expect(screen.getByText("Battery Reminder (Tauri + Rust)")).toBeInTheDocument();
  });
});
