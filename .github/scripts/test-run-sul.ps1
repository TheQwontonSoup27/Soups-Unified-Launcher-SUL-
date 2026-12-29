# Tests tools/run-sul.ps1 in a second. Nothing is built or opened: stand-ins answer for npm, cargo, the list of open programs and
# the start of SUL. Run it in Windows PowerShell 5.1, the one the owner's PC has:
#     powershell -ExecutionPolicy Bypass -File .\.github\scripts\test-run-sul.ps1
$ErrorActionPreference = 'Stop'
$runSul = Join-Path $PSScriptRoot '..\..\tools\run-sul.ps1'
$elsewhere = Join-Path ([System.IO.Path]::GetTempPath()) "sul-run-test-$PID"   # where the pretend Rust builds
$pc = @{ SulIsOpen = $false; Builds = 0; Opened = $null }   # the pretend PC; one table, because the stand-ins run inside the script

function npm { $global:LASTEXITCODE = 0 }
function cargo {
    $global:LASTEXITCODE = 0
    if ($args[0] -eq 'metadata') { return @{ target_directory = $elsewhere } | ConvertTo-Json }
    $pc.Builds++
    $null = New-Item -ItemType File -Force -Path (Join-Path $elsewhere 'try\sul-tauri.exe')
}
function Start-Process($FilePath) { $pc.Opened = $FilePath }
function Get-Process($Name, $Id, $ErrorAction) {
    if ($Id) { return Microsoft.PowerShell.Management\Get-Process -Id $Id }
    if ($pc.SulIsOpen -and $Name -eq 'sul-tauri') { [pscustomobject]@{ Name = $Name } }
}

# Runs the script once and reports what it did.
function Invoke-RunSul([bool]$SulIsOpen, [hashtable]$Options = @{}) {
    $pc.SulIsOpen = $SulIsOpen; $pc.Builds = 0; $pc.Opened = $null
    $global:LASTEXITCODE = 0
    Push-Location
    try { $said = & $runSul @Options *>&1 | Out-String } catch { $said = "it broke off: $_"; $global:LASTEXITCODE = 1 }
    finally {
        Pop-Location
        if (Test-Path $elsewhere) { Remove-Item $elsewhere -Recurse }
    }
    [pscustomobject]@{ Code = $LASTEXITCODE; Said = $said.Trim(); Builds = $pc.Builds; Opened = $pc.Opened }
}
$failures = @()
function Confirm-That([bool]$Holds, [string]$What, $Run) {
    if ($Holds) { Write-Host "ok      $What"; return }
    $script:failures += $What
    Write-Host "::error::run-sul.ps1: $What%0AIt ended with $($Run.Code), built $($Run.Builds) time(s), opened '$($Run.Opened)' and said:%0A$($Run.Said -replace "\r?\n", '%0A')"
}

$run = Invoke-RunSul -SulIsOpen $false
Confirm-That ($run.Code -eq 0 -and $run.Opened -eq (Join-Path $elsewhere 'try\sul-tauri.exe')) 'it opens SUL from the folder Rust really builds in' $run

$run = Invoke-RunSul -SulIsOpen $false -Options @{ NoStart = $true }
Confirm-That ($run.Code -eq 0 -and $run.Builds -eq 1 -and -not $run.Opened) 'with -NoStart it builds and opens nothing' $run

$run = Invoke-RunSul -SulIsOpen $true
Confirm-That ($run.Code -eq 1 -and $run.Said -match 'SUL is open' -and $run.Builds -eq 0) 'while SUL is open it says so before building anything' $run

# The 0 has to be said: the last run above ends with 1 on purpose, and GitHub would take that as the result of this test.
if ($failures) { exit 1 } else { exit 0 }
