# Architecture

ChargeGuard is a tray app. Rust owns everything that matters (battery reading, reminder rules,
settings, windows, tray, sound). React only draws two kinds of window and calls Rust through `invoke`.

```
GetSystemPowerStatus --> battery.rs --> Service (service.rs) --> events --> React
                                          |   ^                    battery:changed
                          Core (reminders.rs) |                    toasts:changed
                          pure rules          |
                          SettingsStore       +-- tray menu, commands, timers
                          windows.rs: place / create / destroy the toast window
```

## Repository layout

| Path | What |
|---|---|
| `src-tauri/src/app.rs` | Names: product, settings file, `--autostart`, tray id |
| `src-tauri/src/error.rs` | `AppError {kind, message}`, serialized to JS as `{kind, message}` |
| `src-tauri/src/native.rs` | Win32 calls: `read_power`, `beep`, `show_without_focus` (stubs off Windows) |
| `src-tauri/src/battery.rs` | `BatteryStatus`, interpreting raw flags, `ChargeEstimator` (minutes to full) |
| `src-tauri/src/settings.rs` | `Settings`, validation, `SettingsStore` (JSON file, atomic write) |
| `src-tauri/src/reminders.rs` | `Core`: the reminder state machine. No I/O, no clocks it cannot be given |
| `src-tauri/src/service.rs` | `Service`: owns `Core`, ticks on the check interval, emits events, tray text, sound, auto-hide timers |
| `src-tauri/src/windows.rs` | Toast window placement (bottom-right of the work area), create/resize/destroy, `show_main` |
| `src-tauri/src/commands.rs` | The `invoke` surface |
| `src-tauri/src/lib.rs` | Tray, plugins, window events, `ExitRequested` prevention |
| `src/lib/api.ts` | Typed wrappers for every command, types, choice lists |
| `src/screens/` | General, Notifications, Startup, About, Toast |
| `src/hooks/` | `useBattery`, `useSettings`, `useToasts`, `useTauriEvent` |
| `src/styles/` | `tokens.css` (single source of colours and sizes), `base.css`, `toast.css` |
| `src/dev/mock.ts` | Browser mock of the Rust side (`?mock=app`, `?w=toast&mock=toast`) |

## Reminder rules (`reminders.rs`)

Per kind (high, low): `KindState` is idle, showing, acknowledged or snoozed-until.

1. Condition: high = AC online and percent >= threshold; low = on battery and percent <= threshold.
2. Condition becomes true while idle: show a card (once).
3. Got it / X: acknowledged. Nothing more until the condition ends.
4. Snooze n: quiet until now + n minutes, then show again if the condition still holds.
5. Condition ends: back to idle, remove a showing card. A 2% margin (`MARGIN`) stops flicker around the threshold.
6. Pause: clear everything. Settings change: reset state and remove real alert cards.

`Core` takes readings and returns what changed, so every rule is a plain unit test. `Service` is the
only thing that turns those results into windows, tray text and sound.

## Windows

- `main`: settings, 820x640, frameless. `TitleBar` draws minimize/maximize/close and calls
  `win_*` commands. Created on demand, destroyed on close.
- `toast`: one transparent, always-on-top, skip-taskbar window that holds the whole stack of cards.
  It is created hidden, placed, then shown with `SW_SHOWNOACTIVATE` so it never steals focus
  (a reminder must not eat what you are typing). It is resized as cards come and go and destroyed
  when the last card goes.
- Card sizes exist twice, in `windows.rs` (Rust, to size the window) and in `tokens.css`
  (`--toast-*`, to lay out the cards). A Rust test reads the stylesheet and fails if they differ.
- No window at startup. `--autostart` also creates none. Closing windows never exits (the
  `ExitRequested` event is prevented); tray "Exit" quits.

## Security model

- No network. CSP: `connect-src ipc: http://ipc.localhost`, asserted in a Rust test.
- The webview has no filesystem or shell access; capabilities are limited to core window drag
  and autostart.
- The only file written is `settings.json` (no secrets in it).

## Data and errors

- `settings.json` is camelCase, `#[serde(default)]` so older files keep working, validated on load
  and on save. Invalid values on load are repaired field by field; unreadable JSON is moved to
  `settings.json.bad` and defaults are used. Writes go to a temp file and are renamed.
- Errors reach React as `{kind, message}` where `kind` is `invalid`, `io` or `not_found`. The UI
  shows `message` verbatim (`describeError`) and keeps the old value.

## Tests

- `cargo test` (62): rules, estimator, settings, window geometry vs CSS, CSP, window flags.
- `npm test` (vitest): settings pages, toast cards, formatting, token contrast. Tauri calls are
  mocked with `mockInvoke` in `src/test/tauri.ts`.
- Not testable here: real Win32 power status, tray menu clicks, window focus behaviour. Check
  those by hand on a laptop (plug in past the high level, unplug below the low level).

## Known limits

- Desktops and VMs report no battery: the status bar says so and no reminder fires.
- When Windows cannot tell the level (flag 255) the status bar says "Battery level unknown" and no level-based reminder can fire.
- Time estimates need a minute of charging data, so "Time to 100%" is absent right after plugging in.
- The tray menu has text only (no icons); the "..." menu on cards from the mockup is not built.
