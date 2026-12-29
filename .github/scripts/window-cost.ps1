# What does SUL's window cost while a game runs, and how much comes back when the window is closed and SUL itself stays?
# Runs the example `window_cost` (src-tauri/examples), which opens SUL's real pages, lists no games and changes no settings. After
# each of its steps this says how much memory, processor time and graphics memory SUL and its page engine use. About 90 seconds.
# Works on GitHub's Windows machine and on an ordinary PC. It only measures: it fails when a step never comes, not on a number.
param([Parameter(Mandatory)][string]$Exe)
$ErrorActionPreference = 'Stop'

$said = Join-Path ([System.IO.Path]::GetTempPath()) "sul-window-cost-$PID.txt"
$app = Start-Process -FilePath $Exe -PassThru -RedirectStandardOutput $said -RedirectStandardError "$said.err"
$null = $app.Handle   # keeps the exit code readable after the program ends

# SUL's own process and everything it started: the page engine runs as several.
function Get-Tree {
    $all = Get-CimInstance Win32_Process -Property ProcessId, ParentProcessId
    $tree = @($app.Id)
    do {
        $more = @($all | Where-Object { $_.ParentProcessId -in $tree -and $_.ProcessId -notin $tree } | ForEach-Object { $_.ProcessId })
        $tree += $more
    } while ($more.Count -gt 0)
    $tree
}

# Graphics memory these programs hold. A machine without a graphics card has no such counter. `Local Usage` and not the better
# known `Dedicated Usage`: that one counts a window's picture again for every program that shows it.
function Get-GraphicsMemory([int[]]$Tree) {
    try {
        $samples = (Get-Counter '\GPU Process Memory(*)\Local Usage' -ErrorAction Stop).CounterSamples
        $sum = 0
        foreach ($s in $samples) { if ($s.InstanceName -match '^pid_(\d+)_' -and [int]$Matches[1] -in $Tree) { $sum += $s.CookedValue } }
        '{0:N0} MB' -f ($sum / 1MB)
    } catch { 'not measured' }
}

function Measure-Step {
    $tree = Get-Tree
    $before = @{}
    foreach ($p in Get-Process -Id $tree -ErrorAction SilentlyContinue) { $before[$p.Id] = $p.CPU }
    $clock = [System.Diagnostics.Stopwatch]::StartNew()
    Start-Sleep -Seconds 4
    $held = 0; $own = 0; $busy = 0; $count = 0
    foreach ($p in Get-Process -Id $tree -ErrorAction SilentlyContinue) {
        $held += $p.WorkingSet64; $own += $p.PrivateMemorySize64; $busy += $p.CPU - $before[$p.Id]; $count++
    }
    'memory held / own {0:N0} / {1:N0} MB in {2} processes, one processor core busy {3:N1}% of the time, graphics memory {4}' -f `
        ($held / 1MB), ($own / 1MB), $count, (100 * $busy / $clock.Elapsed.TotalSeconds), (Get-GraphicsMemory $tree)
}

$report = @()
$seen = 0
$limit = (Get-Date).AddSeconds(240)
while ((Get-Date) -lt $limit) {
    $lines = @(Get-Content $said -ErrorAction SilentlyContinue | Where-Object { $_ -like 'step *' })
    while ($seen -lt $lines.Count) {
        $line = $lines[$seen]; $seen++
        if ($line -match '^step (open|resting|asleep|awake) ') {
            Start-Sleep -Seconds 5   # settled
            $line = "$line`: $(Measure-Step)"
        }
        Write-Host $line
        $report += $line
    }
    if ($app.HasExited -and $seen -eq @(Get-Content $said | Where-Object { $_ -like 'step *' }).Count) { break }
    Start-Sleep -Milliseconds 200
}
if (-not $app.HasExited) { $app.Kill(); $report += 'it had to be stopped' }
$failed = $app.ExitCode -ne 0 -or $report -match 'failed|stopped'
if ($failed) { $report += @(Get-Content "$said.err" -ErrorAction SilentlyContinue | Select-Object -Last 10) }
if ($env:GITHUB_ACTIONS) { Write-Host "::notice title=What the window costs::$($report -join '%0A')" }
if ($failed) { exit 1 }
