#Requires -Version 5.1
param(
    [ValidateSet("16x9", "21x9", "4k_scaled")]
    [string]$Aspect = "16x9",
    [int]$Preset = 1,
    [switch]$ShowRoiWireframe,
    [switch]$DumpPresetsAndExit
)
$ErrorActionPreference = "Stop"

Add-Type -AssemblyName System.Windows.Forms
Add-Type -AssemblyName System.Drawing

if (-not ("Win32DpiHelper" -as [type])) {
    Add-Type -TypeDefinition @"
using System;
using System.Runtime.InteropServices;
public static class Win32DpiHelper {
    [DllImport("user32.dll")]
    public static extern bool SetProcessDPIAware();
}
"@
}
[Win32DpiHelper]::SetProcessDPIAware() | Out-Null

$RootDir  = Resolve-Path (Join-Path $PSScriptRoot "..")
$RoisFile = Join-Path $RootDir "config\rois.json"
$AugFile  = Join-Path $RootDir "data\aramhex\augments.json"

if (-not (Test-Path $RoisFile)) {
    throw "[FAIL] Missing config/rois.json at $RoisFile"
}
$Rois = [System.IO.File]::ReadAllText($RoisFile, [System.Text.Encoding]::UTF8) | ConvertFrom-Json

# Fallback CN names via pure ASCII Unicode escapes in case sync-data.ps1 has not run yet
function U([string]$Escaped) { return [regex]::Unescape($Escaped) }

$AugLookup = @{
    "1029" = @{ name = (U "\u865A\u5E7B\u6B66\u5668"); rarity = "gold" }
    "1134" = @{ name = (U "\u4EAE\u51FA\u4F60\u7684\u5251"); rarity = "prismatic" }
    "1037" = @{ name = (U "\u6025\u6551\u7528\u5177"); rarity = "silver" }
    "1004" = @{ name = (U "\u56DE\u5F52\u57FA\u672C\u529F"); rarity = "prismatic" }
    "1349" = @{ name = (U "\u7EC8\u6781\u5524\u9192"); rarity = "prismatic" }
    "1058" = @{ name = (U "\u79D8\u672F\u51B2\u62F3"); rarity = "prismatic" }
    "1404" = @{ name = (U "\u5C5E\u6027\uFF01"); rarity = "silver" }
    "1403" = @{ name = (U "\u5C5E\u6027\u53E0\u5C5E\u6027\uFF01"); rarity = "gold" }
    "1402" = @{ name = (U "\u5C5E\u6027\u53E0\u5C5E\u6027\u53E0\u5C5E\u6027\uFF01"); rarity = "prismatic" }
    "1015" = @{ name = (U "\u6B7B\u4EA1\u4E4B\u73AF"); rarity = "prismatic" }
    "1322" = @{ name = (U "\u7F6A\u6076\u5FEB\u611F"); rarity = "gold" }
    "3004" = @{ name = (U "\u7F6A\u6076\u5FEB\u611F\uFF01"); rarity = "gold" }
    "3086" = @{ name = (U "\u5C0F\u871C\u8702\uFF01\uFF01\uFF01"); rarity = "gold" }
}

if (Test-Path $AugFile) {
    $AugRaw = [System.IO.File]::ReadAllText($AugFile, [System.Text.Encoding]::UTF8) | ConvertFrom-Json
    $AugRaw.PSObject.Properties | ForEach-Object {
        $AugLookup[$_.Name] = @{ name = $_.Value.name; rarity = $_.Value.rarity }
    }
}

$Presets = @{
    0 = @{ label = "0: Idle Howling Abyss (No Augment Modal)"; layout = "none"; ids = @() }
    1 = @{ label = "1: 3-Card Pivot Offer (1029 / 1134 / 1037)"; layout = "cards_3"; ids = @("1029", "1134", "1037") }
    2 = @{ label = "2: 3-Card Anti-Trap Offer (1004 / 1349 / 1058)"; layout = "cards_3"; ids = @("1004", "1349", "1058") }
    3 = @{ label = "3: 4-Card Mayhem Offer (1404 / 1403 / 1402 / 1015)"; layout = "cards_4"; ids = @("1404", "1403", "1402", "1015") }
    4 = @{ label = "4: Punctuation Twins Stress Test (1322 vs 3004 vs 3086)"; layout = "cards_3"; ids = @("1322", "3004", "3086") }
}

