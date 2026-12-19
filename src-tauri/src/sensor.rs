use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct EnemySnapshotDto {
    #[serde(rename = "championName")]
    pub champion_name: String,
    pub kills: u32,
    pub items: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BoardSnapshotPatch {
    #[serde(rename = "heroId", skip_serializing_if = "Option::is_none")]
    pub hero_id: Option<String>,
    #[serde(rename = "isDead")]
    pub is_dead: bool,
    #[serde(rename = "respawnTimer", default)]
    pub respawn_timer: f64,
    #[serde(rename = "currentGold")]
    pub current_gold: f64,
    #[serde(rename = "gameTimeSeconds")]
    pub game_time_seconds: f64,
    #[serde(rename = "ownedItemIds")]
    pub owned_item_ids: Vec<String>,
    #[serde(rename = "allyHasAntiHeal")]
    pub ally_has_anti_heal: bool,
    pub enemies: Vec<EnemySnapshotDto>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum GameEvent {
    CardOffer {
        offered_ids: Vec<String>,
        timestamp_ms: u64,
    },
    OfferDismissed,
    CardAutoPicked {
        augment_id: String,
    },
    BoardUpdated {
        snapshot: BoardSnapshotPatch,
        is_new_match: bool,
    },
    ChampSelectUpdated(crate::lcu::ChampSelectRawSnapshot),
    ChampSelectEnded,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SensorHealthReport {
    pub status: &'static str,
    pub detail: String,
}

/// Deep module seam (SPEC §2):
/// Unifies live Windows capture/2999 polling and offline deterministic fixture replay.
pub trait ObservationSource: Send {
    fn try_poll(&mut self) -> Vec<GameEvent>;
    fn trigger_rescan(&mut self);
    fn health(&self) -> SensorHealthReport {
        SensorHealthReport {
            status: "ok",
            detail: String::new(),
        }
    }
}

/// Adapter B: Offline deterministic replay sensor (`HEXTACTICS_SENSOR_MODE=fixture_replay`).
pub struct FixtureReplaySensor {
    scenario: String,
    emitted_initial: bool,
    rescan_requested: bool,
}

impl FixtureReplaySensor {
    pub fn new(scenario: impl Into<String>) -> Self {
        Self {
            scenario: scenario.into(),
            emitted_initial: false,
            rescan_requested: false,
        }
    }

    fn build_events(&self) -> Vec<GameEvent> {
        let now_ms = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_millis() as u64)
            .unwrap_or(1_000);

        match self.scenario.as_str() {
            "corki_anti_trap" => vec![
                GameEvent::BoardUpdated {
                    snapshot: BoardSnapshotPatch {
                        hero_id: Some("42".to_string()),
                        is_dead: false,
                        respawn_timer: 0.0,
                        current_gold: 1400.0,
                        game_time_seconds: 210.0,
                        owned_item_ids: vec!["3070".to_string()],
                        ally_has_anti_heal: true,
                        enemies: vec![],
                    },
                    is_new_match: false,
                },
                GameEvent::CardOffer {
                    offered_ids: vec!["1004".to_string(), "1349".to_string(), "1058".to_string()],
                    timestamp_ms: now_ms,
                },
            ],
            "grayscreen_1650g" => vec![GameEvent::BoardUpdated {
                snapshot: BoardSnapshotPatch {
                    hero_id: Some("96".to_string()),
                    is_dead: true,
                    respawn_timer: 18.0,
                    current_gold: 1650.0,
                    game_time_seconds: 615.0,
                    owned_item_ids: vec!["1043".to_string()],
                    ally_has_anti_heal: false,
                    enemies: vec![
                        EnemySnapshotDto {
                            champion_name: "Aatrox".to_string(),
                            kills: 9,
                            items: vec!["3084".to_string()],
                        },
                        EnemySnapshotDto {
                            champion_name: "DrMundo".to_string(),
                            kills: 5,
                            items: vec!["3084".to_string()],
                        },
                    ],
                },
                is_new_match: false,
            }],
            _ => {
                // Default: kogmaw_prismatic_open
                vec![
                    GameEvent::BoardUpdated {
                        snapshot: BoardSnapshotPatch {
                            hero_id: Some("96".to_string()),
                            is_dead: false,
                            respawn_timer: 0.0,
                            current_gold: 1400.0,
                            game_time_seconds: 45.0,
                            owned_item_ids: vec!["1043".to_string()],
                            ally_has_anti_heal: true,
                            enemies: vec![],
                        },
                        is_new_match: false,
                    },
                    GameEvent::CardOffer {
                        offered_ids: vec![
                            "1029".to_string(),
                            "1134".to_string(),
                            "1037".to_string(),
                        ],
                        timestamp_ms: now_ms,
                    },
                ]
            }
        }
    }
}

impl ObservationSource for FixtureReplaySensor {
    fn try_poll(&mut self) -> Vec<GameEvent> {
        if !self.emitted_initial || self.rescan_requested {
            self.emitted_initial = true;
            self.rescan_requested = false;
            return self.build_events();
        }
        Vec::new()
    }

    fn trigger_rescan(&mut self) {
        self.rescan_requested = true;
    }

    fn health(&self) -> SensorHealthReport {
        SensorHealthReport {
            status: "ok",
            detail: format!("fixture_replay:{}", self.scenario),
        }
    }
}
