#Requires -Version 5.1
param(
    [string]$ImagePath = "",
    [ValidateSet("None", "TestBench", "LiveGame")]
    [string]$CaptureTarget = "None",
    [string]$SaveFixtureName = ""
)
$ErrorActionPreference = "Stop"

Add-Type -AssemblyName System.Drawing
Add-Type -AssemblyName System.Windows.Forms
Add-Type -AssemblyName System.Runtime.WindowsRuntime

if (-not ("SafeWindowRect" -as [type])) {
    Add-Type -TypeDefinition @"
using System;
using System.Runtime.InteropServices;
public static class SafeWindowRect {
    [StructLayout(LayoutKind.Sequential)]
    public struct RECT { public int Left; public int Top; public int Right; public int Bottom; }

    [DllImport("user32.dll")]
    public static extern bool SetProcessDPIAware();

    [DllImport("user32.dll", CharSet = CharSet.Unicode)]
    public static extern IntPtr FindWindowW(string lpClassName, string lpWindowName);

    [DllImport("user32.dll")]
    public static extern bool GetWindowRect(IntPtr hWnd, out RECT lpRect);

    [DllImport("dwmapi.dll")]
    public static extern int DwmGetWindowAttribute(IntPtr hwnd, int dwAttribute, out RECT pvAttribute, int cbAttribute);
}
"@
}
[SafeWindowRect]::SetProcessDPIAware() | Out-Null

$RootDir    = Resolve-Path (Join-Path $PSScriptRoot "..")
$RoisFile   = Join-Path $RootDir "config\rois.json"
$AugFile    = Join-Path $RootDir "data\aramhex\augments.json"
$ArtDir     = Join-Path $RootDir "artifacts"
New-Item -ItemType Directory -Force -Path $ArtDir | Out-Null

if (-not (Test-Path $RoisFile)) { throw "[FAIL] Missing config/rois.json" }
$Rois = [System.IO.File]::ReadAllText($RoisFile, [System.Text.Encoding]::UTF8) | ConvertFrom-Json

$AugList = @()
if (Test-Path $AugFile) {
    $AugRaw = [System.IO.File]::ReadAllText($AugFile, [System.Text.Encoding]::UTF8) | ConvertFrom-Json
    $AugRaw.PSObject.Properties | ForEach-Object {
        $AugList += [PSCustomObject]@{ id = $_.Name; name = $_.Value.name; rarity = $_.Value.rarity }
    }
} else {
    Write-Host "[WARN] data/aramhex/augments.json not found. Run scripts/sync-data.ps1 for full ID matching." -ForegroundColor Yellow
}

# WinRT OcrEngine setup (100% user-mode, zero admin)
$null = [Windows.Media.Ocr.OcrEngine, Windows.Media.Ocr, ContentType = WindowsRuntime]
$null = [Windows.Media.Ocr.OcrResult, Windows.Media.Ocr, ContentType = WindowsRuntime]
$null = [Windows.Globalization.Language, Windows.Foundation, ContentType = WindowsRuntime]
$null = [Windows.Graphics.Imaging.BitmapDecoder, Windows.Graphics.Imaging, ContentType = WindowsRuntime]
$null = [Windows.Graphics.Imaging.SoftwareBitmap, Windows.Graphics.Imaging, ContentType = WindowsRuntime]
$null = [Windows.Storage.Streams.InMemoryRandomAccessStream, Windows.Storage.Streams, ContentType = WindowsRuntime]

$AsTaskGeneric = ([System.WindowsRuntimeSystemExtensions].GetMethods() | Where-Object {
    $_.Name -eq 'AsTask' -and $_.GetParameters().Count -eq 1 -and $_.GetParameters()[0].ParameterType.Name -eq 'IAsyncOperation`1'
})[0]

function Await-WinRt($WinRtOp, [Type]$ResultType) {
    $NetTask = $AsTaskGeneric.MakeGenericMethod($ResultType).Invoke($null, @($WinRtOp))
    $NetTask.Wait(-1) | Out-Null
    return $NetTask.Result
}

