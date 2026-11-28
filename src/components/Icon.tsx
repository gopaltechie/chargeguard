// Inline SVG icons: no icon font, no network. Add a path here to add an icon.
const PATHS: Record<string, string> = {
  check: "M5 12.5l4.2 4.2L19 7",
  gear:
    "M12 15a3 3 0 100-6 3 3 0 000 6zM19.4 15a1.7 1.7 0 00.3 1.8l.1.1a2 2 0 11-2.8 2.8l-.1-.1a1.7 1.7 0 00-1.8-.3 1.7 1.7 0 00-1 1.5V21a2 2 0 11-4 0v-.1a1.7 1.7 0 00-1.1-1.5 1.7 1.7 0 00-1.8.3l-.1.1a2 2 0 11-2.8-2.8l.1-.1a1.7 1.7 0 00.3-1.8 1.7 1.7 0 00-1.5-1H3a2 2 0 110-4h.1a1.7 1.7 0 001.5-1.1 1.7 1.7 0 00-.3-1.8l-.1-.1a2 2 0 112.8-2.8l.1.1a1.7 1.7 0 001.8.3H9a1.7 1.7 0 001-1.5V3a2 2 0 114 0v.1a1.7 1.7 0 001 1.5 1.7 1.7 0 001.8-.3l.1-.1a2 2 0 112.8 2.8l-.1.1a1.7 1.7 0 00-.3 1.8V9a1.7 1.7 0 001.5 1H21a2 2 0 110 4h-.1a1.7 1.7 0 00-1.5 1z",
  bell: "M18 8A6 6 0 006 8c0 7-3 9-3 9h18s-3-2-3-9M13.7 21a2 2 0 01-3.4 0",
  power: "M12 2v10M18.4 6.6a9 9 0 11-12.8 0",
  info: "M12 22a10 10 0 100-20 10 10 0 000 20zM12 16v-4M12 8h.01",
  refresh: "M23 4v6h-6M1 20v-6h6M3.5 9a9 9 0 0114.9-3.4L23 10M1 14l4.6 4.4A9 9 0 0020.5 15",
  clock: "M12 22a10 10 0 100-20 10 10 0 000 20zM12 6v6l4 2",
  chevronDown: "M6 9l6 6 6-6",
  minimize: "M5 12h14",
  maximize: "M5.5 5.5h13v13h-13z",
  close: "M6 6l12 12M18 6L6 18",
  bolt: "M13 2L4 14h7l-1 8 9-12h-7z",
};

export function Icon({ name, size = 20 }: { name: keyof typeof PATHS | string; size?: number }) {
  return (
    <svg
      width={size}
      height={size}
      viewBox="0 0 24 24"
      fill="none"
      stroke="currentColor"
      strokeWidth="1.8"
      strokeLinecap="round"
      strokeLinejoin="round"
      aria-hidden="true"
      focusable="false"
    >
      <path d={PATHS[name] ?? ""} />
    </svg>
  );
}

/** The ChargeGuard shield with a lightning bolt. */
export function Logo({ size = 40 }: { size?: number }) {
  return (
    <svg width={size} height={size} viewBox="0 0 48 48" aria-hidden="true" focusable="false">
      <defs>
        <linearGradient id="cg-shield" x1="0" y1="0" x2="0" y2="1">
          <stop offset="0" stopColor="#6ee787" />
          <stop offset="1" stopColor="#16a34a" />
        </linearGradient>
      </defs>
      <path
        d="M24 3 41 9.5v13c0 10.3-7 18.2-17 22.5C14 40.7 7 32.8 7 22.5v-13z"
        fill="url(#cg-shield)"
        stroke="#bbf7d0"
        strokeWidth="2"
        strokeLinejoin="round"
      />
      <path d="M26.5 11 14 26h8.5L20.5 38 34 21.5h-8.6z" fill="#ffffff" />
    </svg>
  );
}

export type Tone = "ok" | "danger" | "accent";

/** A battery picture filled to `percent`, with a bolt while charging. */
export function BatteryIcon({
  percent,
  tone,
  bolt = false,
  width = 64,
}: {
  percent: number | null;
  tone: Tone;
  bolt?: boolean;
  width?: number;
}) {
  const fillW = percent === null ? 0 : Math.max(percent > 0 ? 3 : 0, Math.round((46 * Math.min(100, percent)) / 100));
  return (
    <svg
      className={`battery battery--${tone}`}
      width={width}
      height={width / 2}
      viewBox="0 0 64 32"
      aria-hidden="true"
      focusable="false"
    >
      <rect x="2" y="3" width="54" height="26" rx="7" fill="none" stroke="currentColor" strokeWidth="3" />
      <rect x="58.5" y="11" width="4" height="10" rx="2" fill="currentColor" />
      <rect className="battery__track" x="6" y="7" width="46" height="18" rx="4" />
      <rect className="battery__fill" x="6" y="7" width={fillW} height="18" rx="4" />
      {bolt && <path className="battery__bolt" d="M31.5 6 21 17.5h7L26.5 26 37 14.5h-7z" />}
    </svg>
  );
}
