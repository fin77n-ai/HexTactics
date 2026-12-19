use reqwest::blocking::Client;
use reqwest::StatusCode;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::HashSet;
use std::fs;
#[cfg(target_os = "windows")]
use std::path::Path;
use std::path::PathBuf;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

#[cfg(target_os = "windows")]
const MAX_DRIVE_ROOT_ENTRIES: usize = 64;
const LCU_REQUEST_TIMEOUT_MS: u64 = 700;
const LCU_CONNECT_TIMEOUT_MS: u64 = 400;

/// Parsed credentials from the League Client `lockfile`.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct LcuCredentials {
    pub port: u16,
    pub password: String,
    pub protocol: String,
}

/// Raw Champ Select snapshot read from local LCU `/lol-champ-select/v1/session`.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct ChampSelectRawSnapshot {
    /// Local player's assigned or intended champion ID (`0` if none yet).
    pub my_champion_id: u32,
    /// ARAM / ARAM Mayhem reroll bench champion IDs (unique, non-zero).
    pub bench_champion_ids: Vec<u32>,
    /// Allied locked/assigned champion IDs (excluding `0` and local player).
    pub team_champion_ids: Vec<u32>,
    /// Current champ select timer phase, e.g. `"PLANNING"`, `"BAN_PICK"`, `"FINALIZATION"`.
    pub phase: String,
    /// Remaining seconds in the current phase.
    pub time_left_sec: u32,
}

/// Parse League Client `lockfile` content of the form:
/// `LeagueClient:12345:54321:secretpass:https`
pub fn parse_lockfile_content(raw: &str) -> Option<LcuCredentials> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }
    let parts: Vec<&str> = trimmed.split(':').collect();
    if parts.len() != 5 {
        return None;
    }
    let port: u16 = parts[2].trim().parse().ok()?;
    if port == 0 {
        return None;
    }
    let password = parts[3].trim();
    if password.is_empty() {
        return None;
    }
    let protocol = parts[4].trim().to_ascii_lowercase();
    if protocol != "https" && protocol != "http" {
        return None;
    }
    Some(LcuCredentials {
        port,
        password: password.to_string(),
        protocol,
    })
}

/// Build candidate `lockfile` paths for a given Windows drive letter (e.g. `'C'`).
#[cfg(target_os = "windows")]
fn windows_drive_candidate_paths(drive: char) -> Vec<PathBuf> {
    let root = format!("{drive}:\\");
    let root_path = Path::new(&root);
    let mut paths = vec![
        root_path.join(r"WeGameApps\英雄联盟\LeagueClient\lockfile"),
        root_path.join(r"英雄联盟\LeagueClient\lockfile"),
        root_path.join(r"Program Files\腾讯游戏\英雄联盟\LeagueClient\lockfile"),
        root_path.join(r"Program Files (x86)\腾讯游戏\英雄联盟\LeagueClient\lockfile"),
        root_path.join(r"腾讯游戏\英雄联盟\LeagueClient\lockfile"),
        root_path.join(r"Game\英雄联盟\LeagueClient\lockfile"),
        root_path.join(r"Games\英雄联盟\LeagueClient\lockfile"),
        root_path.join(r"Riot Games\League of Legends\lockfile"),
    ];

    // Fast bounded 1-level scan on existing drive roots:
    // `{drive}:\*\英雄联盟\LeagueClient\lockfile` and `{drive}:\*\LeagueClient\lockfile`
    if let Ok(entries) = fs::read_dir(root_path) {
        for entry in entries.take(MAX_DRIVE_ROOT_ENTRIES).flatten() {
            let dir_path = entry.path();
            if dir_path.is_dir() {
                paths.push(dir_path.join("英雄联盟").join("LeagueClient").join("lockfile"));
                paths.push(dir_path.join("LeagueClient").join("lockfile"));
            }
        }
    }

    paths
}

/// Collect candidate lockfile paths using pure filesystem inspection.
fn collect_candidate_lockfile_paths() -> Vec<PathBuf> {
    let mut candidates = Vec::new();

    if let Ok(env_path) = std::env::var("HEXTACTICS_LCU_LOCKFILE") {
        let trimmed = env_path.trim();
        if !trimmed.is_empty() {
            candidates.push(PathBuf::from(trimmed));
        }
    }

    #[cfg(target_os = "windows")]
    {
        for drive in 'C'..='Z' {
            let root = format!("{drive}:\\");
            if Path::new(&root).exists() {
                candidates.extend(windows_drive_candidate_paths(drive));
            }
        }
    }

    candidates
}

/// Pick the most recently modified readable lockfile whose parsed credentials succeed.
pub fn discover_lcu_credentials_in_paths(paths: &[PathBuf]) -> Option<LcuCredentials> {
    let mut best: Option<(SystemTime, LcuCredentials)> = None;

    for path in paths {
        let Ok(content) = fs::read_to_string(path) else {
            continue;
        };
        let Some(creds) = parse_lockfile_content(&content) else {
            continue;
        };
        let mtime = fs::metadata(path)
            .and_then(|m| m.modified())
            .unwrap_or(UNIX_EPOCH);

        let should_replace = match &best {
            None => true,
            Some((best_mtime, _)) => mtime >= *best_mtime,
        };
        if should_replace {
            best = Some((mtime, creds));
        }
    }

    best.map(|(_, creds)| creds)
}

