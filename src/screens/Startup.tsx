import { useEffect, useState } from "react";
import { Icon } from "../components/Icon";
import { Toggle } from "../components/controls";
import { api, describeError } from "../lib/api";

export function Startup() {
  // null until Windows has answered: the switch is disabled meanwhile.
  const [enabled, setEnabled] = useState<boolean | null>(null);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    api
      .autostartGet()
      .then(setEnabled)
      .catch((e) => setError(describeError(e)));
  }, []);

  async function change(next: boolean) {
    setError(null);
    try {
      setEnabled(await api.autostartSet(next));
    } catch (e) {
      setError(describeError(e));
    }
  }

  return (
    <section aria-labelledby="page-title">
      <h1 id="page-title">Startup</h1>
      <div className="card">
        <div className="switch-row">
          <span className="row__icon">
            <Icon name="power" size={22} />
          </span>
          <div className="card__text">
            <h2>Start with Windows</h2>
            <p>ChargeGuard starts quietly in the system tray when you sign in, without opening a window.</p>
          </div>
          <Toggle
            checked={enabled ?? false}
            disabled={enabled === null}
            onChange={(v) => void change(v)}
            label="Start with Windows"
          />
        </div>
      </div>
      <p className="muted">
        Reminders only work while ChargeGuard is running. Closing this window keeps it running in the tray; choose Exit
        in the tray menu to quit.
      </p>
      {error && (
        <p className="error" role="alert">
          {error}
        </p>
      )}
    </section>
  );
}