$ZhLang = New-Object Windows.Globalization.Language("zh-CN")
if (-not [Windows.Media.Ocr.OcrEngine]::IsLanguageSupported($ZhLang)) {
    throw '[FAIL] Windows.Media.Ocr zh-CN language pack missing! Run in Admin PS: Add-WindowsCapability -Online -Name "Language.OCR~~~zh-CN~0.0.1.0"'
}
$OcrEngine = [Windows.Media.Ocr.OcrEngine]::TryCreateFromLanguage($ZhLang)

function Convert-NormRect($NormBox, [int]$WinW, [int]$WinH) {
    $VirtW = [Math]::Min([double]$WinW, [double]$WinH * 16.0 / 9.0)
    $OffX  = ([double]$WinW - $VirtW) / 2.0
    $Rx = [int][Math]::Max(0, [Math]::Round($OffX + [double]$NormBox.x * $VirtW))
    $Ry = [int][Math]::Max(0, [Math]::Round([double]$NormBox.y * $WinH))
    $Rw = [int][Math]::Min($WinW - $Rx, [Math]::Max(1, [Math]::Round([double]$NormBox.w * $VirtW)))
    $Rh = [int][Math]::Min($WinH - $Ry, [Math]::Max(1, [Math]::Round([double]$NormBox.h * $WinH)))
    return New-Object System.Drawing.Rectangle($Rx, $Ry, $Rw, $Rh)
}

function Get-AverageColor([System.Drawing.Bitmap]$Bmp, [System.Drawing.Rectangle]$Rect) {
    $R = 0L; $G = 0L; $B = 0L; $Cnt = 0L
    $StepX = [Math]::Max(1, [int]($Rect.Width / 24))
    $StepY = [Math]::Max(1, [int]($Rect.Height / 6))
    for ($y = $Rect.Y; $y -lt ($Rect.Y + $Rect.Height); $y += $StepY) {
        for ($x = $Rect.X; $x -lt ($Rect.X + $Rect.Width); $x += $StepX) {
            $Px = $Bmp.GetPixel($x, $y)
            $R += $Px.R; $G += $Px.G; $B += $Px.B; $Cnt++
        }
    }
    if ($Cnt -eq 0) { return @{ R = 0; G = 0; B = 0 } }
    return @{ R = [int]($R / $Cnt); G = [int]($G / $Cnt); B = [int]($B / $Cnt) }
}

function Classify-Tier($Rgb) {
    # Prismatic: strong purple/magenta dominance (B high, R medium-high, B > G + 25)
    if ($Rgb.B -ge 160 -and ($Rgb.B - $Rgb.G) -ge 35 -and $Rgb.R -ge 120) { return "prismatic" }
    # Gold: warm yellow-gold (R > G > B, R - B >= 60)
    if ($Rgb.R -ge 165 -and ($Rgb.R - $Rgb.B) -ge 65 -and $Rgb.G -ge 120) { return "gold" }
    # Silver: cool neutral/blue-gray high brightness
    if ($Rgb.R -ge 115 -and $Rgb.G -ge 125 -and $Rgb.B -ge 135) { return "silver" }
    return "unknown"
}

function Invoke-OcrOnCrop([System.Drawing.Bitmap]$SrcBmp, [System.Drawing.Rectangle]$CropRect) {
    # 2x bicubic upscale + 16px dark border dramatically boosts WinRT zh-CN OCR accuracy on punctuation
    $Pad = 16
    $UpW = $CropRect.Width * 2 + $Pad * 2
    $UpH = $CropRect.Height * 2 + $Pad * 2
    $UpBmp = New-Object System.Drawing.Bitmap($UpW, $UpH, [System.Drawing.Imaging.PixelFormat]::Format32bppArgb)
    $G = [System.Drawing.Graphics]::FromImage($UpBmp)
    $G.Clear([System.Drawing.Color]::FromArgb(255, 16, 22, 32))
    $G.InterpolationMode = [System.Drawing.Drawing2D.InterpolationMode]::HighQualityBicubic
    $DestRect = New-Object System.Drawing.Rectangle($Pad, $Pad, ($CropRect.Width * 2), ($CropRect.Height * 2))
    $G.DrawImage($SrcBmp, $DestRect, $CropRect, [System.Drawing.GraphicsUnit]::Pixel)
    $G.Dispose()

    $WinRtStream = New-Object Windows.Storage.Streams.InMemoryRandomAccessStream
    $NetStream = [System.IO.WindowsRuntimeStreamExtensions]::AsStreamForWrite($WinRtStream)
    $UpBmp.Save($NetStream, [System.Drawing.Imaging.ImageFormat]::Png)
    $NetStream.Flush()
    $UpBmp.Dispose()
    $WinRtStream.Seek(0)

    $Decoder = Await-WinRt ([Windows.Graphics.Imaging.BitmapDecoder]::CreateAsync($WinRtStream)) ([Windows.Graphics.Imaging.BitmapDecoder])
    $SoftBmp = Await-WinRt ($Decoder.GetSoftwareBitmapAsync()) ([Windows.Graphics.Imaging.SoftwareBitmap])
    $OcrRes  = Await-WinRt ($OcrEngine.RecognizeAsync($SoftBmp)) ([Windows.Media.Ocr.OcrResult])
    $WinRtStream.Dispose()

    # Strip CJK inter-character spaces inserted by Windows.Media.Ocr, normalize '!' -> fullwidth '\uFF01'
    $Clean = ($OcrRes.Text -replace '\s+', '') -replace '!', [regex]::Unescape('\uFF01')
    return $Clean
}

