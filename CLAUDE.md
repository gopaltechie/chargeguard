# Project: ChargeGuard (battery reminder for Windows)

Tray app that warns when the battery is high while charging (default 96%) or low on battery
(default 25%). No account, no login, no network, no cloud. UI copies a dark Windows 11 mockup:
settings window (General / Notifications / Startup / About) and bottom-right reminder cards.
Read `docs/ARCHITECTURE.md` before structural changes.

## Stack
- Tauri 2 (Rust, edition 2024) + React 19 + TypeScript + Vite, WebView2. Windows 10/11 only. Thin, low RAM.
- Rust: tokio, serde, windows-sys (`GetSystemPowerStatus`, `MessageBeep`, `ShowWindow`), chrono.
- Tauri plugins: single-instance, tray, autostart. No SQLite, no keyring, no HTTP client.
- Settings: one JSON file, `settings.json` in the app config dir
  (`%APPDATA%\com.chargeguard.desktop\`). A corrupt file is moved to `settings.json.bad`.

## Behaviour (rules live in `src-tauri/src/reminders.rs`, pure and unit-tested)
- High reminder: AC online and percent >= threshold. Low reminder: on battery and percent <= threshold.
- Each kind fires once when its condition becomes true. Got it / X = acknowledged until the
  condition ends. Snooze n = quiet for n minutes, then fires again if still true. When the
  condition ends (with a 2% hysteresis margin) the state resets and a showing card is removed.
- Pause Monitoring clears alerts. Tray "Snooze Reminders" snoozes both kinds and shows the
  "Reminder snoozed" card. Changing settings resets state and removes real alert cards.
- Preview cards (`preview: true`, "Sample") never touch reminder state and auto-hide after 20 s.
  Status card auto-hides after 8 s, snoozed card after 5 s. Alert cards stay until acted on.
- One card per kind; a newer one replaces the older.
- Validation (mirrored in `settings.rs`): high 60..=100, low 5..=50, low < high, snooze in
  {5,10,15,30} min, check interval in {10,30,60,120,300} s. Defaults: 96 / 25 / 10 / 30 s,
  sound on, status card on.
- Minutes to full is estimated from the percent rise over the last 15 min (needs >= 60 s of data).
  Minutes left on battery come from Windows.

## Windows and memory
- `main` (settings, frameless, own `TitleBar`) and `toast` (reminder cards, transparent,
  always on top, never takes focus) are both `"create": false`: created on demand, destroyed
  when closed or empty. With nothing showing there is no WebView2 process at all.
- `--autostart` start creates no window. Closing a window never quits; only tray "Exit" does.
- Toast geometry constants in `windows.rs` must equal the `--toast-*` tokens in `src/styles/tokens.css`
  (Rust test `card_geometry_matches_the_stylesheet`).
- Windows are created from async commands/tasks (creating one in a sync command can deadlock).

## UX
- Tray menu: Check Battery Now, Snooze Reminders >, Pause Monitoring / Resume Monitoring,
  Settings..., About ChargeGuard, Exit. Double-click the tray icon opens Settings.
- No global hotkey.
- Status is shown with text, never colour alone.

## Design tokens (dark theme)
`src/styles/tokens.css`, contrast checked by `tokens.test.ts`. Segoe UI. Targets >= 44 px,
real button/label elements, text contrast >= 4.5:1. Colours: ground #0d1626, surface #131f33,
accent #1f6feb, ok #22c55e, danger #ef4444, snooze #7c3aed, info #3b82f6.

## Critical rules
- NEVER let the webview make network calls: CSP `connect-src` allows IPC only (tested). The app
  has no reason to use the network at all.
- React talks to Rust only through the typed wrappers in `src/lib/api.ts`.
- Keep rules (`reminders.rs`) free of side effects; windows, sound and tray live in `service.rs`.
- Adding a command: `commands.rs`, `generate_handler!` in `lib.rs`, wrapper in `src/lib/api.ts`,
  case in `src/dev/mock.ts`, a test.
- Adding a window: `tauri.conf.json` (`"create": false`), `capabilities/default.json`, route in `src/main.tsx`.

## Status
- [x] Rust: battery reading, reminder rules, settings store, service, tray, toast windows
- [x] React: settings window (4 pages), toast cards, dev mock, tests
- [x] Icon (green shield with bolt)
- [ ] Real alert firing verified on a laptop that is charging past 96% / discharging below 25%
- [x] NSIS installer built (1.47 MB, `ChargeGuard_0.1.0_x64-setup.exe`, built but not installed/run here).
  RAM hidden in tray, release exe: 1.9 MB private working set, 1 process (no WebView2 while idle)
- [ ] Code signing (see `docs/RELEASE.md`)

## Commands
- dev: `npm run tauri dev` (UI only, no Rust: `npm run dev`, open `/?mock=app`, or `/?w=toast&mock=toast`)
- build: `npm run tauri build` or `scripts\build-release.ps1`
- test: `npm test` and, in `src-tauri`, `cargo test` (set `CARGO_PROFILE_DEV_DEBUG=0`)
- type-check: `npx tsc --noEmit`
- release: `scripts\release.ps1 -Version x.y.z -Title "..." -NotesFile notes.md`
- memory: `scripts\measure-memory.ps1`
