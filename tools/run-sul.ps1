# Builds SUL from this folder and opens it. For the owner's PC (Windows PowerShell 5.1 or newer):
#
#     powershell -ExecutionPolicy Bypass -File .\tools\run-sul.ps1
#
# The first build takes several minutes; later ones are much shorter. It builds at low priority, so the PC stays usable.
# It installs no programs. It writes only in this folder and in the folders where npm and Rust keep their downloads and builds. SUL
# itself keeps its settings in your AppData folder.
#
# -NoStart       build only, do not open SUL
# -BuildProfile  "try" (default: quick to build, runs at close to full speed), "dev" (slowest to run) or "release"
param(
    [string]$BuildProfile = 'try',
    [switch]$NoStart
)
$ErrorActionPreference = 'Stop'
Set-Location (Join-Path $PSScriptRoot '..')

function Stop-With([string]$Message) {
    Write-Host ''
    Write-Host "STOPPED: $Message" -ForegroundColor Red
    exit 1
}
function Step([string]$Name, [scriptblock]$Work) {
    Write-Host ''
    Write-Host "== $Name" -ForegroundColor Cyan
    & $Work
    if ($LASTEXITCODE -ne 0) { Stop-With "$Name failed. The lines above say why." }
}

if (-not (Get-Command cargo -ErrorAction SilentlyContinue)) { Stop-With 'Rust is not installed. See step 1 in docs\SETUP-WINDOWS.md.' }
if (-not (Get-Command npm -ErrorAction SilentlyContinue)) { Stop-With 'Node.js is not installed. See step 3 in docs\SETUP-WINDOWS.md.' }
# Windows cannot replace a program that is open, and a second SUL would only bring the window of the first one forward.
if (Get-Process -Name sul-tauri -ErrorAction SilentlyContinue) { Stop-With 'SUL is open. Close its window, then run this again.' }

# Programs started from here inherit "below normal", so a game or browser goes first.
$me = Get-Process -Id $PID
$before = $me.PriorityClass
$me.PriorityClass = 'BelowNormal'
try {
    if (-not (Test-Path 'node_modules')) { Step 'Getting the interface packages (first time only)' { npm ci } }
    Step 'Building the interface' { npm run ui:build }
    # `custom-protocol` makes SUL show the pages that are built into it. Without it, it looks for a developer server.
    Step 'Building SUL' { cargo build -p sul-tauri --locked --profile $BuildProfile --features tauri/custom-protocol }
}
finally {
    $me.PriorityClass = $before
}

$folder = if ($BuildProfile -eq 'dev') { 'debug' } else { $BuildProfile }
# Rust can be told to build somewhere else (CARGO_TARGET_DIR, or its own settings), so ask it where instead of assuming.
$target = (cargo metadata --quiet --format-version 1 --no-deps --locked | ConvertFrom-Json).target_directory
$exe = Join-Path $target "$folder\sul-tauri.exe"
if (-not (Test-Path $exe)) { Stop-With "$exe was not built." }
Write-Host ''
Write-Host "Built: $exe" -ForegroundColor Green
if (-not $NoStart) {
    Start-Process -FilePath $exe
    Write-Host 'SUL is opening.'
}
