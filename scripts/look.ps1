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
function Assert-Open([string]$When) {
    if ($app.HasExited) { throw ("It closed $When with 0x{0:X8}" -f $app.ExitCode) }
    $engine = @(Get-Process msedgewebview2 -ErrorAction SilentlyContinue).Count
    "${When}: $((Get-Process -Id $app.Id).MainWindowTitle) ($engine engine processes)"
    if (-not $engine) { throw "No page engine is running $When" }
}
Start-Process $exe "https://example.com/"
Start-Sleep 20
Save-Screen "2-page"
Assert-Open "after a page"
Stop-Process -Id $app.Id -Force
Start-Sleep 3
# Again as somebody who has been through the welcome.
$kept = Get-ChildItem "$env:APPDATA\Elsewhere" -Filter sonari.json
$set = Get-Content $kept.FullName -Raw | ConvertFrom-Json -AsHashtable
$set["welcomed"] = $true
$set | ConvertTo-Json -Depth 50 | Set-Content $kept.FullName -Encoding utf8NoBOM
$app = Start-Process $exe -PassThru
Start-Sleep 12
Save-Screen "3-start-page"
Assert-Open "on the start page"
$n = 4
foreach ($page in "https://example.com/", "https://en.wikipedia.org/wiki/Comet", "https://github.com/rust-lang/rust") {
    Start-Process $exe $page
    Start-Sleep 12
    Save-Screen "$n-page"
    Assert-Open "after $page"
    $n++
}
Stop-Process -Id $app.Id -Force
