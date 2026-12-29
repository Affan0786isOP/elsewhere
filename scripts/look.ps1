<#
.SYNOPSIS
    Opens Elsewhere on a clean profile and tries what matters, with pictures of the screen.

.DESCRIPTION
    For GitHub Actions: it starts the program, visits pages, syncs as the extension of another browser
    would and measures it. A build that does not start or show pages fails here and not on somebody's
    PC. It writes in %APPDATA%\Elsewhere: never run it where Elsewhere is used.
#>
param([Parameter(Mandatory)][string]$Program, [string]$Out = "looks")
$ErrorActionPreference = "Stop"
if (-not $env:CI -and (Test-Path "$env:APPDATA\Elsewhere")) { throw "There is an Elsewhere in use here: this would change its settings." }
New-Item -ItemType Directory -Force $Out | Out-Null
Add-Type -AssemblyName System.Windows.Forms, System.Drawing
function Save-Screen([string]$Name) {
    $b = [System.Windows.Forms.Screen]::PrimaryScreen.Bounds
    $picture = New-Object System.Drawing.Bitmap $b.Width, $b.Height
    $g = [System.Drawing.Graphics]::FromImage($picture)
    $g.CopyFromScreen($b.Location, [System.Drawing.Point]::Empty, $b.Size)
    $picture.Save((Join-Path (Resolve-Path $Out) "$Name.png"))
}
function Assert-Open([string]$When) {
    if ($app.HasExited) { throw ("It closed $When with 0x{0:X8}" -f $app.ExitCode) }
    $engine = @(Get-Process msedgewebview2 -ErrorAction SilentlyContinue).Count
    "${When}: $((Get-Process -Id $app.Id).MainWindowTitle) ($engine engine processes)"
    if (-not $engine) { throw "No page engine is running $When" }
}
# What Elsewhere and its engine use over some seconds, of one processor.
function Measure-Rest([string]$When, [int]$Seconds = 20) {
    $all = { @(Get-Process -Id $app.Id) + @(Get-Process msedgewebview2 -ErrorAction SilentlyContinue) }
    $sum = { param($of) ($of | ForEach-Object { $_.TotalProcessorTime.TotalMilliseconds } | Measure-Object -Sum).Sum }
    $own, $before = (Get-Process -Id $app.Id).TotalProcessorTime.TotalMilliseconds, (& $sum (& $all))
    Start-Sleep $Seconds
    $now = & $all
    $ownNow = (Get-Process -Id $app.Id).TotalProcessorTime.TotalMilliseconds
    "MEASURED ${When}: Elsewhere {0:N1}% of a processor, all with the engine {1:N1}%; memory Elsewhere {2:N0} MB, all {3:N0} MB" -f `
        (($ownNow - $own) / $Seconds / 10), (((& $sum $now) - $before) / $Seconds / 10), `
        ((Get-Process -Id $app.Id).PrivateMemorySize64 / 1MB), (($now | Measure-Object PrivateMemorySize64 -Sum).Sum / 1MB)
}
function Start-Elsewhere {
    $from = [System.Diagnostics.Stopwatch]::StartNew()
    $script:app = Start-Process $exe -PassThru
    while (-not $app.HasExited -and $from.Elapsed.TotalSeconds -lt 30) {
        $app.Refresh()
        if ($app.MainWindowHandle -ne 0) { break }
        Start-Sleep -Milliseconds 20
    }
    "MEASURED a window after {0:N0} ms" -f $from.Elapsed.TotalMilliseconds
}

try { Set-DisplayResolution -Width 1920 -Height 1080 -Force } catch { "The screen stays as it is: $_" }
$exe = (Resolve-Path $Program).Path
Start-Elsewhere
Start-Sleep 15
Save-Screen "1-first-start"
Start-Process $exe "https://example.com/"
Start-Sleep 15
Save-Screen "2-page"
Assert-Open "after a page"
Stop-Process -Id $app.Id -Force
Start-Sleep 3

# Again as somebody who has been through the welcome, and has sync on.
$kept = "$env:APPDATA\Elsewhere\sonari.json"
$all = Get-Content $kept -Raw | ConvertFrom-Json -AsHashtable
$set = $all["settings"]
$set["welcomed"] = $true
$set["news_told"] = "99.0.0"
$set["browser_sync"] = $true
if (-not $set["translate"]) { $set["translate"] = @{} }
$set["translate"]["offered"] = $true
$all | ConvertTo-Json -Depth 50 | Set-Content $kept -Encoding utf8NoBOM
Start-Elsewhere
Start-Sleep 12
Save-Screen "3-start-page"
Assert-Open "on the start page"
Measure-Rest "on the start page"

