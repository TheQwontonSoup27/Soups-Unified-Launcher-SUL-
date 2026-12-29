# Starts SUL on GitHub's Windows machine with a made-up Steam (tools/made-up-steam.mjs) and looks into its window
# (look-at-window.mjs): do the games, hours and pictures arrive, how long does an answer take, and what does it look like?
# For GitHub's machine only, which has no Steam and is thrown away afterwards: it writes the value by which SUL finds Steam, and the
# setting that opens the page engine's debugging port. On a computer with a Steam of its own it stops before it changes anything.
param([Parameter(Mandatory)][string]$Exe)
$ErrorActionPreference = 'Stop'

$valve = 'HKCU:\Software\Valve\Steam'
if (-not $env:GITHUB_ACTIONS -or (Test-Path $valve)) { throw "this check is for GitHub's machine only, and never for one with a real Steam" }

$root = Join-Path ([System.IO.Path]::GetTempPath()) "sul-look-$PID"
node tools/made-up-steam.mjs $root 300
if ($LASTEXITCODE -ne 0) { throw 'the made-up Steam could not be written' }
New-Item -Path $valve -Force | Out-Null
Set-ItemProperty -Path $valve -Name SteamPath -Value (Join-Path $root 'Steam')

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
}
finally {
    $app.Refresh()
    if (-not $app.HasExited) { $null = $app.CloseMainWindow(); if (-not $app.WaitForExit(15000)) { $app.Kill() } }
    Get-Content (Join-Path $root 'out.txt'), (Join-Path $root 'err.txt') -ErrorAction SilentlyContinue | Select-Object -Last 10
    Remove-Item -Path $valve -Recurse
    Remove-ItemProperty -Path $engine -Name (Split-Path $Exe -Leaf)
}
exit $looked
