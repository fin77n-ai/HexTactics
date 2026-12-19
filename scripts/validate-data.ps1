#Requires -Version 5.1
param(
    [switch]$UpdateRecipes
)
$ErrorActionPreference = "Stop"

$RootDir    = Resolve-Path (Join-Path $PSScriptRoot "..")
$AugFile    = Join-Path $RootDir "data\aramhex\augments.json"
$HeroesFile = Join-Path $RootDir "data\aramhex\heroes.json"
$ItemFile   = Join-Path $RootDir "data\aramhex\item_metadata.json"
$RecipeOut  = Join-Path $RootDir "data\aramhex\item_recipes.json"
$TracksFile = Join-Path $RootDir "data\comp_tracks.json"
$RoisFile   = Join-Path $RootDir "config\rois.json"
$ForbiddenAramFile = Join-Path $RootDir "data\opgg\aram_champions.json"
$MayhemFile        = Join-Path $RootDir "data\opgg\mayhem_champions.json"

if (-not (Test-Path $AugFile) -or -not (Test-Path $ItemFile)) {
    throw "[FAIL] Base dataset missing ($AugFile). Run scripts/sync-data.ps1 first."
}

$Augments = [System.IO.File]::ReadAllText($AugFile, [System.Text.Encoding]::UTF8) | ConvertFrom-Json
$ItemsRaw = [System.IO.File]::ReadAllText($ItemFile, [System.Text.Encoding]::UTF8) | ConvertFrom-Json

$ValidAugIds = @{}
$Augments.PSObject.Properties | ForEach-Object { $ValidAugIds[$_.Name] = $_.Value.name }

$ValidItemIds = @{}
$ItemTotals   = @{}
$ReverseFrom  = @{}

$ItemProps = if ($ItemsRaw.PSObject.Properties["items"]) { $ItemsRaw.items.PSObject.Properties } else { $ItemsRaw.PSObject.Properties }
foreach ($Prop in $ItemProps) {
    $Id = "$($Prop.Name)"
    $ValidItemIds[$Id] = $Prop.Value.name
    $ItemTotals[$Id]   = [int]$Prop.Value.total
    if (-not $ReverseFrom.ContainsKey($Id)) {
        $ReverseFrom[$Id] = New-Object System.Collections.Generic.List[string]
    }
}

$Errors = New-Object System.Collections.Generic.List[string]

if ($UpdateRecipes) {
    # Invert item_metadata.json 'into' edges to build direct component map for GrayscreenBrief
    foreach ($Prop in $ItemProps) {
        $CompId = "$($Prop.Name)"
        if ($Prop.Value.into) {
            foreach ($TargetId in $Prop.Value.into) {
                $Tid = "$TargetId"
                if ($ValidItemIds.ContainsKey($Tid) -and $Tid -ne $CompId) {
                    if (-not $ReverseFrom[$Tid].Contains($CompId)) {
                        $ReverseFrom[$Tid].Add($CompId)
                    }
                }
            }
        }
    }

    $RecipeDict = [ordered]@{}
    foreach ($Id in ($ValidItemIds.Keys | Sort-Object { [int]$_ })) {
        $CompObjs = @()
        foreach ($Cid in ($ReverseFrom[$Id] | Sort-Object { -1 * $ItemTotals[$_] })) {
            $CompObjs += [ordered]@{
                id    = $Cid
                name  = $ValidItemIds[$Cid]
                total = $ItemTotals[$Cid]
            }
        }
        $RecipeDict[$Id] = [ordered]@{
            name       = $ValidItemIds[$Id]
            total      = $ItemTotals[$Id]
            components = $CompObjs
        }
    }
    $Utf8NoBom = New-Object System.Text.UTF8Encoding($false)
    [System.IO.File]::WriteAllText($RecipeOut, ($RecipeDict | ConvertTo-Json -Depth 6), $Utf8NoBom)
    Write-Host "[INFO] Updated $RecipeOut from item_metadata.json (-UpdateRecipes)." -ForegroundColor Cyan
} else {
    if (-not (Test-Path $RecipeOut)) {
        $Errors.Add("Missing data/aramhex/item_recipes.json (run scripts/validate-data.ps1 -UpdateRecipes to generate)")
    } else {
        $RecipeText = [System.IO.File]::ReadAllText($RecipeOut, [System.Text.Encoding]::UTF8)
        if ([string]::IsNullOrWhiteSpace($RecipeText)) {
            $Errors.Add("data/aramhex/item_recipes.json is empty")
        } else {
            $RecipeDoc = $RecipeText | ConvertFrom-Json
            $RecipeCount = 0
            foreach ($RProp in $RecipeDoc.PSObject.Properties) {
                $RecipeCount++
                $Rid = "$($RProp.Name)"
                if ($RProp.Value.components) {
                    foreach ($Comp in $RProp.Value.components) {
                        if ("$($Comp.id)" -eq $Rid) {
                            $Errors.Add("item_recipes.json self-cycle detected for item ID: $Rid")
                        }
                    }
                }
            }
            if ($RecipeCount -eq 0) {
                $Errors.Add("data/aramhex/item_recipes.json contains 0 entries")
            }
        }
    }
}

Write-Host "[INFO] Loaded $($ValidAugIds.Count) CN augments & $($ValidItemIds.Count) items." -ForegroundColor Cyan