/// Pure filesystem lockfile discovery (zero process or memory inspection).
pub fn discover_lcu_credentials() -> Option<LcuCredentials> {
    let candidates = collect_candidate_lockfile_paths();
    discover_lcu_credentials_in_paths(&candidates)
}

/// Parse `/lol-champ-select/v1/session` JSON into a `ChampSelectRawSnapshot`.
pub fn parse_champ_select_session_json(val: &Value) -> Option<ChampSelectRawSnapshot> {
    let local_cell_id = val.get("localPlayerCellId").and_then(Value::as_u64);

    let mut my_champion_id: u32 = 0;
    let mut team_champion_ids: Vec<u32> = Vec::new();
    let mut seen_team: HashSet<u32> = HashSet::new();

    if let Some(my_team) = val.get("myTeam").and_then(Value::as_array) {
        for member in my_team {
            let cell_id = member.get("cellId").and_then(Value::as_u64);
            let champ_id = member
                .get("championId")
                .and_then(Value::as_u64)
                .unwrap_or(0) as u32;
            let pick_intent = member
                .get("championPickIntent")
                .and_then(Value::as_u64)
                .unwrap_or(0) as u32;

            if local_cell_id.is_some() && cell_id == local_cell_id {
                my_champion_id = if champ_id > 0 { champ_id } else { pick_intent };
            } else if champ_id > 0 && seen_team.insert(champ_id) {
                team_champion_ids.push(champ_id);
            }
        }
    }

    let mut bench_champion_ids: Vec<u32> = Vec::new();
    let mut seen_bench: HashSet<u32> = HashSet::new();
    if let Some(bench) = val.get("benchChampions").and_then(Value::as_array) {
        for entry in bench {
            let champ_id = entry
                .get("championId")
                .and_then(Value::as_u64)
                .unwrap_or(0) as u32;
            if champ_id > 0 && seen_bench.insert(champ_id) {
                bench_champion_ids.push(champ_id);
            }
        }
    }

    if my_champion_id == 0 && bench_champion_ids.is_empty() {
        return None;
    }

    let timer = val.get("timer");
    let phase = timer
        .and_then(|t| t.get("phase"))
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or("FINALIZATION")
        .to_string();

    let time_left_ms = timer
        .and_then(|t| t.get("adjustedTimeLeftInPhase"))
        .and_then(Value::as_u64)
        .unwrap_or(0);
    let time_left_sec = (time_left_ms / 1000) as u32;

    Some(ChampSelectRawSnapshot {
        my_champion_id,
        bench_champion_ids,
        team_champion_ids,
        phase,
        time_left_sec,
    })
}

/// Read-only local LCU poller for Champ Select sessions.
pub struct LcuPoller {
    client: Client,
    cached_creds: Option<LcuCredentials>,
}

impl LcuPoller {
    pub fn new() -> Result<Self, String> {
        let client = Client::builder()
            .timeout(Duration::from_millis(LCU_REQUEST_TIMEOUT_MS))
            .connect_timeout(Duration::from_millis(LCU_CONNECT_TIMEOUT_MS))
            .no_proxy()
            // Loopback 127.0.0.1 only: Riot LCU uses a local self-signed certificate.
            .danger_accept_invalid_certs(true)
            .build()
            .map_err(|e| format!("Failed to build LCU HTTP client: {e}"))?;
        Ok(Self {
            client,
            cached_creds: None,
        })
    }

    /// Clear any cached lockfile credentials (forces re-discovery on next poll).
    pub fn invalidate_credentials(&mut self) {
        self.cached_creds = None;
    }