function Get-EditDistance([string]$A, [string]$B) {
    $N = $A.Length; $M = $B.Length
    if ($N -eq 0) { return $M }
    if ($M -eq 0) { return $N }
    $Dp = New-Object 'int[,]' ($N + 1), ($M + 1)
    for ($i = 0; $i -le $N; $i++) { $Dp[$i, 0] = $i }
    for ($j = 0; $j -le $M; $j++) { $Dp[0, $j] = $j }
    for ($i = 1; $i -le $N; $i++) {
        for ($j = 1; $j -le $M; $j++) {
            $Cost = if ($A[$i - 1] -eq $B[$j - 1]) { 0 } else { 1 }
            $Del  = $Dp[($i - 1), $j] + 1
            $Ins  = $Dp[$i, ($j - 1)] + 1
            $Sub  = $Dp[($i - 1), ($j - 1)] + $Cost
            $Dp[$i, $j] = [Math]::Min($Del, [Math]::Min($Ins, $Sub))
        }
    }
    return $Dp[$N, $M]
}

function Match-Augment([string]$OcrClean, [string]$DetectedTier) {
    if ($OcrClean.Length -eq 0 -or $AugList.Count -eq 0) { return $null }
    $Best = $null
    $BestScore = 9999.0
    foreach ($Entry in $AugList) {
        $Dist = [double](Get-EditDistance $OcrClean $Entry.name)
        # Penalize tier mismatch slightly unless tier is unknown, and strongly preserve exclamation count
        $TierPenalty = if ($DetectedTier -ne "unknown" -and $Entry.rarity -ne $DetectedTier) { 1.5 } else { 0.0 }
        $BangOcr = ($OcrClean.ToCharArray() | Where-Object { $_ -eq [char]0xFF01 }).Count
        $BangRef = ($Entry.name.ToCharArray() | Where-Object { $_ -eq [char]0xFF01 }).Count
        $BangPenalty = [Math]::Abs($BangOcr - $BangRef) * 1.25
        $TotalCost = $Dist + $TierPenalty + $BangPenalty
        if ($TotalCost -lt $BestScore) {
            $BestScore = $TotalCost
            $Best = [PSCustomObject]@{
                id     = $Entry.id
                name   = $Entry.name
                rarity = $Entry.rarity
                cost   = [Math]::Round($TotalCost, 2)
            }
        }
    }
    if ($Best -and $Best.cost -le ([Math]::Max(2.0, $Best.name.Length * 0.45))) {
        return $Best
    }
    return $null
}

