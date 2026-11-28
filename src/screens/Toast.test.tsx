import { render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { listen } from "@tauri-apps/api/event";
import { describe, expect, it, vi } from "vitest";
import type { Toast } from "../lib/api";
import { appError, mockInvoke } from "../test/tauri";
import { ToastStack, cardText } from "./Toast";

function toast(over: Partial<Toast>): Toast {
  return {
    id: 1,
    kind: "high",
    percent: 96,
    charging: true,
    acOnline: true,
    minutesToFull: null,
    minutesLeft: null,
    nextAt: null,
    snoozeMinutes: 10,
    preview: false,
    ...over,
  };
}

function show(list: Toast[], extra: Record<string, unknown> = {}) {
  return mockInvoke({ toast_list: list, toast_action: null, ...extra });
}

describe("card text", () => {
  it("matches the design for each kind", () => {
    expect(cardText(toast({}))).toEqual({
      title: "Battery is at 96%",
      body: "Unplug your charger to keep your battery healthy.",
    });
    expect(cardText(toast({ kind: "low", percent: 25, charging: false, acOnline: false }))).toEqual({
      title: "Battery is at 25%",
      body: "Connect your charger to avoid shutdown.",
    });
    expect(cardText(toast({ kind: "snoozed", nextAt: "11:25 AM" }))).toEqual({
      title: "Reminder snoozed",
      body: "Next reminder at 11:25 AM.",
    });
    expect(cardText(toast({ kind: "status", percent: 78, minutesToFull: 22 }))).toEqual({
      title: "Current Battery Status",
      body: "Charging • Time to 100%: ~22 min",
    });
  });

  it("describes status in the other situations", () => {
    expect(cardText(toast({ kind: "status", percent: 78, minutesToFull: null })).body).toBe("Charging");
    expect(
      cardText(toast({ kind: "status", percent: 40, charging: false, acOnline: false, minutesLeft: 80 })).body,
    ).toBe("On battery • ~1 h 20 min left");
    expect(cardText(toast({ kind: "status", percent: 100, charging: false, acOnline: true })).body).toBe(
      "Plugged in • Fully charged",
    );
    expect(cardText(toast({ kind: "status", percent: null, charging: false, acOnline: false })).body).toBe("On battery");
  });
});

describe("reminder cards", () => {
  it("shows a high battery card with its three actions", async () => {
    show([toast({})]);
    render(<ToastStack />);
    expect(await screen.findByRole("heading", { name: "Battery is at 96%" })).toBeInTheDocument();
    expect(screen.getByText("Unplug your charger to keep your battery healthy.")).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Got it" })).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Snooze 10 min" })).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Settings" })).toBeInTheDocument();
  });

  it("Got it and the X dismiss the card", async () => {
    const calls = show([toast({ id: 7 })]);
    const user = userEvent.setup();
    render(<ToastStack />);
    await user.click(await screen.findByRole("button", { name: "Got it" }));
    await user.click(screen.getByRole("button", { name: "Dismiss" }));
    expect(calls.filter((c) => c.cmd === "toast_action").map((c) => c.args)).toEqual([
      { id: 7, action: { type: "dismiss" } },
      { id: 7, action: { type: "dismiss" } },
    ]);
  });

  it("Snooze uses the length from Settings", async () => {
    const calls = show([toast({ id: 3, snoozeMinutes: 15 })]);
    const user = userEvent.setup();
    render(<ToastStack />);
    await user.click(await screen.findByRole("button", { name: "Snooze 15 min" }));
    expect(calls.find((c) => c.cmd === "toast_action")?.args).toEqual({ id: 3, action: { type: "snooze", minutes: 15 } });
  });

  it("the arrow offers 5, 10, 15 and 30 minutes", async () => {
    const calls = show([toast({ id: 3 })]);
    const user = userEvent.setup();
    render(<ToastStack />);
    await user.click(await screen.findByRole("button", { name: "Choose another snooze time" }));
    for (const label of ["5 min", "10 min", "15 min", "30 min"]) {
      expect(screen.getByRole("button", { name: label })).toBeInTheDocument();
    }
    await user.click(screen.getByRole("button", { name: "30 min" }));
    expect(calls.find((c) => c.cmd === "toast_action")?.args).toEqual({ id: 3, action: { type: "snooze", minutes: 30 } });
  });

  it("Back and Escape return to the normal buttons", async () => {
    show([toast({})]);
    const user = userEvent.setup();
    render(<ToastStack />);
    await user.click(await screen.findByRole("button", { name: "Choose another snooze time" }));
    await user.click(screen.getByRole("button", { name: "Back" }));
    expect(screen.getByRole("button", { name: "Got it" })).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "Choose another snooze time" }));
    await user.keyboard("{Escape}");
    expect(screen.getByRole("button", { name: "Got it" })).toBeInTheDocument();
  });

  it("Settings asks Rust to open the settings window", async () => {
    const calls = show([toast({ id: 4 })]);
    const user = userEvent.setup();
    render(<ToastStack />);
    await user.click(await screen.findByRole("button", { name: "Settings" }));
    expect(calls.find((c) => c.cmd === "toast_action")?.args).toEqual({ id: 4, action: { type: "openSettings" } });
  });

  it("shows a low battery card", async () => {
    show([toast({ kind: "low", percent: 25, charging: false, acOnline: false })]);
    render(<ToastStack />);
    expect(await screen.findByRole("heading", { name: "Battery is at 25%" })).toBeInTheDocument();
    expect(screen.getByText("Connect your charger to avoid shutdown.")).toBeInTheDocument();
  });

  it("info cards have a close button but no snooze actions", async () => {
    show([toast({ id: 1, kind: "snoozed", nextAt: "11:25 AM" }), toast({ id: 2, kind: "status", percent: 78, minutesToFull: 22 })]);
    render(<ToastStack />);
    expect(await screen.findByText("Next reminder at 11:25 AM.")).toBeInTheDocument();
    expect(screen.getByText("Charging • Time to 100%: ~22 min")).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "Got it" })).not.toBeInTheDocument();
    expect(screen.getAllByRole("button", { name: "Dismiss" })).toHaveLength(2);
  });

  it("marks a sample card as a sample", async () => {
    show([toast({ preview: true })]);
    render(<ToastStack />);
    expect(await screen.findByText("Sample")).toBeInTheDocument();
  });

  it("keeps the order Rust sends: newest last", async () => {
    show([toast({ id: 1 }), toast({ id: 2, kind: "status", percent: 50 })]);
    render(<ToastStack />);
    const cards = await screen.findAllByRole("article");
    expect(cards.map((c) => c.getAttribute("aria-label"))).toEqual(["Battery is at 96%", "Current Battery Status"]);
  });

  it("updates when Rust sends a new list", async () => {
    const listeners: Record<string, (e: { payload: unknown }) => void> = {};
    vi.mocked(listen).mockImplementation(async (name, cb) => {
      listeners[name] = cb as (e: { payload: unknown }) => void;
      return () => {};
    });
    show([toast({ id: 1 })]);
    render(<ToastStack />);
    await screen.findByRole("heading", { name: "Battery is at 96%" });
    listeners["toasts:changed"]({ payload: [] });
    await waitFor(() => expect(screen.queryByRole("article")).not.toBeInTheDocument());
  });

  it("does not break when the card is already gone", async () => {
    show([toast({ id: 9 })], {
      toast_action: () => {
        throw appError("not_found", "That card is already gone.");
      },
    });
    const user = userEvent.setup();
    render(<ToastStack />);
    await user.click(await screen.findByRole("button", { name: "Got it" }));
    expect(screen.getByRole("button", { name: "Got it" })).toBeInTheDocument();
  });
});