function Get-TierColor([string]$Rarity) {
    switch ($Rarity) {
        "prismatic" { return [System.Drawing.Color]::FromArgb(255, 195, 110, 255) }
        "gold"      { return [System.Drawing.Color]::FromArgb(255, 235, 185, 65) }
        default     { return [System.Drawing.Color]::FromArgb(255, 175, 195, 210) }
    }
}

function Convert-NormRect($NormBox, [int]$WinW, [int]$WinH) {
    $VirtW = [Math]::Min([double]$WinW, [double]$WinH * 16.0 / 9.0)
    $OffX  = ([double]$WinW - $VirtW) / 2.0
    $Rx = [int][Math]::Round($OffX + [double]$NormBox.x * $VirtW)
    $Ry = [int][Math]::Round([double]$NormBox.y * $WinH)
    $Rw = [int][Math]::Round([double]$NormBox.w * $VirtW)
    $Rh = [int][Math]::Round([double]$NormBox.h * $WinH)
    return New-Object System.Drawing.Rectangle($Rx, $Ry, [Math]::Max(1, $Rw), [Math]::Max(1, $Rh))
}

function Render-TestBenchBitmap([int]$WinW, [int]$WinH, [int]$PresetIdx, [bool]$DrawWireframe) {
    $Bmp = New-Object System.Drawing.Bitmap($WinW, $WinH, [System.Drawing.Imaging.PixelFormat]::Format24bppRgb)
    $G = [System.Drawing.Graphics]::FromImage($Bmp)
    $G.SmoothingMode = [System.Drawing.Drawing2D.SmoothingMode]::AntiAlias
    $G.TextRenderingHint = [System.Drawing.Text.TextRenderingHint]::AntiAliasGridFit

    # Simulated Abyss background
    $BgBrush = New-Object System.Drawing.Drawing2D.LinearGradientBrush(
        (New-Object System.Drawing.Point(0, 0)),
        (New-Object System.Drawing.Point(0, $WinH)),
        [System.Drawing.Color]::FromArgb(255, 14, 24, 38),
        [System.Drawing.Color]::FromArgb(255, 22, 38, 54)
    )
    $G.FillRectangle($BgBrush, 0, 0, $WinW, $WinH)
    $BgBrush.Dispose()

    $State = $Presets[$PresetIdx]
    if ($State.layout -ne "none") {
        # Dim backdrop + gold Hextech header banner inside header_gate_box
        $DimBrush = New-Object System.Drawing.SolidBrush([System.Drawing.Color]::FromArgb(165, 6, 10, 18))
        $G.FillRectangle($DimBrush, 0, 0, $WinW, $WinH)
        $DimBrush.Dispose()

        $HeaderRect = Convert-NormRect $Rois.header_gate_box $WinW $WinH
        $HeaderBrush = New-Object System.Drawing.SolidBrush([System.Drawing.Color]::FromArgb(255, 205, 168, 92))
        $G.FillRectangle($HeaderBrush, $HeaderRect.X, $HeaderRect.Y, $HeaderRect.Width, [Math]::Max(6, [int]($HeaderRect.Height * 0.35)))
        $HeaderBrush.Dispose()

        $HeaderText = U "\u9009\u62E9\u4E00\u4E2A\u5F3A\u5316\u7B26\u6587"
        $HeaderFont = New-Object System.Drawing.Font("Microsoft YaHei UI", [Math]::Max(12, [int]($WinH * 0.020)), [System.Drawing.FontStyle]::Bold)
        $SfCenter = New-Object System.Drawing.StringFormat
        $SfCenter.Alignment = [System.Drawing.StringAlignment]::Center
        $SfCenter.LineAlignment = [System.Drawing.StringAlignment]::Far
        $GoldTextBrush = New-Object System.Drawing.SolidBrush([System.Drawing.Color]::FromArgb(255, 240, 225, 185))
        $G.DrawString($HeaderText, $HeaderFont, $GoldTextBrush, [System.Drawing.RectangleF]$HeaderRect, $SfCenter)
        $HeaderFont.Dispose()
        $GoldTextBrush.Dispose()

        $Slots = if ($State.layout -eq "cards_4") { $Rois.layouts.cards_4 } else { $Rois.layouts.cards_3 }
        for ($i = 0; $i -lt $Slots.Count; $i++) {
            $SlotDef = $Slots[$i]
            $AugId   = $State.ids[$i]
            $AugMeta = $AugLookup[$AugId]
            $TierCol = Get-TierColor $AugMeta.rarity

            $CardRect  = Convert-NormRect $SlotDef.card_box $WinW $WinH
            $TierRect  = Convert-NormRect $SlotDef.tier_box $WinW $WinH
            $IconRect  = Convert-NormRect $SlotDef.icon_box $WinW $WinH
            $TitleRect = Convert-NormRect $SlotDef.title_box $WinW $WinH

            $CardBg = New-Object System.Drawing.SolidBrush([System.Drawing.Color]::FromArgb(245, 16, 22, 32))
            $G.FillRectangle($CardBg, $CardRect)
            $CardBg.Dispose()

            $BorderPen = New-Object System.Drawing.Pen($TierCol, 4)
            $G.DrawRectangle($BorderPen, $CardRect)
            $BorderPen.Dispose()

            $TierFill = New-Object System.Drawing.SolidBrush($TierCol)
            $G.FillRectangle($TierFill, $TierRect)
            $TierFill.Dispose()

            $IconBg = New-Object System.Drawing.SolidBrush([System.Drawing.Color]::FromArgb(255, 28, 40, 58))
            $G.FillEllipse($IconBg, $IconRect)
            $IconBg.Dispose()
            $IconPen = New-Object System.Drawing.Pen($TierCol, 2)
            $G.DrawEllipse($IconPen, $IconRect)
            $IconPen.Dispose()

            # Card Title (centered inside title_box)
            $FontPx = if ($AugMeta.name.Length -ge 8) { [int]($WinH * 0.017) } else { [int]($WinH * 0.022) }
            $TitleFont = New-Object System.Drawing.Font("Microsoft YaHei UI", [Math]::Max(11, $FontPx), [System.Drawing.FontStyle]::Bold)
            $WhiteBrush = New-Object System.Drawing.SolidBrush([System.Drawing.Color]::FromArgb(255, 245, 246, 250))
            $SfMid = New-Object System.Drawing.StringFormat
            $SfMid.Alignment = [System.Drawing.StringAlignment]::Center
            $SfMid.LineAlignment = [System.Drawing.StringAlignment]::Center
            $G.DrawString($AugMeta.name, $TitleFont, $WhiteBrush, [System.Drawing.RectangleF]$TitleRect, $SfMid)

            $TitleFont.Dispose()
            $WhiteBrush.Dispose()
            $SfMid.Dispose()
        }
        $SfCenter.Dispose()
    }

    if ($DrawWireframe) {
        $PenCyan = New-Object System.Drawing.Pen([System.Drawing.Color]::Cyan, 2)
        foreach ($S in $Rois.layouts.cards_3) { $G.DrawRectangle($PenCyan, (Convert-NormRect $S.title_box $WinW $WinH)) }
        $PenCyan.Dispose()

        $PenOrange = New-Object System.Drawing.Pen([System.Drawing.Color]::Orange, 1)
        foreach ($S in $Rois.layouts.cards_4) { $G.DrawRectangle($PenOrange, (Convert-NormRect $S.title_box $WinW $WinH)) }
        $PenOrange.Dispose()
    }

    # Tiny non-interfering status bar at very top-left
    $InfoFont = New-Object System.Drawing.Font("Consolas", 10, [System.Drawing.FontStyle]::Regular)
    $InfoBrush = New-Object System.Drawing.SolidBrush([System.Drawing.Color]::FromArgb(200, 160, 210, 255))
    $G.DrawString("[HexTactics-TestBench ${WinW}x${WinH}] $($State.label) | Keys: [1-4] Offers [0] Idle [G] Wireframe [S] Save PNG [Esc] Quit", $InfoFont, $InfoBrush, 12, 10)
    $InfoFont.Dispose()
    $InfoBrush.Dispose()

    $G.Dispose()
    return $Bmp
}

