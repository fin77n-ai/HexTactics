use reqwest::blocking::Client;
use reqwest::StatusCode;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{HashMap, HashSet};
use std::fs::{self, File};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

#[cfg(target_os = "windows")]
const MAX_SCAN_ENTRIES_PER_DIR: usize = 48;
const MAX_LOG_FILES_PER_DIR: usize = 3;
const MAX_LOG_AGE_SECS: u64 = 12 * 3600;
const MAX_LOG_READ_BYTES: u64 = 256 * 1024;
const LCU_REQUEST_TIMEOUT_MS: u64 = 700;
const LCU_CONNECT_TIMEOUT_MS: u64 = 400;

/// Parsed credentials from the League Client `lockfile` or WeGame log fallback.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct LcuCredentials {
    pub port: u16,
    pub password: String,
    pub protocol: String,
}

/// High-level LCU connection and Champ Select polling state.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub enum LcuPollState {
    Offline,
    LobbyIdle,
    InChampSelect(ChampSelectRawSnapshot),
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

fn extract_flag_value<'a>(chunk: &'a str, flag: &str) -> Option<&'a str> {
    let idx = chunk.find(flag)?;
    let mut rest = &chunk[idx + flag.len()..];
    if let Some(stripped) = rest.strip_prefix('"').or_else(|| rest.strip_prefix('\'')) {
        rest = stripped;
    }
    let end = rest
        .find(|c: char| c.is_whitespace() || matches!(c, '"' | '\'' | ',' | ';' | ')' | ']' | '}'))
        .unwrap_or(rest.len());
    let val = &rest[..end];
    if val.is_empty() {
        None
    } else {
        Some(val)
    }
}

fn parse_lcu_url_credentials(chunk: &str, prefix: &str, protocol: &str) -> Option<LcuCredentials> {
    let mut search = chunk;
    while let Some(idx) = search.find(prefix) {
        let after = &search[idx + prefix.len()..];
        if let Some(at_idx) = after.find('@') {
            let token = &after[..at_idx];
            if !token.is_empty() && !token.chars().any(char::is_whitespace) {
                let host_part = &after[at_idx + 1..];
                if let Some(port_part) = host_part.strip_prefix("127.0.0.1:") {
                    let digits_len = port_part
                        .bytes()
                        .take_while(|b| b.is_ascii_digit())
                        .count();
                    if digits_len > 0 {
                        if let Ok(port) = port_part[..digits_len].parse::<u16>() {
                            if port > 0 {
                                return Some(LcuCredentials {
                                    port,
                                    password: token.to_string(),
                                    protocol: protocol.to_string(),
                                });
                            }
                        }
                    }
                }
            }
        }
        search = after;
    }
    None
}

/// Extract LCU connection credentials from a LeagueClient log chunk.
///
/// Supports both CLI flag style (`--app-port=NNNNN` + `--remoting-auth-token=XXXXX`)
/// and loopback URL style (`https://riot:XXXXX@127.0.0.1:NNNNN`).
pub fn parse_lcu_log_credentials(chunk: &str) -> Option<LcuCredentials> {
    if let (Some(port_str), Some(token)) = (
        extract_flag_value(chunk, "--app-port="),
        extract_flag_value(chunk, "--remoting-auth-token="),
    ) {
        if let Ok(port) = port_str.parse::<u16>() {
            if port > 0 {
                return Some(LcuCredentials {
                    port,
                    password: token.to_string(),
                    protocol: "https".to_string(),
                });
            }
        }
    }

    parse_lcu_url_credentials(chunk, "https://riot:", "https")
        .or_else(|| parse_lcu_url_credentials(chunk, "http://riot:", "http"))
}

#[cfg(target_os = "windows")]
fn is_skipped_windows_dir(path: &Path) -> bool {
    let Some(name) = path.file_name().and_then(|n| n.to_str()) else {
        return true;
    };
    matches!(
        name.to_ascii_lowercase().as_str(),
        "windows"
            | "users"
            | "$recycle.bin"
            | "system volume information"
            | "programdata"
            | "recovery"
    )
}

