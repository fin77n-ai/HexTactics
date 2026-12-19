use crate::domain::{MatchState, TacticalPlan};
use crate::engine::TacticsEngine;
use crate::sensor::{
    BoardSnapshotPatch, EnemySnapshotDto, GameEvent, ObservationSource, SensorHealthReport,
};
use crate::stats_db::StatsDb;
use reqwest::blocking::Client;
use serde::Deserialize;
use std::collections::HashSet;
use std::sync::Arc;
use std::time::{Duration, Instant};

pub const DEFAULT_LIVECLIENT_URL: &str = "https://127.0.0.1:2999/liveclientdata/allgamedata";

#[derive(Debug, Deserialize)]
struct RiotAllGameData {
    #[serde(rename = "activePlayer")]
    active_player: Option<RiotActivePlayer>,
    #[serde(rename = "gameData")]
    game_data: Option<RiotGameData>,
    #[serde(rename = "allPlayers", default)]
    all_players: Vec<RiotPlayer>,
}

#[derive(Debug, Deserialize)]
struct RiotActivePlayer {
    #[serde(rename = "summonerName", default)]
    summoner_name: String,
    #[serde(rename = "riotId", default)]
    riot_id: String,
    #[serde(rename = "riotIdGameName", default)]
    riot_id_game_name: String,
    #[serde(rename = "currentGold", default)]
    current_gold: f64,
}

#[derive(Debug, Deserialize)]
struct RiotGameData {
    #[serde(rename = "gameTime", default)]
    game_time: f64,
}

#[derive(Debug, Default, Deserialize)]
struct RiotScores {
    #[serde(default)]
    kills: u32,
}

#[derive(Debug, Deserialize)]
struct RiotItem {
    #[serde(rename = "itemID")]
    item_id: u64,
}

#[derive(Debug, Deserialize)]
struct RiotPlayer {
    #[serde(rename = "summonerName", default)]
    summoner_name: String,
    #[serde(rename = "riotId", default)]
    riot_id: String,
    #[serde(rename = "riotIdGameName", default)]
    riot_id_game_name: String,
    #[serde(rename = "championName", default)]
    champion_name: String,
    #[serde(rename = "rawChampionName", default)]
    raw_champion_name: String,
    #[serde(default)]
    team: String,
    #[serde(rename = "isDead", default)]
    is_dead: bool,
    #[serde(default, rename = "respawnTimer")]
    respawn_timer: f64,
    #[serde(default)]
    scores: RiotScores,
    #[serde(default)]
    items: Vec<RiotItem>,
}

/// Normalize Riot 6-digit mode-prefixed item IDs (e.g. Arena/Mayhem `223084` -> `"3084"`,
/// `223153` -> `"3153"`, `443089` -> `"3089"`) back to canonical base item IDs when recognized.
pub fn normalize_riot_item_id(raw_id: u64, db: &StatsDb) -> String {
    let raw_str = raw_id.to_string();
    if db.item_metadata.contains_key(&raw_str)
        || db.mayhem_champions.extra_items_zh.contains_key(&raw_str)
    {
        return raw_str;
    }
    if raw_id >= 10_000 {
        let mod_10k = (raw_id % 10_000).to_string();
        if db.item_metadata.contains_key(&mod_10k)
            || db.mayhem_champions.extra_items_zh.contains_key(&mod_10k)
            || matches!(
                mod_10k.as_str(),
                "3084" | "3123" | "3916" | "3076" | "3033" | "3165" | "3075" | "6609"
            )
        {
            return mod_10k;
        }
    }
    raw_str
}

/// Strictly verify whether URL points exclusively to local loopback (`127.0.0.1` or `localhost`).
/// `.danger_accept_invalid_certs(true)` is ONLY permitted for local Riot self-signed 2999 loopback.
pub fn is_strict_loopback_url(url: &str) -> bool {
    let after_scheme = url
        .strip_prefix("https://")
        .or_else(|| url.strip_prefix("http://"))
        .unwrap_or("");
    let authority = after_scheme.split('/').next().unwrap_or("");
    let host = if let Some(bracketed) = authority.strip_prefix('[') {
        bracketed.split(']').next().unwrap_or("")
    } else {
        authority.split(':').next().unwrap_or("")
    };
    matches!(host, "127.0.0.1" | "localhost" | "::1")
}