    /// Poll `GET https://127.0.0.1:{port}/lol-champ-select/v1/session`.
    ///
    /// - Returns `Ok(None)` when no lockfile is found or LCU returns `404` (not in Champ Select).
    /// - Returns `Ok(Some(snapshot))` when an active Champ Select session is parsed.
    /// - Clears cached credentials and returns `Err(...)` on connection failure or `401`/`403`.
    pub fn poll_champ_select(&mut self) -> Result<Option<ChampSelectRawSnapshot>, String> {
        if self.cached_creds.is_none() {
            self.cached_creds = discover_lcu_credentials();
        }
        let Some(creds) = self.cached_creds.clone() else {
            return Ok(None);
        };

        let scheme = if creds.protocol == "http" {
            "http"
        } else {
            "https"
        };
        let url = format!("{scheme}://127.0.0.1:{}/lol-champ-select/v1/session", creds.port);

        let resp = match self
            .client
            .get(&url)
            .basic_auth("riot", Some(&creds.password))
            .send()
        {
            Ok(r) => r,
            Err(e) => {
                self.cached_creds = None;
                return Err(format!("LCU request failed: {e}"));
            }
        };

        match resp.status() {
            StatusCode::NOT_FOUND => Ok(None),
            StatusCode::UNAUTHORIZED | StatusCode::FORBIDDEN => {
                self.cached_creds = None;
                Err(format!("LCU auth rejected: HTTP {}", resp.status()))
            }
            status if !status.is_success() => Err(format!("LCU HTTP {}", status)),
            _ => {
                let val: Value = resp
                    .json()
                    .map_err(|e| format!("LCU session JSON parse error: {e}"))?;
                Ok(parse_champ_select_session_json(&val))
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::thread;

    #[test]
    fn parse_lockfile_valid_and_invalid() {
        let valid = parse_lockfile_content("LeagueClient:12345:54321:secretpass:https\n")
            .expect("valid lockfile");
        assert_eq!(
            valid,
            LcuCredentials {
                port: 54321,
                password: "secretpass".to_string(),
                protocol: "https".to_string(),
            }
        );

        assert!(parse_lockfile_content("").is_none());
        assert!(parse_lockfile_content("LeagueClient:12345:0:secretpass:https").is_none());
        assert!(parse_lockfile_content("LeagueClient:12345:54321::https").is_none());
        assert!(parse_lockfile_content("LeagueClient:12345:54321:secretpass").is_none());
        assert!(parse_lockfile_content("LeagueClient:12345:notaport:secretpass:https").is_none());
        assert!(parse_lockfile_content("LeagueClient:12345:54321:secretpass:ftp").is_none());
    }

    #[test]
    fn discover_credentials_picks_most_recently_modified_valid_lockfile() {
        let dir = std::env::temp_dir().join(format!(
            "hextactics_lcu_test_{}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).expect("create temp dir");

        let older = dir.join("lockfile_old");
        let newer = dir.join("lockfile_new");
        let invalid = dir.join("lockfile_bad");

        fs::write(&older, "LeagueClient:100:11111:oldpass:https").expect("write older");
        thread::sleep(Duration::from_millis(25));
        fs::write(&newer, "LeagueClient:200:22222:newpass:https").expect("write newer");
        fs::write(&invalid, "corrupted_lockfile").expect("write invalid");

        let found = discover_lcu_credentials_in_paths(&[older.clone(), invalid.clone(), newer.clone()])
            .expect("should discover newer lockfile");
        assert_eq!(found.port, 22222);
        assert_eq!(found.password, "newpass");

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn parse_champ_select_aram_mayhem_bench_and_timer() {
        let session: Value = serde_json::json!({
            "localPlayerCellId": 2,
            "myTeam": [
                { "cellId": 0, "championId": 81, "championPickIntent": 0 },
                { "cellId": 1, "championId": 0, "championPickIntent": 0 },
                { "cellId": 2, "championId": 96, "championPickIntent": 0 },
                { "cellId": 3, "championId": 222, "championPickIntent": 0 },
                { "cellId": 4, "championId": 81, "championPickIntent": 0 }
            ],
            "benchChampions": [
                { "championId": 157 },
                { "championId": 67 },
                { "championId": 157 },
                { "championId": 0 }
            ],
            "timer": {
                "phase": "FINALIZATION",
                "adjustedTimeLeftInPhase": 42900
            }
        });

        let snap = parse_champ_select_session_json(&session).expect("valid ARAM session");
        assert_eq!(snap.my_champion_id, 96);
        assert_eq!(snap.bench_champion_ids, vec![157, 67]);
        assert_eq!(snap.team_champion_ids, vec![81, 222]);
        assert_eq!(snap.phase, "FINALIZATION");
        assert_eq!(snap.time_left_sec, 42);
    }

    #[test]
    fn parse_champ_select_pick_intent_fallback_and_default_phase() {
        let session: Value = serde_json::json!({
            "localPlayerCellId": 1,
            "myTeam": [
                { "cellId": 1, "championId": 0, "championPickIntent": 42 }
            ],
            "benchChampions": [],
            "timer": {
                "phase": "",
                "adjustedTimeLeftInPhase": 15000
            }
        });

        let snap = parse_champ_select_session_json(&session).expect("pick intent fallback");
        assert_eq!(snap.my_champion_id, 42);
        assert!(snap.bench_champion_ids.is_empty());
        assert!(snap.team_champion_ids.is_empty());
        assert_eq!(snap.phase, "FINALIZATION");
        assert_eq!(snap.time_left_sec, 15);
    }

    #[test]
    fn parse_champ_select_empty_or_non_active_returns_none() {
        let empty: Value = serde_json::json!({});
        assert!(parse_champ_select_session_json(&empty).is_none());

        let no_picks: Value = serde_json::json!({
            "localPlayerCellId": 0,
            "myTeam": [
                { "cellId": 0, "championId": 0, "championPickIntent": 0 }
            ],
            "benchChampions": [],
            "timer": {
                "phase": "PLANNING",
                "adjustedTimeLeftInPhase": 20000
            }
        });
        assert!(parse_champ_select_session_json(&no_picks).is_none());
    }
}