# Structural Data Purity Gate: forbid regular ARAM, require pure aram-mayhem (173/173 heroes)
if (Test-Path $ForbiddenAramFile) {
    $Errors.Add("[FAIL] Regular ARAM file detected ($ForbiddenAramFile); only aram-mayhem data is allowed!")
}
if (-not (Test-Path $MayhemFile)) {
    $Errors.Add("Missing pure aram-mayhem dataset: data/opgg/mayhem_champions.json")
} else {
    $MayhemDoc = [System.IO.File]::ReadAllText($MayhemFile, [System.Text.Encoding]::UTF8) | ConvertFrom-Json
    $MayhemMode = ""
    if ($MayhemDoc.meta -and $MayhemDoc.meta.mode) { $MayhemMode = "$($MayhemDoc.meta.mode)" }
    if ($MayhemMode -notmatch "aram-mayhem") {
        $Errors.Add("data/opgg/mayhem_champions.json meta.mode must contain 'aram-mayhem' (got: '$MayhemMode')")
    }
    if (Test-Path $HeroesFile) {
        $HeroesDoc = [System.IO.File]::ReadAllText($HeroesFile, [System.Text.Encoding]::UTF8) | ConvertFrom-Json
        $MayhemHeroKeys = @{}
        if ($MayhemDoc.champions) {
            $MayhemDoc.champions.PSObject.Properties | ForEach-Object { $MayhemHeroKeys[$_.Name] = $true }
        }
        $MissingHeroCount = 0
        $HeroesDoc.PSObject.Properties | ForEach-Object {
            if (-not $MayhemHeroKeys.ContainsKey($_.Name)) {
                $MissingHeroCount++
            }
        }
        if ($MissingHeroCount -gt 0) {
            $Errors.Add("data/opgg/mayhem_champions.json is missing $MissingHeroCount hero(es) from data/aramhex/heroes.json")
        }
    }
}

if (-not (Test-Path $RoisFile)) {
    $Errors.Add("Missing config/rois.json")
} else {
    $RoisDoc = [System.IO.File]::ReadAllText($RoisFile, [System.Text.Encoding]::UTF8) | ConvertFrom-Json
    if ($RoisDoc.layouts.cards_3.Count -ne 3) { $Errors.Add("config/rois.json cards_3 must contain exactly 3 slots") }
    if ($RoisDoc.layouts.cards_4.Count -ne 4) { $Errors.Add("config/rois.json cards_4 must contain exactly 4 slots") }
}

if (-not (Test-Path $TracksFile)) {
    Write-Host "[WARN] data/comp_tracks.json not found yet." -ForegroundColor Yellow
    exit 0
}

$TracksDoc = [System.IO.File]::ReadAllText($TracksFile, [System.Text.Encoding]::UTF8) | ConvertFrom-Json

if ($TracksDoc.global_rules) {
    foreach ($Iid in $TracksDoc.global_rules.late_game_decay_item_ids) {
        if (-not $ValidItemIds.ContainsKey("$Iid")) { $Errors.Add("global_rules.late_game_decay_item_ids unknown item ID: $Iid") }
    }
    foreach ($Iid in $TracksDoc.global_rules.tear_family_item_ids) {
        if (-not $ValidItemIds.ContainsKey("$Iid")) { $Errors.Add("global_rules.tear_family_item_ids unknown item ID: $Iid") }
    }
    foreach ($Rule in $TracksDoc.global_rules.counter_triggers) {
        foreach ($Field in @("watch_enemy_item_ids", "team_grievous_item_ids", "inject_ad_item_ids", "inject_ap_item_ids", "inject_tank_item_ids")) {
            $Arr = $Rule.PSObject.Properties[$Field]
            if ($Arr -and $Arr.Value) {
                foreach ($Iid in $Arr.Value) {
                    if (-not $ValidItemIds.ContainsKey("$Iid")) {
                        $Errors.Add("CounterTrigger [$($Rule.id)].$Field unknown item ID: $Iid")
                    }
                }
            }
        }
    }
}

foreach ($Track in $TracksDoc.tracks) {
    foreach ($ReqField in @("id", "name", "core_item_ids", "pivot_augment_ids", "synergy_augment_ids", "anti_trap_augment_ids")) {
        if (-not $Track.PSObject.Properties[$ReqField]) {
            $Errors.Add("Track [$($Track.id)] missing required schema field: $ReqField")
        }
    }
    foreach ($Aid in $Track.pivot_augment_ids) {
        if (-not $ValidAugIds.ContainsKey("$Aid")) { $Errors.Add("Track [$($Track.id)] unknown pivot_augment_id: $Aid") }
    }
    foreach ($Aid in $Track.synergy_augment_ids) {
        if (-not $ValidAugIds.ContainsKey("$Aid")) { $Errors.Add("Track [$($Track.id)] unknown synergy_augment_id: $Aid") }
    }
    foreach ($Aid in $Track.anti_trap_augment_ids) {
        if (-not $ValidAugIds.ContainsKey("$Aid")) { $Errors.Add("Track [$($Track.id)] unknown anti_trap_augment_id: $Aid") }
    }
    if ($Track.PSObject.Properties["anti_trap_item_ids"] -and $Track.anti_trap_item_ids) {
        foreach ($Iid in $Track.anti_trap_item_ids) {
            if (-not $ValidItemIds.ContainsKey("$Iid")) { $Errors.Add("Track [$($Track.id)] unknown anti_trap_item_id: $Iid") }
        }
    }
    foreach ($Iid in $Track.core_item_ids) {
        if (-not $ValidItemIds.ContainsKey("$Iid")) { $Errors.Add("Track [$($Track.id)] unknown core_item_id: $Iid") }
    }
}

if ($Errors.Count -gt 0) {
    Write-Host "[FAIL] Data validation failed ($($Errors.Count) error(s)):" -ForegroundColor Red
    $Errors | ForEach-Object { Write-Host "  - $_" -ForegroundColor Red }
    exit 1
}

Write-Host "[PASS] Verified all $($TracksDoc.tracks.Count) CompTracks, global counter rules, and ROI layout definitions." -ForegroundColor Green
exit 0