# Step 1: Acquire Frame (from ImagePath OR safe desktop window screen rect)
$FrameBmp = $null
if ($ImagePath -ne "") {
    if (-not (Test-Path $ImagePath)) { throw "[FAIL] ImagePath not found: $ImagePath" }
    $TmpImg = [System.Drawing.Image]::FromFile((Resolve-Path $ImagePath).Path)
    $FrameBmp = New-Object System.Drawing.Bitmap($TmpImg)
    $TmpImg.Dispose()
    Write-Host "==> Loaded image fixture: $ImagePath ($($FrameBmp.Width)x$($FrameBmp.Height))" -ForegroundColor Cyan
} elseif ($CaptureTarget -ne "None") {
    $Hwnd = [IntPtr]::Zero
    if ($CaptureTarget -eq "TestBench") {
        $Hwnd = [SafeWindowRect]::FindWindowW($null, "HexTactics-CardTestBench")
    } else {
        $Hwnd = [SafeWindowRect]::FindWindowW("RiotWindowClass", $null)
        if ($Hwnd -eq [IntPtr]::Zero) {
            $Hwnd = [SafeWindowRect]::FindWindowW($null, "League of Legends (TM) Client")
        }
    }
    if ($Hwnd -eq [IntPtr]::Zero) {
        throw "[FAIL] Target window [$CaptureTarget] not found. Launch open-card-testbench.ps1 or enter a match first."
    }
    $Rect = New-Object SafeWindowRect+RECT
    $Hr = [SafeWindowRect]::DwmGetWindowAttribute($Hwnd, 9, [ref]$Rect, [System.Runtime.InteropServices.Marshal]::SizeOf($Rect))
    if ($Hr -ne 0) {
        [SafeWindowRect]::GetWindowRect($Hwnd, [ref]$Rect) | Out-Null
    }
    $W = $Rect.Right - $Rect.Left
    $H = $Rect.Bottom - $Rect.Top
    if ($W -le 100 -or $H -le 100) { throw "[FAIL] Window rect invalid or minimized (${W}x${H})." }

    $FrameBmp = New-Object System.Drawing.Bitmap($W, $H, [System.Drawing.Imaging.PixelFormat]::Format24bppRgb)
    $CapG = [System.Drawing.Graphics]::FromImage($FrameBmp)
    $CapG.CopyFromScreen($Rect.Left, $Rect.Top, 0, 0, (New-Object System.Drawing.Size($W, $H)))
    $CapG.Dispose()
    Write-Host "==> Captured [$CaptureTarget] window frame: ${W}x${H} at ($($Rect.Left), $($Rect.Top))" -ForegroundColor Cyan
} else {
    throw "[FAIL] Specify either -ImagePath <file.png> or -CaptureTarget TestBench|LiveGame"
}

$Stamp = Get-Date -Format "yyyyMMdd_HHmmss"
$RawOut = Join-Path $ArtDir "roi_debug_${Stamp}_raw.png"
$AnnOut = Join-Path $ArtDir "roi_debug_${Stamp}_annotated.png"
$FrameBmp.Save($RawOut, [System.Drawing.Imaging.ImageFormat]::Png)

if ($SaveFixtureName -ne "") {
    $FixDir = Join-Path $RootDir "tests\fixtures"
    New-Item -ItemType Directory -Force -Path $FixDir | Out-Null
    $FixPath = Join-Path $FixDir (($SaveFixtureName -replace '\.png$', '') + ".png")
    $FrameBmp.Save($FixPath, [System.Drawing.Imaging.ImageFormat]::Png)
    Write-Host "  [FIXTURE] Saved clean test fixture -> $FixPath" -ForegroundColor Green
}

# Step 2: Idle Header Gate + Auto-Detect 3-Card vs 4-Card Layout + OCR Benchmark
$SwTotal = [System.Diagnostics.Stopwatch]::StartNew()
$WinW = $FrameBmp.Width
$WinH = $FrameBmp.Height

$HeaderRect = Convert-NormRect $Rois.header_gate_box $WinW $WinH
$HeaderOcr  = Invoke-OcrOnCrop $FrameBmp $HeaderRect
Write-Host "  [GATE] Header Box ${HeaderRect} -> OCR: '$HeaderOcr'" -ForegroundColor DarkCyan

$BestLayoutName = "none"
$BestCards = @()

