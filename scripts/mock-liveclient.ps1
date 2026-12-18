#Requires -Version 5.1
param(
    [int]$Port = 12999,
    [ValidateSet("opening", "double_heartsteel", "grayscreen_1650g", "new_match")]
    [string]$Scenario = "double_heartsteel",
    [string]$ReplayFile = "",
    [switch]$SelfTest
)
$ErrorActionPreference = "Stop"

function U([string]$Escaped) { return [regex]::Unescape($Escaped) }

function Build-ScenarioPayload([string]$Name) {
    $KogMaw = U "\u6DF1\u6E0A\u5DE8\u53E3"
    $Ezreal = U "\u63A2\u9669\u5BB6"
    $Sion   = U "\u4EA1\u7075\u6218\u795E"
    $Mundo  = U "\u7956\u5B89\u72C2\u4EBA"
    $Aatrox = U "\u6697\u88D4\u5251\u9B54"
    $Jinx   = U "\u66B4\u8D70\u841D\u8389"

    switch ($Name) {
        "opening" {
            $GameTime = 42.0; $Gold = 1400.0; $Dead = $false; $MyChamp = $KogMaw
            $MyItems = @(@{ itemID = 1001; displayName = "Boots" })
            $EnemyItems1 = @(@{ itemID = 1028; displayName = "Ruby Crystal" })
            $EnemyItems2 = @(@{ itemID = 1036; displayName = "Long Sword" })
            $AatroxKills = 0
        }
        "grayscreen_1650g" {
            $GameTime = 615.0; $Gold = 1650.0; $Dead = $true; $MyChamp = $KogMaw
            $MyItems = @(@{ itemID = 3124; displayName = "Guinsoo" }, @{ itemID = 3006; displayName = "Berserker" })
            $EnemyItems1 = @(@{ itemID = 3084; displayName = "Heartsteel" }, @{ itemID = 3083; displayName = "Warmog" })
            $EnemyItems2 = @(@{ itemID = 3084; displayName = "Heartsteel" }, @{ itemID = 3068; displayName = "Sunfire" })
            $AatroxKills = 9
        }
        "new_match" {
            $GameTime = 12.0; $Gold = 1400.0; $Dead = $false; $MyChamp = $Jinx
            $MyItems = @()
            $EnemyItems1 = @()
            $EnemyItems2 = @()
            $AatroxKills = 0
        }
        default {
            # double_heartsteel
            $GameTime = 540.0; $Gold = 950.0; $Dead = $false; $MyChamp = $KogMaw
            $MyItems = @(@{ itemID = 3124; displayName = "Guinsoo" })
            $EnemyItems1 = @(@{ itemID = 3084; displayName = "Heartsteel" }, @{ itemID = 3083; displayName = "Warmog" })
            $EnemyItems2 = @(@{ itemID = 3084; displayName = "Heartsteel" })
            $AatroxKills = 8
        }
    }

    $Obj = [ordered]@{
        activePlayer = [ordered]@{
            summonerName = "Player_1"
            currentGold  = $Gold
            level        = 11
        }
        gameData = [ordered]@{
            gameMode = "ARAM"
            gameTime = $GameTime
            mapName  = "Map12"
        }
        allPlayers = @(
            [ordered]@{
                summonerName = "Player_1"
                championName = $MyChamp
                team         = "ORDER"
                isDead       = $Dead
                scores       = @{ kills = 4; deaths = 3; assists = 11 }
                items        = $MyItems
            },
            [ordered]@{
                summonerName = "Player_2"
                championName = $Ezreal
                team         = "ORDER"
                isDead       = $false
                scores       = @{ kills = 3; deaths = 2; assists = 9 }
                items        = @(@{ itemID = 3004; displayName = "Manamune" })
            },
            [ordered]@{
                summonerName = "Player_6"
                championName = $Sion
                team         = "CHAOS"
                isDead       = $false
                scores       = @{ kills = 2; deaths = 4; assists = 12 }
                items        = $EnemyItems1
            },
            [ordered]@{
                summonerName = "Player_7"
                championName = $Mundo
                team         = "CHAOS"
                isDead       = $false
                scores       = @{ kills = 5; deaths = 2; assists = 8 }
                items        = $EnemyItems2
            },
            [ordered]@{
                summonerName = "Player_8"
                championName = $Aatrox
                team         = "CHAOS"
                isDead       = $false
                scores       = @{ kills = $AatroxKills; deaths = 1; assists = 6 }
                items        = @(@{ itemID = 3161; displayName = "Shojin" }, @{ itemID = 3065; displayName = "SpiritVisage" })
            }
        )
    }
    return ($Obj | ConvertTo-Json -Depth 10)
}

$CurrentScenario = $Scenario
$CustomJson = $null
if ($ReplayFile -ne "") {
    if (-not (Test-Path $ReplayFile)) { throw "[FAIL] ReplayFile not found: $ReplayFile" }
    $CustomJson = [System.IO.File]::ReadAllText((Resolve-Path $ReplayFile).Path, [System.Text.Encoding]::UTF8)
}

