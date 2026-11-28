import { useEffect, useRef } from "react";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";

/** Run `cb(payload)` whenever Rust emits `event` (and once on mount if `immediate`). */
export function useTauriEvent<T = unknown>(event: string, cb: (payload: T) => void, immediate = false) {
  const ref = useRef(cb);
  ref.current = cb;
  useEffect(() => {
    let dead = false;
    let unlisten: UnlistenFn | undefined;
    if (immediate) ref.current(undefined as T);
    listen<T>(event, (e) => ref.current(e.payload))
      .then((u) => {
        if (dead) u();
        else unlisten = u;
      })
      .catch(() => {});
    return () => {
      dead = true;
      unlisten?.();
    };
  }, [event, immediate]);
}

/** Run `cb` whenever Rust reports `sync:changed` (and on mount unless `immediate` is false). */
export function useSyncChanged(cb: () => void, immediate = true) {
  useTauriEvent("sync:changed", () => cb(), immediate);
}
