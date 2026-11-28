# Starts the release build hidden in the tray (--autostart) and reports memory.
# Usage: powershell -File scripts/measure-memory.ps1 [-Seconds 60] [-Exe path]
param(
  [int]$Seconds = 45,
  [string]$Exe
)

# The exe is named after [package] name in src-tauri/Cargo.toml.
$pkg = [regex]::Match((Get-Content "$PSScriptRoot\..\src-tauri\Cargo.toml" -Raw), '(?m)^name\s*=\s*"([^"]+)"').Groups[1].Value
if (-not $Exe) { $Exe = Join-Path $PSScriptRoot "../src-tauri/target/release/$pkg.exe" }

if (-not (Test-Path $Exe)) { throw "Build first: npm run tauri build ($Exe not found)" }

Get-Process $pkg -ErrorAction SilentlyContinue | Stop-Process -Force
$app = Start-Process -FilePath $Exe -ArgumentList "--autostart" -PassThru
Start-Sleep -Seconds $Seconds

# This app plus the WebView2 processes it owns (not other apps' WebView2).
function Get-Tree($rootPid) {
  $all = Get-CimInstance Win32_Process
  $ids = @($rootPid)
  do {
    $kids = $all | Where-Object { $ids -contains $_.ParentProcessId -and $ids -notcontains $_.ProcessId }
    $ids += $kids.ProcessId
  } while ($kids)
  $ids
}

$ids = Get-Tree $app.Id | Sort-Object -Unique
# "Private working set" is what Task Manager's Details tab shows as Memory:
# RAM that only this process holds (shared DLL pages excluded).
$perf = @{}
Get-CimInstance Win32_PerfFormattedData_PerfProc_Process | ForEach-Object { $perf[[int]$_.IDProcess] = $_.WorkingSetPrivate }
$rows = foreach ($id in $ids) {
  $p = Get-Process -Id $id -ErrorAction SilentlyContinue
  if ($p) {
    [pscustomobject]@{
      Name = $p.ProcessName
      Id = $p.Id
      PrivateWS_MB = [math]::Round($perf[[int]$id] / 1MB, 1)
      CommitMB = [math]::Round($p.PrivateMemorySize64 / 1MB, 1)
      WorkingSetMB = [math]::Round($p.WorkingSet64 / 1MB, 1)
    }
  }
}
$rows | Format-Table -AutoSize
"Processes:        {0}" -f ($rows | Measure-Object).Count
"Private working set total: {0} MB  <- compare with the ~120 MB target" -f [math]::Round(($rows | Measure-Object PrivateWS_MB -Sum).Sum, 1)
"Committed (private bytes) total: {0} MB" -f [math]::Round(($rows | Measure-Object CommitMB -Sum).Sum, 1)
"Working set total:{0} MB (overstates: shared pages counted per process)" -f [math]::Round(($rows | Measure-Object WorkingSetMB -Sum).Sum, 1)

Get-Process $pkg -ErrorAction SilentlyContinue | Stop-Process -Force
