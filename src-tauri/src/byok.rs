use crate::domain::TacticalPlan;
use reqwest::blocking::Client;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs;
use std::path::Path;
use std::sync::OnceLock;
use std::time::Duration;

fn shared_byok_client() -> Option<&'static Client> {
    static CLIENT: OnceLock<Option<Client>> = OnceLock::new();
    CLIENT
        .get_or_init(|| {
            Client::builder()
                .timeout(Duration::from_secs(3))
                .connect_timeout(Duration::from_millis(1500))
                .build()
                .ok()
        })
        .as_ref()
}

#[derive(Debug, Clone)]
pub struct ByokConfig {
    pub enabled: bool,
    pub base_url: String,
    pub model: String,
    pub api_key: String,
}

impl Default for ByokConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            base_url: "https://api.deepseek.com/v1".to_string(),
            model: "deepseek-chat".to_string(),
            api_key: String::new(),
        }
    }
}

impl ByokConfig {
    pub fn load_from_env_file(project_root: &Path) -> Self {
        let mut cfg = Self::default();
        let env_path = project_root.join(".env.local");
        let mut kv = HashMap::new();

        if let Ok(raw) = fs::read_to_string(env_path) {
            for line in raw.lines() {
                let trimmed = line.trim();
                if trimmed.is_empty() || trimmed.starts_with('#') {
                    continue;
                }
                if let Some((k, v)) = trimmed.split_once('=') {
                    kv.insert(k.trim().to_string(), v.trim().trim_matches('"').to_string());
                }
            }
        }

        if let Some(en) = std::env::var("HEXTACTICS_LLM_ENABLED")
            .ok()
            .or_else(|| kv.get("HEXTACTICS_LLM_ENABLED").cloned())
        {
            cfg.enabled = en.eq_ignore_ascii_case("true") || en == "1";
        }
        if let Some(url) = std::env::var("HEXTACTICS_LLM_BASE_URL")
            .ok()
            .or_else(|| kv.get("HEXTACTICS_LLM_BASE_URL").cloned())
        {
            if !url.is_empty() {
                cfg.base_url = url;
            }
        }
        if let Some(m) = std::env::var("HEXTACTICS_LLM_MODEL")
            .ok()
            .or_else(|| kv.get("HEXTACTICS_LLM_MODEL").cloned())
        {
            if !m.is_empty() {
                cfg.model = m;
            }
        }
        if let Some(k) = std::env::var("HEXTACTICS_LLM_API_KEY")
            .ok()
            .or_else(|| kv.get("HEXTACTICS_LLM_API_KEY").cloned())
        {
            cfg.api_key = k;
        }

        if cfg.api_key.is_empty() {
            cfg.enabled = false;
        }
        cfg
    }
}

#[derive(Serialize)]
struct ChatMsg<'a> {
    role: &'a str,
    content: String,
}

#[derive(Serialize)]
struct ChatCompletionReq<'a> {
    model: &'a str,
    messages: Vec<ChatMsg<'a>>,
    max_tokens: u32,
    temperature: f32,
}

#[derive(Deserialize)]
struct ChatChoiceMsg {
    content: String,
}

#[derive(Deserialize)]
struct ChatChoice {
    message: ChatChoiceMsg,
}

#[derive(Deserialize)]
struct ChatCompletionResp {
    choices: Vec<ChatChoice>,
}

/// Optional async 2-sentence BYOK coach brief (strictly 3-second timeout, silent on failure).
pub fn fetch_byok_two_line_brief(cfg: &ByokConfig, trigger: &str, plan: &TacticalPlan) -> Option<String> {
    if !cfg.enabled || cfg.api_key.is_empty() {
        return None;
    }

    let client = shared_byok_client()?;

    let track_name = plan
        .locked_track
        .as_ref()
        .map(|t| t.name.as_str())
        .unwrap_or("常规高胜率轨道");
    let buys: Vec<String> = plan
        .shopping_plan
        .recommended_buys
        .iter()
        .map(|b| b.name.clone())
        .collect();

    let prompt = format!(
        "你是英雄联盟海克斯大乱斗战棋教练。当前时机：{trigger}。英雄：{}，流派：{track_name}，泉水推荐购买：{}。请用不超过2句极简中文给出当前最关键的操作提示，不要废话。",
        plan.hero_name,
        if buys.is_empty() { "攒钱待合成".to_string() } else { buys.join("+") }
    );

    let endpoint = format!("{}/chat/completions", cfg.base_url.trim_end_matches('/'));
    let req_body = ChatCompletionReq {
        model: &cfg.model,
        messages: vec![ChatMsg {
            role: "user",
            content: prompt,
        }],
        max_tokens: 90,
        temperature: 0.3,
    };

    let resp = client
        .post(endpoint)
        .bearer_auth(&cfg.api_key)
        .json(&req_body)
        .send()
        .ok()?;
    if !resp.status().is_success() {
        return None;
    }
    let parsed: ChatCompletionResp = resp.json().ok()?;
    parsed
        .choices
        .into_iter()
        .next()
        .map(|c| c.message.content.trim().to_string())
        .filter(|s| !s.is_empty())
}