# As the extension in Comet or Chrome does it.
$config = Get-Content "$env:LOCALAPPDATA\Elsewhere\elsewhere-sync\config.js" -Raw
$port = [regex]::Match($config, 'PORT = (\d+)').Groups[1].Value
$known = @{ "X-Elsewhere-Token" = [regex]::Match($config, 'TOKEN = "(\w+)"').Groups[1].Value }
function Ask-Sync([string]$To, $Body) {
    Invoke-RestMethod "http://127.0.0.1:$port$To" -Method Post -Headers $known -Body ($Body | ConvertTo-Json -Depth 9 -Compress) -TimeoutSec 20
}
$sent = @{ id = "look"; name = "Comet"; history = @(); favorites = @(@{ path = @("From Comet"); url = "https://www.rust-lang.org/"; title = "Rust" },
    @{ path = @(); url = "https://www.youtube.com/"; title = "" }, @{ path = @(); url = "https://github.com/"; title = "" }, @{ path = @(); url = "https://claude.ai/"; title = "My Claude" }) }
$answer = Ask-Sync "/sync" $sent
"Sync answered with $(@($answer.changes).Count) changes, mark $($answer.mark)"
if ((Ask-Sync "/mark" @{}).mark -ne $answer.mark) { throw "Elsewhere's favorites are not what it told the extension" }
Ask-Sync "/open" @{ url = "https://example.com/?from=comet" } | Out-Null
Start-Sleep 8
$library = Get-Content "$env:APPDATA\Elsewhere\sonari-library.json" -Raw
if ($library -notmatch "rust-lang") { throw "The bookmark that came by sync is not kept" }
try {
    Invoke-RestMethod "http://127.0.0.1:$port/mark" -Method Post -Body "{}" -TimeoutSec 20 | Out-Null
    $let = $true
} catch { $let = $false }
if ($let) { throw "Sync answers who does not know the token" }
Save-Screen "4-synced"
Assert-Open "after a sync"

$n = 5
foreach ($page in "https://example.com/", "https://en.wikipedia.org/wiki/Comet", "https://github.com/rust-lang/rust") {
    Start-Process $exe $page
    Start-Sleep 10
    Save-Screen "$n-page"
    Assert-Open "after $page"
    $n++
}
Measure-Rest "with 6 tabs"
# Closed as a person closes it, it ends by itself.
$null = $app.CloseMainWindow()
if (-not $app.WaitForExit(20000)) { Save-Screen "$n-not-closed"; "It asked something before it closed"; Stop-Process -Id $app.Id -Force }
elseif ($app.ExitCode) { throw ("It ended with 0x{0:X8}" -f $app.ExitCode) }

# In the dark, what is pressed on the toolbar: the favorites and the page's menu; and a page that went some way down.
Add-Type -Namespace Look -Name Win -MemberDefinition @"
[DllImport("user32.dll")] public static extern bool SetCursorPos(int x, int y);
[DllImport("user32.dll")] public static extern void mouse_event(uint f, uint x, uint y, uint d, UIntPtr e);
[DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr h, out RECT r);
public struct RECT { public int Left, Top, Right, Bottom; }
"@
function Press-FromEnd([int]$End, [int]$Down) {
    $r = New-Object Look.Win+RECT
    $app.Refresh()
    $null = [Look.Win]::GetWindowRect($app.MainWindowHandle, [ref]$r)
    $null = [Look.Win]::SetCursorPos($r.Right - $End, $r.Top + $Down)
    Start-Sleep -Milliseconds 300
    foreach ($f in 2, 4) { [Look.Win]::mouse_event($f, 0, 0, 0, [UIntPtr]::Zero); Start-Sleep -Milliseconds 80 }
}
$all = Get-Content $kept -Raw | ConvertFrom-Json -AsHashtable
$all["settings"]["theme"] = "Dark"
$all["settings"]["favorites_bar"] = $true
$all | ConvertTo-Json -Depth 50 | Set-Content $kept -Encoding utf8NoBOM
Start-Elsewhere
Start-Sleep 8
Save-Screen "dark-1-start"
# The pointer touches the page's top edge near its corner: Settings and Customize come.
$r = New-Object Look.Win+RECT
$app.Refresh()
$null = [Look.Win]::GetWindowRect($app.MainWindowHandle, [ref]$r)
foreach ($down in 122, 120, 119) { $null = [Look.Win]::SetCursorPos($r.Right - 100, $r.Top + $down); Start-Sleep -Milliseconds 200 }
Start-Sleep 1
Save-Screen "dark-1b-corner"
Press-FromEnd 100 62
Start-Sleep 3
Save-Screen "dark-2-favorites"
Press-FromEnd 100 62
Start-Process $exe "https://en.wikipedia.org/wiki/Comet"
Start-Sleep 9
Press-FromEnd 500 500
1..6 | ForEach-Object { [Look.Win]::mouse_event(0x800, 0, 0, [uint32]4294967176, [UIntPtr]::Zero); Start-Sleep -Milliseconds 150 }
Start-Sleep 2
Save-Screen "dark-3-page"
Assert-Open "on a page in the dark"
# F11: the page has the whole display; the toolbar comes when the pointer touches the top, and goes.
[System.Windows.Forms.SendKeys]::SendWait("{F11}")
Start-Sleep 3
Save-Screen "whole-1-page"
$null = [Look.Win]::SetCursorPos(500, 0)
Start-Sleep 2
Save-Screen "whole-2-top"
$null = [Look.Win]::SetCursorPos(500, 500)
Start-Sleep 2
Save-Screen "whole-3-again"
[System.Windows.Forms.SendKeys]::SendWait("{F11}")
Start-Sleep 3
Save-Screen "whole-4-out"
Press-FromEnd 28 62
Start-Sleep 2
Save-Screen "dark-4-menu"
[System.Windows.Forms.SendKeys]::SendWait("{ESC}")
Start-Sleep 1

