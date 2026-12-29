<#
.SYNOPSIS
    Repeatable RAM and CPU test for Elsewhere using isolated temp profiles and local fixtures.

.DESCRIPTION
    Starts one exe (baseline) or two exes (baseline and candidate, alternating across runs) with
    fresh temporary APPDATA and LOCALAPPDATA folders passed only to the child process. Serves
    deterministic local fixture pages over loopback (no internet), tracks page loads to catch
    unexpected reloads, and measures ONLY the started process tree (verified by parent PID and
    creation time, because Windows reuses PIDs).

    Reports private working set, private commit and CPU time separately, split into app, browser,
    gpu, renderer and utility (plus other if present), as medians over multiple samples. Writes
    JSON and a short table. Compares candidate against baseline and flags growth only when it
    exceeds both 10% and 50 MiB.

    Works in both Windows PowerShell 5.1 and PowerShell 7 (pwsh, used by CI). Refuses to run
    outside CI unless -AllowLocal is passed. Use -SelfTest to verify pure functions without
    starting any process or touching Elsewhere folders.
#>
[CmdletBinding()]
param(
    [string]$Baseline,
    [string]$Candidate,
    [int]$Runs = 3,
    [int]$Tabs = 6,
    [int]$SettleSeconds = 30,
    [int]$SampleSeconds = 60,
    [int]$SampleIntervalSeconds = 5,
    [string]$Out = "ram",
    # Memory Saver in each: "Balanced" is what a new Elsewhere has.
    [ValidateSet("Off", "Moderate", "Balanced", "Maximum")][string]$Saver = "Balanced",
    [ValidateSet("", "Off", "Moderate", "Balanced", "Maximum")][string]$CandidateSaver = "",
    # Also measures after the pages in the back are paused, which is set to a minute.
    [switch]$Paused,
    [switch]$AllowLocal,
    [switch]$SelfTest
)

$ErrorActionPreference = "Stop"

# --- Pure helpers (exercised by -SelfTest without starting any process) ---

function Get-RunSchedule {
    param(
        [int]$Runs,
        [bool]$HasCandidate
    )
    $schedule = New-Object System.Collections.ArrayList
    for ($r = 0; $r -lt $Runs; $r++) {
        if (-not $HasCandidate) {
            [void]$schedule.Add([PSCustomObject]@{ Round = $r + 1; Role = "baseline" })
        } elseif (($r % 2) -eq 0) {
            [void]$schedule.Add([PSCustomObject]@{ Round = $r + 1; Role = "baseline" })
            [void]$schedule.Add([PSCustomObject]@{ Round = $r + 1; Role = "candidate" })
        } else {
            [void]$schedule.Add([PSCustomObject]@{ Round = $r + 1; Role = "candidate" })
            [void]$schedule.Add([PSCustomObject]@{ Round = $r + 1; Role = "baseline" })
        }
    }
    return @($schedule)
}

function Get-Median {
    param([double[]]$Values)
    if (-not $Values -or $Values.Count -eq 0) { return 0.0 }
    $sorted = @($Values | Sort-Object)
    $n = $sorted.Count
    $mid = [int][Math]::Floor($n / 2)
    if (($n % 2) -eq 1) {
        return [double]$sorted[$mid]
    }
    return ([double]$sorted[$mid - 1] + [double]$sorted[$mid]) / 2.0
}

function Get-ProcessBucket {
    param(
        [bool]$IsRoot,
        [string]$CommandLine
    )
    if ($IsRoot) { return "app" }
    if ([string]::IsNullOrEmpty($CommandLine)) { return "browser" }
    $m = [regex]::Match($CommandLine, '(?:^|\s)--type=([^\s"]+)')
    if (-not $m.Success) { return "browser" }
    switch ($m.Groups[1].Value.ToLowerInvariant()) {
        "gpu-process" { return "gpu" }
        "renderer"    { return "renderer" }
        "utility"     { return "utility" }
        default       { return "other" }
    }
}

# Walks only from RootPid through msedgewebview2.exe children whose creation time is at or after
# their parent's creation time, matching shell/platform-windows/src/sonari/monitor.rs.
function Select-ProcessTree {
    param(
        [int]$RootPid,
        [long]$RootCreationTicks,
        [object[]]$Processes
    )
    $byParent = @{}
    foreach ($p in $Processes) {
        $ppid = [int]$p.ParentProcessId
        if (-not $byParent.ContainsKey($ppid)) {
            $byParent[$ppid] = New-Object System.Collections.ArrayList
        }
        [void]$byParent[$ppid].Add($p)
    }

    $seen = @{}
    $queue = New-Object System.Collections.ArrayList
    $rootObj = $null
    foreach ($p in $Processes) {
        if ([int]$p.ProcessId -eq $RootPid) { $rootObj = $p; break }
    }
    if (-not $rootObj) { return @() }

    $rootTicks = if ($RootCreationTicks -gt 0) { $RootCreationTicks } else { [long]$rootObj.CreationTicks }
    if ([long]$rootObj.CreationTicks -ne $rootTicks) { return @() }

    $seen[$RootPid] = $true
    [void]$queue.Add([PSCustomObject]@{
        ProcessId     = $RootPid
        CreationTicks = $rootTicks
        Name          = [string]$rootObj.Name
        CommandLine   = [string]$rootObj.CommandLine
        IsRoot        = $true
        Bucket        = "app"
    })

    $i = 0
    while ($i -lt $queue.Count) {
        $parent = $queue[$i]
        $i++
        if (-not $byParent.ContainsKey($parent.ProcessId)) { continue }
        foreach ($child in $byParent[$parent.ProcessId]) {
            $cid = [int]$child.ProcessId
            if ($seen.ContainsKey($cid)) { continue }
            $name = [string]$child.Name
            if ($name -ine "msedgewebview2.exe") { continue }
            $childTicks = [long]$child.CreationTicks
            # Child older than parent means the parent PID was reused by Windows.
            if ($childTicks -lt $parent.CreationTicks) { continue }
            $seen[$cid] = $true
            $cmd = [string]$child.CommandLine
            [void]$queue.Add([PSCustomObject]@{
                ProcessId     = $cid
                CreationTicks = $childTicks
                Name          = $name
                CommandLine   = $cmd
                IsRoot        = $false
                Bucket        = (Get-ProcessBucket -IsRoot $false -CommandLine $cmd)
            })
        }
    }
    return @($queue)
}

function Compare-SceneMetrics {
    param(
        [double]$BaselineBytes,
        [double]$CandidateBytes,
        [double]$MinPercent = 10.0,
        [double]$MinMiB = 50.0
    )
    $deltaBytes = $CandidateBytes - $BaselineBytes
    $deltaMiB = $deltaBytes / 1048576.0
    $deltaPct = if ($BaselineBytes -gt 0) { ($deltaBytes / $BaselineBytes) * 100.0 } else { 0.0 }
    # Flag growth only when it exceeds BOTH 10% and 50 MiB.
    $flagged = ($deltaPct -gt $MinPercent) -and ($deltaMiB -gt $MinMiB)
    return [PSCustomObject]@{
        baseline_bytes = [Math]::Round($BaselineBytes)
        candidate_bytes = [Math]::Round($CandidateBytes)
        delta_bytes    = [Math]::Round($deltaBytes)
        delta_mib      = [Math]::Round($deltaMiB, 2)
        delta_pct      = [Math]::Round($deltaPct, 2)
        flagged        = $flagged
    }
}