pub fn build_liveclient_http_client(target_url: &str) -> Result<Client, String> {
    let allow_self_signed = is_strict_loopback_url(target_url);
    Client::builder()
        .timeout(Duration::from_millis(900))
        .connect_timeout(Duration::from_millis(500))
        .no_proxy()
        .danger_accept_invalid_certs(allow_self_signed)
        .build()
        .map_err(|e| format!("Failed to build LiveClient HTTP client: {e}"))
}

fn normalize_player_key(s: &str) -> String {
    s.trim().to_lowercase()
}

fn strip_riot_tag(s: &str) -> &str {
    let trimmed = s.trim();
    trimmed.split('#').next().unwrap_or(trimmed).trim()
}

fn player_matches_active(p: &RiotPlayer, active: &RiotActivePlayer) -> bool {
    let active_keys = [
        normalize_player_key(&active.riot_id),
        normalize_player_key(&active.summoner_name),
        normalize_player_key(&active.riot_id_game_name),
        normalize_player_key(strip_riot_tag(&active.riot_id)),
        normalize_player_key(strip_riot_tag(&active.summoner_name)),
    ];
    let player_keys = [
        normalize_player_key(&p.riot_id),
        normalize_player_key(&p.summoner_name),
        normalize_player_key(&p.riot_id_game_name),
        normalize_player_key(strip_riot_tag(&p.riot_id)),
        normalize_player_key(strip_riot_tag(&p.summoner_name)),
    ];
    active_keys
        .iter()
        .filter(|k| !k.is_empty())
        .any(|ak| player_keys.iter().any(|pk| !pk.is_empty() && pk == ak))
}

fn resolve_player_hero_id(p: &RiotPlayer, db: &StatsDb) -> Option<String> {
    db.resolve_hero_id(&p.champion_name).or_else(|| {
        if p.raw_champion_name.is_empty() {
            None
        } else {
            db.resolve_hero_id(&p.raw_champion_name).or_else(|| {
                let stripped = p
                    .raw_champion_name
                    .trim()
                    .strip_prefix("game_character_displayname_")
                    .unwrap_or(&p.raw_champion_name);
                db.resolve_hero_id(stripped)
            })
        }
    })
}

pub fn parse_allgamedata_json(raw_json: &str, db: &StatsDb) -> Result<BoardSnapshotPatch, String> {
    parse_allgamedata_json_with_hint(raw_json, db, None)
}

