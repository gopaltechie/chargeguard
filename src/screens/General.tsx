import { BatteryIcon, Icon, type Tone } from "../components/Icon";
import { Row, Select, Toggle, type Option } from "../components/controls";
import { CHECK_CHOICES, HIGH_RANGE, LOW_RANGE, SNOOZE_CHOICES, type BatteryStatus, type Settings } from "../lib/api";
import { checkLabel, describeBattery } from "../lib/format";

function range(from: number, to: number): number[] {
  const step = from > to ? -1 : 1;
  return Array.from({ length: Math.abs(to - from) + 1 }, (_, i) => from + i * step);
}

function statusTone(s: BatteryStatus | null): "charging" | "low" | "idle" {
  if (!s || !s.hasBattery) return "idle";
  if (s.charging || s.acOnline) return "charging";
  return s.percent !== null && s.percent <= 25 ? "low" : "idle";
}

export function General({
  settings,
  status,
  error,
  update,
  checkNow,
}: {
  settings: Settings;
  status: BatteryStatus | null;
  error: string | null;
  update: (patch: Partial<Settings>) => void;
  checkNow: () => void;
}) {
  // A level the other one would cross is greyed out, not hidden: the reason stays visible.
  const highOptions: Option[] = range(HIGH_RANGE.max, HIGH_RANGE.min).map((v) => ({
    value: v,
    label: `${v}%`,
    disabled: v <= settings.lowThreshold,
  }));
  const lowOptions: Option[] = range(LOW_RANGE.min, LOW_RANGE.max).map((v) => ({
    value: v,
    label: `${v}%`,
    disabled: v >= settings.highThreshold,
  }));
  const tone = statusTone(status);
  const batteryTone: Tone = tone === "low" ? "danger" : tone === "charging" ? "ok" : "accent";

  return (
    <section aria-labelledby="page-title">
      <h1 id="page-title">General</h1>

      <div className="card">
        <div className="card__head">
          <BatteryIcon percent={100} tone="ok" bolt />
          <div className="card__text">
            <h2>High Battery Reminder</h2>
            <p>Notify when battery reaches this level (when charging)</p>
          </div>
          <Toggle
            checked={settings.highEnabled}
            onChange={(v) => update({ highEnabled: v })}
            label="High battery reminder"
          />
        </div>
        <Row label="Threshold">
          <Select
            label="High battery threshold"
            value={settings.highThreshold}
            options={highOptions}
            disabled={!settings.highEnabled}
            onChange={(v) => update({ highThreshold: v })}
          />
        </Row>
      </div>

      <div className="card">
        <div className="card__head">
          <BatteryIcon percent={25} tone="danger" />
          <div className="card__text">
            <h2>Low Battery Reminder</h2>
            <p>Notify when battery drops to this level (on battery)</p>
          </div>
          <Toggle
            checked={settings.lowEnabled}
            onChange={(v) => update({ lowEnabled: v })}
            label="Low battery reminder"
          />
        </div>
        <Row label="Threshold">
          <Select
            label="Low battery threshold"
            value={settings.lowThreshold}
            options={lowOptions}
            disabled={!settings.lowEnabled}
            onChange={(v) => update({ lowThreshold: v })}
          />
        </Row>
      </div>

      <div className="card card--row">
        <Row label="Snooze Duration" icon={<Icon name="bell" size={22} />}>
          <Select
            label="Snooze duration"
            value={settings.snoozeMinutes}
            options={SNOOZE_CHOICES.map((m) => ({ value: m, label: `${m} minutes` }))}
            onChange={(v) => update({ snoozeMinutes: v })}
          />
        </Row>
      </div>

      <div className="card card--row">
        <Row label="Check Interval" icon={<Icon name="refresh" size={22} />}>
          <Select
            label="Check interval"
            value={settings.checkIntervalSecs}
            options={CHECK_CHOICES.map((s) => ({ value: s, label: checkLabel(s) }))}
            onChange={(v) => update({ checkIntervalSecs: v })}
          />
        </Row>
      </div>

      {error && (
        <p className="error" role="alert">
          {error}
        </p>
      )}

      <div className={`statusbar statusbar--${tone}`}>
        <BatteryIcon percent={status?.percent ?? null} tone={batteryTone} bolt={status?.charging} width={44} />
        <span className="statusbar__text" aria-live="polite">
          {describeBattery(status)}
        </span>
        <button type="button" className="btn btn--primary" onClick={checkNow}>
          <Icon name="refresh" size={18} />
          Check Battery Now
        </button>
      </div>
    </section>
  );
}
