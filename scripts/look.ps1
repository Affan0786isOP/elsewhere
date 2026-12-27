# Opens Elsewhere on a clean profile, visits a page and takes pictures of the screen, so that a
# build that does not start or show pages fails here and not on somebody's PC.
param([Parameter(Mandatory)][string]$Program, [string]$Out = "looks")
$ErrorActionPreference = "Stop"
New-Item -ItemType Directory -Force $Out | Out-Null
Add-Type -AssemblyName System.Windows.Forms, System.Drawing
function Save-Screen([string]$Name) {
    $b = [System.Windows.Forms.Screen]::PrimaryScreen.Bounds
    $picture = New-Object System.Drawing.Bitmap $b.Width, $b.Height
    $g = [System.Drawing.Graphics]::FromImage($picture)
    $g.CopyFromScreen($b.Location, [System.Drawing.Point]::Empty, $b.Size)
    $picture.Save((Join-Path (Resolve-Path $Out) "$Name.png"))
}
try { Set-DisplayResolution -Width 1920 -Height 1080 -Force } catch { "The screen stays as it is: $_" }
$exe = (Resolve-Path $Program).Path
$app = Start-Process $exe -PassThru
Start-Sleep 15
Save-Screen "1-first-start"
if ($app.HasExited) { throw "It closed by itself with $($app.ExitCode)" }
Start-Process $exe "https://example.com/"
Start-Sleep 15
Save-Screen "2-page"
$running = @(Get-Process elsewhere -ErrorAction SilentlyContinue)
"Windows: " + (($running | ForEach-Object MainWindowTitle) -join " | ")
"Page engine: " + @(Get-Process msedgewebview2 -ErrorAction SilentlyContinue).Count + " processes"
Get-ChildItem "$env:LOCALAPPDATA\Elsewhere", "$env:APPDATA\Elsewhere" -Recurse -Depth 1 -ErrorAction SilentlyContinue | ForEach-Object FullName
if (-not $running) { throw "It is not running any more" }
if (-not (Get-Process msedgewebview2 -ErrorAction SilentlyContinue)) { throw "No page engine started" }
$running | Stop-Process -Force