pub fn parse_allgamedata_json_with_hint(
    raw_json: &str,
    db: &StatsDb,
    current_hero_id: Option<&str>,
) -> Result<BoardSnapshotPatch, String> {
    let payload: RiotAllGameData =
        serde_json::from_str(raw_json).map_err(|e| format!("Invalid 2999 JSON: {e}"))?;
    if payload.all_players.is_empty() {
        return Err("allPlayers is empty".to_string());
    }

    let me = if let Some(active) = payload.active_player.as_ref() {
        payload
            .all_players
            .iter()
            .find(|p| player_matches_active(p, active))
            .or_else(|| {
                current_hero_id.and_then(|hid| {
                    payload
                        .all_players
                        .iter()
                        .find(|p| resolve_player_hero_id(p, db).as_deref() == Some(hid))
                })
            })
            .ok_or_else(|| "Unable to match activePlayer in allPlayers".to_string())?
    } else if let Some(hid) = current_hero_id {
        payload
            .all_players
            .iter()
            .find(|p| resolve_player_hero_id(p, db).as_deref() == Some(hid))
            .ok_or_else(|| "Missing activePlayer (spectator or loading screen)".to_string())?
    } else {
        return Err("Missing activePlayer (spectator or loading screen)".to_string());
    };

    let hero_id = resolve_player_hero_id(me, db);

    let my_team = if me.team.is_empty() {
        "ORDER"
    } else {
        me.team.as_str()
    };

    let grievous_ids: HashSet<&str> = db
        .comp_tracks
        .global_rules
        .counter_triggers
        .iter()
        .find(|r| r.id == "anti_heal_urgent")
        .map(|r| r.team_grievous_item_ids.iter().map(String::as_str).collect())
        .unwrap_or_else(|| {
            ["3123", "3916", "3076", "3033", "3165", "3075", "6609"]
                .into_iter()
                .collect()
        });

    let mut ally_has_anti_heal = false;
    let mut enemies = Vec::new();

    for p in &payload.all_players {
        let item_ids: Vec<String> = p
            .items
            .iter()
            .filter(|i| i.item_id > 0)
            .map(|i| normalize_riot_item_id(i.item_id, db))
            .collect();
        if p.team == my_team {
            if item_ids
                .iter()
                .any(|id| grievous_ids.contains(id.as_str()))
            {
                ally_has_anti_heal = true;
            }
        } else {
            let canonical_name = if !p.champion_name.trim().is_empty()
                && db.resolve_hero_id(&p.champion_name).is_some()
            {
                p.champion_name.clone()
            } else {
                resolve_player_hero_id(p, db)
                    .and_then(|hid| db.heroes_all.get(&hid).map(|h| h.name.clone()))
                    .unwrap_or_else(|| {
                        if !p.champion_name.trim().is_empty() {
                            p.champion_name.clone()
                        } else {
                            p.raw_champion_name
                                .trim()
                                .strip_prefix("game_character_displayname_")
                                .unwrap_or(&p.raw_champion_name)
                                .to_string()
                        }
                    })
            };
            enemies.push(EnemySnapshotDto {
                champion_name: canonical_name,
                kills: p.scores.kills,
                items: item_ids,
            });
        }
    }

    let owned_item_ids: Vec<String> = me
        .items
        .iter()
        .filter(|i| i.item_id > 0)
        .map(|i| normalize_riot_item_id(i.item_id, db))
        .collect();

    Ok(BoardSnapshotPatch {
        hero_id,
        is_dead: me.is_dead,
        respawn_timer: me.respawn_timer.max(0.0),
        current_gold: payload
            .active_player
            .as_ref()
            .map(|a| a.current_gold)
            .unwrap_or(0.0),
        game_time_seconds: payload.game_data.map(|g| g.game_time).unwrap_or(0.0),
        owned_item_ids,
        ally_has_anti_heal,
        enemies,
    })
}

/// Apply a `BoardSnapshotPatch` to `MatchState` with automatic cross-match reset detection
/// and re-evaluate the `TacticalPlan`.
pub fn apply_board_patch_and_evaluate(
    state: &mut MatchState,
    patch: &BoardSnapshotPatch,
    is_new_match: bool,
    db: &StatsDb,
) -> TacticalPlan {
    if is_new_match {
        state.stage = 1;
        state.owned_augments.clear();
        state.offered_augments.clear();
        state.last_offer_ms = None;
        state.reroll_count_in_stage = 0;
    }
    if let Some(ref hid) = patch.hero_id {
        state.hero_id = hid.clone();
        state.board.hero_id = hid.clone();
    }
    state.board.is_dead = patch.is_dead;
    state.board.respawn_timer = patch.respawn_timer;
    state.board.current_gold = patch.current_gold;
    state.board.game_time_seconds = patch.game_time_seconds;
    state.board.owned_item_ids = patch.owned_item_ids.clone();
    state.board.ally_has_anti_heal = patch.ally_has_anti_heal;
    state.board.enemies = patch
        .enemies
        .iter()
        .map(|e| crate::domain::EnemyPlayerSnapshot {
            champion_name: e.champion_name.clone(),
            kills: e.kills,
            items: e.items.clone(),
        })
        .collect();

    TacticsEngine::evaluate(state, db)
}

/// LiveClient 2999 Sensor polling every 1000ms with cross-match reset & graceful offline fallback.
pub struct LiveClient2999Sensor {
    url: String,
    client: Client,
    db: Arc<StatsDb>,
    last_poll: Instant,
    last_game_time: Option<f64>,
    last_hero_id: Option<String>,
    has_connected_live: bool,
    last_status: &'static str,
    last_detail: String,
    force_poll: bool,
}

