#Requires -Version 5.1
param(
    [string]$Endpoint = "https://127.0.0.1:2999/liveclientdata/allgamedata",
    [string]$SaveTag = "",
    [switch]$Watch,
    [int]$IntervalSec = 3
)
$ErrorActionPreference = "Stop"

# Strict localhost-only self-signed TLS allowance for Riot LiveClientData (127.0.0.1)
[Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12
[Net.ServicePointManager]::ServerCertificateValidationCallback = {
    param($Sender, $Cert, $Chain, $Errors)
    if ($Sender -is [System.Net.HttpWebRequest]) {
        return ($Sender.RequestUri.Host -eq "127.0.0.1" -or $Sender.RequestUri.Host -eq "localhost")
    }
    return $false
}

$RootDir    = Resolve-Path (Join-Path $PSScriptRoot "..")
$FixtureDir = Join-Path $RootDir "tests\fixtures"
$ItemFile   = Join-Path $RootDir "data\aramhex\item_metadata.json"

$ItemNames = @{}
if (Test-Path $ItemFile) {
    $ItemsRaw = [System.IO.File]::ReadAllText($ItemFile, [System.Text.Encoding]::UTF8) | ConvertFrom-Json
    $Props = if ($ItemsRaw.PSObject.Properties["items"]) { $ItemsRaw.items.PSObject.Properties } else { $ItemsRaw.PSObject.Properties }
    foreach ($P in $Props) { $ItemNames["$($P.Name)"] = $P.Value.name }
}

function Save-AnonymizedSnapshot($RawJsonText, [string]$Tag) {
    New-Item -ItemType Directory -Force -Path $FixtureDir | Out-Null
    $Doc = $RawJsonText | ConvertFrom-Json
    $Idx = 1
    $ActiveRaw = "$($Doc.activePlayer.summonerName)"
    if ($Doc.allPlayers) {
        foreach ($Pl in $Doc.allPlayers) {
            $Alias = "Player_$Idx"
            if ($Pl.summonerName -eq $ActiveRaw -or ($Pl.riotId -and $Pl.riotId -eq $ActiveRaw)) {
                $Doc.activePlayer.summonerName = $Alias
                if ($Doc.activePlayer.PSObject.Properties["riotId"]) { $Doc.activePlayer.riotId = $Alias }
            }
            $Pl.summonerName = $Alias
            if ($Pl.PSObject.Properties["riotId"]) { $Pl.riotId = $Alias }
            if ($Pl.PSObject.Properties["riotIdGameName"]) { $Pl.riotIdGameName = $Alias }
            $Idx++
        }
    }
    $Stamp = Get-Date -Format "yyyyMMdd_HHmmss"
    $OutPath = Join-Path $FixtureDir "liveclient_${Tag}_${Stamp}.json"
    $Utf8NoBom = New-Object System.Text.UTF8Encoding($false)
    [System.IO.File]::WriteAllText($OutPath, ($Doc | ConvertTo-Json -Depth 12), $Utf8NoBom)
    Write-Host "  [RECORDED] Saved anonymized snapshot -> $OutPath" -ForegroundColor Green
}

function Poll-Once([hashtable]$RecordedMilestones) {
    try {
        $Resp = Invoke-WebRequest -Uri $Endpoint -UseBasicParsing -TimeoutSec 2
    } catch {
        Write-Host "[WAIT] 127.0.0.1:2999 not active yet (enter an LoL / Practice / ARAM match)..." -ForegroundColor DarkGray
        return
    }

    $RawText = [System.Text.Encoding]::UTF8.GetString($Resp.RawContentStream.ToArray())
    if (-not $RawText -or $RawText.Length -lt 20) {
        $RawText = $Resp.Content
    }
    $Data = $RawText | ConvertFrom-Json

    $GameTime = [Math]::Round([double]$Data.gameData.gameTime, 1)
    $Mode     = $Data.gameData.gameMode
    $MeName   = $Data.activePlayer.summonerName
    $Gold     = [Math]::Round([double]$Data.activePlayer.currentGold, 0)
    $Lvl      = $Data.activePlayer.level

    $MePlayer = $null
    foreach ($P in $Data.allPlayers) {
        if ($P.summonerName -eq $MeName -or ($P.riotId -and $P.riotId -eq $MeName)) {
            $MePlayer = $P; break
        }
    }
    if (-not $MePlayer -and $Data.allPlayers.Count -gt 0) { $MePlayer = $Data.allPlayers[0] }

    $MyTeam   = if ($MePlayer) { $MePlayer.team } else { "ORDER" }
    $MyChamp  = if ($MePlayer) { $MePlayer.championName } else { "Unknown" }
    $IsDead   = if ($MePlayer) { [bool]$MePlayer.isDead } else { $false }
    $DeadTag  = if ($IsDead) { "GRAYSCREEN (DEAD)" } else { "ALIVE" }

    Write-Host ""
    Write-Host "======================================================================" -ForegroundColor Cyan
    Write-Host (" [{0}] Time: {1}s | Me: {2} (Lv.{3}) | Gold: {4}g | State: {5}" -f $Mode, $GameTime, $MyChamp, $Lvl, $Gold, $DeadTag) -ForegroundColor Green
    Write-Host "======================================================================" -ForegroundColor Cyan

    $EnemyHeartsteels = 0
    foreach ($P in $Data.allPlayers) {
        $Side = if ($P.team -eq $MyTeam) { "ALLY " } else { "ENEMY" }
        $ItemLabels = @()
        foreach ($It in $P.items) {
            $Iid = "$($It.itemID)"
            if ($Side -eq "ENEMY" -and ($Iid -eq "3084" -or $Iid -eq "3083")) { $EnemyHeartsteels++ }
            $Nm = if ($ItemNames.ContainsKey($Iid)) { $ItemNames[$Iid] } else { $It.displayName }
            $ItemLabels += "${Iid}:${Nm}"
        }
        $Kda = "$($P.scores.kills)/$($P.scores.deaths)/$($P.scores.assists)"
        $Col = if ($Side -eq "ENEMY") { "Yellow" } else { "Gray" }
        Write-Host ("  [{0}] {1,-14} | KDA {2,-8} | Items: {3}" -f $Side, $P.championName, $Kda, ($ItemLabels -join ", ")) -ForegroundColor $Col
    }

    if ($EnemyHeartsteels -ge 2) {
        Write-Host "  >>> [COUNTER TRIGGER] Enemy holds $EnemyHeartsteels Heartsteel/Warmog items! Inject %HP shred!" -ForegroundColor Magenta
    }

    if ($SaveTag -ne "" -and (-not $RecordedMilestones["manual"])) {
        Save-AnonymizedSnapshot $RawText $SaveTag
        $RecordedMilestones["manual"] = $true
    }

    if ($Watch) {
        if ($GameTime -gt 15 -and (-not $RecordedMilestones["opening"])) {
            Save-AnonymizedSnapshot $RawText "opening"
            $RecordedMilestones["opening"] = $true
        }
        if ($IsDead -and $Gold -ge 800 -and (-not $RecordedMilestones["grayscreen"])) {
            Save-AnonymizedSnapshot $RawText "grayscreen"
            $RecordedMilestones["grayscreen"] = $true
        }
        if ($EnemyHeartsteels -ge 2 -and (-not $RecordedMilestones["heartsteel"])) {
            Save-AnonymizedSnapshot $RawText "enemy_heartsteels"
            $RecordedMilestones["heartsteel"] = $true
        }
    }
}

$Milestones = @{}
if (-not $Watch) {
    Poll-Once $Milestones
} else {
    Write-Host "==> Watching $Endpoint every ${IntervalSec}s (Press Ctrl+C to stop) ..." -ForegroundColor Cyan
    while ($true) {
        Poll-Once $Milestones
        Start-Sleep -Seconds $IntervalSec
    }
}
