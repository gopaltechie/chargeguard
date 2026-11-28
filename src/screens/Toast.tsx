import { useEffect, useState } from "react";
import { BatteryIcon, Icon, Logo, type Tone } from "../components/Icon";
import { SNOOZE_CHOICES, api, type Toast, type ToastAction } from "../lib/api";
import { formatMinutes, powerState } from "../lib/format";
import { useToasts } from "../hooks/useToasts";

/** Text for a card. Kept apart from the markup so it is easy to read and to test. */
export function cardText(t: Toast): { title: string; body: string } {
  const p = t.percent === null ? "unknown" : `${t.percent}%`;
  switch (t.kind) {
    case "high":
      return { title: `Battery is at ${p}`, body: "Unplug your charger to keep your battery healthy." };
    case "low":
      return { title: `Battery is at ${p}`, body: "Connect your charger to avoid shutdown." };
    case "snoozed":
      return { title: "Reminder snoozed", body: t.nextAt ? `Next reminder at ${t.nextAt}.` : "Reminders are snoozed." };
    case "status": {
      const parts = [powerState(t)];
      if (t.percent === 100 && t.acOnline) parts.push("Fully charged");
      else if (t.charging && t.minutesToFull !== null) parts.push(`Time to 100%: ${formatMinutes(t.minutesToFull)}`);
      else if (!t.acOnline && t.minutesLeft !== null) parts.push(`${formatMinutes(t.minutesLeft)} left`);
      return { title: "Current Battery Status", body: parts.join(" • ") };
    }
  }
}

function tone(t: Toast): Tone {
  if (t.kind === "low") return "danger";
  if (t.kind === "status" && !t.acOnline && t.percent !== null && t.percent <= 25) return "danger";
  return t.kind === "status" && !t.acOnline ? "accent" : "ok";
}

export function ToastCard({ toast, act }: { toast: Toast; act: (id: number, action: ToastAction) => void }) {
  const [choosing, setChoosing] = useState(false);
  const { title, body } = cardText(toast);
  const alert = toast.kind === "high" || toast.kind === "low";
  const dismiss = () => act(toast.id, { type: "dismiss" });

  useEffect(() => {
    if (!choosing) return;
    const onKey = (e: KeyboardEvent) => e.key === "Escape" && setChoosing(false);
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [choosing]);

  return (
    <article className={`toast toast--${toast.kind} ${alert ? "toast--alert" : "toast--info"}`} aria-label={title}>
      <header className="toast__head">
        <Logo size={22} />
        <span className="toast__app">ChargeGuard</span>
        {toast.preview && <span className="toast__sample">Sample</span>}
        <button type="button" className="toast__x" aria-label="Dismiss" onClick={dismiss}>
          <Icon name="close" size={18} />
        </button>
      </header>

      {toast.kind === "snoozed" ? (
        <div className="toast__body toast__body--snoozed">
          <span className="toast__clock">
            <Icon name="clock" size={30} />
          </span>
          <div>
            <h2>{title}</h2>
            <p>{body}</p>
          </div>
        </div>
      ) : (
        <div className="toast__body">
          <div className="toast__level">
            <BatteryIcon
              percent={toast.percent}
              tone={tone(toast)}
              bolt={toast.kind === "high" || toast.charging}
              width={alert ? 64 : 56}
            />
            <span className="toast__percent">{toast.percent === null ? "?" : `${toast.percent}%`}</span>
          </div>
          <div className="toast__text">
            <h2>{title}</h2>
            <p>{body}</p>
          </div>
        </div>
      )}

      {alert &&
        (choosing ? (
          <div className="toast__actions" role="group" aria-label="Snooze for">
            <span className="toast__snooze-label">Snooze for</span>
            {SNOOZE_CHOICES.map((m) => (
              <button
                key={m}
                type="button"
                className="btn btn--chip"
                onClick={() => act(toast.id, { type: "snooze", minutes: m })}
              >
                {m} min
              </button>
            ))}
            <button type="button" className="btn btn--chip btn--ghost" onClick={() => setChoosing(false)}>
              Back
            </button>
          </div>
        ) : (
          <div className="toast__actions">
            <button type="button" className="btn btn--soft" onClick={dismiss}>
              <Icon name="check" size={18} />
              Got it
            </button>
            <button
              type="button"
              className="btn btn--snooze"
              onClick={() => act(toast.id, { type: "snooze", minutes: toast.snoozeMinutes })}
            >
              <Icon name="clock" size={18} />
              Snooze {toast.snoozeMinutes} min
            </button>
            <button
              type="button"
              className="btn btn--icon"
              aria-label="Choose another snooze time"
              aria-haspopup="true"
              onClick={() => setChoosing(true)}
            >
              <Icon name="chevronDown" size={18} />
            </button>
            <button
              type="button"
              className="btn btn--snooze"
              onClick={() => act(toast.id, { type: "openSettings" })}
            >
              <Icon name="gear" size={18} />
              Settings
            </button>
          </div>
        ))}
    </article>
  );
}

/** The contents of the reminder window: the cards, newest at the bottom, like Windows notifications. */
export function ToastStack() {
  const toasts = useToasts();

  function act(id: number, action: ToastAction) {
    // A card that is already gone (timed out, replaced) is not an error worth showing.
    api.toastAction(id, action).catch(() => {});
  }

  return (
    <main className="stack" aria-live="polite">
      {toasts.map((t) => (
        <ToastCard key={t.id} toast={t} act={act} />
      ))}
    </main>
  );
}