impl LiveClient2999Sensor {
    pub fn new(db: Arc<StatsDb>, custom_url: Option<String>) -> Result<Self, String> {
        let url = custom_url
            .filter(|s| !s.trim().is_empty())
            .or_else(|| std::env::var("HEXTACTICS_LIVECLIENT_URL").ok())
            .unwrap_or_else(|| DEFAULT_LIVECLIENT_URL.to_string());
        let client = build_liveclient_http_client(&url)?;
        Ok(Self {
            url,
            client,
            db,
            last_poll: Instant::now() - Duration::from_secs(2),
            last_game_time: None,
            last_hero_id: None,
            has_connected_live: false,
            last_status: "idle",
            last_detail: "Waiting for League LiveClient 2999".to_string(),
            force_poll: false,
        })
    }

    pub fn poll_once_now(&mut self) -> Option<(BoardSnapshotPatch, bool)> {
        let resp = match self.client.get(&self.url).send() {
            Ok(r) => r,
            Err(e) => {
                self.last_status = "offline";
                self.last_detail = format!("2999 unreachable: {e}");
                return None;
            }
        };
        if !resp.status().is_success() {
            self.last_status = "degraded";
            self.last_detail = format!("HTTP {}", resp.status());
            return None;
        }
        let body = match resp.text() {
            Ok(b) => b,
            Err(e) => {
                self.last_status = "degraded";
                self.last_detail = format!("Read body error: {e}");
                return None;
            }
        };
        let patch = match parse_allgamedata_json_with_hint(
            &body,
            &self.db,
            self.last_hero_id.as_deref(),
        ) {
            Ok(p) => p,
            Err(e) => {
                self.last_status = "degraded";
                self.last_detail = e;
                return None;
            }
        };

        let first_connection = !self.has_connected_live;
        let time_went_backwards = self
            .last_game_time
            .map(|prev| patch.game_time_seconds + 20.0 < prev)
            .unwrap_or(false);
        let hero_changed = match (&self.last_hero_id, &patch.hero_id) {
            (Some(prev_h), Some(new_h)) => prev_h != new_h,
            _ => false,
        };
        let is_new_match = first_connection || time_went_backwards || hero_changed;

        self.has_connected_live = true;
        self.last_game_time = Some(patch.game_time_seconds);
        if patch.hero_id.is_some() {
            self.last_hero_id = patch.hero_id.clone();
        }
        self.last_status = "ok";
        self.last_detail = format!(
            "LiveClient connected (t={:.0}s)",
            patch.game_time_seconds
        );

        Some((patch, is_new_match))
    }
}

impl ObservationSource for LiveClient2999Sensor {
    fn try_poll(&mut self) -> Vec<GameEvent> {
        if !self.force_poll && self.last_poll.elapsed() < Duration::from_millis(1000) {
            return Vec::new();
        }
        self.last_poll = Instant::now();
        self.force_poll = false;

        if let Some((snapshot, is_new_match)) = self.poll_once_now() {
            return vec![GameEvent::BoardUpdated {
                snapshot,
                is_new_match,
            }];
        }
        Vec::new()
    }

    fn trigger_rescan(&mut self) {
        self.force_poll = true;
    }

