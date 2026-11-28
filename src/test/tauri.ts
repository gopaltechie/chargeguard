import { vi } from "vitest";
import { invoke } from "@tauri-apps/api/core";

type Handler = (args: Record<string, unknown> | undefined) => unknown;

/** Route `invoke(cmd, args)` to per-command handlers; unknown commands reject. */
export function mockInvoke(handlers: Record<string, Handler | unknown>) {
  const calls: { cmd: string; args?: Record<string, unknown> }[] = [];
  vi.mocked(invoke).mockImplementation(async (cmd: string, args?: unknown) => {
    calls.push({ cmd, args: args as Record<string, unknown> | undefined });
    if (!(cmd in handlers)) throw { kind: "unknown", message: `unmocked command ${cmd}`, status: null, certain: false };
    const h = handlers[cmd];
    if (typeof h === "function") {
      const out = (h as Handler)(args as Record<string, unknown> | undefined);
      if (out instanceof Error) throw out;
      return out;
    }
    return h;
  });
  return calls;
}

export function appError(kind: string, message: string, extra: Record<string, unknown> = {}) {
  return { kind, message, status: null, certain: true, ...extra };
}
