# Starts the built app on GitHub's Windows machine and checks that a person would see SUL:
#   1. a window with SUL's title appears, and Windows does not leave it out of the picture;
#   2. the interface loaded and reached the Rust side (`app_info` writes one line to the log when the page asks for it);
#   3. opened a second time while minimised, the second SUL ends at once and the first one's window comes back;
#   4. the window closes when asked, and the program ends without an error.
# It also measures, and says in the same notice: when each part of the start was done, and how much memory SUL and its page engine
# hold when open and 15 seconds after being minimised. A measurement never fails the check: the machine is shared and slow.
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

# SUL's own process and everything it started (the page engine runs as several), in MB: held in memory / its own.
function Get-Memory {
    $all = Get-CimInstance Win32_Process -Property ProcessId, ParentProcessId
    $tree = @($app.Id)
    do {
        $more = @($all | Where-Object { $_.ParentProcessId -in $tree -and $_.ProcessId -notin $tree } | ForEach-Object { $_.ProcessId })
        $tree += $more
    } while ($more.Count -gt 0)
    $held = 0; $own = 0
    foreach ($p in Get-Process -Id $tree -ErrorAction SilentlyContinue) { $held += $p.WorkingSet64; $own += $p.PrivateMemorySize64 }
    '{0:N0} / {1:N0} MB in {2} processes' -f ($held / 1MB), ($own / 1MB), $tree.Count
}
# When SUL wrote a line with these words, in seconds after Windows started the program.
function Get-When([string]$Words) {
    $line = Select-String -Path $log -SimpleMatch $Words | Select-Object -First 1
    if ("$line" -notmatch '(\d{4}-\d\d-\d\dT[\d:.]+Z)') { return 'unknown' }
    '{0:N2} s' -f ([DateTimeOffset]::Parse($Matches[1]) - [DateTimeOffset]$app.StartTime).TotalSeconds
}
Add-Type -Namespace Sul -Name Window -MemberDefinition '[DllImport("user32.dll")] public static extern bool ShowWindowAsync(System.IntPtr window, int how); [DllImport("user32.dll")] public static extern bool IsIconic(System.IntPtr window); [DllImport("user32.dll")] public static extern System.IntPtr GetForegroundWindow(); [DllImport("dwmapi.dll")] public static extern int DwmGetWindowAttribute(System.IntPtr window, int what, out int value, int size);'

$title = ''
$loaded = $false
$limit = (Get-Date).AddSeconds(90)
while ((Get-Date) -lt $limit) {
    Start-Sleep -Milliseconds 100
    $app.Refresh()
    if ($app.HasExited) { Fail "it ended by itself with code $($app.ExitCode)" }
    if ($app.MainWindowHandle -ne 0) { $title = $app.MainWindowTitle }
    $loaded = [bool](Select-String -Path $log -SimpleMatch $connected -Quiet -ErrorAction SilentlyContinue)
    if ($title -and $loaded) { break }
}
if (-not $title) { Fail 'no window appeared in 90 seconds' }
if ($title -ne 'Soups Unified Launcher') { Fail "the window is called '$title'" }
if (-not $loaded) { Fail 'the window opened, but the interface never reached the Rust side' }

$start = "SUL's own code ran after $(Get-When 'SUL starts'), the window existed after $(Get-When 'the window exists'), the library was open after $(Get-When 'the library is open'), the interface was connected after $(Get-When $connected)"

Start-Sleep -Seconds 10   # past the opening picture, and settled
$app.Refresh()
if ($app.HasExited) { Fail "it ended by itself after opening, with code $($app.ExitCode)" }
if (-not $app.Responding) { Fail 'the window is not responding' }

$open = Get-Memory
$window = $app.MainWindowHandle
$leftOut = 0
$null = [Sul.Window]::DwmGetWindowAttribute($window, 14, [ref]$leftOut, 4)   # DWMWA_CLOAKED
if ($leftOut) { Fail "the window is there, but nobody can see it (cloaked: $leftOut)" }
$front = if ([Sul.Window]::GetForegroundWindow() -eq $window) { 'has the keyboard' } else { 'does not have the keyboard' }
$null = [Sul.Window]::ShowWindowAsync($window, 6)   # minimise
Start-Sleep -Seconds 15
$small = Get-Memory
if (-not [Sul.Window]::IsIconic($window)) { Fail 'the window did not become small when asked' }

# A person who forgot that SUL is open starts it again.
$again = Start-Process -FilePath $Exe -PassThru -RedirectStandardOutput (Join-Path $root 'again.txt') -RedirectStandardError (Join-Path $root 'again-err.txt')
$null = $again.Handle
if (-not $again.WaitForExit(20000)) { $again.Kill(); Fail 'a second SUL kept running beside the first one' }
if ($again.ExitCode -ne 0) { Fail "the second SUL ended with code $($again.ExitCode)" }
Start-Sleep -Seconds 3
if ([Sul.Window]::IsIconic($window)) { Fail 'opening SUL again did not bring its window back' }
$app.Refresh()
if ($app.HasExited) { Fail "it ended by itself after being minimised, with code $($app.ExitCode)" }
if (-not $app.Responding) { Fail 'the window is not responding after being minimised and restored' }

if (-not $app.CloseMainWindow()) { Fail 'the window did not take the request to close' }
if (-not $app.WaitForExit(30000)) { Fail 'it was still running 30 seconds after it was asked to close' }
if ($app.ExitCode -ne 0) { Fail "it closed with code $($app.ExitCode)" }
Write-Host "::notice::SUL opened its window, the interface loaded, and it closed cleanly. Opened a second time, it showed the same window. After its start it $front. The start: $start. Memory held / own: open $open; minimised $small."
