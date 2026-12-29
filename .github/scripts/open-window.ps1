# Starts the built app on GitHub's Windows machine and checks that a person would see SUL:
#   1. a window with SUL's title appears;
#   2. the interface loaded and reached the Rust side (`app_info` writes one line to the log when the page asks for it);
#   3. the window closes when asked, and the program ends without an error.
# It runs in portable mode in a temporary folder, so it reads and writes no one's settings. It scans no games.
param([Parameter(Mandatory)][string]$Exe)
$ErrorActionPreference = 'Stop'

$root = Join-Path ([System.IO.Path]::GetTempPath()) "sul-window-$PID"
New-Item -ItemType Directory -Path $root | Out-Null
New-Item -ItemType File -Path (Join-Path $root 'portable.marker') | Out-Null
$env:SUL_APP_ROOT = $root
$log = Join-Path $root 'out.txt'
$errors = Join-Path $root 'err.txt'
$connected = 'the interface is connected'

$app = Start-Process -FilePath $Exe -PassThru -RedirectStandardOutput $log -RedirectStandardError $errors
$null = $app.Handle   # keeps the exit code readable after the program ends

function Fail([string]$Why) {
    $said = (Get-Content $log, $errors -ErrorAction SilentlyContinue | Select-Object -Last 15) -join '%0A'
    Write-Host "::error::SUL's window check failed: $Why%0ALast lines it wrote:%0A$said"
    if (-not $app.HasExited) { $app.Kill() }
    exit 1
}

$title = ''
$loaded = $false
$limit = (Get-Date).AddSeconds(90)
while ((Get-Date) -lt $limit) {
    Start-Sleep -Milliseconds 500
    $app.Refresh()
    if ($app.HasExited) { Fail "it ended by itself with code $($app.ExitCode)" }
    if ($app.MainWindowHandle -ne 0) { $title = $app.MainWindowTitle }
    $loaded = [bool](Select-String -Path $log -SimpleMatch $connected -Quiet -ErrorAction SilentlyContinue)
    if ($title -and $loaded) { break }
}
if (-not $title) { Fail 'no window appeared in 90 seconds' }
if ($title -ne 'Soups Unified Launcher') { Fail "the window is called '$title'" }
if (-not $loaded) { Fail 'the window opened, but the interface never reached the Rust side' }

Start-Sleep -Seconds 3   # past the opening picture
$app.Refresh()
if ($app.HasExited) { Fail "it ended by itself after opening, with code $($app.ExitCode)" }
if (-not $app.Responding) { Fail 'the window is not responding' }

if (-not $app.CloseMainWindow()) { Fail 'the window did not take the request to close' }
if (-not $app.WaitForExit(30000)) { Fail 'it was still running 30 seconds after it was asked to close' }
if ($app.ExitCode -ne 0) { Fail "it closed with code $($app.ExitCode)" }
Write-Host "::notice::SUL opened its window, the interface loaded, and it closed cleanly."