    fn health(&self) -> SensorHealthReport {
        SensorHealthReport {
            status: self.last_status,
            detail: self.last_detail.clone(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::lock_augment;
    use crate::roi::resolve_project_root;
    use std::io::{Read, Write};
    use std::net::TcpListener;
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::Mutex;

    fn scenario_json(name: &str) -> &'static str {
        match name {
            "grayscreen_1650g" => {
                r#"{
                    "activePlayer": { "summonerName": "HexTester#CN1", "riotId": "HexTester#CN1", "riotIdGameName": "HexTester", "currentGold": 1650.0 },
                    "gameData": { "gameTime": 615.0 },
                    "allPlayers": [
                        { "summonerName": "HexTester#CN1", "riotId": "HexTester#CN1", "riotIdGameName": "HexTester", "championName": "深渊巨口", "rawChampionName": "game_character_displayname_KogMaw", "team": "ORDER", "isDead": true, "scores": { "kills": 4 }, "items": [{ "itemID": 1043 }] },
                        { "summonerName": "Enemy1", "championName": "暗裔剑魔", "team": "CHAOS", "isDead": false, "scores": { "kills": 9 }, "items": [{ "itemID": 3084 }] },
                        { "summonerName": "Enemy2", "championName": "祖安狂人", "team": "CHAOS", "isDead": false, "scores": { "kills": 5 }, "items": [{ "itemID": 3084 }] }
                    ]
                }"#
            }
            "new_match" => {
                r#"{
                    "activePlayer": { "summonerName": "HexTester#CN1", "riotId": "HexTester#CN1", "riotIdGameName": "HexTester", "currentGold": 1400.0 },
                    "gameData": { "gameTime": 12.0 },
                    "allPlayers": [
                        { "summonerName": "HexTester#CN1", "riotId": "HexTester#CN1", "riotIdGameName": "HexTester", "championName": "暴走萝莉", "rawChampionName": "game_character_displayname_Jinx", "team": "ORDER", "isDead": false, "scores": { "kills": 0 }, "items": [] }
                    ]
                }"#
            }
            _ => {
                // double_heartsteel
                r#"{
                    "activePlayer": { "summonerName": "HexTester#CN1", "riotId": "HexTester#CN1", "riotIdGameName": "HexTester", "currentGold": 1400.0 },
                    "gameData": { "gameTime": 520.0 },
                    "allPlayers": [
                        { "summonerName": "HexTester#CN1", "riotId": "HexTester#CN1", "riotIdGameName": "HexTester", "championName": "深渊巨口", "rawChampionName": "game_character_displayname_KogMaw", "team": "ORDER", "isDead": false, "scores": { "kills": 5 }, "items": [{ "itemID": 1043 }] },
                        { "summonerName": "Enemy1", "championName": "Aatrox", "team": "CHAOS", "isDead": false, "scores": { "kills": 8 }, "items": [{ "itemID": 3084 }] },
                        { "summonerName": "Enemy2", "championName": "DrMundo", "team": "CHAOS", "isDead": false, "scores": { "kills": 6 }, "items": [{ "itemID": 3084 }] }
                    ]
                }"#
            }
        }
    }

    struct InProcessMockServer {
        port: u16,
        scenario: Arc<Mutex<String>>,
        stop: Arc<AtomicBool>,
        handle: Option<std::thread::JoinHandle<()>>,
    }

    impl InProcessMockServer {
        fn try_start(initial_scenario: &str) -> Option<Self> {
            let listener = match TcpListener::bind("127.0.0.1:0") {
                Ok(l) => l,
                Err(e) if e.kind() == std::io::ErrorKind::PermissionDenied => return None,
                Err(e) => panic!("ephemeral loopback port: {e:?}"),
            };
            let port = listener.local_addr().unwrap().port();
            listener.set_nonblocking(true).unwrap();

            let scenario = Arc::new(Mutex::new(initial_scenario.to_string()));
            let stop = Arc::new(AtomicBool::new(false));
            let sc_clone = Arc::clone(&scenario);
            let stop_clone = Arc::clone(&stop);

            let handle = std::thread::spawn(move || {
                while !stop_clone.load(Ordering::Relaxed) {
                    match listener.accept() {
                        Ok((mut stream, _)) => {
                            let _ = stream.set_read_timeout(Some(Duration::from_millis(500)));
                            let mut buf = [0u8; 1024];
                            let n = stream.read(&mut buf).unwrap_or(0);
                            let req = String::from_utf8_lossy(&buf[..n]);
                            let path = req
                                .lines()
                                .next()
                                .and_then(|l| l.split_whitespace().nth(1))
                                .unwrap_or("/");

                            let body = if let Some(next_sc) = path.strip_prefix("/_scenario/") {
                                if let Ok(mut guard) = sc_clone.lock() {
                                    *guard = next_sc.to_string();
                                }
                                r#"{"ok":true}"#.to_string()
                            } else {
                                let cur = sc_clone
                                    .lock()
                                    .map(|g| g.clone())
                                    .unwrap_or_else(|_| "double_heartsteel".to_string());
                                scenario_json(&cur).to_string()
                            };

                            let resp = format!(
                                "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                                body.len(),
                                body
                            );
                            let _ = stream.write_all(resp.as_bytes());
                            let _ = stream.flush();
                        }
                        Err(ref e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                            std::thread::sleep(Duration::from_millis(5));
                        }
                        Err(_) => break,
                    }
                }
            });

            Some(Self {
                port,
                scenario,
                stop,
                handle: Some(handle),
            })
        }

        fn set_scenario(&self, name: &str) {
            if let Ok(mut g) = self.scenario.lock() {
                *g = name.to_string();
            }
        }
    }

    impl Drop for InProcessMockServer {
        fn drop(&mut self) {
            self.stop.store(true, Ordering::Relaxed);
            if let Some(h) = self.handle.take() {
                let _ = h.join();
            }
        }
    }

    #[test]
    fn t04_strict_loopback_cert_guard() {
        assert!(is_strict_loopback_url(
            "https://127.0.0.1:2999/liveclientdata/allgamedata"
        ));
        assert!(is_strict_loopback_url(
            "http://127.0.0.1:12999/liveclientdata/allgamedata"
        ));
        assert!(is_strict_loopback_url(
            "https://localhost:2999/liveclientdata/allgamedata"
        ));
        assert!(!is_strict_loopback_url("https://api.deepseek.com/v1"));
        assert!(!is_strict_loopback_url("https://example.com:2999/allgamedata"));
    }

    #[test]
    fn t04_exact_riot_id_matching_and_no_spectator_impersonation() {
        let root = resolve_project_root();
        let db = StatsDb::load_from_root(&root).expect("StatsDb load");

        // Spectator mode: missing activePlayer must NOT impersonate allPlayers[0]
        let spectator_json = r#"{
            "gameData": { "gameTime": 100.0 },
            "allPlayers": [
                { "summonerName": "Stranger#CN1", "riotIdGameName": "Stranger", "championName": "Aatrox", "team": "ORDER", "isDead": false, "scores": { "kills": 1 }, "items": [] }
            ]
        }"#;
        assert!(parse_allgamedata_json(spectator_json, &db).is_err());

        // Prefix collision: active "FooBar" must NOT match player with riotIdGameName "Foo"
        let prefix_collision_json = r#"{
            "activePlayer": { "summonerName": "FooBar", "currentGold": 500.0 },
            "gameData": { "gameTime": 100.0 },
            "allPlayers": [
                { "summonerName": "Foo#1111", "riotIdGameName": "Foo", "championName": "Aatrox", "team": "ORDER", "isDead": false, "scores": { "kills": 0 }, "items": [] },
                { "summonerName": "FooBar", "riotIdGameName": "FooBar", "championName": "深渊巨口", "team": "ORDER", "isDead": false, "scores": { "kills": 2 }, "items": [] }
            ]
        }"#;
        let parsed = parse_allgamedata_json(prefix_collision_json, &db).expect("exact match");
        assert_eq!(parsed.hero_id.as_deref(), Some("96"));

        // Delimited `#` match: active "Foo#1111" matches player with riotIdGameName "Foo"
        let delimited_json = r#"{
            "activePlayer": { "summonerName": "Foo#1111", "currentGold": 750.0 },
            "gameData": { "gameTime": 120.0 },
            "allPlayers": [
                { "summonerName": "Other", "riotIdGameName": "Foo", "championName": "暴走萝莉", "team": "ORDER", "isDead": false, "scores": { "kills": 3 }, "items": [] }
            ]
        }"#;
        let parsed_delim = parse_allgamedata_json(delimited_json, &db).expect("delimited match");
        assert_eq!(parsed_delim.hero_id.as_deref(), Some("222"));
    }

    #[test]
    fn t04_mock_liveclient_four_scenarios_and_cross_match_reset() {
        let root = resolve_project_root();
        let db = Arc::new(StatsDb::load_from_root(&root).expect("StatsDb load"));
        let Some(server) = InProcessMockServer::try_start("double_heartsteel") else {
            // Sandboxed environment without loopback TCP bind: verify all 3 scenarios & reset directly via parser
            let patch_hs =
                parse_allgamedata_json(scenario_json("double_heartsteel"), &db).expect("hs parse");
            assert_eq!(patch_hs.hero_id.as_deref(), Some("96"));
            let mut state = lock_augment(&MatchState::default(), "1029");
            let plan_hs = apply_board_patch_and_evaluate(&mut state, &patch_hs, true, &db);
            assert!(state.owned_augments.is_empty());
            let alert_ids: Vec<&str> = plan_hs
                .counter_alerts
                .iter()
                .map(|a| a.id.as_str())
                .collect();
            assert!(alert_ids.contains(&"anti_heartsteel_stack"));
            assert!(alert_ids.contains(&"anti_heal_urgent"));

            state = lock_augment(&state, "1029");
            let patch_gray =
                parse_allgamedata_json(scenario_json("grayscreen_1650g"), &db).expect("gray parse");
            assert!(patch_gray.is_dead);
            assert_eq!(patch_gray.current_gold, 1650.0);
            let plan_gray = apply_board_patch_and_evaluate(&mut state, &patch_gray, false, &db);
            assert_eq!(
                plan_gray.shopping_plan.target_item_id.as_deref(),
                Some("3153")
            );
            assert!(!plan_gray.shopping_plan.recommended_buys.is_empty());

            let patch_new =
                parse_allgamedata_json(scenario_json("new_match"), &db).expect("new parse");
            assert_eq!(patch_new.hero_id.as_deref(), Some("222"));
            let _plan_new = apply_board_patch_and_evaluate(&mut state, &patch_new, true, &db);
            assert!(state.owned_augments.is_empty());
            assert_eq!(state.stage, 1);
            return;
        };

        let endpoint = format!("http://127.0.0.1:{}/liveclientdata/allgamedata", server.port);
        let mut sensor =
            LiveClient2999Sensor::new(Arc::clone(&db), Some(endpoint)).expect("sensor init");

        // First live connection MUST emit is_new_match = true (First-Match Reset)
        let (patch_hs, is_new_1) = sensor.poll_once_now().expect("mock server must respond");
        assert!(is_new_1, "First live connection must trigger is_new_match reset");
        assert_eq!(patch_hs.hero_id.as_deref(), Some("96")); // 深渊巨口 -> 96 克格莫
        assert_eq!(sensor.health().status, "ok");

        let mut state = lock_augment(&MatchState::default(), "1029");
        let plan_hs = apply_board_patch_and_evaluate(&mut state, &patch_hs, is_new_1, &db);
        // After first-match reset, pre-game augments were cleared cleanly
        assert!(state.owned_augments.is_empty());
        let alert_ids: Vec<&str> = plan_hs
            .counter_alerts
            .iter()
            .map(|a| a.id.as_str())
            .collect();
        assert!(alert_ids.contains(&"anti_heartsteel_stack"));
        assert!(alert_ids.contains(&"anti_heal_urgent"));

        // Lock an augment during match 1, then hot-switch scenario -> grayscreen_1650g
        state = lock_augment(&state, "1029");
        server.set_scenario("grayscreen_1650g");

        let (patch_gray, is_new_2) = sensor.poll_once_now().expect("poll grayscreen_1650g");
        assert!(!is_new_2, "Same match must NOT trigger is_new_match");
        assert!(patch_gray.is_dead);
        assert_eq!(patch_gray.current_gold, 1650.0);
        let plan_gray = apply_board_patch_and_evaluate(&mut state, &patch_gray, is_new_2, &db);
        assert_eq!(
            plan_gray.shopping_plan.target_item_id.as_deref(),
            Some("3153")
        );
        assert!(!plan_gray.shopping_plan.recommended_buys.is_empty());

        // Hot-switch scenario -> new_match (Jinx 暴走萝莉 -> 222, gameTime 12.0s)
        server.set_scenario("new_match");

        let (patch_new, is_new_3) = sensor.poll_once_now().expect("poll new_match");
        assert!(is_new_3, "Must detect cross-match reset");
        assert_eq!(patch_new.hero_id.as_deref(), Some("222")); // 暴走萝莉 -> 222 金克丝
        let _plan_new = apply_board_patch_and_evaluate(&mut state, &patch_new, is_new_3, &db);
        assert!(
            state.owned_augments.is_empty(),
            "OwnedAugments must be 100% cleared on new_match"
        );
        assert_eq!(state.stage, 1);
    }

    #[test]
    fn t04_normalizes_six_digit_mode_prefixed_items_and_parses_respawn_timer() {
        let root = resolve_project_root();
        let db = StatsDb::load_from_root(&root).expect("StatsDb load");

        assert_eq!(normalize_riot_item_id(223084, &db), "3084");
        assert_eq!(normalize_riot_item_id(223153, &db), "3153");

        let json = r#"{
            "activePlayer": { "summonerName": "HexTester#CN1", "currentGold": 1800.0 },
            "gameData": { "gameTime": 540.0 },
            "allPlayers": [
                {
                    "summonerName": "HexTester#CN1",
                    "championName": "深渊巨口",
                    "team": "ORDER",
                    "isDead": true,
                    "respawnTimer": 22.5,
                    "scores": { "kills": 3 },
                    "items": [{ "itemID": 223153 }]
                },
                {
                    "summonerName": "Enemy1",
                    "championName": "Aatrox",
                    "team": "CHAOS",
                    "isDead": false,
                    "scores": { "kills": 7 },
                    "items": [{ "itemID": 223084 }]
                }
            ]
        }"#;
        let patch = parse_allgamedata_json(json, &db).expect("parse 6-digit items & respawnTimer");
        assert_eq!(patch.owned_item_ids, vec!["3153"]);
        assert_eq!(patch.enemies[0].items, vec!["3084"]);
        assert!((patch.respawn_timer - 22.5).abs() < 1e-6);
    }

    #[test]
    fn t05_tencent_riot_id_tag_and_raw_champion_name_populates_enemies_and_melee_counts() {
        let root = resolve_project_root();
        let db = StatsDb::load_from_root(&root).expect("StatsDb load");

        let json = r#"{
            "activePlayer": { "summonerName": "hextester#QQ9", "currentGold": 950.0 },
            "gameData": { "gameTime": 180.0 },
            "allPlayers": [
                {
                    "summonerName": "HexTester#CN1",
                    "championName": "",
                    "rawChampionName": "game_character_displayname_Corki",
                    "team": "ORDER",
                    "isDead": false,
                    "scores": { "kills": 1 },
                    "items": []
                },
                {
                    "summonerName": "E1",
                    "championName": "",
                    "rawChampionName": "game_character_displayname_Darius",
                    "team": "CHAOS",
                    "isDead": false,
                    "scores": { "kills": 2 },
                    "items": []
                },
                {
                    "summonerName": "E2",
                    "championName": "",
                    "rawChampionName": "game_character_displayname_Garen",
                    "team": "CHAOS",
                    "isDead": false,
                    "scores": { "kills": 0 },
                    "items": []
                },
                {
                    "summonerName": "E3",
                    "championName": "",
                    "rawChampionName": "game_character_displayname_Aatrox",
                    "team": "CHAOS",
                    "isDead": false,
                    "scores": { "kills": 1 },
                    "items": []
                },
                {
                    "summonerName": "E4",
                    "championName": "",
                    "rawChampionName": "game_character_displayname_Corki",
                    "team": "CHAOS",
                    "isDead": false,
                    "scores": { "kills": 0 },
                    "items": []
                },
                {
                    "summonerName": "E5",
                    "championName": "",
                    "rawChampionName": "game_character_displayname_Jinx",
                    "team": "CHAOS",
                    "isDead": false,
                    "scores": { "kills": 3 },
                    "items": []
                }
            ]
        }"#;

        let patch = parse_allgamedata_json(json, &db).expect("parse Tencent riotId/rawChampionName");
        assert_eq!(patch.hero_id.as_deref(), Some("42"));
        assert_eq!(patch.enemies.len(), 5);
        let melee_cnt = patch
            .enemies
            .iter()
            .filter(|e| crate::engine::is_melee_champion(&e.champion_name) == Some(true))
            .count();
        assert_eq!(melee_cnt, 3);
    }
}