foreach ($LayoutKey in @("cards_3", "cards_4")) {
    $Slots = $Rois.layouts.$LayoutKey
    $CandidateHits = @()
    $ValidCount = 0
    foreach ($Slot in $Slots) {
        $SwCard = [System.Diagnostics.Stopwatch]::StartNew()
        $TierRect  = Convert-NormRect $Slot.tier_box $WinW $WinH
        $TitleRect = Convert-NormRect $Slot.title_box $WinW $WinH
        $AvgRgb    = Get-AverageColor $FrameBmp $TierRect
        $Tier      = Classify-Tier $AvgRgb
        $Text      = Invoke-OcrOnCrop $FrameBmp $TitleRect
        $Matched   = Match-Augment $Text $Tier
        $SwCard.Stop()

        if ($Matched -or $Text.Length -ge 2) { $ValidCount++ }
        $CandidateHits += [PSCustomObject]@{
            slot       = $Slot.slot
            tier       = $Tier
            rgb        = "$($AvgRgb.R),$($AvgRgb.G),$($AvgRgb.B)"
            ocr_text   = $Text
            matched_id = if ($Matched) { $Matched.id } else { "-" }
            matched_nm = if ($Matched) { $Matched.name } else { "(unmatched)" }
            latency_ms = [Math]::Round($SwCard.Elapsed.TotalMilliseconds, 1)
        }
    }
    if ($ValidCount -eq $Slots.Count) {
        $BestLayoutName = $LayoutKey
        $BestCards = $CandidateHits
        if ($LayoutKey -eq "cards_4") { break }
    } elseif ($ValidCount -gt $BestCards.Count) {
        $BestLayoutName = "$LayoutKey (partial)"
        $BestCards = $CandidateHits
    }
}
$SwTotal.Stop()

# Step 3: Draw Annotated Debug Image (16:9 safe frame + 3-card cyan + 4-card gold + HUD yellow)
$AnnBmp = New-Object System.Drawing.Bitmap($FrameBmp)
$G = [System.Drawing.Graphics]::FromImage($AnnBmp)
$VirtRect = Convert-NormRect ([PSCustomObject]@{ x = 0.0; y = 0.0; w = 1.0; h = 1.0 }) $WinW $WinH

$PenSafe = New-Object System.Drawing.Pen([System.Drawing.Color]::Lime, 2)
$G.DrawRectangle($PenSafe, $VirtRect)
$G.DrawRectangle($PenSafe, $HeaderRect)
$PenSafe.Dispose()

$Pen3 = New-Object System.Drawing.Pen([System.Drawing.Color]::Cyan, 2)
foreach ($S in $Rois.layouts.cards_3) {
    $G.DrawRectangle($Pen3, (Convert-NormRect $S.title_box $WinW $WinH))
    $G.DrawRectangle($Pen3, (Convert-NormRect $S.tier_box $WinW $WinH))
}
$Pen3.Dispose()

$Pen4 = New-Object System.Drawing.Pen([System.Drawing.Color]::Gold, 2)
foreach ($S in $Rois.layouts.cards_4) {
    $G.DrawRectangle($Pen4, (Convert-NormRect $S.title_box $WinW $WinH))
}
$Pen4.Dispose()

$PenHud = New-Object System.Drawing.Pen([System.Drawing.Color]::Yellow, 2)
foreach ($HSlot in $Rois.owned_hud_slots) {
    $G.DrawRectangle($PenHud, (Convert-NormRect $HSlot $WinW $WinH))
}
$PenHud.Dispose()

$G.Dispose()
$AnnBmp.Save($AnnOut, [System.Drawing.Imaging.ImageFormat]::Png)
$AnnBmp.Dispose()
$FrameBmp.Dispose()

Write-Host ""
Write-Host "==> Vision + WinRT OCR Result (Layout: $BestLayoutName | Total: $([Math]::Round($SwTotal.Elapsed.TotalMilliseconds, 1)) ms)" -ForegroundColor Green
if ($BestCards.Count -eq 0) {
    Write-Host "  [IDLE] No augment cards detected on screen (Idle gate passed)." -ForegroundColor Yellow
} else {
    foreach ($C in $BestCards) {
        Write-Host ("  Slot #{0} | Tier: {1,-9} (RGB {2}) | OCR: '{3}' -> ID [{4}] {5} ({6} ms)" -f $C.slot, $C.tier, $C.rgb, $C.ocr_text, $C.matched_id, $C.matched_nm, $C.latency_ms) -ForegroundColor White
    }
}
Write-Host "  [DEBUG PNG] Annotated ROI boxes -> $AnnOut" -ForegroundColor Cyan
exit 0