function Test-PathInsideRoot {
    param(
        [string]$CandidatePath,
        [string]$AllowedRoot,
        [string]$RequiredPrefix = "elsewhere-ram-"
    )
    if ([string]::IsNullOrWhiteSpace($CandidatePath) -or [string]::IsNullOrWhiteSpace($AllowedRoot)) {
        return $false
    }
    try {
        $rootFull = [System.IO.Path]::GetFullPath($AllowedRoot).TrimEnd('\', '/') + [System.IO.Path]::DirectorySeparatorChar
        $candFull = [System.IO.Path]::GetFullPath($CandidatePath)
        $leaf = [System.IO.Path]::GetFileName($candFull.TrimEnd('\', '/'))
        if (-not $candFull.StartsWith($rootFull, [System.StringComparison]::OrdinalIgnoreCase)) {
            return $false
        }
        if ($RequiredPrefix -and -not $leaf.StartsWith($RequiredPrefix, [System.StringComparison]::OrdinalIgnoreCase)) {
            return $false
        }
        return $true
    } catch {
        return $false
    }
}

function Get-FixturePlan {
    param([int]$TabCount)
    $kinds = New-Object System.Collections.ArrayList
    for ($i = 0; $i -lt $TabCount; $i++) {
        if ($i -eq 1 -and $TabCount -ge 2) {
            [void]$kinds.Add("scripted")
        } elseif ($i -eq 2 -and $TabCount -ge 3) {
            [void]$kinds.Add("images")
        } elseif ($i -eq 3 -and $TabCount -ge 5) {
            [void]$kinds.Add("sending")
        } else {
            [void]$kinds.Add("text")
        }
    }
    return @($kinds)
}

function Test-ReloadCounts {
    param(
        [string[]]$ExpectedPages,
        [hashtable]$PageHits,
        [hashtable]$AssetHits
    )
    $failures = New-Object System.Collections.ArrayList
    foreach ($p in $ExpectedPages) {
        $count = if ($PageHits.ContainsKey($p)) { [int]$PageHits[$p] } else { 0 }
        if ($count -eq 0) {
            [void]$failures.Add("Fixture page never loaded: $p")
        } elseif ($count -gt 1) {
            [void]$failures.Add("Unexpected reload ($count loads): $p")
        }
    }
    foreach ($k in $AssetHits.Keys) {
        $count = [int]$AssetHits[$k]
        if ($count -gt 1) {
            [void]$failures.Add("Unexpected asset reload ($count loads): $k")
        }
    }
    return @($failures)
}

function Get-SampleMedianByBucket {
    param([object[]]$Samples)
    $buckets = @("app", "browser", "gpu", "renderer", "utility", "other", "total")
    $result = [ordered]@{}
    foreach ($b in $buckets) {
        $ws = @($Samples | ForEach-Object { [double]$_[$b].private_ws_bytes })
        $cm = @($Samples | ForEach-Object { [double]$_[$b].private_commit_bytes })
        $cp = @($Samples | ForEach-Object { [double]$_[$b].cpu_ms })
        $ct = @($Samples | ForEach-Object { [double]$_[$b].processes })
        $result[$b] = [ordered]@{
            private_ws_bytes     = [Math]::Round((Get-Median $ws))
            private_commit_bytes = [Math]::Round((Get-Median $cm))
            cpu_ms               = [Math]::Round((Get-Median $cp), 1)
            processes            = [Math]::Round((Get-Median $ct))
        }
    }
    return $result
}

function Invoke-SelfTest {
    $assert = {
        param([bool]$Ok, [string]$Message)
        if (-not $Ok) { throw "SelfTest failed: $Message" }
    }

    # 1. Process tree: only root + verified msedgewebview2 descendants, PID reuse excluded.
    $procs = @(
        [PSCustomObject]@{ ProcessId = 100; ParentProcessId = 1;   Name = "elsewhere.exe";      CreationTicks = 1000L; CommandLine = "elsewhere.exe" },
        [PSCustomObject]@{ ProcessId = 200; ParentProcessId = 100; Name = "msedgewebview2.exe"; CreationTicks = 1010L; CommandLine = "msedgewebview2.exe --embedded-browser-webview=1" },
        [PSCustomObject]@{ ProcessId = 201; ParentProcessId = 200; Name = "msedgewebview2.exe"; CreationTicks = 1020L; CommandLine = "msedgewebview2.exe --type=gpu-process" },
        [PSCustomObject]@{ ProcessId = 202; ParentProcessId = 200; Name = "msedgewebview2.exe"; CreationTicks = 1025L; CommandLine = "msedgewebview2.exe --type=renderer" },
        [PSCustomObject]@{ ProcessId = 203; ParentProcessId = 200; Name = "msedgewebview2.exe"; CreationTicks = 1030L; CommandLine = "msedgewebview2.exe --type=utility" },
        [PSCustomObject]@{ ProcessId = 204; ParentProcessId = 100; Name = "msedgewebview2.exe"; CreationTicks = 500L;  CommandLine = "msedgewebview2.exe --type=renderer" },
        [PSCustomObject]@{ ProcessId = 205; ParentProcessId = 200; Name = "notepad.exe";        CreationTicks = 1040L; CommandLine = "notepad.exe" },
        [PSCustomObject]@{ ProcessId = 206; ParentProcessId = 205; Name = "msedgewebview2.exe"; CreationTicks = 1050L; CommandLine = "msedgewebview2.exe --type=renderer" },
        [PSCustomObject]@{ ProcessId = 999; ParentProcessId = 50;  Name = "msedgewebview2.exe"; CreationTicks = 1010L; CommandLine = "msedgewebview2.exe --type=renderer" }
    )
    $tree = Select-ProcessTree -RootPid 100 -RootCreationTicks 1000L -Processes $procs
    $pids = @($tree | ForEach-Object { $_.ProcessId } | Sort-Object)
    & $assert (($pids -join ",") -eq "100,200,201,202,203") "Expected 100,200,201,202,203, got $($pids -join ',')"
    $byPid = @{}
    foreach ($t in $tree) { $byPid[$t.ProcessId] = $t.Bucket }
    & $assert ($byPid[100] -eq "app") "Root bucket should be app"
    & $assert ($byPid[200] -eq "browser") "Browser bucket mismatch"
    & $assert ($byPid[201] -eq "gpu") "GPU bucket mismatch"
    & $assert ($byPid[202] -eq "renderer") "Renderer bucket mismatch"
    & $assert ($byPid[203] -eq "utility") "Utility bucket mismatch"

    # Root creation time mismatch returns empty (PID reused).
    $reused = Select-ProcessTree -RootPid 100 -RootCreationTicks 2000L -Processes $procs
    & $assert ($reused.Count -eq 0) "Reused root PID must return empty tree"

    # 2. Medians (odd and even counts).
    & $assert ((Get-Median @(30, 10, 20)) -eq 20.0) "Odd median failed"
    & $assert ((Get-Median @(40, 10, 30, 20)) -eq 25.0) "Even median failed"

    # 3. Alternation schedule.
    $sched = Get-RunSchedule -Runs 3 -HasCandidate $true
    $roles = ($sched | ForEach-Object { $_.Role }) -join ","
    & $assert ($roles -eq "baseline,candidate,candidate,baseline,baseline,candidate") "Schedule mismatch: $roles"

    # 4. Comparison threshold: must exceed BOTH 10% AND 50 MiB.
    $mib = 1048576.0
    & $assert (-not (Compare-SceneMetrics -BaselineBytes (100 * $mib) -CandidateBytes (140 * $mib)).flagged) "+40% / +40 MiB must NOT flag"
    & $assert (-not (Compare-SceneMetrics -BaselineBytes (1000 * $mib) -CandidateBytes (1060 * $mib)).flagged) "+6% / +60 MiB must NOT flag"
    & $assert ((Compare-SceneMetrics -BaselineBytes (400 * $mib) -CandidateBytes (460 * $mib)).flagged) "+15% / +60 MiB MUST flag"

    # 5. Reload check.
    $rOk = Test-ReloadCounts -ExpectedPages @("/page/0", "/page/1") -PageHits @{ "/page/0" = 1; "/page/1" = 1 } -AssetHits @{ "/img/0.bmp" = 1 }
    & $assert ($rOk.Count -eq 0) "Exact single load should pass"
    $rDup = Test-ReloadCounts -ExpectedPages @("/page/0", "/page/1") -PageHits @{ "/page/0" = 2; "/page/1" = 1 } -AssetHits @{}
    & $assert ($rDup.Count -eq 1) "Duplicate page load should fail"
    $rMiss = Test-ReloadCounts -ExpectedPages @("/page/0") -PageHits @{} -AssetHits @{}
    & $assert ($rMiss.Count -eq 1) "Missing page load should fail"

    # 6. Temp path safety guard.
    & $assert (Test-PathInsideRoot -CandidatePath "C:\Temp\elsewhere-ram-abc" -AllowedRoot "C:\Temp") "Valid temp dir rejected"
    & $assert (-not (Test-PathInsideRoot -CandidatePath "C:\Temp\other-dir" -AllowedRoot "C:\Temp")) "Wrong prefix allowed"
    & $assert (-not (Test-PathInsideRoot -CandidatePath "C:\Temp\..\Windows\elsewhere-ram-abc" -AllowedRoot "C:\Temp")) "Traversal path allowed"

    # 7. Fixture plan includes scripted and images when Tabs >= 3.
    $plan = Get-FixturePlan -TabCount 6
    & $assert (($plan -contains "scripted") -and ($plan -contains "images") -and $plan.Count -eq 6) "Fixture plan invalid"

    # 8. Bucket median aggregation.
    $s1 = @{
        app = @{ private_ws_bytes = 100; private_commit_bytes = 200; cpu_ms = 10; processes = 1 }
        browser = @{ private_ws_bytes = 50; private_commit_bytes = 80; cpu_ms = 5; processes = 1 }
        gpu = @{ private_ws_bytes = 40; private_commit_bytes = 60; cpu_ms = 2; processes = 1 }
        renderer = @{ private_ws_bytes = 300; private_commit_bytes = 400; cpu_ms = 20; processes = 2 }
        utility = @{ private_ws_bytes = 20; private_commit_bytes = 30; cpu_ms = 1; processes = 1 }
        other = @{ private_ws_bytes = 0; private_commit_bytes = 0; cpu_ms = 0; processes = 0 }
        total = @{ private_ws_bytes = 510; private_commit_bytes = 770; cpu_ms = 38; processes = 6 }
    }
    $s2 = @{
        app = @{ private_ws_bytes = 120; private_commit_bytes = 220; cpu_ms = 14; processes = 1 }
        browser = @{ private_ws_bytes = 60; private_commit_bytes = 90; cpu_ms = 7; processes = 1 }
        gpu = @{ private_ws_bytes = 40; private_commit_bytes = 60; cpu_ms = 4; processes = 1 }
        renderer = @{ private_ws_bytes = 340; private_commit_bytes = 440; cpu_ms = 24; processes = 2 }
        utility = @{ private_ws_bytes = 20; private_commit_bytes = 30; cpu_ms = 1; processes = 1 }
        other = @{ private_ws_bytes = 0; private_commit_bytes = 0; cpu_ms = 0; processes = 0 }
        total = @{ private_ws_bytes = 580; private_commit_bytes = 840; cpu_ms = 50; processes = 6 }
    }
    $med = Get-SampleMedianByBucket -Samples @($s1, $s2)
    & $assert ($med["total"].private_ws_bytes -eq 545) "Bucket median WS mismatch"
    & $assert ($med["renderer"].cpu_ms -eq 22.0) "Bucket median CPU mismatch"

    Write-Output "RAM self-test passed (8 checks)."
}

if ($SelfTest) {
    Invoke-SelfTest
    exit 0
}

# --- Safety guard matching scripts/look.ps1 ---
if (-not $env:CI -and -not $AllowLocal) {
    throw "Refusing to run outside CI without -AllowLocal. Use -SelfTest to verify pure functions safely."
}
if ([string]::IsNullOrWhiteSpace($Baseline)) {
    throw "-Baseline exe path is required (unless -SelfTest is used)."
}
if ($Runs -lt 1) { throw "-Runs must be >= 1." }
if ($Tabs -lt 1) { throw "-Tabs must be >= 1." }
if ($SettleSeconds -lt 0) { throw "-SettleSeconds must be >= 0." }
if ($SampleSeconds -lt 1) { throw "-SampleSeconds must be >= 1." }
if ($SampleIntervalSeconds -lt 1) { $SampleIntervalSeconds = 1 }

# --- Native Win32 helpers (loaded lazily, never in -SelfTest) ---
function Initialize-NativeHelpers {
    if ("RamProbe.Win32" -as [type]) { return }
    Add-Type -TypeDefinition @"
using System;
using System.Runtime.InteropServices;

namespace RamProbe {
    public struct ProcMetrics {
        public bool Ok;
        public long PrivateWorkingSetBytes;
        public long PrivateCommitBytes;
        public double CpuMs;
        public long CreationTicks;
    }

    public static class Win32 {
        private const uint PROCESS_QUERY_LIMITED_INFORMATION = 0x1000;
        public const int SW_MINIMIZE = 6;

        [StructLayout(LayoutKind.Sequential)]
        private struct PROCESS_MEMORY_COUNTERS_EX2 {
            public uint cb;
            public uint PageFaultCount;
            public UIntPtr PeakWorkingSetSize;
            public UIntPtr WorkingSetSize;
            public UIntPtr QuotaPeakPagedPoolUsage;
            public UIntPtr QuotaPagedPoolUsage;
            public UIntPtr QuotaPeakNonPagedPoolUsage;
            public UIntPtr QuotaNonPagedPoolUsage;
            public UIntPtr PagefileUsage;
            public UIntPtr PeakPagefileUsage;
            public UIntPtr PrivateUsage;
            public UIntPtr PrivateWorkingSetSize;
            public ulong SharedCommitUsage;
        }

        [StructLayout(LayoutKind.Sequential)]
        private struct FILETIME {
            public uint dwLowDateTime;
            public uint dwHighDateTime;
        }

        [DllImport("kernel32.dll", SetLastError = true)]
        private static extern IntPtr OpenProcess(uint access, bool inherit, int pid);

        [DllImport("kernel32.dll", SetLastError = true)]
        private static extern bool CloseHandle(IntPtr handle);

        [DllImport("kernel32.dll", SetLastError = true)]
        private static extern bool K32GetProcessMemoryInfo(IntPtr process, out PROCESS_MEMORY_COUNTERS_EX2 counters, uint cb);

        [DllImport("kernel32.dll", SetLastError = true)]
        private static extern bool GetProcessTimes(IntPtr process, out FILETIME created, out FILETIME exited, out FILETIME kernel, out FILETIME user);

        [DllImport("user32.dll")]
        public static extern bool ShowWindow(IntPtr hWnd, int nCmdShow);

        [DllImport("user32.dll")]
        public static extern bool SetForegroundWindow(IntPtr hWnd);

        private static long ToTicks(FILETIME ft) {
            return ((long)ft.dwHighDateTime << 32) | (long)ft.dwLowDateTime;
        }

        public static ProcMetrics Query(int pid) {
            ProcMetrics m = new ProcMetrics();
            IntPtr h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid);
            if (h == IntPtr.Zero) return m;
            try {
                PROCESS_MEMORY_COUNTERS_EX2 c = new PROCESS_MEMORY_COUNTERS_EX2();
                c.cb = (uint)Marshal.SizeOf(typeof(PROCESS_MEMORY_COUNTERS_EX2));
                FILETIME cr, ex, kn, us;
                if (GetProcessTimes(h, out cr, out ex, out kn, out us)) {
                    m.CreationTicks = ToTicks(cr);
                    m.CpuMs = (ToTicks(kn) + ToTicks(us)) / 10000.0;
                }
                if (K32GetProcessMemoryInfo(h, out c, c.cb)) {
                    m.PrivateWorkingSetBytes = (long)c.PrivateWorkingSetSize.ToUInt64();
                    m.PrivateCommitBytes = (long)c.PrivateUsage.ToUInt64();
                    m.Ok = true;
                }
            } finally {
                CloseHandle(h);
            }
            return m;
        }
    }
}
"@
}

# --- Deterministic BMP image generator (24-bit uncompressed, no System.Drawing needed) ---
function New-DeterministicBmp {
    param(
        [int]$Width = 256,
        [int]$Height = 256,
        [int]$Seed = 0
    )
    $rowStride = [int]([Math]::Ceiling(($Width * 3) / 4.0) * 4)
    $pixelBytes = $rowStride * $Height
    $fileSize = 54 + $pixelBytes
    $buf = New-Object byte[] $fileSize
    # BITMAPFILEHEADER
    $buf[0] = 0x42; $buf[1] = 0x4D
    [BitConverter]::GetBytes([int]$fileSize).CopyTo($buf, 2)
    [BitConverter]::GetBytes([int]54).CopyTo($buf, 10)
    # BITMAPINFOHEADER
    [BitConverter]::GetBytes([int]40).CopyTo($buf, 14)
    [BitConverter]::GetBytes([int]$Width).CopyTo($buf, 18)
    [BitConverter]::GetBytes([int]$Height).CopyTo($buf, 22)
    [BitConverter]::GetBytes([int16]1).CopyTo($buf, 26)
    [BitConverter]::GetBytes([int16]24).CopyTo($buf, 28)
    [BitConverter]::GetBytes([int]$pixelBytes).CopyTo($buf, 34)
    for ($y = 0; $y -lt $Height; $y++) {
        $rowOff = 54 + $y * $rowStride
        for ($x = 0; $x -lt $Width; $x++) {
            $off = $rowOff + $x * 3
            $band = (($x + $y + ($Seed * 37)) -shr 4) -band 1
            $buf[$off]     = [byte](($x + $Seed * 53 + $band * 90) -band 0xFF)
            $buf[$off + 1] = [byte](($y + $Seed * 97 + (1 - $band) * 70) -band 0xFF)
            $buf[$off + 2] = [byte]((($x -bxor $y) + $Seed * 29) -band 0xFF)
        }
    }
    return $buf
}

function New-FixtureContent {
    param([string[]]$Plan)
    $pages = @{}
    $assets = @{}
    $para = "<p>Elsewhere measures local deterministic pages without touching the internet. Each paragraph holds fixed prose so layout, font shaping and raster memory stay repeatable across baseline and candidate builds.</p>"
    $textBody = ($para * 24)
    for ($i = 0; $i -lt $Plan.Count; $i++) {
        $kind = $Plan[$i]
        $path = "/page/$i"
        if ($kind -eq "text") {
            $pages[$path] = "<!doctype html><html><head><meta charset='utf-8'><title>Text $i</title><style>body{font-family:sans-serif;max-width:780px;margin:24px auto;line-height:1.5;color:#222;background:#f7f7f7}</style></head><body><h1>Text fixture $i</h1>$textBody<script>document.addEventListener('visibilitychange',function(){fetch('/told/'+document.visibilityState,{keepalive:true}).catch(function(){});});</script></body></html>"
        } elseif ($kind -eq "sending") {
            # Has a file of the user's that it sends in parts: it may not be paused.
            $pages[$path] = "<!doctype html><html><head><meta charset='utf-8'><title>Sending $i</title></head><body><h1>Sending fixture $i</h1><script>var file=new File([new Uint8Array(65536)],'a.bin');var at=0;function part(){at=(at+1024)%65536;fetch('/part',{method:'POST',body:file.slice(at,at+1024)}).catch(function(){}).then(function(){setTimeout(part,2000);});}part();</script></body></html>"
        } elseif ($kind -eq "scripted") {
            # Tells every two seconds that it runs, as the one that sends does but with no file: the
            # engine itself slows a page that only has timers down to one a minute.
            $pages[$path] = "<!doctype html><html><head><meta charset='utf-8'><title>Scripted $i</title><style>body{font-family:sans-serif;margin:24px}li{padding:2px 0}</style></head><body><h1>Scripted fixture $i</h1><div id='tick'>0</div><ul id='list'></ul><script>var list=document.getElementById('list');for(var i=0;i<200;i++){var li=document.createElement('li');li.textContent='Row '+i;list.appendChild(li);}var n=0;function step(){n++;document.getElementById('tick').textContent=String(n);setTimeout(step,500);}setTimeout(step,500);function beat(){fetch('/beat',{method:'POST',body:'x'}).catch(function(){}).then(function(){setTimeout(beat,2000);});}beat();</script></body></html>"
        } else {
            $imgs = New-Object System.Text.StringBuilder
            for ($k = 0; $k -lt 8; $k++) {
                $imgPath = "/img/$k.bmp"
                if (-not $assets.ContainsKey($imgPath)) {
                    $assets[$imgPath] = New-DeterministicBmp -Width 256 -Height 256 -Seed $k
                }
                [void]$imgs.Append("<img src='$imgPath' width='256' height='256' alt='tile $k' style='margin:6px'>")
            }
            $pages[$path] = "<!doctype html><html><head><meta charset='utf-8'><title>Images $i</title><style>body{font-family:sans-serif;margin:24px;background:#fff}</style></head><body><h1>Image fixture $i</h1><div>$($imgs.ToString())</div></body></html>"
        }
    }
    return @{ Pages = $pages; Assets = $assets }
}

function Start-FixtureServer {
    param([hashtable]$Fixtures)
    $tcp = [System.Net.Sockets.TcpListener]::new([System.Net.IPAddress]::Loopback, 0)
    $tcp.Start()
    $port = ([System.Net.IPEndPoint]$tcp.LocalEndpoint).Port
    $tcp.Stop()

    $prefix = "http://127.0.0.1:$port/"
    $state = [hashtable]::Synchronized(@{
        Stop      = $false
        PageHits  = [hashtable]::Synchronized(@{})
        AssetHits = [hashtable]::Synchronized(@{})
        Error     = $null
    })

    $rs = [runspacefactory]::CreateRunspace()
    $rs.Open()
    $rs.SessionStateProxy.SetVariable("Prefix", $prefix)
    $rs.SessionStateProxy.SetVariable("Fixtures", $Fixtures)
    $rs.SessionStateProxy.SetVariable("State", $state)

    $ps = [powershell]::Create()
    $ps.Runspace = $rs
    [void]$ps.AddScript({
        $listener = New-Object System.Net.HttpListener
        $listener.Prefixes.Add($Prefix)
        try {
            $listener.Start()
            while (-not $State.Stop) {
                $ctx = $listener.GetContext()
                $path = $ctx.Request.Url.AbsolutePath
                $resp = $ctx.Response
                try {
                    if ($path -eq "/__stop") {
                        $resp.StatusCode = 200
                        $resp.Close()
                        break
                    } elseif ($path -eq "/favicon.ico") {
                        $resp.StatusCode = 204
                        $resp.Close()
                    } elseif ($Fixtures.Pages.ContainsKey($path)) {
                        $prev = if ($State.PageHits.ContainsKey($path)) { [int]$State.PageHits[$path] } else { 0 }
                        $State.PageHits[$path] = $prev + 1
                        $bytes = [System.Text.Encoding]::UTF8.GetBytes([string]$Fixtures.Pages[$path])
                        $resp.ContentType = "text/html; charset=utf-8"
                        $resp.Headers.Add("Cache-Control", "no-store")
                        $resp.ContentLength64 = $bytes.Length
                        $resp.OutputStream.Write($bytes, 0, $bytes.Length)
                        $resp.Close()
                    } elseif ($path -eq "/beat" -or $path -eq "/part" -or $path.StartsWith("/told/")) {
                        # A page runs, sends, or is hidden or seen.
                        $State[$path] = [int]$State[$path] + 1
                        $resp.StatusCode = 204
                        $resp.Close()
                    } elseif ($Fixtures.Assets.ContainsKey($path)) {
                        $prev = if ($State.AssetHits.ContainsKey($path)) { [int]$State.AssetHits[$path] } else { 0 }
                        $State.AssetHits[$path] = $prev + 1
                        $bytes = [byte[]]$Fixtures.Assets[$path]
                        $resp.ContentType = "image/bmp"
                        $resp.Headers.Add("Cache-Control", "public, max-age=3600")
                        $resp.ContentLength64 = $bytes.Length
                        $resp.OutputStream.Write($bytes, 0, $bytes.Length)
                        $resp.Close()
                    } else {
                        $resp.StatusCode = 404
                        $resp.Close()
                    }
                } catch {
                    try { $resp.Close() } catch {}
                }
            }
        } catch {
            $State.Error = $_.ToString()
        } finally {
            try { $listener.Stop() } catch {}
            try { $listener.Close() } catch {}
        }
    })
    $handle = $ps.BeginInvoke()
    return [PSCustomObject]@{
        BaseUrl    = $prefix.TrimEnd("/")
        Port       = $port
        State      = $state
        Runspace   = $rs
        PowerShell = $ps
        Handle     = $handle
    }
}

function Stop-FixtureServer {
    param($Server)
    if (-not $Server) { return }
    $Server.State.Stop = $true
    try {
        Invoke-WebRequest -Uri "$($Server.BaseUrl)/__stop" -UseBasicParsing -TimeoutSec 3 | Out-Null
    } catch {}
    try { [void]$Server.PowerShell.EndInvoke($Server.Handle) } catch {}
    try { $Server.PowerShell.Dispose() } catch {}
    try { $Server.Runspace.Close(); $Server.Runspace.Dispose() } catch {}
}

function Start-ChildWithProfile {
    param(
        [string]$ExePath,
        [string[]]$Arguments,
        [string]$RoamingDir,
        [string]$LocalDir
    )
    $psi = New-Object System.Diagnostics.ProcessStartInfo
    $psi.FileName = $ExePath
    $psi.UseShellExecute = $false
    $psi.EnvironmentVariables["APPDATA"] = $RoamingDir
    $psi.EnvironmentVariables["LOCALAPPDATA"] = $LocalDir
    if ($Arguments -and $Arguments.Count -gt 0) {
        $escaped = foreach ($a in $Arguments) {
            if ($a -match '[\s"]') { '"' + ($a -replace '"', '\"') + '"' } else { $a }
        }
        $psi.Arguments = ($escaped -join " ")
    }
    return [System.Diagnostics.Process]::Start($psi)
}

function Get-LiveProcessTree {
    param(
        [int]$RootPid,
        [long]$RootCreationTicks
    )
    $cim = Get-CimInstance Win32_Process -ErrorAction SilentlyContinue
    $list = New-Object System.Collections.ArrayList
    foreach ($p in $cim) {
        $pidInt = [int]$p.ProcessId
        $name = [string]$p.Name
        $ticks = 0L
        if ($p.CreationDate) {
            $ticks = ([DateTime]$p.CreationDate).ToFileTimeUtc()
        }
        [void]$list.Add([PSCustomObject]@{
            ProcessId       = $pidInt
            ParentProcessId = [int]$p.ParentProcessId
            Name            = $name
            CommandLine     = [string]$p.CommandLine
            CreationTicks   = $ticks
        })
    }
    # Match root creation ticks from CIM when querying tree, then verify exact FILETIME via Win32.
    $rootCim = $list | Where-Object { $_.ProcessId -eq $RootPid } | Select-Object -First 1
    if (-not $rootCim) { return @() }
    $rootWin = [RamProbe.Win32]::Query($RootPid)
    if ($rootWin.CreationTicks -ne $RootCreationTicks) { return @() }
    $tree = Select-ProcessTree -RootPid $RootPid -RootCreationTicks $rootCim.CreationTicks -Processes @($list)
    $verified = New-Object System.Collections.ArrayList
    foreach ($node in $tree) {
        $m = if ($node.IsRoot) { $rootWin } else { [RamProbe.Win32]::Query($node.ProcessId) }
        if ($m.CreationTicks -le 0) { continue }
        # Re-verify child is not older than its parent using exact FILETIME ticks.
        if (-not $node.IsRoot -and $m.CreationTicks -lt $rootWin.CreationTicks) { continue }
        $node.CreationTicks = $m.CreationTicks
        $node | Add-Member -NotePropertyName Metrics -NotePropertyValue $m -Force
        [void]$verified.Add($node)
    }
    return @($verified)
}

function Measure-TreeSample {
    param(
        [int]$RootPid,
        [long]$RootCreationTicks
    )
    $tree = Get-LiveProcessTree -RootPid $RootPid -RootCreationTicks $RootCreationTicks
    $buckets = @("app", "browser", "gpu", "renderer", "utility", "other", "total")
    $sample = [ordered]@{}
    foreach ($b in $buckets) {
        $sample[$b] = [ordered]@{
            private_ws_bytes     = 0.0
            private_commit_bytes = 0.0
            cpu_ms               = 0.0
            processes            = 0
        }
    }
    foreach ($node in $tree) {
        $m = $node.Metrics
        if (-not $m.Ok) { continue }
        $b = $node.Bucket
        $sample[$b].private_ws_bytes     += [double]$m.PrivateWorkingSetBytes
        $sample[$b].private_commit_bytes += [double]$m.PrivateCommitBytes
        $sample[$b].cpu_ms               += [double]$m.CpuMs
        $sample[$b].processes            += 1
        $sample["total"].private_ws_bytes     += [double]$m.PrivateWorkingSetBytes
        $sample["total"].private_commit_bytes += [double]$m.PrivateCommitBytes
        $sample["total"].cpu_ms               += [double]$m.CpuMs
        $sample["total"].processes            += 1
    }
    return $sample
}

function Measure-Scene {
    param(
        [int]$RootPid,
        [long]$RootCreationTicks,
        [int]$Settle,
        [int]$SampleSec,
        [int]$IntervalSec
    )
    if ($Settle -gt 0) { Start-Sleep -Seconds $Settle }
    $sw = [System.Diagnostics.Stopwatch]::StartNew()
    $samples = New-Object System.Collections.ArrayList
    while ($true) {
        $s = Measure-TreeSample -RootPid $RootPid -RootCreationTicks $RootCreationTicks
        if ($s["app"].processes -eq 0) { throw "Elsewhere process exited during sampling." }
        [void]$samples.Add($s)
        $remaining = $SampleSec - $sw.Elapsed.TotalSeconds
        if ($remaining -le 0.25) { break }
        $sleepSec = [Math]::Min($IntervalSec, $remaining)
        Start-Sleep -Milliseconds ([int][Math]::Ceiling($sleepSec * 1000))
    }
    $result = Get-SampleMedianByBucket -Samples @($samples)
    # Windows counts processor time since a process began: the scene is the last count less the first.
    foreach ($b in @($result.Keys)) {
        $used = $samples[$samples.Count - 1][$b].cpu_ms - $samples[0][$b].cpu_ms
        $result[$b].cpu_ms = [Math]::Round([Math]::Max(0, $used), 1)
    }
    return $result
}

function Stop-VerifiedTree {
    param(
        [int]$RootPid,
        [long]$RootCreationTicks
    )
    if ($RootPid -le 0 -or $RootCreationTicks -le 0) { return }
    $tree = Get-LiveProcessTree -RootPid $RootPid -RootCreationTicks $RootCreationTicks
    # Stop children first, then root, checking creation ticks again so PID reuse cannot hit another app.
    $ordered = @($tree | Sort-Object -Property @{ Expression = { $_.IsRoot }; Ascending = $true })
    foreach ($node in $ordered) {
        $now = [RamProbe.Win32]::Query($node.ProcessId)
        if ($now.CreationTicks -eq $node.CreationTicks) {
            Stop-Process -Id $node.ProcessId -Force -ErrorAction SilentlyContinue
        }
    }
}

function Write-IsolatedSettings {
    param([string]$RoamingDir, [string]$MemorySaver)
    $elsewhereDir = Join-Path $RoamingDir "Elsewhere"
    New-Item -ItemType Directory -Force -Path $elsewhereDir | Out-Null
    $prefsPath = Join-Path $elsewhereDir "sonari.json"
    # Field names from shell/shell-core/src/sonari/settings.rs and scripts/look.ps1:
    # welcomed, news_told, browser_sync, auto_update, memory_saver, pause_tabs, translate.offered. A
    # run is over before a tab sleeps.
    $json = @{
        settings = @{
            welcomed     = $true
            news_told    = "99.0.0"
            browser_sync = $false
            auto_update  = $false
            memory_saver = $MemorySaver
            pause_tabs   = $(if ($Paused) { "AfterOneMinute" } else { "Never" })
            translate    = @{ offered = $true }
        }
    } | ConvertTo-Json -Depth 10
    [System.IO.File]::WriteAllText($prefsPath, $json, [System.Text.UTF8Encoding]::new($false))
}

function Invoke-OneRun {
    param(
        [string]$ExePath,
        [string]$Role,
        [int]$Round,
        [string[]]$Plan,
        [hashtable]$Fixtures
    )
    $tempRoot = [System.IO.Path]::GetTempPath()
    $runDir = Join-Path $tempRoot ("elsewhere-ram-" + [guid]::NewGuid().ToString("N"))
    $roamingDir = Join-Path $runDir "roaming"
    $localDir = Join-Path $runDir "local"
    $server = $null
    $proc = $null
    $rootPid = 0
    $rootTicks = 0L

    try {
        New-Item -ItemType Directory -Force -Path $roamingDir, $localDir | Out-Null
        Write-IsolatedSettings -RoamingDir $roamingDir -MemorySaver $(if ($Role -eq "candidate" -and $CandidateSaver) { $CandidateSaver } else { $Saver })

        $server = Start-FixtureServer -Fixtures $Fixtures
        $urls = @()
        $expectedPages = @()
        for ($i = 0; $i -lt $Plan.Count; $i++) {
            $p = "/page/$i"
            $expectedPages += $p
            $urls += "$($server.BaseUrl)$p"
        }

        # Open tab 0 first so the window exists, then hand off remaining URLs in one launch via
        # show_links (together.rs / mod.rs): tab 1 activates and tabs 2..N open in bulk in the
        # background without a visit. Initial launch cannot do this because open_wanted activates
        # every command-line URL.
        $proc = Start-ChildWithProfile -ExePath $ExePath -Arguments @($urls[0]) -RoamingDir $roamingDir -LocalDir $localDir
        $rootPid = $proc.Id
        $rootTicks = [RamProbe.Win32]::Query($rootPid).CreationTicks
        if ($rootTicks -le 0) { throw "Could not read creation time for $Role process $rootPid." }

        $sw = [System.Diagnostics.Stopwatch]::StartNew()
        while (-not $proc.HasExited -and $sw.Elapsed.TotalSeconds -lt 30) {
            $proc.Refresh()
            if ($proc.MainWindowHandle -ne [IntPtr]::Zero) { break }
            Start-Sleep -Milliseconds 50
        }
        if ($proc.HasExited) { throw ("$Role exited early with 0x{0:X8}" -f $proc.ExitCode) }
        if ($proc.MainWindowHandle -eq [IntPtr]::Zero) { throw "$Role opened no window within 30 s." }

        if ($urls.Count -gt 1) {
            Start-Sleep -Seconds 2
            $bulkUrls = @($urls[1..($urls.Count - 1)])
            $helper = Start-ChildWithProfile -ExePath $ExePath -Arguments $bulkUrls -RoamingDir $roamingDir -LocalDir $localDir
            try { [void]$helper.WaitForExit(15000) } catch {}
        }

        $scenes = [ordered]@{}

        # Scene 1: bulk (tabs opened without visiting tabs 2..N).
        $scenes["bulk"] = Measure-Scene -RootPid $rootPid -RootCreationTicks $rootTicks -Settle $SettleSeconds -SampleSec $SampleSeconds -IntervalSec $SampleIntervalSeconds
        if ($scenes["bulk"]["total"].processes -le 1) {
            throw "No WebView2 engine processes found in the $Role process tree."
        }

        # Scene 2: visited (cycle through tabs with Ctrl+Tab, matching shortcuts.rs / mod.rs).
        if ($urls.Count -gt 1) {
            $proc.Refresh()
            [void][RamProbe.Win32]::SetForegroundWindow($proc.MainWindowHandle)
            Start-Sleep -Milliseconds 300
            # All of them, and three more: from the second tab to the fifth, which is a text. The one in
            # front is not paused, so it may be neither the scripted one nor the one that sends.
            for ($t = 0; $t -lt $urls.Count + $(if ($Paused) { 3 } else { 0 }); $t++) {
                [System.Windows.Forms.SendKeys]::SendWait("^{TAB}")
                Start-Sleep -Milliseconds 800
            }
        }
        $scenes["visited"] = Measure-Scene -RootPid $rootPid -RootCreationTicks $rootTicks -Settle $SettleSeconds -SampleSec $SampleSeconds -IntervalSec $SampleIntervalSeconds

        # Scene: paused (a minute in the back; the browser looks once a minute, and asks each first).
        $beats = [ordered]@{}
        if ($Paused) {
            Start-Sleep -Seconds 130
            $before = [int]$server.State["/beat"]
            $sent = [int]$server.State["/part"]
            $scenes["paused"] = Measure-Scene -RootPid $rootPid -RootCreationTicks $rootTicks -Settle 0 -SampleSec $SampleSeconds -IntervalSec $SampleIntervalSeconds
            $beats["paused"] = [int]$server.State["/beat"] - $before
            $beats["sent"] = [int]$server.State["/part"] - $sent
            $before = [int]$server.State["/beat"]
            # Looked at again, they go on: none may load a second time.
            [void][RamProbe.Win32]::SetForegroundWindow($proc.MainWindowHandle)
            Start-Sleep -Milliseconds 300
            for ($t = 0; $t -lt $urls.Count; $t++) {
                [System.Windows.Forms.SendKeys]::SendWait("^{TAB}")
                Start-Sleep -Milliseconds 800
            }
            Start-Sleep -Seconds 5
            $beats["after"] = [int]$server.State["/beat"] - $before
            Write-Host "  the scripted page ran $($beats["paused"]) times while paused, $($beats["after"]) times when looked at again; the one with a file sent $($beats["sent"]) parts meanwhile"
        }

        # What fills the screen, as a game does, hides the page in front; it is there again after it.
        if ($Paused -and $Role -eq "candidate") {
            $hidden = [int]$server.State["/told/hidden"]
            $game = Start-Process pwsh -PassThru -ArgumentList "-NoProfile", "-Command", "Add-Type -AssemblyName System.Windows.Forms; `$f = [System.Windows.Forms.Form]::new(); `$f.FormBorderStyle = 'None'; `$f.Bounds = [System.Windows.Forms.Screen]::PrimaryScreen.Bounds; `$f.StartPosition = 'Manual'; `$f.Add_Shown({ `$f.Activate() }); [void]`$f.ShowDialog()"
            try {
                Start-Sleep -Seconds 5
                $game.Refresh()
                [void][RamProbe.Win32]::SetForegroundWindow($game.MainWindowHandle)
                Start-Sleep -Seconds 185
                $during = Measure-Scene -RootPid $rootPid -RootCreationTicks $rootTicks -Settle 0 -SampleSec 10 -IntervalSec 5
                $beats["hidden_by_game"] = [int]$server.State["/told/hidden"] - $hidden
                $seen = [int]$server.State["/told/visible"]
            } finally {
                Stop-Process -Id $game.Id -Force -ErrorAction SilentlyContinue
            }
            Start-Sleep -Seconds 4
            $beats["seen_after_game"] = [int]$server.State["/told/visible"] - $seen
            Write-Host "  behind a game: $(Format-MiB $during["total"].private_ws_bytes) MiB, $($during["total"].cpu_ms) ms; the page was hidden $($beats["hidden_by_game"]) times and seen $($beats["seen_after_game"]) times after it"
        }

        # Scene 3: minimized.
        $proc.Refresh()
        [void][RamProbe.Win32]::ShowWindow($proc.MainWindowHandle, [RamProbe.Win32]::SW_MINIMIZE)
        $scenes["minimized"] = Measure-Scene -RootPid $rootPid -RootCreationTicks $rootTicks -Settle $SettleSeconds -SampleSec $SampleSeconds -IntervalSec $SampleIntervalSeconds

        $pageHits = @{}
        foreach ($k in $server.State.PageHits.Keys) { $pageHits[$k] = [int]$server.State.PageHits[$k] }
        $assetHits = @{}
        foreach ($k in $server.State.AssetHits.Keys) { $assetHits[$k] = [int]$server.State.AssetHits[$k] }
        $reloadFailures = Test-ReloadCounts -ExpectedPages $expectedPages -PageHits $pageHits -AssetHits $assetHits

        return [PSCustomObject]@{
            round           = $Round
            role            = $Role
            exe             = $ExePath
            scenes          = $scenes
            page_hits       = $pageHits
            beats           = $beats
            asset_hits      = $assetHits
            reload_failures = $reloadFailures
            server_error    = $server.State.Error
        }
    } finally {
        Stop-VerifiedTree -RootPid $rootPid -RootCreationTicks $rootTicks
        Stop-FixtureServer -Server $server
        Start-Sleep -Milliseconds 500
        if (Test-PathInsideRoot -CandidatePath $runDir -AllowedRoot $tempRoot -RequiredPrefix "elsewhere-ram-") {
            Remove-Item -LiteralPath $runDir -Recurse -Force -ErrorAction SilentlyContinue
        }
    }
}

function Format-MiB {
    param([double]$Bytes)
    return ("{0:N1}" -f ($Bytes / 1048576.0))
}

# --- Main ---
Initialize-NativeHelpers
Add-Type -AssemblyName System.Windows.Forms

$baselinePath = (Resolve-Path $Baseline).Path
$candidatePath = if (-not [string]::IsNullOrWhiteSpace($Candidate)) { (Resolve-Path $Candidate).Path } else { $null }
New-Item -ItemType Directory -Force -Path $Out | Out-Null
$outJson = Join-Path (Resolve-Path $Out).Path "ram.json"

$plan = Get-FixturePlan -TabCount $Tabs
$fixtures = New-FixtureContent -Plan $plan
$schedule = Get-RunSchedule -Runs $Runs -HasCandidate ([bool]$candidatePath)
$sceneNames = @("bulk", "visited") + $(if ($Paused) { @("paused") } else { @() }) + @("minimized")

$runResults = New-Object System.Collections.ArrayList
$failed = $false
$reloadErrors = New-Object System.Collections.ArrayList

foreach ($step in $schedule) {
    $exe = if ($step.Role -eq "baseline") { $baselinePath } else { $candidatePath }
    Write-Output "Run $($step.Round) ($($step.Role)): $exe"
    $res = Invoke-OneRun -ExePath $exe -Role $step.Role -Round $step.Round -Plan $plan -Fixtures $fixtures
    [void]$runResults.Add($res)
    if ($res.reload_failures.Count -gt 0) {
        $failed = $true
        foreach ($err in $res.reload_failures) {
            [void]$reloadErrors.Add("Round $($step.Round) ($($step.Role)): $err")
        }
    }
    if ($res.server_error) {
        $failed = $true
        [void]$reloadErrors.Add("Round $($step.Round) ($($step.Role)) server error: $($res.server_error)")
    }
}

$summary = [ordered]@{}
$rolesPresent = if ($candidatePath) { @("baseline", "candidate") } else { @("baseline") }
foreach ($role in $rolesPresent) {
    $roleRuns = @($runResults | Where-Object { $_.role -eq $role })
    $roleScenes = [ordered]@{}
    foreach ($sn in $sceneNames) {
        $sceneData = @($roleRuns | ForEach-Object { $_.scenes[$sn] })
        $roleScenes[$sn] = Get-SampleMedianByBucket -Samples $sceneData
    }
    $summary[$role] = $roleScenes
}

$comparison = [ordered]@{}
$flagged = $false
if ($candidatePath) {
    foreach ($sn in $sceneNames) {
        $b = $summary["baseline"][$sn]["total"]
        $c = $summary["candidate"][$sn]["total"]
        $wsCmp = Compare-SceneMetrics -BaselineBytes $b.private_ws_bytes -CandidateBytes $c.private_ws_bytes
        $cmCmp = Compare-SceneMetrics -BaselineBytes $b.private_commit_bytes -CandidateBytes $c.private_commit_bytes
        if ($wsCmp.flagged -or $cmCmp.flagged) { $flagged = $true }
        $comparison[$sn] = [ordered]@{
            private_ws     = $wsCmp
            private_commit = $cmCmp
        }
    }
}

$report = [ordered]@{
    generated_at    = (Get-Date).ToUniversalTime().ToString("o")
    runs            = $Runs
    tabs            = $Tabs
    saver           = $Saver
    paused          = [bool]$Paused
    candidate_saver = $(if ($CandidateSaver) { $CandidateSaver } else { $Saver })
    fixture_plan    = $plan
    settle_seconds  = $SettleSeconds
    sample_seconds  = $SampleSeconds
    scenes          = $sceneNames
    baseline        = $baselinePath
    candidate       = $candidatePath
    summary         = $summary
    comparison      = $comparison
    flagged_growth  = $flagged
    reload_errors   = @($reloadErrors)
    raw_runs        = @($runResults)
}
$reportJson = $report | ConvertTo-Json -Depth 12
[System.IO.File]::WriteAllText($outJson, $reportJson, [System.Text.UTF8Encoding]::new($false))

Write-Output ""
Write-Output "RAM summary (median private WS MiB / private commit MiB / CPU ms):"
foreach ($role in $rolesPresent) {
    Write-Output "[$role]"
    foreach ($sn in $sceneNames) {
        $s = $summary[$role][$sn]
        $line = "  {0,-10} total {1,6} / {2,6} MiB ({3,7:N0} ms) | app {4,5} | browser {5,5} | gpu {6,5} | renderer {7,5} | utility {8,5}" -f `
            $sn,
            (Format-MiB $s["total"].private_ws_bytes),
            (Format-MiB $s["total"].private_commit_bytes),
            $s["total"].cpu_ms,
            (Format-MiB $s["app"].private_ws_bytes),
            (Format-MiB $s["browser"].private_ws_bytes),
            (Format-MiB $s["gpu"].private_ws_bytes),
            (Format-MiB $s["renderer"].private_ws_bytes),
            (Format-MiB $s["utility"].private_ws_bytes)
        Write-Output $line
    }
}

if ($candidatePath) {
    Write-Output ""
    Write-Output "Comparison (flag when > +10% AND > +50 MiB):"
    foreach ($sn in $sceneNames) {
        $ws = $comparison[$sn]["private_ws"]
        $cm = $comparison[$sn]["private_commit"]
        $tag = if ($ws.flagged -or $cm.flagged) { "FLAGGED" } else { "ok" }
        Write-Output ("  {0,-10} WS {1:+0.0;-0.0;0.0} MiB ({2:+0.0;-0.0;0.0}%), Commit {3:+0.0;-0.0;0.0} MiB ({4:+0.0;-0.0;0.0}%) [{5}]" -f `
            $sn, $ws.delta_mib, $ws.delta_pct, $cm.delta_mib, $cm.delta_pct, $tag)
    }
}

if ($reloadErrors.Count -gt 0) {
    Write-Output ""
    Write-Output "Reload failures:"
    foreach ($err in $reloadErrors) { Write-Output "  - $err" }
}
Write-Output ""
Write-Output "Wrote $outJson"

if ($failed -or $flagged) { exit 1 }
exit 0
