# ChargeGuard

Charge smart. Unplug on time. Stay powered.

A small Windows tray app that reminds you to unplug at a high charge (default 96%) and to plug in
at a low one (default 25%). No account, no login, no network. Settings are saved in a local file.

- Reminder cards appear bottom-right: Got it, Snooze (5/10/15/30 min) and Settings.
- Tray menu: Check Battery Now, Snooze Reminders, Pause Monitoring, Settings, About, Exit.
- Runs in the background with no window open; the settings window and the cards exist only while shown.

Built with Tauri 2, Rust and React. Windows 10/11 only.

## Run

```powershell
npm install
npm run tauri dev
```

## Test and build

```powershell
npm test                       # frontend (vitest)
cd src-tauri; cargo test       # Rust
powershell -ExecutionPolicy Bypass -File scripts\build-release.ps1
```

Design and rules: `docs/ARCHITECTURE.md`. Releases: `docs/RELEASE.md`. Project rules for Claude Code: `CLAUDE.md`.