# The Chrome Web Store's own button adds an extension, and its button opens its side panel.
Start-Process $exe "https://chromewebstore.google.com/detail/claude/fcoeoabgfenejglbffodgkkbkcdhcgfn"
Start-Sleep 14
Save-Screen "store-1-page"
Press-FromEnd 157 266
Start-Sleep 15
Save-Screen "store-2-asked"
# Enter gives an extension nothing, on purpose: its Add is clicked.
Press-FromEnd 483 458
Start-Sleep 12
Save-Screen "store-3-added"
$added = @(Get-ChildItem "$env:APPDATA\Elsewhere\ElsewhereExtensions" -Recurse -Filter manifest.json -ErrorAction SilentlyContinue)
"The store added $($added.Count) extensions"
if (-not $added.Count) { Write-Warning "The store's button added nothing: see the pictures" }
Press-FromEnd 141 62
Start-Sleep 12
Save-Screen "store-4-panel"
Assert-Open "with an extension"
Stop-Process -Id $app.Id -Force
Start-Sleep 3

# The toolbar as somebody may have it: with the fewest buttons, and then with all its looks and the menu it has where it is empty.
$all = Get-Content $kept -Raw | ConvertFrom-Json -AsHashtable
$set = $all["settings"]
foreach ($button in "show_home_button", "favorites_button", "privacy_button") { $set[$button] = $false }
$set["toolbar"] = @{ order = @(); hidden = @("sidebar", "share", "downloads", "tabs") }
$all | ConvertTo-Json -Depth 50 | Set-Content $kept -Encoding utf8NoBOM
Start-Elsewhere
Start-Process $exe "https://example.com/"
Start-Sleep 8
Save-Screen "toolbar-1-minimal"
Press-FromEnd 28 62
Start-Sleep 2
Save-Screen "toolbar-2-minimal-menu"
Assert-Open "with the fewest buttons"
Stop-Process -Id $app.Id -Force
Start-Sleep 3
$all = Get-Content $kept -Raw | ConvertFrom-Json -AsHashtable
$all["settings"]["toolbar"] = @{ order = @(); hidden = @(); looks = @{ centred = $true; low = $true; clear = $true; cross = $true } }
$all | ConvertTo-Json -Depth 50 | Set-Content $kept -Encoding utf8NoBOM
Start-Elsewhere
Start-Process $exe "https://example.com/"
Start-Sleep 8
Save-Screen "toolbar-3-compact"
# Beside the field in the middle nothing is.
$r = New-Object Look.Win+RECT
$app.Refresh()
$null = [Look.Win]::GetWindowRect($app.MainWindowHandle, [ref]$r)
$null = [Look.Win]::SetCursorPos([int](($r.Left + $r.Right) / 2) + 340, $r.Top + 54)
Start-Sleep -Milliseconds 300
foreach ($f in 8, 16) { [Look.Win]::mouse_event($f, 0, 0, 0, [UIntPtr]::Zero); Start-Sleep -Milliseconds 80 }
Start-Sleep 2
Save-Screen "toolbar-4-its-menu"
Assert-Open "with the toolbar's menu"
# Reload is dragged past Share, to the end of the toolbar.
[System.Windows.Forms.SendKeys]::SendWait("{ESC}")
Start-Sleep 1
$null = [Look.Win]::SetCursorPos($r.Left + 172, $r.Top + 54)
Start-Sleep -Milliseconds 300
[Look.Win]::mouse_event(2, 0, 0, 0, [UIntPtr]::Zero)
foreach ($step in 1..20) {
    $null = [Look.Win]::SetCursorPos([int]($r.Left + 172 + ($r.Right - $r.Left - 172 - 50) * $step / 20), $r.Top + 54)
    Start-Sleep -Milliseconds 40
}
[Look.Win]::mouse_event(4, 0, 0, 0, [UIntPtr]::Zero)
Start-Sleep 2
Save-Screen "toolbar-5-arranged"

