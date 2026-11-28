# Building and releasing

## Build the installers

```powershell
npm install
npm run tauri build
```

Output, named after `productName` and `version` in `src-tauri/tauri.conf.json`:

- `src-tauri/target/release/bundle/nsis/<Product>_<version>_x64-setup.exe`: per user, no administrator rights, installs under `%LOCALAPPDATA%`.
- `src-tauri/target/release/bundle/msi/<Product>_<version>_x64_en-US.msi`: all users, asks for administrator rights. For IT deployment.

The MSI needs the WiX toolset, which Tauri downloads on first use. If that download
times out ("timeout: global"), download `wix314-binaries.zip` from
github.com/wixtoolset/wix3 (release wix3141rtm) and unzip it into
`%LOCALAPPDATA%\tauri\WixTools314`, then build again.

If WebView2 is missing (rare on Windows 10/11) the installer downloads the bootstrapper.

The first release compile takes several minutes. Later builds reuse `src-tauri/target`.

## Release scripts

Both live in `scripts/` and run in Windows PowerShell. They read the product name from
`tauri.conf.json`, so nothing needs editing when you rename the app.

- `scripts\build-release.ps1` runs vitest and cargo test, builds both installers for the version in the repo,
  and prints their size and SHA-256. It touches no git state. `-SkipTests` skips the suites.
- `scripts\release.ps1` does the whole release: checks (on `main`, tracked files committed, tag unused,
  `gh` signed in, notes file present), bumps the version in `package.json`, `src-tauri/Cargo.toml` and
  `src-tauri/tauri.conf.json`, calls the build script, commits `Release <version>: <title>`, tags `v<version>`,
  pushes both, and creates the GitHub release with the setup exe and the MSI attached.
  Commit your feature work first; the script commits only the version bump.

```powershell
# notes.md: one "- " line per change since the last release
powershell -ExecutionPolicy Bypass -File scripts\release.ps1 -Version 0.2.0 -Title "Printer queue view" -NotesFile notes.md
```

Add `-Draft` to create the GitHub release as a draft first. If the push worked but `gh release create`
failed, the script prints the exact command to retry. The first release works without an earlier tag. It needs a
GitHub remote first (`gh repo create`, then `git push -u origin main`).

## Start with Windows

The Startup page has a "Start with Windows" switch (off by default). It writes a per-user `Run` registry
entry that launches the exe with `--autostart`. With that flag the main window stays hidden and the
app sits in the tray, where battery monitoring keeps running. A normal launch
opens the main window.

## Code signing

The installer is **not signed** until you do this, so Windows SmartScreen shows "Windows protected
your PC" on first run (More info, then Run anyway). To sign:

1. Get a code-signing certificate (an OV/EV certificate from a CA, or a cloud signing service such as
   Azure Trusted Signing).
2. Install it in the Windows certificate store of the build machine and note its SHA-1 thumbprint.
3. Add to `src-tauri/tauri.conf.json` under `bundle.windows`:

   ```json
   "certificateThumbprint": "<thumbprint>",
   "digestAlgorithm": "sha256",
   "timestampUrl": "http://timestamp.digicert.com"
   ```

   or use `signCommand` for a cloud signer. Never commit private keys, `.pfx` files or passwords;
   a thumbprint is not a secret.
4. Rebuild, then check: `Get-AuthenticodeSignature <installer>.exe` shows `Valid`.

## Memory check

A Tauri app's memory is the Rust process plus the WebView2 processes it spawns. Measure them
together with the main window closed (hidden in the tray):

```powershell
powershell -ExecutionPolicy Bypass -File scripts\measure-memory.ps1 -Seconds 60
```

It starts the release exe with `--autostart`, waits, and prints the **private working set** (what
Task Manager's Details tab shows as "Memory"). ChargeGuard keeps this low because the `main`
window is created on demand and destroyed on close, and the `toast` window is destroyed when empty
(`windows.rs`). Record the number in `CLAUDE.md` after each change to the window model.
