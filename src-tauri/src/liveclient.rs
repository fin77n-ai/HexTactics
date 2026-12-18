use crate::domain::{MatchState, TacticalPlan};
use crate::engine::TacticsEngine;
use crate::sensor::{BoardSnapshotPatch, EnemySnapshotDto, GameEvent, ObservationSource};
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
    item_id: u32,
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
    #[serde(default)]
    scores: RiotScores,
    #[serde(default)]
    items: Vec<RiotItem>,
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

fn player_matches_active(p: &RiotPlayer, active: &RiotActivePlayer) -> bool {
    if !active.riot_id.is_empty() && p.riot_id == active.riot_id {
        return true;
    }
    if !active.summoner_name.is_empty() && p.summoner_name == active.summoner_name {
        return true;
    }
    if !active.riot_id_game_name.is_empty() && p.riot_id_game_name == active.riot_id_game_name {
        return true;
    }
    if !active.summoner_name.is_empty()
        && !p.riot_id_game_name.is_empty()
        && active.summoner_name.starts_with(&p.riot_id_game_name)
    {
        return true;
    }
    false
}

pub fn parse_allgamedata_json(raw_json: &str, db: &StatsDb) -> Result<BoardSnapshotPatch, String> {
    let payload: RiotAllGameData =
        serde_json::from_str(raw_json).map_err(|e| format!("Invalid 2999 JSON: {e}"))?;
    if payload.all_players.is_empty() {
        return Err("allPlayers is empty".to_string());
    }

    let active = payload.active_player.as_ref();
    let me = active
        .and_then(|act| {
            payload
                .all_players
                .iter()
                .find(|p| player_matches_active(p, act))
        })
        .or_else(|| payload.all_players.first())
        .ok_or_else(|| "Unable to locate active player".to_string())?;

    let hero_id = db
        .resolve_hero_id(&me.champion_name)
        .or_else(|| {
            if me.raw_champion_name.is_empty() {
                None
            } else {
                db.resolve_hero_id(&me.raw_champion_name)
            }
        });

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
            .map(|i| i.item_id.to_string())
            .collect();
        if p.team == my_team {
            if item_ids
                .iter()
                .any(|id| grievous_ids.contains(id.as_str()))
            {
                ally_has_anti_heal = true;
            }
        } else {
            enemies.push(EnemySnapshotDto {
                champion_name: p.champion_name.clone(),
                kills: p.scores.kills,
                items: item_ids,
            });
        }
    }

    let owned_item_ids: Vec<String> = me
        .items
        .iter()
        .filter(|i| i.item_id > 0)
        .map(|i| i.item_id.to_string())
        .collect();

    Ok(BoardSnapshotPatch {
        hero_id,
        is_dead: me.is_dead,
        current_gold: active.map(|a| a.current_gold).unwrap_or(0.0),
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
            force_poll: false,
        })
    }

    pub fn poll_once_now(&mut self) -> Option<(BoardSnapshotPatch, bool)> {
        let resp = self.client.get(&self.url).send().ok()?;
        if !resp.status().is_success() {
            return None;
        }
        let body = resp.text().ok()?;
        let patch = parse_allgamedata_json(&body, &self.db).ok()?;

        let time_went_backwards = self
            .last_game_time
            .map(|prev| patch.game_time_seconds + 20.0 < prev)
            .unwrap_or(false);
        let hero_changed = match (&self.last_hero_id, &patch.hero_id) {
            (Some(prev_h), Some(new_h)) => prev_h != new_h,
            _ => false,
        };
        let is_new_match = time_went_backwards || hero_changed;

        self.last_game_time = Some(patch.game_time_seconds);
        if patch.hero_id.is_some() {
            self.last_hero_id = patch.hero_id.clone();
        }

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
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::lock_augment;
    use crate::roi::resolve_project_root;
    use std::process::{Child, Command, Stdio};

    struct MockServerGuard(Child);
    impl Drop for MockServerGuard {
        fn drop(&mut self) {
            let _ = self.0.kill();
            let _ = self.0.wait();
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
    fn t04_mock_liveclient_four_scenarios_and_cross_match_reset() {
        let root = resolve_project_root();
        let db = Arc::new(StatsDb::load_from_root(&root).expect("StatsDb load"));
        let probe_listener =
            std::net::TcpListener::bind("127.0.0.1:0").expect("ephemeral loopback port");
        let port = probe_listener.local_addr().unwrap().port();
        drop(probe_listener);

        let script = root.join("scripts").join("mock-liveclient.ps1");
        let ps_exe = r"C:\Windows\System32\WindowsPowerShell\v1.0\powershell.exe";
        let spawn_bin = if std::path::Path::new(ps_exe).exists() {
            ps_exe
        } else {
            "powershell.exe"
        };

        let child = Command::new(spawn_bin)
            .args([
                "-NoProfile",
                "-ExecutionPolicy",
                "Bypass",
                "-File",
                script.to_str().unwrap(),
                "-Port",
                &port.to_string(),
                "-Scenario",
                "double_heartsteel",
            ])
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .expect("spawn mock-liveclient.ps1");
        let mut guard = MockServerGuard(child);

        let endpoint = format!("http://127.0.0.1:{port}/liveclientdata/allgamedata");
        let mut sensor =
            LiveClient2999Sensor::new(Arc::clone(&db), Some(endpoint)).expect("sensor init");

        let deadline = Instant::now() + Duration::from_secs(12);
        let mut first_poll = None;
        while Instant::now() < deadline {
            if let Some(res) = sensor.poll_once_now() {
                first_poll = Some(res);
                break;
            }
            if let Ok(Some(status)) = guard.0.try_wait() {
                let mut err_s = String::new();
                if let Some(mut se) = guard.0.stderr.take() {
                    use std::io::Read;
                    let _ = se.read_to_string(&mut err_s);
                }
                panic!("mock-liveclient.ps1 exited early ({status}): {err_s}");
            }
            std::thread::sleep(Duration::from_millis(150));
        }
        let (patch_hs, is_new_1) = first_poll.expect("mock server must respond");
        assert!(!is_new_1);
        assert_eq!(patch_hs.hero_id.as_deref(), Some("96")); // 深渊巨口 -> 96 克格莫

        let mut state = lock_augment(&MatchState::default(), "1029");
        let plan_hs = apply_board_patch_and_evaluate(&mut state, &patch_hs, is_new_1, &db);
        let alert_ids: Vec<&str> = plan_hs
            .counter_alerts
            .iter()
            .map(|a| a.id.as_str())
            .collect();
        assert!(alert_ids.contains(&"anti_heartsteel_stack"));
        assert!(alert_ids.contains(&"anti_heal_urgent"));

        // Hot-switch scenario -> grayscreen_1650g
        let switch_client = Client::builder().no_proxy().build().unwrap();
        let sw1 = switch_client
            .get(format!("http://127.0.0.1:{port}/_scenario/grayscreen_1650g"))
            .send()
            .expect("switch to grayscreen_1650g");
        assert!(sw1.status().is_success());

        let (patch_gray, is_new_2) = sensor.poll_once_now().expect("poll grayscreen_1650g");
        assert!(!is_new_2);
        assert!(patch_gray.is_dead);
        assert_eq!(patch_gray.current_gold, 1650.0);
        let plan_gray = apply_board_patch_and_evaluate(&mut state, &patch_gray, is_new_2, &db);
        assert_eq!(
            plan_gray.shopping_plan.target_item_id.as_deref(),
            Some("3153")
        );
        assert!(!plan_gray.shopping_plan.recommended_buys.is_empty());

        // Hot-switch scenario -> new_match (Jinx 暴走萝莉 -> 222, gameTime 12.0s)
        let sw2 = switch_client
            .get(format!("http://127.0.0.1:{port}/_scenario/new_match"))
            .send()
            .expect("switch to new_match");
        assert!(sw2.status().is_success());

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
}
