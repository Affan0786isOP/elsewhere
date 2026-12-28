<#
.SYNOPSIS
    Clicks through what only a person can: saves and fills a password, adds an extension from the
    Chrome Web Store, opens the settings, starts again. Look at the pictures in `looks`.

.DESCRIPTION
    For GitHub Actions (run the Elsewhere workflow by hand). It clicks at fixed places of a 1024 x 768
    screen, so a changed layout needs its numbers changed here.
#>
param($Program)
$ErrorActionPreference = "Stop"
if (-not $env:CI) { throw "This changes %APPDATA%\Elsewhere: it is for GitHub Actions." }
$out = New-Item -ItemType Directory -Force looks
Add-Type -AssemblyName System.Windows.Forms, System.Drawing
Add-Type @"
using System; using System.Runtime.InteropServices;
public static class M {
  [DllImport("user32.dll")] public static extern bool SetProcessDPIAware();
  [DllImport("user32.dll")] public static extern bool SetCursorPos(int x,int y);
  [DllImport("user32.dll")] public static extern void mouse_event(uint f,int x,int y,uint d,UIntPtr e);
}
"@
$null = [M]::SetProcessDPIAware()
$n = 0
function Shot($Name) {
    $script:n++
    $b = [System.Windows.Forms.Screen]::PrimaryScreen.Bounds
    $p = New-Object System.Drawing.Bitmap $b.Width, $b.Height
    [System.Drawing.Graphics]::FromImage($p).CopyFromScreen($b.Location, [System.Drawing.Point]::Empty, $b.Size)
    $p.Save("$out\try-$('{0:d2}' -f $n)-$Name.png")
}
function Click($x, $y) { $null = [M]::SetCursorPos($x, $y); Start-Sleep -Milliseconds 300; [M]::mouse_event(2,0,0,0,[UIntPtr]::Zero); Start-Sleep -Milliseconds 80; [M]::mouse_event(4,0,0,0,[UIntPtr]::Zero); Start-Sleep 1 }
function Keys($k) { [System.Windows.Forms.SendKeys]::SendWait($k); Start-Sleep -Milliseconds 700 }
try { Set-DisplayResolution -Width 1024 -Height 768 -Force } catch { "The screen stays as it is: $_" }
Get-CimInstance Win32_OperatingSystem | % Caption
# A site to sign in to
$site = Start-ThreadJob {
    $l = [System.Net.HttpListener]::new(); $l.Prefixes.Add("http://localhost:8123/"); $l.Start()
    while ($true) {
        $c = $l.GetContext()
        $html = if ($c.Request.HttpMethod -eq "POST") { "<title>In</title><h1>Welcome</h1>" } else { "<title>Sign in</title><h1>Sign in</h1><form method=post action=/in><input name=username autocomplete=username autofocus><br><input name=password type=password autocomplete=current-password><br><button>Sign in</button></form><pre id=o></pre><script>setInterval(()=>o.textContent=document.querySelector('[type=password]').value.length+' letters in the password',300)</script>" }
        $b = [Text.Encoding]::UTF8.GetBytes($html); $c.Response.ContentType = "text/html"; $c.Response.OutputStream.Write($b, 0, $b.Length); $c.Response.Close()
    }
}
$app = Start-Process $Program -PassThru; Start-Sleep 12; Stop-Process -Id $app.Id -Force; Start-Sleep 2
$kept = "$env:APPDATA\Elsewhere\sonari.json"
$all = Get-Content $kept -Raw | ConvertFrom-Json -AsHashtable
$all.settings.welcomed = $true; $all.settings.news_told = "99.0.0"; $all.settings.browser_sync = $true
if (-not $all.settings.translate) { $all.settings.translate = @{} }; $all.settings.translate.offered = $true
$all | ConvertTo-Json -Depth 50 | Set-Content $kept -Encoding utf8NoBOM
$app = Start-Process $Program -PassThru; Start-Sleep 10; Shot start
Start-Process $Program "http://localhost:8123/"; Start-Sleep 5
Click 107 173; Keys "someone@example.com"; Click 107 194; Keys "a-Secret-1"; Keys "{ENTER}"; Start-Sleep 3; Shot asked
Keys "{ENTER}"; Start-Sleep 2
"SAY passwords file: $((Get-Item "$env:APPDATA\Elsewhere\sonari-autofill.dat" -EA SilentlyContinue).Length)"
Start-Process $Program "http://localhost:8123/again"; Start-Sleep 4; Click 107 173; Shot offered; Keys "{DOWN}{ENTER}"; Start-Sleep 1; Keys "{ESC}"; Shot filled
Start-Process $Program "https://chromewebstore.google.com/detail/ublock-origin-lite/ddkjiahejlhfcafbddmgiahcphecmpfh"; Start-Sleep 10; Click 842 62; Start-Sleep 12
Click 648 357; Start-Sleep 8; Shot added
Get-ChildItem "$env:APPDATA\Elsewhere\SonariExtensions" -EA SilentlyContinue | % { "SAY extension $($_.Name)" }
Keys "^,"; Start-Sleep 3; Click 119 511; Shot extensions; Click 119 613; Start-Sleep 5; Shot about; Click 119 111; Start-Sleep 1; $null = [M]::SetCursorPos(600, 400); 1..30 | % { [M]::mouse_event(0x800,0,0,[uint32]4294967176,[UIntPtr]::Zero); Start-Sleep -Milliseconds 40 }; Start-Sleep 1; Shot sync
Stop-Process -Id $app.Id -Force; Start-Sleep 3; $app = Start-Process $Program "https://example.com/" -PassThru; Start-Sleep 10; Shot restarted
"open: $(-not $app.HasExited)"
Stop-Process -Id $app.Id -Force
[Environment]::Exit(0)
