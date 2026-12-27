<#
.SYNOPSIS
    Builds what a release of Elsewhere has.

.DESCRIPTION
    Into `dist/elsewhere-<version>/`:

      Elsewhere-Setup.exe     the installer (NSIS), what people download
      elsewhere.exe           the program alone: what Elsewhere updates itself with
      elsewhere-update.json   what this version is: Elsewhere looks for it in the latest release
      SHA256SUMS.txt          of the two programs

    The version is the one in `shell/sonari-bin/Cargo.toml`. The release is named `v<version>`, and
    the files keep these names: Elsewhere finds them by them.

    Releases are signed only when `update-key.txt` has a key (`scripts/update-key.ps1` makes one). The
    private half is then read from the environment variable ELSEWHERE_UPDATE_KEY.

.EXAMPLE
    .\scripts\package.ps1 -Program target\release\elsewhere.exe
#>
[CmdletBinding()]
param(
    # Refuses to go on when the code has another one.
    [string]$Version = "",
    [string]$OutputDir = "dist",
    # The commit it is built from, for the source code's address.
    [string]$Commit = "",
    # A program built before, instead of building it.
    [string]$Program = "",
    # Another name makes an installer to try beside the real one.
    [string]$Name = "Elsewhere",
    [string]$MakeNsis = ""
)

$ErrorActionPreference = "Stop"
Set-StrictMode -Version Latest

$repo = (Resolve-Path (Join-Path $PSScriptRoot "..")).Path
$plain = New-Object System.Text.UTF8Encoding $false

function ConvertFrom-Hex([string]$Text) {
    $Text = $Text.Trim()
    if ($Text.Length % 2 -or $Text -notmatch '^[0-9a-fA-F]+$') { throw "Not a key: it is not hexadecimal." }
    [byte[]]@(for ($i = 0; $i -lt $Text.Length; $i += 2) { [Convert]::ToByte($Text.Substring($i, 2), 16) })
}

function ConvertTo-Hex([byte[]]$Bytes) {
    -join ($Bytes | ForEach-Object { $_.ToString("x2") })
}

function Get-Sum([string]$Path) {
    (Get-FileHash $Path -Algorithm SHA256).Hash.ToLowerInvariant()
}

# The libraries that are inside the program, each with the license files it comes with.
function Get-Licenses {
    $names = @(& cargo tree --locked -p sonari-bin -e normal --target x86_64-pc-windows-msvc --prefix none --format "{p}") |
        ForEach-Object { ($_ -split " ")[0..1] -join " " } | Sort-Object -Unique
    if ($LASTEXITCODE -or -not $names) { throw "cargo tree failed ($LASTEXITCODE)" }
    $about = (& cargo metadata --locked --format-version 1 --filter-platform x86_64-pc-windows-msvc) | ConvertFrom-Json
    $line = "=" * 80
    $all = foreach ($one in $about.packages | Where-Object { $_.source -and "$($_.name) v$($_.version)" -in $names } | Sort-Object name, version) {
        "$line`n$($one.name) $($one.version)`n$($one.license)`n$($one.repository)`n$line`n"
        $files = @(Get-ChildItem (Split-Path $one.manifest_path) -File | Where-Object { $_.Name -match '^(LICEN[CS]E|COPYING|COPYRIGHT|NOTICE|UNLICENSE)' })
        foreach ($file in $files) { [System.IO.File]::ReadAllText($file.FullName).Trim() + "`n" }
    }
    if (-not $all) { throw "No library was found: the licenses would be missing." }
    ($all -join "`n").Replace("`r`n", "`n").Replace("`n", "`r`n")
}

# The picture beside the installer's first and last page: Elsewhere's icon on its own soft sky.
function New-SidePicture([string]$Icon, [string]$Path) {
    Add-Type -AssemblyName System.Drawing
    $ico = [System.IO.File]::ReadAllBytes($Icon)
    $best = 0; $offset = 0; $length = 0
    for ($n = 0; $n -lt [BitConverter]::ToUInt16($ico, 4); $n++) {
        $at = 6 + 16 * $n
        $side = if ($ico[$at]) { [int]$ico[$at] } else { 256 }
        if ($side -gt $best) {
            $best = $side
            $length = [BitConverter]::ToInt32($ico, $at + 8)
            $offset = [BitConverter]::ToInt32($ico, $at + 12)
        }
    }
    $stream = New-Object System.IO.MemoryStream (, [byte[]]$ico[$offset..($offset + $length - 1)])
    $mark = [System.Drawing.Image]::FromStream($stream)
    $sheet = New-Object System.Drawing.Bitmap 328, 628, ([System.Drawing.Imaging.PixelFormat]::Format24bppRgb)
    $g = [System.Drawing.Graphics]::FromImage($sheet)
    try {
        $all = New-Object System.Drawing.Rectangle 0, 0, 328, 628
        $sky = New-Object System.Drawing.Drawing2D.LinearGradientBrush $all, ([System.Drawing.Color]::FromArgb(222, 238, 255)), ([System.Drawing.Color]::FromArgb(150, 196, 250)), 90
        $g.FillRectangle($sky, $all)
        $g.InterpolationMode = [System.Drawing.Drawing2D.InterpolationMode]::HighQualityBicubic
        $g.PixelOffsetMode = [System.Drawing.Drawing2D.PixelOffsetMode]::HighQuality
        $g.DrawImage($mark, 64, 200, 200, 200)
        $sheet.Save($Path, [System.Drawing.Imaging.ImageFormat]::Bmp)
    } finally {
        $g.Dispose(); $sheet.Dispose(); $mark.Dispose()
    }
}

