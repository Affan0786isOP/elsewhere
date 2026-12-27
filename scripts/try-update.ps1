<#
.SYNOPSIS
    Sees the release before the latest one update itself to it, as it does on somebody's PC.

.DESCRIPTION
    For GitHub Actions, right after a release: the program of the release before is started, finds the
    new one on GitHub with a token kept as Elsewhere keeps it, brings it, and is it after it closes.
#>
param([Parameter(Mandatory)][string]$To, [string]$Repo = "Affan0786isOP/elsewhere")
$ErrorActionPreference = "Stop"
if (-not $env:CI) { throw "This changes %APPDATA%\Elsewhere: it is for GitHub Actions." }
$before = gh release list --repo $Repo --exclude-drafts --limit 10 --json tagName --jq '.[].tagName' | Where-Object { $_ -ne "v$To" } | Select-Object -First 1
if (-not $before) { "This is the first release: there is none to update from."; exit 0 }
Get-Process elsewhere -ErrorAction SilentlyContinue | Stop-Process -Force
$folder = Join-Path $env:RUNNER_TEMP "update"
New-Item -ItemType Directory -Force $folder, "$env:APPDATA\Elsewhere" | Out-Null
gh release download $before --repo $Repo --pattern elsewhere.exe --dir $folder --clobber
$exe = Join-Path $folder "elsewhere.exe"
"From $before, which is $((Get-Item $exe).VersionInfo.FileVersion)"

Add-Type -AssemblyName System.Security
$text = [System.Text.Encoding]::UTF8
$sealed = [System.Security.Cryptography.ProtectedData]::Protect($text.GetBytes($env:GH_TOKEN), $text.GetBytes("elsewhere-autofill"), "CurrentUser")
[System.IO.File]::WriteAllBytes("$env:APPDATA\Elsewhere\github-token.dat", $sealed)

$app = Start-Process $exe -PassThru
$from = Get-Date
while (-not (Test-Path "$exe.new")) {
    if ($app.HasExited) { throw "It closed before it had the new version" }
    if (((Get-Date) - $from).TotalSeconds -gt 240) { throw "The new version did not come: $((Get-ChildItem $folder).Name -join ', ')" }
    Start-Sleep 2
}
"The new version came after {0:N0} s" -f ((Get-Date) - $from).TotalSeconds
# It is asked whether it starts before it counts as ready.
Start-Sleep 20
$null = $app.CloseMainWindow()
if (-not $app.WaitForExit(30000)) { throw "It did not close" }
$now = (Get-Item $exe).VersionInfo.FileVersion
if ($now -ne $To) { throw "It is still $now, not $To" }
$app = Start-Process $exe -PassThru
Start-Sleep 12
if ($app.HasExited) { throw "The new version does not stay open" }
Stop-Process -Id $app.Id -Force
"$before updated itself to $now"