# The settings, dark and light, by keys alone: Ctrl+Tab goes to the next section.
function Save-Settings([string]$Look) {
    [System.Windows.Forms.SendKeys]::SendWait("^,")
    Start-Sleep 3
    Save-Screen "$Look-settings-general"
    1..5 | ForEach-Object { [System.Windows.Forms.SendKeys]::SendWait("^{TAB}"); Start-Sleep -Milliseconds 300 }
    Start-Sleep 1
    Save-Screen "$Look-settings-appearance"
    [System.Windows.Forms.SendKeys]::SendWait("^{TAB}")
    Start-Sleep 1
    Save-Screen "$Look-settings-tabs"
    1..5 | ForEach-Object { [System.Windows.Forms.SendKeys]::SendWait("^{TAB}"); Start-Sleep -Milliseconds 300 }
    Start-Sleep 1
    Save-Screen "$Look-settings-performance"
    Assert-Open "in the settings"
}
Stop-Process -Id $app.Id -Force
Start-Sleep 3
$all = Get-Content $kept -Raw | ConvertFrom-Json -AsHashtable
$all["settings"].Remove("toolbar")
foreach ($button in "show_home_button", "favorites_button", "privacy_button") { $all["settings"].Remove($button) }
$all | ConvertTo-Json -Depth 50 | Set-Content $kept -Encoding utf8NoBOM
Start-Elsewhere
Start-Sleep 5
Save-Settings "dark"
Stop-Process -Id $app.Id -Force
Start-Sleep 3
$all = Get-Content $kept -Raw | ConvertFrom-Json -AsHashtable
$all["settings"]["theme"] = "Light"
$all | ConvertTo-Json -Depth 50 | Set-Content $kept -Encoding utf8NoBOM
Start-Elsewhere
Start-Sleep 8
Save-Settings "light"
Stop-Process -Id $app.Id -Force
Start-Sleep 3
# And in a tab, as Chrome has them.
$all = Get-Content $kept -Raw | ConvertFrom-Json -AsHashtable
$all["settings"]["settings_in_tab"] = $true
$all | ConvertTo-Json -Depth 50 | Set-Content $kept -Encoding utf8NoBOM
Start-Elsewhere
Start-Sleep 8
[System.Windows.Forms.SendKeys]::SendWait("^,")
Start-Sleep 3
Save-Screen "light-settings-in-a-tab"
Assert-Open "with the settings in a tab"
Stop-Process -Id $app.Id -Force

