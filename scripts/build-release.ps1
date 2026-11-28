<#
.SYNOPSIS
  Test and build the installers for the version currently in the repo.

.DESCRIPTION
  Runs the vitest and cargo test suites (unless -SkipTests), then `npm run tauri build`,
  then checks both installers exist and prints their size and SHA-256.
  Touches no git state. `scripts/release.ps1` calls this; run it alone for a local build.

.EXAMPLE
  powershell -ExecutionPolicy Bypass -File scripts\build-release.ps1
  powershell -ExecutionPolicy Bypass -File scripts\build-release.ps1 -SkipTests
#>
[CmdletBinding()]
param(
  [switch]$SkipTests
)

$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest
$root = (Resolve-Path (Join-Path $PSScriptRoot '..')).Path
Set-Location $root

function Step([string]$m) { Write-Host "`n==> $m" -ForegroundColor Cyan }

# Run a native command, show its output, and stop on a non-zero exit code.
function Invoke-Native([string]$exe, [string[]]$arguments) {
  & $exe @arguments | Out-Host
  if ($LASTEXITCODE -ne 0) { throw "'$exe $($arguments -join ' ')' failed with exit code $LASTEXITCODE" }
}

$product = (Get-Content (Join-Path $root 'src-tauri\tauri.conf.json') -Raw | ConvertFrom-Json).productName
$version = (Get-Content (Join-Path $root 'package.json') -Raw | ConvertFrom-Json).version
Write-Host "$product $version"

if (-not $SkipTests) {
  Step 'npm test (vitest)'
  Invoke-Native 'npm' @('test')

  Step 'cargo test'
  Push-Location (Join-Path $root 'src-tauri')
  try {
    # No debug symbols for test builds: much smaller target folder, same results.
    $env:CARGO_PROFILE_DEV_DEBUG = '0'
    Invoke-Native 'cargo' @('test')
  } finally {
    Remove-Item Env:\CARGO_PROFILE_DEV_DEBUG -ErrorAction SilentlyContinue
    Pop-Location
  }
}

Step 'npm run tauri build'
Invoke-Native 'npm' @('run', 'tauri', 'build')

Step 'Installers'
$bundle = Join-Path $root 'src-tauri\target\release\bundle'
$installers = @(
  (Join-Path $bundle "nsis\${product}_${version}_x64-setup.exe"),
  (Join-Path $bundle "msi\${product}_${version}_x64_en-US.msi")
)
foreach ($f in $installers) {
  if (-not (Test-Path $f)) { throw "Expected installer not found: $f" }
  $item = Get-Item $f
  $hash = (Get-FileHash $f -Algorithm SHA256).Hash.ToLower()
  '{0}  {1:N1} MB  sha256 {2}' -f $item.Name, ($item.Length / 1MB), $hash | Write-Host
}
Write-Host "`nBuilt $product $version." -ForegroundColor Green