if ($DumpPresetsAndExit) {
    $FixtureDir = Join-Path $RootDir "tests\fixtures"
    New-Item -ItemType Directory -Force -Path $FixtureDir | Out-Null

    $Matrix = @(
        @{ name = "fixture_1080p_3card_pivot.png";   w = 1920; h = 1080; preset = 1 },
        @{ name = "fixture_1080p_3card_trap.png";    w = 1920; h = 1080; preset = 2 },
        @{ name = "fixture_1080p_4card_mayhem.png";  w = 1920; h = 1080; preset = 3 },
        @{ name = "fixture_1080p_twins_punct.png";   w = 1920; h = 1080; preset = 4 },
        @{ name = "fixture_21x9_4card_ultrawide.png";w = 3440; h = 1440; preset = 3 },
        @{ name = "fixture_1080p_idle_battle.png";   w = 1920; h = 1080; preset = 0 }
    )

    foreach ($Item in $Matrix) {
        $OutFile = Join-Path $FixtureDir $Item.name
        $Bmp = Render-TestBenchBitmap $Item.w $Item.h $Item.preset $false
        $Bmp.Save($OutFile, [System.Drawing.Imaging.ImageFormat]::Png)
        $Bmp.Dispose()
        Write-Host "  [SAVED] $OutFile ($($Item.w)x$($Item.h))" -ForegroundColor Green
    }
    Write-Host "[PASS] Generated $($Matrix.Count) pixel-accurate test fixtures in $FixtureDir" -ForegroundColor Green
    exit 0
}