# PDFs in Elsewhere's own viewer: from a server, from the disk, and with Back and Forward around them.
$made = (Resolve-Path (Join-Path $PSScriptRoot "../tools/pdf-test/files")).Path
$server = Start-ThreadJob -ArgumentList $made {
    param($made)
    $l = [System.Net.HttpListener]::new(); $l.Prefixes.Add("http://localhost:8124/"); $l.Start()
    while ($true) {
        $c = $l.GetContext()
        if ($c.Request.Url.AbsolutePath -eq "/stop") { $c.Response.Close(); $l.Stop(); break }
        "$($c.Request.HttpMethod) $($c.Request.Url.AbsolutePath) range=$($c.Request.Headers['Range']) dest=$($c.Request.Headers['Sec-Fetch-Dest'])"
        $path = Join-Path $made ([IO.Path]::GetFileName($c.Request.Url.LocalPath))
        if ($path -like "*.pdf" -and (Test-Path $path)) { $c.Response.ContentType = "application/pdf"; $b = [IO.File]::ReadAllBytes($path) }
        else { $c.Response.ContentType = "text/html"; $b = [Text.Encoding]::UTF8.GetBytes("<title>A page</title><h1>A page before the PDF</h1>") }
        try { $c.Response.ContentLength64 = $b.Length; $c.Response.OutputStream.Write($b, 0, $b.Length); $c.Response.Close() } catch { "left: $_" }
    }
}
$all = Get-Content $kept -Raw | ConvertFrom-Json -AsHashtable
$all["settings"]["settings_in_tab"] = $false
$all["settings"]["theme"] = "Dark"
$all | ConvertTo-Json -Depth 50 | Set-Content $kept -Encoding utf8NoBOM
Start-Elsewhere
Start-Sleep 6
function Send([string]$Keys, [double]$Wait = 1) { [System.Windows.Forms.SendKeys]::SendWait($Keys); Start-Sleep -Milliseconds ($Wait * 1000) }
Start-Process $exe "http://localhost:8124/before"
Start-Sleep 4
Send "^l" 0.5
Send "http://localhost:8124/plain.pdf{ENTER}" 8
Save-Screen "pdf-1-from-a-site"
Assert-Open "with a PDF"
Send "^f" 1
Send "lens" 2
Save-Screen "pdf-2-find"
Send "{ESC}" 1
Send "%{LEFT}" 4
Save-Screen "pdf-3-back"
Send "%{RIGHT}" 5
Save-Screen "pdf-4-forward"
$disk = Join-Path $env:TEMP "A file é #1.pdf"
Copy-Item (Join-Path $made "outline.pdf") $disk -ErrorAction SilentlyContinue
if (-not (Test-Path $disk)) { Copy-Item (Join-Path $made "plain.pdf") $disk }
Start-Process $exe "`"$disk`""
Start-Sleep 7
Save-Screen "pdf-5-from-the-disk"
Assert-Open "with a PDF from the disk"
Send "^p" 5
Save-Screen "pdf-6-print"
Send "{ESC}" 2
Start-Process $exe "http://localhost:8124/form.pdf"
Start-Sleep 7
Save-Screen "pdf-7-form"
Measure-Rest "with three tabs of PDFs" 10
# A field is filled in and the tab closed: it asks first, and stays open for now.
$null = [Look.Win]::SetCursorPos(1115, 404)
foreach ($f in 2, 4) { [Look.Win]::mouse_event($f, 0, 0, 0, [UIntPtr]::Zero); Start-Sleep -Milliseconds 80 }
Send "Changed " 1
Send "^w" 2
Save-Screen "pdf-8-asks-before-closing"
Send "{ESC}" 1
Send "^s" 3
Save-Screen "pdf-9-saved"
Send "{ESC}" 1
Start-Process $exe "http://localhost:8124/outline.pdf"
Start-Sleep 6
# By the keyboard alone: the page has it as soon as it is there.
Send "m" 1.5
# The pen, and a line with it.
$null = [Look.Win]::SetCursorPos(370, 364)
foreach ($f in 2, 4) { [Look.Win]::mouse_event($f, 0, 0, 0, [UIntPtr]::Zero); Start-Sleep -Milliseconds 80 }
Start-Sleep 1
$null = [Look.Win]::SetCursorPos(800, 700)
Start-Sleep -Milliseconds 300
[Look.Win]::mouse_event(2, 0, 0, 0, [UIntPtr]::Zero)
foreach ($step in 1..15) { $null = [Look.Win]::SetCursorPos(800 + 20 * $step, 700 + 40 * ($step % 3)); Start-Sleep -Milliseconds 40 }
[Look.Win]::mouse_event(4, 0, 0, 0, [UIntPtr]::Zero)
Start-Sleep 1
Save-Screen "pdf-10-mark-up"
Send "{ESC}" 0.5
Send "{ESC}" 1
Send "^k" 1
Send "arrange" 1
Save-Screen "pdf-11-commands"
Send "{ENTER}" 4
Save-Screen "pdf-12-arrange"
Assert-Open "after arranging pages"
Stop-Process -Id $app.Id -Force
"What the PDF server was asked:"
# It waits for a request, and cannot be stopped while it does.
try { $null = Invoke-WebRequest "http://localhost:8124/stop" -TimeoutSec 5 } catch { "The server: $_" }
$null = Wait-Job $server -Timeout 5
Receive-Job $server -ErrorAction SilentlyContinue