# Zero-admin loopback TcpListener (avoids Windows http.sys netsh URLACL permission errors)
$Listener = New-Object System.Net.Sockets.TcpListener([System.Net.IPAddress]::Loopback, $Port)
$Listener.Start()

Write-Host "==> Mock LiveClient Server listening on http://127.0.0.1:$Port/liveclientdata/allgamedata" -ForegroundColor Cyan
Write-Host "    Active Scenario : $CurrentScenario" -ForegroundColor Green
Write-Host "    Hot-Switch URL  : http://127.0.0.1:$Port/_scenario/grayscreen_1650g (or opening | double_heartsteel | new_match)" -ForegroundColor DarkCyan

try {
    if ($SelfTest) {
        # Handle exactly 1 loopback self-test request in-process via async client
        $ClientTask = [System.Net.Sockets.TcpClient]::new()
        $ClientTask.Connect("127.0.0.1", $Port)
        $ReqBytes = [System.Text.Encoding]::ASCII.GetBytes("GET /liveclientdata/allgamedata HTTP/1.1`r`nHost: 127.0.0.1`r`nConnection: close`r`n`r`n")
        $ClientTask.GetStream().Write($ReqBytes, 0, $ReqBytes.Length)

        $SrvClient = $Listener.AcceptTcpClient()
        $SrvStream = $SrvClient.GetStream()
        $SrvStream.ReadTimeout = 2000
        $SrvReader = New-Object System.IO.StreamReader($SrvStream, [System.Text.Encoding]::ASCII, $false, 1024, $true)
        while ($true) {
            $ReqHdr = $SrvReader.ReadLine()
            if ([string]::IsNullOrEmpty($ReqHdr)) { break }
        }
        $Body = if ($CustomJson) { $CustomJson } else { Build-ScenarioPayload $CurrentScenario }
        $BodyBytes = [System.Text.Encoding]::UTF8.GetBytes($Body)
        $Header = "HTTP/1.1 200 OK`r`nContent-Type: application/json; charset=utf-8`r`nContent-Length: $($BodyBytes.Length)`r`nConnection: close`r`n`r`n"
        $HeadBytes = [System.Text.Encoding]::ASCII.GetBytes($Header)
        $SrvStream.Write($HeadBytes, 0, $HeadBytes.Length)
        $SrvStream.Write($BodyBytes, 0, $BodyBytes.Length)
        $SrvStream.Flush()
        $SrvClient.Close()

        $Reader = New-Object System.IO.StreamReader($ClientTask.GetStream(), [System.Text.Encoding]::UTF8)
        $FullResp = $Reader.ReadToEnd()
        $ClientTask.Close()
        if ($FullResp -notmatch '"allPlayers"') { throw "[FAIL] Mock self-test response malformed." }
        Write-Host "[PASS] Mock LiveClient server self-test succeeded on port $Port." -ForegroundColor Green
        exit 0
    }

    while ($true) {
        $Client = $Listener.AcceptTcpClient()
        try {
            $Stream = $Client.GetStream()
            $Stream.ReadTimeout = 2000
            $Reader = New-Object System.IO.StreamReader($Stream, [System.Text.Encoding]::ASCII, $false, 1024, $true)
            $RequestLine = $Reader.ReadLine()
            while ($true) {
                $HdrLine = $Reader.ReadLine()
                if ([string]::IsNullOrEmpty($HdrLine)) { break }
            }

            $Path = "/"
            if ($RequestLine -match '^[A-Z]+\s+(\S+)') { $Path = $Matches[1] }

            if ($Path -match '^/_scenario/([a-zA-Z0-9_]+)') {
                $CurrentScenario = $Matches[1]
                $CustomJson = $null
                $Body = "{`"status`":`"ok`",`"scenario`":`"$CurrentScenario`"}"
                Write-Host "  [SWITCH] Active scenario -> $CurrentScenario" -ForegroundColor Yellow
            } else {
                $Body = if ($CustomJson) { $CustomJson } else { Build-ScenarioPayload $CurrentScenario }
            }

            $BodyBytes = [System.Text.Encoding]::UTF8.GetBytes($Body)
            $RespHeader = "HTTP/1.1 200 OK`r`nContent-Type: application/json; charset=utf-8`r`nAccess-Control-Allow-Origin: *`r`nContent-Length: $($BodyBytes.Length)`r`nConnection: close`r`n`r`n"
            $HeadBytes = [System.Text.Encoding]::ASCII.GetBytes($RespHeader)
            $Stream.Write($HeadBytes, 0, $HeadBytes.Length)
            $Stream.Write($BodyBytes, 0, $BodyBytes.Length)
            $Stream.Flush()
        } catch {
            # Ignore client disconnect / timeout during response write so server keeps running
        } finally {
            $Client.Close()
        }
    }
} finally {
    $Listener.Stop()
}
