<#
.SYNOPSIS
  Cut a release: bump the version, test, build, commit, tag, push and publish on GitHub.

.DESCRIPTION
  Steps, in order (any failure stops the script before anything is pushed):
    1. checks: on `main`, no uncommitted changes to tracked files, tag not used yet,
       `gh` signed in, release notes file present
    2. bumps the version in package.json, src-tauri/Cargo.toml, src-tauri/tauri.conf.json
    3. scripts/build-release.ps1 (tests + installers; also updates Cargo.lock)
    4. commits "Release <version>: <title>" and creates the annotated tag v<version>
    5. pushes `main` and the tag, then `gh release create` with the setup exe and the MSI

  Commit your feature work first. This script only commits the version bump.

.PARAMETER Version
  New version, x.y.z. Must be higher than the current one.

.PARAMETER Title
  Short phrase for the commit subject and release name suffix, e.g. "Printer queue view".

.PARAMETER NotesFile
  Markdown/text file with the "New since the last release" bullet list (one `- ` line per change).

.PARAMETER SkipTests
  Skip vitest and cargo test (the build still runs).

.PARAMETER Trailer
  Optional extra line at the end of the commit message (e.g. a Co-Authored-By line).

.PARAMETER Draft
  Create the GitHub release as a draft instead of publishing it.

.EXAMPLE
  powershell -ExecutionPolicy Bypass -File scripts\release.ps1 -Version 0.2.0 -Title "Printer queue view" -NotesFile notes.md
#>
[CmdletBinding()]
param(
  [Parameter(Mandatory)][ValidatePattern('^\d+\.\d+\.\d+$')][string]$Version,
  [Parameter(Mandatory)][string]$Title,
  [Parameter(Mandatory)][string]$NotesFile,
  [switch]$SkipTests,
  [string]$Trailer,
  [switch]$Draft
)

$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest
$root = (Resolve-Path (Join-Path $PSScriptRoot '..')).Path
Set-Location $root

$product = (Get-Content (Join-Path $root 'src-tauri\tauri.conf.json') -Raw | ConvertFrom-Json).productName

function Step([string]$m) { Write-Host "`n==> $m" -ForegroundColor Cyan }

function Invoke-Native([string]$exe, [string[]]$arguments) {
  & $exe @arguments | Out-Host
  if ($LASTEXITCODE -ne 0) { throw "'$exe $($arguments -join ' ')' failed with exit code $LASTEXITCODE" }
}

function Get-NativeOutput([string]$exe, [string[]]$arguments) {
  $out = & $exe @arguments
  if ($LASTEXITCODE -ne 0) { throw "'$exe $($arguments -join ' ')' failed with exit code $LASTEXITCODE" }
  return ($out -join "`n").Trim()
}

# Replace only the first match, keep the file's encoding (UTF-8 without BOM) and line endings.
function Set-FirstMatch([string]$path, [string]$pattern, [string]$replacement) {
  $text = [IO.File]::ReadAllText($path)
  $re = [regex]::new($pattern, [Text.RegularExpressions.RegexOptions]::Multiline)
  if (-not $re.IsMatch($text)) { throw "No version line found in $path" }
  [IO.File]::WriteAllText($path, $re.Replace($text, $replacement, 1), [Text.UTF8Encoding]::new($false))
}

# ---- 1. checks ----------------------------------------------------------------------------
Step 'Checks'
$tag = "v$Version"
$current = (Get-Content 'package.json' -Raw | ConvertFrom-Json).version
if ([version]$Version -le [version]$current) { throw "Version $Version is not higher than the current $current." }

$branch = Get-NativeOutput 'git' @('rev-parse', '--abbrev-ref', 'HEAD')
if ($branch -ne 'main') { throw "Release from 'main' (you are on '$branch')." }

$dirty = Get-NativeOutput 'git' @('status', '--porcelain', '--untracked-files=no')
if ($dirty) { throw "Uncommitted changes to tracked files. Commit or stash them first:`n$dirty" }