$ScreenBounds = [System.Windows.Forms.Screen]::PrimaryScreen.Bounds
switch ($Aspect) {
    "21x9"      { $WinW = [Math]::Min($ScreenBounds.Width, 2580); $WinH = [int][Math]::Round($WinW * 9.0 / 21.5) }
    "4k_scaled" { $WinW = $ScreenBounds.Width; $WinH = $ScreenBounds.Height }
    default     {
        if ($ScreenBounds.Width -ge 1920 -and $ScreenBounds.Height -ge 1080) {
            $WinW = 1600; $WinH = 900
        } else {
            $WinW = 1280; $WinH = 720
        }
    }
}

$script:CurrentPreset = if ($Presets.ContainsKey($Preset)) { $Preset } else { 1 }
$script:WireframeOn   = [bool]$ShowRoiWireframe

$Form = New-Object System.Windows.Forms.Form
$Form.Text = "HexTactics-CardTestBench"
$Form.FormBorderStyle = [System.Windows.Forms.FormBorderStyle]::None
$Form.StartPosition = [System.Windows.Forms.FormStartPosition]::CenterScreen
$Form.ClientSize = New-Object System.Drawing.Size($WinW, $WinH)
$Form.KeyPreview = $true

# Enable double buffering via reflection to prevent flicker
$PropDb = $Form.GetType().GetProperty("DoubleBuffered", [System.Reflection.BindingFlags]"Instance,NonPublic")
if ($PropDb) { $PropDb.SetValue($Form, $true, $null) }

$Form.Add_Paint({
    param($Sender, $EventArgs)
    $Bmp = Render-TestBenchBitmap $Sender.ClientSize.Width $Sender.ClientSize.Height $script:CurrentPreset $script:WireframeOn
    $EventArgs.Graphics.DrawImage($Bmp, 0, 0)
    $Bmp.Dispose()
})

$Form.Add_KeyDown({
    param($Sender, $EventArgs)
    switch ($EventArgs.KeyCode) {
        "D0"     { $script:CurrentPreset = 0; $Sender.Invalidate() }
        "D1"     { $script:CurrentPreset = 1; $Sender.Invalidate() }
        "D2"     { $script:CurrentPreset = 2; $Sender.Invalidate() }
        "D3"     { $script:CurrentPreset = 3; $Sender.Invalidate() }
        "D4"     { $script:CurrentPreset = 4; $Sender.Invalidate() }
        "G"      { $script:WireframeOn = -not $script:WireframeOn; $Sender.Invalidate() }
        "S"      {
            $ArtDir = Join-Path $RootDir "artifacts"
            New-Item -ItemType Directory -Force -Path $ArtDir | Out-Null
            $SnapPath = Join-Path $ArtDir ("testbench_preset_" + $script:CurrentPreset + ".png")
            $SnapBmp = Render-TestBenchBitmap $Sender.ClientSize.Width $Sender.ClientSize.Height $script:CurrentPreset $false
            $SnapBmp.Save($SnapPath, [System.Drawing.Imaging.ImageFormat]::Png)
            $SnapBmp.Dispose()
            Write-Host "[SAVED] $SnapPath" -ForegroundColor Green
        }
        "Escape" { $Sender.Close() }
    }
})

Write-Host "==> Launched HexTactics-CardTestBench (${WinW}x${WinH}). Use keys [1-4], [0], [G], [S], [Esc]." -ForegroundColor Cyan
[System.Windows.Forms.Application]::Run($Form)