/// Build candidate LeagueClient directories for a given Windows drive letter (e.g. `'C'`).
#[cfg(target_os = "windows")]
fn windows_drive_candidate_dirs(drive: char) -> Vec<PathBuf> {
    let root = format!("{drive}:\\");
    let root_path = Path::new(&root);
    let mut dirs = vec![
        root_path.join(r"WeGameApps\英雄联盟\LeagueClient"),
        root_path.join(r"英雄联盟\LeagueClient"),
        root_path.join(r"腾讯游戏\英雄联盟\LeagueClient"),
        root_path.join(r"Program Files\腾讯游戏\英雄联盟\LeagueClient"),
        root_path.join(r"Program Files (x86)\腾讯游戏\英雄联盟\LeagueClient"),
        root_path.join(r"Program Files\WeGameApps\英雄联盟\LeagueClient"),
        root_path.join(r"Program Files (x86)\WeGameApps\英雄联盟\LeagueClient"),
        root_path.join(r"Program Files\英雄联盟\LeagueClient"),
        root_path.join(r"Program Files (x86)\英雄联盟\LeagueClient"),
        root_path.join(r"Riot Games\League of Legends"),
    ];

    // Bounded 1-level and 2-level scan on existing drive roots.
    if let Ok(level1_entries) = fs::read_dir(root_path) {
        for entry1 in level1_entries.take(MAX_SCAN_ENTRIES_PER_DIR).flatten() {
            let dir1 = entry1.path();
            if !dir1.is_dir() || is_skipped_windows_dir(&dir1) {
                continue;
            }
            dirs.push(dir1.join("英雄联盟").join("LeagueClient"));
            dirs.push(dir1.join("WeGameApps").join("英雄联盟").join("LeagueClient"));
            dirs.push(dir1.join("腾讯游戏").join("英雄联盟").join("LeagueClient"));
            dirs.push(dir1.join("LeagueClient"));

            if let Ok(level2_entries) = fs::read_dir(&dir1) {
                for entry2 in level2_entries.take(MAX_SCAN_ENTRIES_PER_DIR).flatten() {
                    let dir2 = entry2.path();
                    if !dir2.is_dir() || is_skipped_windows_dir(&dir2) {
                        continue;
                    }
                    dirs.push(dir2.join("英雄联盟").join("LeagueClient"));
                    dirs.push(dir2.join("WeGameApps").join("英雄联盟").join("LeagueClient"));
                    dirs.push(dir2.join("腾讯游戏").join("英雄联盟").join("LeagueClient"));
                }
            }
        }
    }

    dirs
}