Push-Location $repo
try {
    $manifest = Get-Content "shell\sonari-bin\Cargo.toml" -Raw
    if ($manifest -notmatch '(?m)^version\s*=\s*"(\d+\.\d+\.\d+)"') { throw "No version in shell/sonari-bin/Cargo.toml" }
    $here = $Matches[1]
    if ($Version -and $Version.TrimStart("v") -ne $here) {
        throw "The code is version $here, not $Version. Elsewhere would look for the update again forever: change shell/sonari-bin/Cargo.toml first."
    }

    # Everything the signature needs is looked at before the long part.
    $secret = $null
    $public = @(Get-Content "shell\platform-windows\src\sonari\update-key.txt" | Where-Object { $_.Trim() -and -not $_.StartsWith("#") })
    if ($public.Count) {
        if (-not $env:ELSEWHERE_UPDATE_KEY) { throw "ELSEWHERE_UPDATE_KEY has no private key." }
        $secret = ConvertFrom-Hex $env:ELSEWHERE_UPDATE_KEY
        if ($secret.Length -ne 96) { throw "ELSEWHERE_UPDATE_KEY is not a key of scripts\update-key.ps1." }
        if ((ConvertTo-Hex $secret[0..63]) -ne $public[0].Trim()) { throw "ELSEWHERE_UPDATE_KEY is not the other half of the key Elsewhere has: nobody could update." }
    }

    if (-not $MakeNsis) {
        $places = @(
            (Get-Command makensis -ErrorAction SilentlyContinue | Select-Object -First 1 -ExpandProperty Source),
            "${env:ProgramFiles(x86)}\NSIS\makensis.exe",
            "$env:LOCALAPPDATA\tauri\NSIS\makensis.exe"
        )
        $MakeNsis = $places | Where-Object { $_ -and (Test-Path $_) } | Select-Object -First 1
        if (-not $MakeNsis) { throw "NSIS 3 is not installed (https://nsis.sourceforge.io)." }
    }

    if (-not $Program) {
        $flags, $trial = $env:RUSTFLAGS, $env:SONARI_UPDATE_TRIAL
        try {
            # The C runtime goes inside, so that no Visual C++ package is needed.
            $env:RUSTFLAGS = "$flags -C target-feature=+crt-static".Trim()
            # A build to try updating with trusts another key.
            $env:SONARI_UPDATE_TRIAL = $null
            & cargo build --release --locked -p sonari-bin
            if ($LASTEXITCODE) { throw "cargo build failed ($LASTEXITCODE)" }
        } finally {
            $env:RUSTFLAGS, $env:SONARI_UPDATE_TRIAL = $flags, $trial
        }
        $targets = if ($env:CARGO_TARGET_DIR) { $env:CARGO_TARGET_DIR } else { "target" }
        $Program = Join-Path $targets "release\elsewhere.exe"
    }
    $built = (Get-Item $Program).VersionInfo.FileVersion
    if ($built -ne $here) { throw "$Program is version $built, not $here." }

    $out = Join-Path ($ExecutionContext.SessionState.Path.GetUnresolvedProviderPathFromPSPath($OutputDir)) "elsewhere-$here"
    $stage = Join-Path $out "stage"
    if (Test-Path $stage) { Remove-Item $stage -Recurse -Force }
    New-Item -ItemType Directory -Force $stage | Out-Null

    if (-not $Commit) { $Commit = (& git rev-parse HEAD).Trim() }
    $about = @(
        "Elsewhere $here",
        "",
        "Elsewhere is a changed version of Sonari by trymakos (https://github.com/trymakos/sonari), and free software under the GNU General Public License, version 3 (LICENSE.txt).",
        "Its source code: https://github.com/Affan0786isOP/elsewhere/tree/$Commit",
        "",
        "Trackers and ads are recognized with EasyPrivacy and EasyList, by the EasyList authors",
        "(https://easylist.to), with the uBlock filters, by Raymond Hill and the uBlock Origin",
        "contributors (https://github.com/uBlockOrigin/uAssets), and with the AdGuard",
        "Spanish/Portuguese filter (https://github.com/AdguardTeam/AdguardFilters). The page scripts",
        "and stand-ins they name are uBlock Origin's (https://github.com/gorhill/uBlock). All of them",
        "are under the GNU General Public License, version 3, or later where they say so.",
        "Pages are translated with the translator of Firefox, by Mozilla and the Bergamot Project",
        "(https://github.com/mozilla/translations), under the Mozilla Public License 2.0",
        "(https://www.mozilla.org/MPL/2.0/). Its source code is at that address.",
        "The Web Inspector is WebKit's (https://webkit.org): LICENSE-WebInspector.txt.",
        "The letters are Mako iPanema, made from Inter (LICENSE-MakoiPanema.txt).",
        "The icons are Cupertino Icons (LICENSE-CupertinoIcons.txt).",
        "The photographs that tell what is new are from Unsplash (https://unsplash.com/license).",
        "The libraries inside the program, with their licenses, are in LICENSES.txt."
    )
    Copy-Item $Program (Join-Path $stage "elsewhere.exe")
    Copy-Item "LICENSE" (Join-Path $stage "LICENSE.txt")
    Copy-Item "crates\mako-ui\assets\cupertino\LICENSE" (Join-Path $stage "LICENSE-CupertinoIcons.txt")
    Copy-Item "crates\mako-ui\assets\ipanema\OFL.txt" (Join-Path $stage "LICENSE-MakoiPanema.txt")
    Copy-Item "shell\platform-windows\src\sonari\inspector\NOTICES.txt" (Join-Path $stage "LICENSE-WebInspector.txt")
    [System.IO.File]::WriteAllText((Join-Path $stage "SOURCE.txt"), ($about -join "`r`n") + "`r`n", $plain)
    [System.IO.File]::WriteAllText((Join-Path $stage "LICENSES.txt"), (Get-Licenses), $plain)

    $icon = Join-Path $repo "shell\sonari-bin\assets\elsewhere.ico"
    $side = Join-Path $out "side.bmp"
    New-SidePicture $icon $side
    $setup = Join-Path $out ("{0}-Setup.exe" -f $Name.Replace(" ", "-"))
    & $MakeNsis /V2 /INPUTCHARSET UTF8 "/DVERSION=$here" "/DNAME=$Name" "/DSTAGE=$stage" "/DICON=$icon" "/DSIDE=$side" "/DOUT=$setup" (Join-Path $repo "installer\elsewhere.nsi")
    if ($LASTEXITCODE) { throw "makensis failed ($LASTEXITCODE)" }
    Remove-Item $side

    $alone = Join-Path $out "elsewhere.exe"
    Move-Item (Join-Path $stage "elsewhere.exe") $alone -Force
    Remove-Item $stage -Recurse -Force
    $sums = foreach ($file in $setup, $alone) { "$(Get-Sum $file)  $(Split-Path $file -Leaf)" }
    [System.IO.File]::WriteAllText((Join-Path $out "SHA256SUMS.txt"), ($sums -join "`n") + "`n", $plain)

    $update = Join-Path $out "elsewhere-update.json"
    if (Test-Path $update) { Remove-Item $update }
    $size = (Get-Item $alone).Length
    $sum = Get-Sum $alone
    $says = [ordered]@{ version = $here; file = "elsewhere.exe"; size = $size; sha256 = $sum }
    if ($secret) {
        # Exactly what `Manifest::signed_text` says in shell-core/src/sonari/update.rs.
        $said = "sonari-update`n$here`nelsewhere.exe`n$size`n$sum`n"
        $sha = [System.Security.Cryptography.SHA256]::Create()
        $hash = $sha.ComputeHash($plain.GetBytes($said))
        # BCRYPT_ECCKEY_BLOB of a private P-256 key: "ECS2", the length of a number, x, y and d.
        $blob = [byte[]]([System.Text.Encoding]::ASCII.GetBytes("ECS2") + [BitConverter]::GetBytes([uint32]32) + $secret)
        $key = [System.Security.Cryptography.CngKey]::Import($blob, [System.Security.Cryptography.CngKeyBlobFormat]::EccPrivateBlob)
        $signer = New-Object System.Security.Cryptography.ECDsaCng $key
        try {
            $signature = $signer.SignHash($hash)
            if (-not $signer.VerifyHash($hash, $signature)) { throw "The signature does not hold." }
        } finally {
            $signer.Dispose(); $key.Dispose(); $sha.Dispose()
        }
        $says.signature = ConvertTo-Hex $signature
    }
    [System.IO.File]::WriteAllText($update, ($says | ConvertTo-Json) + "`n", $plain)
    Get-ChildItem $out | Select-Object Name, Length | Format-Table | Out-String | Write-Host
    Write-Host "In $out"
} finally {
    Pop-Location
}
