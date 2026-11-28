import { useCallback, useEffect, useState } from "react";
import { api, type BatteryStatus } from "../lib/api";
import { useTauriEvent } from "./useTauriEvent";

/** The live battery status: read once, then kept current by Rust's `battery:changed`. */
export function useBattery() {
  const [status, setStatus] = useState<BatteryStatus | null>(null);

  useEffect(() => {
    api.batteryStatus().then(setStatus).catch(() => {});
  }, []);
  useTauriEvent<BatteryStatus>("battery:changed", setStatus);

  const checkNow = useCallback(async () => {
    try {
      setStatus(await api.checkNow());
    } catch {
      /* the next battery:changed brings the state anyway */
    }
  }, []);

  return { status, checkNow };
}
