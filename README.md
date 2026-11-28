<p align="center">
  <img src="docs/banner.jpg" alt="ChargeGuard: smart battery reminder for Windows, with high battery, low battery and snooze cards" width="100%">
</p>

# ChargeGuard

**Charge smart. Unplug on time. Stay powered.**

A lightweight Windows tray app that watches your laptop battery and reminds you at the right time to unplug or plug in the charger. No account, no sign-in, no network, no cloud.

[**Download**](https://github.com/gopaltechie/chargeguard/releases/latest) | [Website](https://gopaltechie.github.io/chargeguard/) | Windows 10 and 11, 64-bit

## Features

- **High battery alert.** While charging, a card appears at your chosen level (default **96%**): "Unplug your charger to keep your battery healthy."
- **Low battery alert.** On battery, a card appears at your chosen level (default **25%**): "Connect your charger to avoid shutdown."
- **Cards you can act on.** Each alert shows Got it, Snooze and Settings in the bottom-right corner. Cards never take focus, so they don't interrupt what you are typing.
- **Snooze.** Pick 5, 10, 15 or 30 minutes. The reminder comes back only if the condition still holds, and a "Reminder snoozed" card tells you when.
- **Live battery status.** See the level, whether it is charging, the estimated time to 100% or the time left, from the tray or the Settings window.
- **System tray.** Right-click for Check Battery Now, Snooze Reminders, Pause Monitoring, Settings, About and Exit. Double-click the icon to open Settings.
- **Your thresholds.** Set the high and low levels and how often the battery is checked.
- **Runs in the background.** Start with Windows (optional) and ChargeGuard sits quietly in the tray with no window open.
- **Private.** Settings are one small local file. No telemetry, and the app cannot make network requests.
- **Light.** Built with Rust and Tauri. With no window or card showing there is no browser process at all: about 2 MB of memory.

## How the reminders behave

| Situation | What happens |
|---|---|
| Charging and the level reaches the high threshold | One high battery card appears and stays until you act on it |
| On battery and the level falls to the low threshold | One low battery card appears and stays until you act on it |
| You press **Got it** (or the X) | No more reminders until the condition ends, for example you unplug |
| You press **Snooze** | Quiet for the chosen time, then the card returns if the condition still holds |
| The condition ends (you unplug, or plug in) | The state resets and a showing card disappears. A 2% margin prevents flicker at the threshold |
| **Pause Monitoring** in the tray | Alerts are cleared and nothing fires until you resume |
| You change a setting | Reminder state is reset so the new levels apply right away |

## Settings

| Setting | Default | Choices |
|---|---|---|
| High battery reminder | 96%, on | 60% to 100% |
| Low battery reminder | 25%, on | 5% to 50%, always below the high level |
| Snooze duration | 10 minutes | 5, 10, 15 or 30 minutes |
| Check interval | 30 seconds | 10 s, 30 s, 1, 2 or 5 minutes |
| Play a sound | on | on or off |
| Show the status card | on | on or off |
| Start with Windows | off | on or off |

Settings are saved in `%APPDATA%\com.chargeguard.desktop\settings.json`. The About page shows the exact path.

## Install

1. Download `ChargeGuard_<version>_x64-setup.exe` from the [latest release](https://github.com/gopaltechie/chargeguard/releases/latest). It installs for your user only and needs no administrator rights. The `.msi` installs for all users, for IT deployment.
2. The installers are not code-signed yet, so Windows SmartScreen shows "Windows protected your PC". Choose **More info**, then **Run anyway**. Each release lists the SHA-256 of its files.
3. Open Settings from the tray icon and pick your levels.

Closing the Settings window keeps ChargeGuard running in the tray. Choose **Exit** in the tray menu to quit.

## Notes

- It needs a battery. On a desktop PC or a virtual machine it shows "No battery found" and no reminders fire.
- The time to full is estimated from how fast the level has risen over the last few minutes, so it appears about a minute after you plug in. The time left on battery comes from Windows.

## Build from source

Needs Node.js, Rust (stable) and the Tauri 2 prerequisites for Windows (WebView2 and the MSVC build tools).

```powershell
npm install
npm run tauri dev
```

```powershell
npm test                       # frontend (vitest)
cd src-tauri; cargo test       # Rust
powershell -ExecutionPolicy Bypass -File scripts\build-release.ps1
```

Design and rules: [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md). Releases: [docs/RELEASE.md](docs/RELEASE.md). Project rules for Claude Code: [CLAUDE.md](CLAUDE.md).
