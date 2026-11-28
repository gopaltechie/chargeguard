import { Icon } from "../components/Icon";
import { Toggle } from "../components/controls";
import { api, type Settings } from "../lib/api";

export function Notifications({
  settings,
  error,
  update,
}: {
  settings: Settings;
  error: string | null;
  update: (patch: Partial<Settings>) => void;
}) {
  return (
    <section aria-labelledby="page-title">
      <h1 id="page-title">Notifications</h1>

      <div className="card">
        <div className="switch-row">
          <span className="row__icon">
            <Icon name="bell" size={22} />
          </span>
          <div className="card__text">
            <h2>Play a sound</h2>
            <p>Use the Windows notification sound when a reminder appears.</p>
          </div>
          <Toggle checked={settings.sound} onChange={(v) => update({ sound: v })} label="Play a sound" />
        </div>
      </div>

      <div className="card">
        <div className="switch-row">
          <span className="row__icon">
            <Icon name="info" size={22} />
          </span>
          <div className="card__text">
            <h2>Show the status card</h2>
            <p>Show the current battery card when you choose Check Battery Now.</p>
          </div>
          <Toggle
            checked={settings.showStatusCard}
            onChange={(v) => update({ showStatusCard: v })}
            label="Show the status card"
          />
        </div>
      </div>

      <div className="card">
        <h2>Preview the cards</h2>
        <p className="muted">A sample only: it changes no reminder and disappears by itself.</p>
        <div className="actions">
          <button type="button" className="btn" onClick={() => void api.toastPreview("high")}>
            Preview high battery
          </button>
          <button type="button" className="btn" onClick={() => void api.toastPreview("low")}>
            Preview low battery
          </button>
          <button type="button" className="btn" onClick={() => void api.toastPreview("status")}>
            Preview status
          </button>
        </div>
      </div>

      {error && (
        <p className="error" role="alert">
          {error}
        </p>
      )}
    </section>
  );
}