if (Get-NativeOutput 'git' @('tag', '-l', $tag)) { throw "Tag $tag already exists." }
if (Get-NativeOutput 'git' @('ls-remote', '--tags', 'origin', $tag)) { throw "Tag $tag already exists on origin." }

cmd /c "gh auth status >nul 2>&1"
if ($LASTEXITCODE -ne 0) { throw "GitHub CLI is not signed in. Run: gh auth login" }

if (-not (Test-Path $NotesFile)) { throw "Notes file not found: $NotesFile" }
$notes = (Get-Content $NotesFile -Raw).Trim()
if (-not $notes) { throw "Notes file is empty: $NotesFile" }

$previous = (cmd /c "git describe --tags --abbrev=0 2>nul")
if ($LASTEXITCODE -ne 0 -or -not $previous) { $previous = "v$current" }  # first release: no tag yet
Write-Host "Releasing $current -> $Version (previous tag $previous)"

# ---- 2. bump ------------------------------------------------------------------------------
Step "Bump version to $Version"
Set-FirstMatch 'package.json' '(?<=^\s*"version":\s*")[^"]+' $Version
Set-FirstMatch 'src-tauri\tauri.conf.json' '(?<=^\s*"version":\s*")[^"]+' $Version
Set-FirstMatch 'src-tauri\Cargo.toml' '(?<=^version\s*=\s*")[^"]+' $Version

# ---- 3. test + build ----------------------------------------------------------------------
$buildArgs = @('-ExecutionPolicy', 'Bypass', '-File', (Join-Path $PSScriptRoot 'build-release.ps1'))
if ($SkipTests) { $buildArgs += '-SkipTests' }
Invoke-Native 'powershell' $buildArgs

$bundle = Join-Path $root 'src-tauri\target\release\bundle'
$setup = Join-Path $bundle "nsis\${product}_${Version}_x64-setup.exe"
$msi = Join-Path $bundle "msi\${product}_${Version}_x64_en-US.msi"

# ---- 4. commit + tag ----------------------------------------------------------------------
Step 'Commit and tag'
Invoke-Native 'git' @('add', 'package.json', 'src-tauri/Cargo.toml', 'src-tauri/Cargo.lock', 'src-tauri/tauri.conf.json')
$message = "Release ${Version}: $Title"
if ($Trailer) { $message += "`n`n$Trailer" }
Invoke-Native 'git' @('commit', '-m', $message)
Invoke-Native 'git' @('tag', '-a', $tag, '-m', "$product $Version")

# ---- 5. push + GitHub release -------------------------------------------------------------
Step 'Push'
Invoke-Native 'git' @('push', 'origin', 'main')
Invoke-Native 'git' @('push', 'origin', $tag)

Step 'GitHub release'
$body = @"
Windows installers for ${product}: the setup exe (per user, no administrator rights) or the MSI (all users, for IT deployment).

New since ${previous}:
$notes

Notes:
- The installer is not code-signed yet, so Windows SmartScreen shows "Windows protected your PC" on first run: click More info, then Run anyway.
- The MSI installs for all users and asks for administrator rights. The setup exe installs per user and does not.
"@
$bodyFile = Join-Path ([IO.Path]::GetTempPath()) "$($product.ToLower())-release-$Version.md"
[IO.File]::WriteAllText($bodyFile, $body, [Text.UTF8Encoding]::new($false))
$ghArgs = @('release', 'create', $tag, $setup, $msi, '--title', "$product $Version", '--notes-file', $bodyFile)
if ($Draft) { $ghArgs += '--draft' }
try {
  Invoke-Native 'gh' $ghArgs
} catch {
  Write-Warning "The commit and tag are pushed but the GitHub release failed. Retry with:`n  gh $($ghArgs -join ' ')"
  throw
} finally {
  Remove-Item $bodyFile -ErrorAction SilentlyContinue
}

Write-Host "`nReleased $product $Version." -ForegroundColor Green
