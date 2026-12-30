# Starts SUL on GitHub's Windows machine with a made-up Steam (tools/made-up-steam.mjs) and looks into its window
# (look-at-window.mjs): do the games, hours and pictures arrive, does SUL say why a game crashed, how long does an answer take, and
# what does it look like?
# For GitHub's machine only, which has no Steam and is thrown away afterwards: it writes the value by which SUL finds Steam, and the
# setting that opens the page engine's debugging port, and one of the made-up games crashes for real, which Windows writes down. On a
# computer with a Steam of its own it stops before it changes anything.
param([Parameter(Mandatory)][string]$Exe)
$ErrorActionPreference = 'Stop'

$valve = 'HKCU:\Software\Valve\Steam'
if (-not $env:GITHUB_ACTIONS -or (Test-Path $valve)) { throw "this check is for GitHub's machine only, and never for one with a real Steam" }

$root = Join-Path $env:RUNNER_TEMP "sul-look-$PID"
node tools/made-up-steam.mjs $root 300
if ($LASTEXITCODE -ne 0) { throw 'the made-up Steam could not be written' }
New-Item -Path $valve -Force | Out-Null
Set-ItemProperty -Path $valve -Name SteamPath -Value (Join-Path $root 'Steam')

# This game writes to a place in the memory that is not its own. It is started as games are: by its path, and through a folder link that
# somebody left behind when the game moved to another drive.
$game = Join-Path $root 'Steam\steamapps\common\Soup Quest'
$null = New-Item -ItemType Directory -Path $game -Force
$null = New-Item -ItemType Junction -Path (Join-Path $root 'link') -Target $game
Set-Content -Path (Join-Path $root 'crash.rs') -Value 'fn main() { unsafe { (std::hint::black_box(8_usize) as *mut u8).write_volatile(1) } }'
rustc -O -o (Join-Path $game 'SoupQuest.exe') (Join-Path $root 'crash.rs')
if ($LASTEXITCODE -ne 0) { throw 'the game that crashes could not be built' }
$began = Get-Date
foreach ($folder in $game, (Join-Path $root 'link')) {
    $crash = Start-Process -FilePath (Join-Path $folder 'SoupQuest.exe') -PassThru -WindowStyle Hidden
    $null = $crash.Handle
    if (-not $crash.WaitForExit(30000)) { $crash.Kill(); Write-Host '::warning::the game that crashes did not end by itself' }
    Write-Host ('{0}\SoupQuest.exe ended with 0x{1:x8}' -f $folder, $crash.ExitCode)
}
# Windows writes them down only some time after the end.
foreach ($second in 1..30) {
    $notes = @(Get-WinEvent -FilterHashtable @{ LogName = 'Application'; Id = 1000; StartTime = $began } -ErrorAction SilentlyContinue)
    if ($notes.Count -ge 2) { break }
    Start-Sleep -Seconds 1
}
Write-Host "Windows wrote $($notes.Count) notes about it:"
$notes | ForEach-Object { Write-Host $_.ToXml() }

$env:SUL_APP_ROOT = $root
# Programs run as administrator on this machine. For those the page engine does not listen to WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS
# since its version 150, only to this setting for the whole machine.
$engine = 'HKLM:\Software\Policies\Microsoft\Edge\WebView2\AdditionalBrowserArguments'
if (-not (Test-Path $engine)) { New-Item -Path $engine -Force | Out-Null }
Set-ItemProperty -Path $engine -Name (Split-Path $Exe -Leaf) -Value '--remote-debugging-port=9222'
$app = Start-Process -FilePath $Exe -PassThru -RedirectStandardOutput (Join-Path $root 'out.txt') -RedirectStandardError (Join-Path $root 'err.txt')
$null = $app.Handle   # keeps the exit code readable after the program ends
try {
    node .github/scripts/look-at-window.mjs 9222
    $looked = $LASTEXITCODE
    $copied = Get-Clipboard -Raw
    Write-Host "The clipboard says: $copied"
    if ($looked -eq 0 -and $copied -notlike 'SoupQuest.exe *faulting module SoupQuest.exe*') { throw '"Copy crash details" copied something else' }
}
finally {
    $app.Refresh()
    if (-not $app.HasExited) { $null = $app.CloseMainWindow(); if (-not $app.WaitForExit(15000)) { $app.Kill() } }
    Get-Content (Join-Path $root 'out.txt'), (Join-Path $root 'err.txt') -ErrorAction SilentlyContinue | Select-Object -Last 10
    Remove-Item -Path $valve -Recurse
    Remove-ItemProperty -Path $engine -Name (Split-Path $Exe -Leaf)
}
exit $looked