/// Collect candidate LeagueClient directories using pure filesystem inspection.
fn collect_candidate_league_client_dirs() -> Vec<PathBuf> {
    let mut dirs = Vec::new();

    if let Ok(env_dir) = std::env::var("HEXTACTICS_LOL_DIR") {
        let trimmed = env_dir.trim();
        if !trimmed.is_empty() {
            let base = PathBuf::from(trimmed);
            dirs.push(base.join("LeagueClient"));
            dirs.push(base);
        }
    }

    #[cfg(target_os = "windows")]
    {
        for drive in 'C'..='Z' {
            let root = format!("{drive}:\\");
            if Path::new(&root).exists() {
                dirs.extend(windows_drive_candidate_dirs(drive));
            }
        }
    }

    dirs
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

fn read_log_prefix(path: &Path) -> Option<String> {
    let file = File::open(path).ok()?;
    let mut buf = Vec::new();
    file.take(MAX_LOG_READ_BYTES).read_to_end(&mut buf).ok()?;
    Some(String::from_utf8_lossy(&buf).into_owned())
}

fn discover_credentials_in_log_dir(dir: &Path) -> Option<(SystemTime, LcuCredentials)> {
    let logs_dir = dir.join("Logs").join("LeagueClient Logs");
    let entries = fs::read_dir(&logs_dir).ok()?;
    let now = SystemTime::now();
    let max_age = Duration::from_secs(MAX_LOG_AGE_SECS);

    let mut recent_logs: Vec<(SystemTime, PathBuf)> = Vec::new();
    for entry in entries.flatten() {
        let path = entry.path();
        let Some(name) = path.file_name().and_then(|n| n.to_str()) else {
            continue;
        };
        if !(name.ends_with("_LeagueClientUx.log") || name.ends_with("_LeagueClient.log")) {
            continue;
        }
        let Ok(meta) = entry.metadata() else {
            continue;
        };
        if !meta.is_file() {
            continue;
        }
        let Ok(mtime) = meta.modified() else {
            continue;
        };
        let age = now.duration_since(mtime).unwrap_or(Duration::ZERO);
        if age > max_age {
            continue;
        }
        recent_logs.push((mtime, path));
    }

    recent_logs.sort_by_key(|a| std::cmp::Reverse(a.0));
    for (mtime, path) in recent_logs.into_iter().take(MAX_LOG_FILES_PER_DIR) {
        if let Some(chunk) = read_log_prefix(&path) {
            if let Some(creds) = parse_lcu_log_credentials(&chunk) {
                return Some((mtime, creds));
            }
        }
    }

    None
}

/// Discover LCU credentials across candidate LeagueClient directories using both
/// `lockfile` (Method A) and recent `Logs/LeagueClient Logs` fallback (Method B).
pub fn discover_lcu_credentials_in_dirs(dirs: &[PathBuf]) -> Option<LcuCredentials> {
    let mut best: Option<(SystemTime, LcuCredentials)> = None;

    for dir in dirs {
        if !dir.is_dir() {
            continue;
        }

        // Method A: `<dir>/lockfile`
        let lockfile_path = dir.join("lockfile");
        if let Ok(content) = fs::read_to_string(&lockfile_path) {
            if let Some(creds) = parse_lockfile_content(&content) {
                let mtime = fs::metadata(&lockfile_path)
                    .and_then(|m| m.modified())
                    .unwrap_or(UNIX_EPOCH);
                let should_replace = best.as_ref().map_or(true, |(b, _)| mtime >= *b);
                if should_replace {
                    best = Some((mtime, creds));
                }
            }
        }

        // Method B: CN WeGame log fallback in `<dir>/Logs/LeagueClient Logs`
        if let Some((mtime, creds)) = discover_credentials_in_log_dir(dir) {
            let should_replace = best.as_ref().map_or(true, |(b, _)| mtime >= *b);
            if should_replace {
                best = Some((mtime, creds));
            }
        }
    }

    best.map(|(_, creds)| creds)
}

/// Pure filesystem LCU credential discovery (zero OS-level inspection).
pub fn discover_lcu_credentials() -> Option<LcuCredentials> {
    if let Ok(env_path) = std::env::var("HEXTACTICS_LCU_LOCKFILE") {
        let trimmed = env_path.trim();
        if !trimmed.is_empty() {
            let path = PathBuf::from(trimmed);
            if let Some(creds) = discover_lcu_credentials_in_paths(&[path]) {
                return Some(creds);
            }
        }
    }

    let dirs = collect_candidate_league_client_dirs();
    discover_lcu_credentials_in_dirs(&dirs)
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

    /// Poll local LCU and distinguish `Offline`, `LobbyIdle`, and `InChampSelect`.
    ///
    /// - Returns `LcuPollState::LobbyIdle` when LCU responds with HTTP `404` or `400`
    ///   (or an empty session payload): the client is alive and connected, just not in Champ Select.
    /// - Clears cached credentials and returns `LcuPollState::Offline` on network failure,
    ///   timeout, or `401`/`403` auth rejection so the next poll re-discovers fresh port/token.
    pub fn poll_state(&mut self) -> LcuPollState {
        if self.cached_creds.is_none() {
            self.cached_creds = discover_lcu_credentials();
        }
        let Some(creds) = self.cached_creds.clone() else {
            return LcuPollState::Offline;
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
            Err(_) => {
                self.cached_creds = None;
                return LcuPollState::Offline;
            }
        };

        match resp.status() {
            StatusCode::NOT_FOUND | StatusCode::BAD_REQUEST => LcuPollState::LobbyIdle,
            StatusCode::UNAUTHORIZED | StatusCode::FORBIDDEN => {
                self.cached_creds = None;
                LcuPollState::Offline
            }
            status if !status.is_success() => LcuPollState::LobbyIdle,
            _ => match resp.json::<Value>() {
                Ok(val) => match parse_champ_select_session_json(&val) {
                    Some(snap) => LcuPollState::InChampSelect(snap),
                    None => LcuPollState::LobbyIdle,
                },
                Err(_) => LcuPollState::LobbyIdle,
            },
        }
    }

    /// Poll `GET https://127.0.0.1:{port}/lol-champ-select/v1/session`.
    ///
    /// - Returns `Ok(None)` when no credentials are found or LCU returns `404`/`400` (not in Champ Select).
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
            StatusCode::NOT_FOUND | StatusCode::BAD_REQUEST => Ok(None),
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

/// Minimal RFC 4648 standard Base64 encoder (zero external crate dependency).
pub(crate) fn base64_encode(bytes: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let b0 = chunk[0] as u32;
        let b1 = if chunk.len() > 1 { chunk[1] as u32 } else { 0 };
        let b2 = if chunk.len() > 2 { chunk[2] as u32 } else { 0 };
        let triple = (b0 << 16) | (b1 << 8) | b2;
        out.push(TABLE[((triple >> 18) & 0x3f) as usize] as char);
        out.push(TABLE[((triple >> 12) & 0x3f) as usize] as char);
        if chunk.len() > 1 {
            out.push(TABLE[((triple >> 6) & 0x3f) as usize] as char);
        } else {
            out.push('=');
        }
        if chunk.len() > 2 {
            out.push(TABLE[(triple & 0x3f) as usize] as char);
        } else {
            out.push('=');
        }
    }
    out
}

/// Parse `/lol-game-data/assets/v1/items.json` into an `item_id -> iconPath` map.
/// Also indexes 4-digit normalized base IDs for 6-digit mode-prefixed entries.
pub fn parse_lcu_items_json(val: &Value) -> HashMap<String, String> {
    let mut map = HashMap::new();
    let Some(arr) = val.as_array() else {
        return map;
    };
    for entry in arr {
        let id_opt = entry
            .get("id")
            .and_then(|v| v.as_u64().or_else(|| v.as_i64().and_then(|i| u64::try_from(i).ok())));
        let Some(id) = id_opt.filter(|&id| id > 0) else {
            continue;
        };
        let Some(icon_path) = entry
            .get("iconPath")
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty())
        else {
            continue;
        };
        let id_str = id.to_string();
        let icon_owned = icon_path.to_string();
        let base_id = crate::stats_db::normalize_item_base_id(&id_str).to_string();
        map.insert(id_str.clone(), icon_owned.clone());
        if base_id != id_str {
            map.entry(base_id).or_insert(icon_owned);
        }
    }
    map
}

