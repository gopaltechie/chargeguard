import { useCallback, useEffect, useRef, useState } from "react";
import { api, describeError, type Settings } from "../lib/api";

/** The saved preferences. `update` saves a change; if Rust refuses it the old values stay. */
export function useSettings() {
  const [settings, setSettings] = useState<Settings | null>(null);
  const [error, setError] = useState<string | null>(null);
  // The latest values, so two quick changes do not overwrite each other.
  const latest = useRef<Settings | null>(null);

  useEffect(() => {
    api
      .getSettings()
      .then((s) => {
        latest.current = s;
        setSettings(s);
      })
      .catch((e) => setError(describeError(e)));
  }, []);

  const update = useCallback(async (patch: Partial<Settings>) => {
    if (!latest.current) return;
    setError(null);
    try {
      const saved = await api.setSettings({ ...latest.current, ...patch });
      latest.current = saved;
      setSettings(saved);
    } catch (e) {
      setError(describeError(e));
    }
  }, []);

  return { settings, error, update };
}
