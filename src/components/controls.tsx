import { useId, type ReactNode } from "react";
import { Icon } from "./Icon";

/** An on/off switch. A real button with role=switch, so it works with the keyboard and screen readers. */
export function Toggle({
  checked,
  onChange,
  label,
  disabled,
}: {
  checked: boolean;
  onChange: (next: boolean) => void;
  /** What the switch controls, for screen readers. */
  label: string;
  disabled?: boolean;
}) {
  return (
    <button
      type="button"
      role="switch"
      aria-checked={checked}
      aria-label={label}
      disabled={disabled}
      className="toggle"
      onClick={() => onChange(!checked)}
    >
      <span className="toggle__knob" />
    </button>
  );
}

export interface Option {
  value: number;
  label: string;
  disabled?: boolean;
}

/** A native select (keyboard and screen reader behaviour for free) in the app's pill style. */
export function Select({
  value,
  options,
  onChange,
  label,
  disabled,
}: {
  value: number;
  options: Option[];
  onChange: (next: number) => void;
  label: string;
  disabled?: boolean;
}) {
  return (
    <span className="select">
      <select
        aria-label={label}
        value={value}
        disabled={disabled}
        onChange={(e) => onChange(Number(e.target.value))}
      >
        {options.map((o) => (
          <option key={o.value} value={o.value} disabled={o.disabled}>
            {o.label}
          </option>
        ))}
      </select>
      <span className="select__chevron">
        <Icon name="chevronDown" size={16} />
      </span>
    </span>
  );
}

/** A labelled row inside a card: label on the left, the control on the right. */
export function Row({ label, icon, children }: { label: string; icon?: ReactNode; children: ReactNode }) {
  const id = useId();
  return (
    <div className="row" role="group" aria-labelledby={id}>
      {icon && <span className="row__icon">{icon}</span>}
      <span className="row__label" id={id}>
        {label}
      </span>
      {children}
    </div>
  );
}