#[derive(Default)]
struct LcuIconCache {
    port: u16,
    icon_paths: HashMap<String, String>,
    data_urls: HashMap<String, String>,
}

static LCU_ICON_CACHE: OnceLock<Mutex<LcuIconCache>> = OnceLock::new();

fn lcu_icon_cache() -> &'static Mutex<LcuIconCache> {
    LCU_ICON_CACHE.get_or_init(|| Mutex::new(LcuIconCache::default()))
}

/// Fetch and cache local LCU item PNGs as `data:image/png;base64,...` data URLs.
/// Returns whatever icons succeeded (empty map if LCU is offline) with zero panics.
pub fn fetch_lcu_item_icons(item_ids: &[String]) -> HashMap<String, String> {
    let mut unique_ids: Vec<String> = Vec::new();
    let mut seen: HashSet<String> = HashSet::new();
    for raw in item_ids {
        let trimmed = raw.trim();
        if !trimmed.is_empty() && seen.insert(trimmed.to_string()) {
            unique_ids.push(trimmed.to_string());
        }
    }
    if unique_ids.is_empty() {
        return HashMap::new();
    }

    let Some(creds) = discover_lcu_credentials() else {
        return HashMap::new();
    };

    let Ok(client) = Client::builder()
        .no_proxy()
        // Loopback 127.0.0.1 only: Riot LCU uses a local self-signed certificate.
        .danger_accept_invalid_certs(true)
        .connect_timeout(Duration::from_millis(500))
        .timeout(Duration::from_millis(3500))
        .build()
    else {
        return HashMap::new();
    };

    let scheme = if creds.protocol == "http" {
        "http"
    } else {
        "https"
    };

    let needs_index = {
        let Ok(cache) = lcu_icon_cache().lock() else {
            return HashMap::new();
        };
        cache.port != creds.port || cache.icon_paths.is_empty()
    };

    if needs_index {
        let items_url = format!("{scheme}://127.0.0.1:{}/lol-game-data/assets/v1/items.json", creds.port);
        if let Ok(resp) = client
            .get(&items_url)
            .basic_auth("riot", Some(&creds.password))
            .send()
        {
            if resp.status().is_success() {
                if let Ok(val) = resp.json::<Value>() {
                    let parsed = parse_lcu_items_json(&val);
                    if !parsed.is_empty() {
                        if let Ok(mut cache) = lcu_icon_cache().lock() {
                            if cache.port != creds.port {
                                cache.data_urls.clear();
                            }
                            cache.port = creds.port;
                            cache.icon_paths = parsed;
                        }
                    }
                }
            }
        }
    }

    let mut result = HashMap::new();
    let mut to_fetch: Vec<(String, String)> = Vec::new();
    {
        let Ok(cache) = lcu_icon_cache().lock() else {
            return result;
        };
        for id in &unique_ids {
            if let Some(cached) = cache.data_urls.get(id) {
                result.insert(id.clone(), cached.clone());
                continue;
            }
            let base_id = crate::stats_db::normalize_item_base_id(id);
            let path_opt = cache
                .icon_paths
                .get(id)
                .or_else(|| cache.icon_paths.get(base_id));
            if let Some(path) = path_opt {
                to_fetch.push((id.clone(), path.clone()));
            }
        }
    }

    let mut newly_fetched: Vec<(String, String)> = Vec::new();
    for (id, icon_path) in to_fetch {
        let normalized_path = if icon_path.starts_with('/') {
            icon_path
        } else {
            format!("/{icon_path}")
        };
        let url = format!("{scheme}://127.0.0.1:{}{normalized_path}", creds.port);
        let Ok(resp) = client
            .get(&url)
            .basic_auth("riot", Some(&creds.password))
            .send()
        else {
            continue;
        };
        if !resp.status().is_success() {
            continue;
        }
        let Ok(bytes) = resp.bytes() else {
            continue;
        };
        if bytes.is_empty() {
            continue;
        }
        let data_url = format!("data:image/png;base64,{}", base64_encode(&bytes));
        result.insert(id.clone(), data_url.clone());
        newly_fetched.push((id, data_url));
    }

    if !newly_fetched.is_empty() {
        if let Ok(mut cache) = lcu_icon_cache().lock() {
            if cache.port == creds.port {
                for (id, data_url) in newly_fetched {
                    cache.data_urls.insert(id, data_url);
                }
            }
        }
    }

    result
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

    #[test]
    fn parse_lcu_log_credentials_cli_flags_and_url_formats() {
        let cli_log = r#"000000.001| OKAY| Command line: "LeagueClientUx.exe" "--app-port=58421" "--remoting-auth-token=WeGame_Tok3n-XYZ" "--riotclient-app-port=12345""#;
        let creds_cli = parse_lcu_log_credentials(cli_log).expect("CLI flags credentials");
        assert_eq!(
            creds_cli,
            LcuCredentials {
                port: 58421,
                password: "WeGame_Tok3n-XYZ".to_string(),
                protocol: "https".to_string(),
            }
        );

        let url_log = "000001.234| ALWAYS| Connected to https://riot:UrlToken_987@127.0.0.1:61234/lol-champ-select/v1/session\n";
        let creds_url = parse_lcu_log_credentials(url_log).expect("URL credentials");
        assert_eq!(
            creds_url,
            LcuCredentials {
                port: 61234,
                password: "UrlToken_987".to_string(),
                protocol: "https".to_string(),
            }
        );

        assert!(parse_lcu_log_credentials("no credentials here").is_none());
        assert!(parse_lcu_log_credentials("--app-port=0 --remoting-auth-token=abc").is_none());
    }

    #[test]
    fn discover_credentials_cn_wegame_log_fallback_without_lockfile() {
        let root = std::env::temp_dir().join(format!(
            "hextactics_wegame_log_test_{}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&root);

        let league_client_dir = root.join("LeagueClient");
        let logs_dir = league_client_dir.join("Logs").join("LeagueClient Logs");
        fs::create_dir_all(&logs_dir).expect("create CN WeGame logs dir");

        // Ensure lockfile does NOT exist.
        assert!(!league_client_dir.join("lockfile").exists());

        let log_file = logs_dir.join("2026-12-19T17-00-00_1234_LeagueClientUx.log");
        fs::write(
            &log_file,
            "000000.000| ALWAYS| Launching UX with --remoting-auth-token=CN_WeGame_Pass --app-port=59999\n",
        )
        .expect("write LeagueClientUx log");

        let found = discover_lcu_credentials_in_dirs(std::slice::from_ref(&league_client_dir))
            .expect("should discover credentials from CN WeGame log without lockfile");
        assert_eq!(found.port, 59999);
        assert_eq!(found.password, "CN_WeGame_Pass");
        assert_eq!(found.protocol, "https");

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn base64_encode_matches_rfc4648_test_vectors() {
        assert_eq!(base64_encode(b""), "");
        assert_eq!(base64_encode(b"f"), "Zg==");
        assert_eq!(base64_encode(b"fo"), "Zm8=");
        assert_eq!(base64_encode(b"foo"), "Zm9v");
        assert_eq!(base64_encode(b"foob"), "Zm9vYg==");
        assert_eq!(base64_encode(b"fooba"), "Zm9vYmE=");
        assert_eq!(base64_encode(b"foobar"), "Zm9vYmFy");
        assert_eq!(base64_encode(&[0x89, 0x50, 0x4e, 0x47]), "iVBORw==");
    }

    #[test]
    fn parse_lcu_items_json_indexes_exact_and_normalized_base_ids() {
        let payload = serde_json::json!([
            { "id": 2510, "iconPath": "/lol-game-data/assets/ASSETS/Items/Icons2D/2510_DuskAndDawn.png" },
            { "id": 126697, "iconPath": "/lol-game-data/assets/ASSETS/Items/Icons2D/6697_Hubris.png" },
            { "id": 0, "iconPath": "/lol-game-data/assets/ASSETS/Items/Icons2D/0.png" },
            { "id": 3089, "iconPath": "" }
        ]);
        let map = parse_lcu_items_json(&payload);
        assert_eq!(
            map.get("2510").map(String::as_str),
            Some("/lol-game-data/assets/ASSETS/Items/Icons2D/2510_DuskAndDawn.png")
        );
        assert_eq!(
            map.get("126697").map(String::as_str),
            Some("/lol-game-data/assets/ASSETS/Items/Icons2D/6697_Hubris.png")
        );
        assert_eq!(
            map.get("6697").map(String::as_str),
            Some("/lol-game-data/assets/ASSETS/Items/Icons2D/6697_Hubris.png")
        );
        assert!(!map.contains_key("0"));
        assert!(!map.contains_key("3089"));
    }
}
