use crate::domain::{
    AugmentRarity, BoardSnapshot, CardTagType, CompTrack, DamageProfile, EnemyPlayerSnapshot,
    MatchState, RatingBand, TacticalPlan,
};
use crate::engine::{
    auto_lock_augment, hero_default_damage_profile, lock_augment, process_card_offer,
    process_card_offer_with_flag, TacticalEvaluator,
};
use crate::stats_db::StatsDb;
use serde::{Deserialize, Serialize};
use std::sync::Arc;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HeroBrief {
    pub id: String,
    pub name: String,
    pub title: String,
    pub slug: String,
    pub win_rate: f64,
    pub pick_rate: f64,
    pub icon_url: String,
    pub damage_profile: String,
    pub tier: u8,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AugmentBrief {
    pub id: String,
    pub name: String,
    pub rarity: AugmentRarity,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ItemBrief {
    pub id: String,
    pub name: String,
    pub gold: u32,
    pub icon_url: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TrackBrief {
    pub id: String,
    pub name: String,
    pub archetype_hint: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SimulationPreset {
    pub id: String,
    pub label: String,
    pub subtitle: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CatalogSnapshot {
    pub patch: String,
    pub heroes: Vec<HeroBrief>,
    pub augments: Vec<AugmentBrief>,
    pub items: Vec<ItemBrief>,
    pub tracks: Vec<TrackBrief>,
    pub presets: Vec<SimulationPreset>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EnemyHeroView {
    pub champion_name: String,
    pub kills: u32,
    #[serde(alias = "items")]
    pub item_ids: Vec<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BoardPatchInput {
    pub hero_id: Option<String>,
    pub current_gold: Option<f64>,
    pub game_time_seconds: Option<f64>,
    pub is_dead: Option<bool>,
    #[serde(default)]
    pub respawn_timer: Option<f64>,
    pub owned_item_ids: Option<Vec<String>>,
    pub ally_has_anti_heal: Option<bool>,
    pub enemies: Option<Vec<EnemyHeroView>>,
    #[serde(default)]
    pub enemy_melee_override: Option<u8>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(
    tag = "type",
    rename_all = "snake_case",
    rename_all_fields = "camelCase"
)]
pub enum SessionCommand {
    SelectHero {
        hero_id: String,
    },
    SetBand {
        band: RatingBand,
    },
    SelectTrack {
        track_id: Option<String>,
    },
    CycleTrack,
    LockAugment {
        augment_id: String,
    },
    ReplaceLastAugment {
        augment_id: String,
    },
    RemoveAugment {
        augment_id: String,
    },
    OfferCards {
        augment_ids: Vec<String>,
        #[serde(default)]
        is_reroll: bool,
    },
    ToggleOwnedItem {
        item_id: String,
    },
    SetEnemyMeleeCount {
        count: Option<u8>,
    },
    ToggleThreatTag {
        tag: String,
    },
    DismissOffer,
    UpdateBoard {
        patch: BoardPatchInput,
    },
    LoadPreset {
        preset_id: String,
    },
    ToggleHud,
    ToggleDrawer,
    SetDrawerPinned {
        #[serde(default)]
        pinned: Option<bool>,
    },
    NudgeDrawerOffset {
        #[serde(default)]
        dx: i32,
        #[serde(default)]
        dy: i32,
        #[serde(default)]
        reset: bool,
    },
    SetOverlayInteractive {
        #[serde(default)]
        interactive: Option<bool>,
    },
    TriggerRescan,
    ResetMatch,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OwnedAugmentView {
    pub id: String,
    pub name: String,
    pub rarity: AugmentRarity,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ItemSlotView {
    pub id: String,
    pub name: String,
    pub icon_url: String,
    pub gold: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BoardView {
    pub game_time_seconds: f64,
    pub current_gold: f64,
    pub is_dead: bool,
    pub respawn_timer: f64,
    pub owned_items: Vec<ItemSlotView>,
    pub ally_has_anti_heal: bool,
    pub enemies: Vec<EnemyHeroView>,
    #[serde(default)]
    pub enemy_melee_override: Option<u8>,
    #[serde(default)]
    pub enemy_threat_tags: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MatchStateView {
    pub hero_id: String,
    pub band: RatingBand,
    pub stage: u8,
    pub owned_augments: Vec<OwnedAugmentView>,
    pub offered_augments: Vec<String>,
    #[serde(default)]
    pub last_offered_augments: Vec<OwnedAugmentView>,
    pub selected_track_id: Option<String>,
    pub board: BoardView,
    pub has_live_match: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TrackSummaryView {
    pub id: String,
    pub name: String,
    pub archetype_hint: String,
    pub skill_priority_note: String,
    pub is_manually_selected: bool,
    pub affinity_score: f64,
    #[serde(default)]
    pub live_reason: String,
    #[serde(default)]
    pub core_item_previews: Vec<ItemSlotView>,
    #[serde(default)]
    pub target_augments: Vec<OwnedAugmentView>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ScoredCardView {
    pub slot_index: usize,
    pub augment_id: String,
    pub name: String,
    pub rarity: AugmentRarity,
    pub score: f64,
    pub win_rate: f64,
    pub delta_win_rate: f64,
    pub games: u64,
    pub low_sample: bool,
    pub opgg_endorsed: bool,
    pub opgg_tier: Option<u32>,
    pub tag: String,
    pub badge: String,
    pub rationale: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CounterAlertView {
    pub id: String,
    pub badge: String,
    pub reason: String,
    pub recommended_items: Vec<ItemSlotView>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ShoppingPlanView {
    pub target_item: Option<ItemSlotView>,
    pub urgent_counter_item: Option<ItemSlotView>,
    pub can_complete_now: bool,
    pub remaining_gold_to_finish: u32,
    pub deducted_gold: u32,
    pub immediate_buys: Vec<ItemSlotView>,
    pub rationale: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HeartsteelAdviceView {
    pub verdict: String, // "strong_buy" | "situational" | "trap_avoid" | "unknown"
    pub badge: String,
    pub enemy_melee_count: Option<u8>,
    pub source: String, // "live2999" | "manual" | "none"
    pub reason: String,
    pub recommended_alt_item: Option<ItemSlotView>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TacticalPlanView {
    pub hero_id: String,
    pub hero_name: String,
    pub hero_title: String,
    pub hero_icon_url: String,
    pub hero_base_win_rate: f64,
    pub damage_profile: String,
    pub active_track: Option<TrackSummaryView>,
    pub recommended_tracks: Vec<TrackSummaryView>,
    pub scored_cards: Vec<ScoredCardView>,
    pub should_reroll: bool,
    pub reroll_reason: String,
    pub skill_order: String,
    pub skill_priority_note: String,
    pub core_items: Vec<ItemSlotView>,
    pub core_build_win_rate: Option<f64>,
    pub core_build_pick_rate: Option<f64>,
    pub core_build_source: String,
    pub flex_items: Vec<ItemSlotView>,
    pub counter_alerts: Vec<CounterAlertView>,
    pub late_game_decay_warning: Option<String>,
    pub shopping_plan: ShoppingPlanView,
    pub heartsteel_advice: HeartsteelAdviceView,
    #[serde(default)]
    pub build_phase_label: String,
    #[serde(default)]
    pub pivot_reforge_hint: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UiStateView {
    pub show_hud: bool,
    pub show_drawer: bool,
    pub drawer_pinned: bool,
    pub drawer_offset_x: i32,
    pub drawer_offset_y: i32,
    pub overlay_interactive: bool,
    pub coach_tip: Option<String>,
    pub byok_configured: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SensorHealthView {
    pub mode: String,
    pub vision_status: String,
    pub vision_detail: String,
    pub live_client_status: String,
    pub live_client_detail: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SessionProjection {
    pub state: MatchStateView,
    pub plan: TacticalPlanView,
    pub ui: UiStateView,
    pub sensors: SensorHealthView,
}

pub struct TacticalSession {
    db: Arc<StatsDb>,
    state: MatchState,
    show_hud: bool,
    show_drawer: bool,
    drawer_pinned: bool,
    drawer_offset_x: i32,
    drawer_offset_y: i32,
    overlay_interactive: bool,
    coach_tip: Option<String>,
    byok_configured: bool,
    sensors: SensorHealthView,
    has_live_match: bool,
    announced_opening: bool,
}

impl TacticalSession {
    pub fn new(db: Arc<StatsDb>, mode: &str) -> Self {
        let state = MatchState {
            hero_id: "96".to_string(),
            band: RatingBand::All,
            stage: 1,
            owned_augments: Vec::new(),
            offered_augments: Vec::new(),
            last_offered_augments: Vec::new(),
            stage_manually_locked: false,
            last_offer_ms: None,
            reroll_count_in_stage: 0,
            provisional_auto_lock_id: None,
            selected_track_id: None,
            board: BoardSnapshot::default(),
        };
        Self {
            db,
            state,
            show_hud: true,
            show_drawer: false,
            drawer_pinned: false,
            drawer_offset_x: 0,
            drawer_offset_y: 0,
            overlay_interactive: true,
            coach_tip: None,
            byok_configured: false,
            sensors: SensorHealthView {
                mode: mode.to_string(),
                vision_status: "idle".to_string(),
                vision_detail: "等待游戏画面".to_string(),
                live_client_status: "idle".to_string(),
                live_client_detail: "等待 2999 本地对局接口".to_string(),
            },
            has_live_match: false,
            announced_opening: false,
        }
    }

    pub fn is_dead(&self) -> bool {
        self.state.board.is_dead
    }

    pub fn set_byok_configured(&mut self, configured: bool) {
        self.byok_configured = configured;
    }

    pub fn announced_opening(&self) -> bool {
        self.announced_opening
    }

    pub fn mark_opening_announced(&mut self) {
        self.announced_opening = true;
    }

    pub fn evaluate_raw_plan(&self) -> TacticalPlan {
        TacticalEvaluator::evaluate(&self.state, &self.db)
    }

    pub fn set_coach_tip(&mut self, tip: Option<String>) -> SessionProjection {
        self.coach_tip = tip;
        self.projection()
    }

    pub fn set_sensor_health(
        &mut self,
        source: &str,
        status: &str,
        detail: impl Into<String>,
    ) -> SessionProjection {
        match source {
            "vision" => {
                self.sensors.vision_status = status.to_string();
                self.sensors.vision_detail = detail.into();
            }
            "liveclient" | "live_client" => {
                self.sensors.live_client_status = status.to_string();
                self.sensors.live_client_detail = detail.into();
            }
            _ => {}
        }
        self.projection()
    }

    pub fn lock_offered_slot(&mut self, slot_index: usize) -> Option<SessionProjection> {
        let aug_id = self.state.offered_augments.get(slot_index)?.clone();
        self.state = lock_augment(&self.state, &aug_id);
        if !self.drawer_pinned {
            self.show_drawer = false;
        }
        Some(self.projection())
    }

    pub fn catalog(&self) -> CatalogSnapshot {
        let mut heroes: Vec<HeroBrief> = self
            .db
            .heroes_all
            .iter()
            .map(|(id, stat)| {
                let mayhem = self.db.mayhem_champions.champions.get(id);
                let damage_profile = match hero_default_damage_profile(id, &self.db) {
                    DamageProfile::Ad => "AD",
                    DamageProfile::Ap => "AP",
                    DamageProfile::Tank => "Tank",
                }
                .to_string();
                let tier = mayhem.map(|c| c.tier.min(255) as u8).unwrap_or(0);
                HeroBrief {
                    id: id.clone(),
                    name: stat.name.clone(),
                    title: stat.title.clone(),
                    slug: mayhem
                        .map(|c| c.slug.clone())
                        .unwrap_or_else(|| id.clone()),
                    win_rate: stat.win_rate,
                    pick_rate: stat.pick_rate,
                    icon_url: StatsDb::hero_icon_url(id),
                    damage_profile,
                    tier,
                }
            })
            .collect();
        heroes.sort_by(|a, b| {
            let ta = if a.tier == 0 { 99 } else { a.tier };
            let tb = if b.tier == 0 { 99 } else { b.tier };
            ta.cmp(&tb).then_with(|| a.slug.cmp(&b.slug))
        });

        let mut augments: Vec<AugmentBrief> = self
            .db
            .augments
            .iter()
            .map(|(id, meta)| AugmentBrief {
                id: id.clone(),
                name: meta.name.clone(),
                rarity: meta.rarity,
            })
            .collect();
        augments.sort_by(|a, b| a.id.cmp(&b.id));

        let mut items: Vec<ItemBrief> = self
            .db
            .item_metadata
            .iter()
            .map(|(id, meta)| ItemBrief {
                id: id.clone(),
                name: meta.name.clone(),
                gold: meta.total,
                icon_url: meta.icon.clone(),
            })
            .collect();
        items.sort_by(|a, b| a.id.cmp(&b.id));

        let tracks: Vec<TrackBrief> = self
            .db
            .comp_tracks
            .tracks
            .iter()
            .map(|t| TrackBrief {
                id: t.id.clone(),
                name: t.name.clone(),
                archetype_hint: t.archetype_hint.clone(),
            })
            .collect();

        let presets = vec![
            SimulationPreset {
                id: "kogmaw_prismatic_open".to_string(),
                label: "大嘴彩海克斯开局".to_string(),
                subtitle: "虚幻武器转职核 vs 常规海克斯，锁定特效流".to_string(),
            },
            SimulationPreset {
                id: "corki_anti_trap".to_string(),
                label: "飞机返璞归真避坑".to_string(),
                subtitle: "已持有返璞归真(1004)，识别大招强化废卡冲突".to_string(),
            },
            SimulationPreset {
                id: "grayscreen_1650g".to_string(),
                label: "1650g 灰屏精准购装".to_string(),
                subtitle: "已持反曲之弓，1650g 贪心合成破败散件".to_string(),
            },
            SimulationPreset {
                id: "vs_heartsteel_soraka".to_string(),
                label: "双钢+肥索拉卡克制".to_string(),
                subtitle: "触发破钢打坦 + 800g小重伤刚需并注入购物清单".to_string(),
            },
            SimulationPreset {
                id: "brand_infernal".to_string(),
                label: "火男炼狱导管灼烧".to_string(),
                subtitle: "火男 AP 灼烧体系，测试多海克斯联动与 Top 5% 分段".to_string(),
            },
        ];

        CatalogSnapshot {
            patch: self.db.meta.patch.clone(),
            heroes,
            augments,
            items,
            tracks,
            presets,
        }
    }

    pub fn apply_command(&mut self, cmd: SessionCommand) -> SessionProjection {
        match cmd {
            SessionCommand::SelectHero { hero_id } => {
                if self.db.heroes_all.contains_key(&hero_id) {
                    self.state.hero_id = hero_id.clone();
                    self.state.board.hero_id = hero_id;
                    self.state.selected_track_id = None;
                    self.overlay_interactive = true;
                }
            }
            SessionCommand::SetBand { band } => {
                self.state.band = band;
            }
            SessionCommand::SelectTrack { track_id } => {
                self.state.selected_track_id = track_id;
            }
            SessionCommand::CycleTrack => {
                let plan = TacticalEvaluator::evaluate(&self.state, &self.db);
                let ids: Vec<String> = plan
                    .recommended_tracks
                    .iter()
                    .map(|t| t.id.clone())
                    .collect();
                if !ids.is_empty() {
                    let next = match self.state.selected_track_id.as_deref() {
                        None => Some(ids[0].clone()),
                        Some(cur) => {
                            if let Some(pos) = ids.iter().position(|x| x == cur) {
                                if pos + 1 < ids.len() {
                                    Some(ids[pos + 1].clone())
                                } else {
                                    None
                                }
                            } else {
                                Some(ids[0].clone())
                            }
                        }
                    };
                    self.state.selected_track_id = next;
                }
            }
            SessionCommand::LockAugment { augment_id } => {
                let had_offer = !self.state.offered_augments.is_empty();
                self.state = lock_augment(&self.state, &augment_id);
                if had_offer && !self.drawer_pinned {
                    self.show_drawer = false;
                }
            }
            SessionCommand::ReplaceLastAugment { augment_id } => {
                if !self.state.owned_augments.iter().any(|id| id == &augment_id) {
                    if let Some(last) = self.state.owned_augments.last_mut() {
                        *last = augment_id;
                    } else {
                        self.state.owned_augments.push(augment_id);
                    }
                }
                self.state.provisional_auto_lock_id = None;
                self.state.stage_manually_locked = true;
                self.state.offered_augments.clear();
            }
            SessionCommand::RemoveAugment { augment_id } => {
                self.state.owned_augments.retain(|id| id != &augment_id);
                if self.state.provisional_auto_lock_id.as_deref() == Some(augment_id.as_str()) {
                    self.state.provisional_auto_lock_id = None;
                }
                self.state.stage = ((self.state.owned_augments.len() as u8) + 1).clamp(1, 6);
            }
            SessionCommand::OfferCards {
                augment_ids,
                is_reroll,
            } => {
                let now_ms = self.state.last_offer_ms.unwrap_or(0) + 1_000;
                self.state =
                    process_card_offer_with_flag(&self.state, augment_ids, now_ms, is_reroll);
            }
            SessionCommand::ToggleOwnedItem { item_id } => {
                if let Some(pos) = self
                    .state
                    .board
                    .owned_item_ids
                    .iter()
                    .position(|id| id == &item_id)
                {
                    self.state.board.owned_item_ids.remove(pos);
                } else if self.state.board.owned_item_ids.len() < 6 {
                    self.state.board.owned_item_ids.push(item_id);
                }
            }
            SessionCommand::SetEnemyMeleeCount { count } => {
                self.state.board.enemy_melee_override = count.map(|n| n.min(5));
            }
            SessionCommand::ToggleThreatTag { tag } => {
                if matches!(tag.as_str(), "heavy_heal" | "tank_stack" | "dive_burst") {
                    if let Some(pos) = self
                        .state
                        .board
                        .enemy_threat_tags
                        .iter()
                        .position(|t| t == &tag)
                    {
                        self.state.board.enemy_threat_tags.remove(pos);
                    } else {
                        self.state.board.enemy_threat_tags.push(tag);
                    }
                }
            }
            SessionCommand::DismissOffer => {
                self.state.offered_augments.clear();
                if !self.drawer_pinned {
                    self.show_drawer = false;
                }
            }
            SessionCommand::UpdateBoard { patch } => {
                self.apply_board_patch(patch);
            }
            SessionCommand::LoadPreset { preset_id } => {
                self.load_preset(&preset_id);
            }
            SessionCommand::ToggleHud => {
                self.show_hud = !self.show_hud;
            }
            SessionCommand::ToggleDrawer => {
                self.show_drawer = !self.show_drawer;
                if self.show_drawer {
                    self.overlay_interactive = true;
                }
            }
            SessionCommand::SetDrawerPinned { pinned } => {
                self.drawer_pinned = pinned.unwrap_or(!self.drawer_pinned);
                if self.drawer_pinned {
                    self.show_drawer = true;
                }
            }
            SessionCommand::NudgeDrawerOffset { dx, dy, reset } => {
                if reset {
                    self.drawer_offset_x = 0;
                    self.drawer_offset_y = 0;
                } else {
                    self.drawer_offset_x = (self.drawer_offset_x + dx).clamp(-1600, 400);
                    self.drawer_offset_y = (self.drawer_offset_y + dy).clamp(-300, 800);
                }
            }
            SessionCommand::SetOverlayInteractive { interactive } => {
                self.overlay_interactive = interactive.unwrap_or(!self.overlay_interactive);
            }
            SessionCommand::TriggerRescan => {
                self.sensors.vision_detail = "已触发手动重扫".to_string();
            }
            SessionCommand::ResetMatch => {
                let hero_id = self.state.hero_id.clone();
                let band = self.state.band;
                self.state = MatchState {
                    hero_id: hero_id.clone(),
                    band,
                    board: BoardSnapshot {
                        hero_id,
                        ..BoardSnapshot::default()
                    },
                    ..MatchState::default()
                };
                self.has_live_match = false;
                self.announced_opening = false;
                self.coach_tip = None;
                self.overlay_interactive = true;
            }
        }
        self.projection()
    }

    pub fn apply_sensor_event(&mut self, event: crate::sensor::GameEvent) -> SessionProjection {
        match event {
            crate::sensor::GameEvent::CardOffer {
                offered_ids,
                timestamp_ms,
            } => {
                self.state = process_card_offer(&self.state, offered_ids, timestamp_ms);
                self.has_live_match = true;
            }
            crate::sensor::GameEvent::OfferDismissed => {
                self.state.offered_augments.clear();
                if !self.drawer_pinned {
                    self.show_drawer = false;
                }
            }
            crate::sensor::GameEvent::CardAutoPicked { augment_id } => {
                self.state = auto_lock_augment(&self.state, &augment_id);
                if !self.drawer_pinned {
                    self.show_drawer = false;
                }
            }
            crate::sensor::GameEvent::BoardUpdated {
                snapshot,
                is_new_match,
            } => {
                if is_new_match {
                    let hero_id = snapshot
                        .hero_id
                        .clone()
                        .unwrap_or_else(|| self.state.hero_id.clone());
                    let band = self.state.band;
                    self.state = MatchState {
                        hero_id: hero_id.clone(),
                        band,
                        board: BoardSnapshot {
                            hero_id,
                            ..BoardSnapshot::default()
                        },
                        ..MatchState::default()
                    };
                    self.announced_opening = false;
                    self.coach_tip = None;
                    self.overlay_interactive = true;
                }
                if let Some(hero_id) = snapshot.hero_id {
                    if self.db.heroes_all.contains_key(&hero_id) {
                        if self.state.hero_id != hero_id {
                            self.state.selected_track_id = None;
                            self.overlay_interactive = true;
                        }
                        self.state.hero_id = hero_id.clone();
                        self.state.board.hero_id = hero_id;
                    }
                }
                self.state.board.is_dead = snapshot.is_dead;
                self.state.board.respawn_timer = snapshot.respawn_timer;
                self.state.board.current_gold = snapshot.current_gold;
                self.state.board.game_time_seconds = snapshot.game_time_seconds;
                self.state.board.owned_item_ids = snapshot.owned_item_ids;
                self.state.board.ally_has_anti_heal = snapshot.ally_has_anti_heal;
                self.state.board.enemies = snapshot
                    .enemies
                    .into_iter()
                    .map(|e| EnemyPlayerSnapshot {
                        champion_name: e.champion_name,
                        kills: e.kills,
                        items: e.items,
                    })
                    .collect();
                self.has_live_match = true;
                self.sensors.live_client_status = "ok".to_string();
                self.sensors.live_client_detail =
                    format!("2999 已连接 ({:.0}s)", self.state.board.game_time_seconds);
            }
        }
        self.projection()
    }

    fn apply_board_patch(&mut self, patch: BoardPatchInput) {
        if let Some(hero_id) = patch.hero_id {
            if self.db.heroes_all.contains_key(&hero_id) {
                self.state.hero_id = hero_id.clone();
                self.state.board.hero_id = hero_id;
            }
        }
        if let Some(is_dead) = patch.is_dead {
            self.state.board.is_dead = is_dead;
        }
        if let Some(respawn_timer) = patch.respawn_timer {
            self.state.board.respawn_timer = respawn_timer.max(0.0);
        }
        if let Some(gold) = patch.current_gold {
            self.state.board.current_gold = gold;
        }
        if let Some(time_s) = patch.game_time_seconds {
            self.state.board.game_time_seconds = time_s;
        }
        if let Some(items) = patch.owned_item_ids {
            self.state.board.owned_item_ids = items;
        }
        if let Some(anti_heal) = patch.ally_has_anti_heal {
            self.state.board.ally_has_anti_heal = anti_heal;
        }
        if let Some(enemies) = patch.enemies {
            self.state.board.enemies = enemies
                .into_iter()
                .map(|e| EnemyPlayerSnapshot {
                    champion_name: e.champion_name,
                    kills: e.kills,
                    items: e.item_ids,
                })
                .collect();
        }
        if let Some(melee_override) = patch.enemy_melee_override {
            self.state.board.enemy_melee_override = Some(melee_override.min(5));
        }
    }

    fn load_preset(&mut self, preset_id: &str) {
        match preset_id {
            "kogmaw_prismatic_open" => {
                self.state = MatchState {
                    hero_id: "96".to_string(),
                    band: RatingBand::All,
                    stage: 1,
                    owned_augments: Vec::new(),
                    offered_augments: vec![
                        "1029".to_string(),
                        "1045".to_string(),
                        "1058".to_string(),
                    ],
                    last_offer_ms: Some(1_000),
                    board: BoardSnapshot {
                        hero_id: "96".to_string(),
                        current_gold: 1400.0,
                        ..BoardSnapshot::default()
                    },
                    ..MatchState::default()
                };
            }
            "corki_anti_trap" => {
                self.state = MatchState {
                    hero_id: "42".to_string(),
                    band: RatingBand::All,
                    stage: 2,
                    owned_augments: vec!["1004".to_string()],
                    offered_augments: vec![
                        "1349".to_string(),
                        "1088".to_string(),
                        "1058".to_string(),
                    ],
                    last_offer_ms: Some(60_000),
                    board: BoardSnapshot {
                        hero_id: "42".to_string(),
                        current_gold: 1500.0,
                        game_time_seconds: 300.0,
                        ..BoardSnapshot::default()
                    },
                    ..MatchState::default()
                };
            }
            "grayscreen_1650g" => {
                self.state = MatchState {
                    hero_id: "96".to_string(),
                    band: RatingBand::All,
                    stage: 2,
                    owned_augments: vec!["1029".to_string()],
                    offered_augments: Vec::new(),
                    board: BoardSnapshot {
                        hero_id: "96".to_string(),
                        is_dead: true,
                        respawn_timer: 18.0,
                        current_gold: 1650.0,
                        game_time_seconds: 480.0,
                        owned_item_ids: vec!["1043".to_string()],
                        ally_has_anti_heal: true,
                        enemies: Vec::new(),
                        enemy_melee_override: None,
                        enemy_threat_tags: Vec::new(),
                    },
                    ..MatchState::default()
                };
            }
            "vs_heartsteel_soraka" => {
                self.state = MatchState {
                    hero_id: "96".to_string(),
                    band: RatingBand::All,
                    stage: 2,
                    owned_augments: vec!["1029".to_string()],
                    offered_augments: Vec::new(),
                    board: BoardSnapshot {
                        hero_id: "96".to_string(),
                        is_dead: true,
                        respawn_timer: 24.0,
                        current_gold: 1650.0,
                        game_time_seconds: 540.0,
                        owned_item_ids: vec!["1043".to_string()],
                        ally_has_anti_heal: false,
                        enemies: vec![
                            EnemyPlayerSnapshot {
                                champion_name: "索拉卡".to_string(),
                                kills: 5,
                                items: vec!["3084".to_string()],
                            },
                            EnemyPlayerSnapshot {
                                champion_name: "暗裔剑魔".to_string(),
                                kills: 7,
                                items: vec!["3084".to_string()],
                            },
                        ],
                        enemy_melee_override: None,
                        enemy_threat_tags: Vec::new(),
                    },
                    ..MatchState::default()
                };
            }
            "brand_infernal" => {
                self.state = MatchState {
                    hero_id: "63".to_string(),
                    band: RatingBand::Top,
                    stage: 2,
                    owned_augments: vec!["1134".to_string()],
                    offered_augments: vec![
                        "1129".to_string(),
                        "1068".to_string(),
                        "1045".to_string(),
                    ],
                    last_offer_ms: Some(90_000),
                    board: BoardSnapshot {
                        hero_id: "63".to_string(),
                        current_gold: 1300.0,
                        game_time_seconds: 420.0,
                        ..BoardSnapshot::default()
                    },
                    ..MatchState::default()
                };
            }
            _ => {}
        }
    }

    fn build_item_slot(&self, item_id: &str) -> ItemSlotView {
        let meta = self.db.item_metadata.get(item_id);
        let recipe = self.db.item_recipes.get(item_id);
        ItemSlotView {
            id: item_id.to_string(),
            name: meta
                .map(|m| m.name.clone())
                .or_else(|| recipe.map(|r| r.name.clone()))
                .unwrap_or_else(|| item_id.to_string()),
            icon_url: self.db.item_icon_url(item_id),
            gold: recipe
                .map(|r| r.total)
                .or_else(|| meta.map(|m| m.total))
                .unwrap_or(0),
        }
    }

    fn build_track_summary(
        &self,
        track: &CompTrack,
        affinity_score: f64,
        live_reason: String,
    ) -> TrackSummaryView {
        let is_manual = self.state.selected_track_id.as_deref() == Some(track.id.as_str());
        let rounded_score = (affinity_score * 10.0).round() / 10.0;
        let core_item_previews = track
            .core_item_ids
            .iter()
            .take(3)
            .map(|id| self.build_item_slot(id))
            .collect();
        let mut target_augments = Vec::with_capacity(5);
        let mut seen_augs = std::collections::HashSet::new();
        for aug_id in track
            .pivot_augment_ids
            .iter()
            .chain(track.synergy_augment_ids.iter())
        {
            if target_augments.len() >= 5 {
                break;
            }
            if !seen_augs.insert(aug_id.as_str()) {
                continue;
            }
            if let Some(meta) = self.db.augments.get(aug_id) {
                target_augments.push(OwnedAugmentView {
                    id: aug_id.clone(),
                    name: meta.name.clone(),
                    rarity: meta.rarity,
                });
            }
        }
        TrackSummaryView {
            id: track.id.clone(),
            name: track.name.clone(),
            archetype_hint: track.archetype_hint.clone(),
            skill_priority_note: track.skill_priority_note.clone(),
            is_manually_selected: is_manual,
            affinity_score: rounded_score,
            live_reason,
            core_item_previews,
            target_augments,
        }
    }

    pub fn projection(&self) -> SessionProjection {
        let plan = TacticalEvaluator::evaluate(&self.state, &self.db);

        let owned_augments = self
            .state
            .owned_augments
            .iter()
            .map(|id| {
                let meta = self.db.augments.get(id);
                OwnedAugmentView {
                    id: id.clone(),
                    name: meta
                        .map(|m| m.name.clone())
                        .unwrap_or_else(|| format!("海克斯 #{id}")),
                    rarity: meta.map(|m| m.rarity).unwrap_or(AugmentRarity::Gold),
                }
            })
            .collect();

        let owned_items = self
            .state
            .board
            .owned_item_ids
            .iter()
            .map(|id| self.build_item_slot(id))
            .collect();

        let enemies = self
            .state
            .board
            .enemies
            .iter()
            .map(|e| EnemyHeroView {
                champion_name: e.champion_name.clone(),
                kills: e.kills,
                item_ids: e.items.clone(),
            })
            .collect();

        let last_offered_augments = self
            .state
            .last_offered_augments
            .iter()
            .map(|id| {
                let meta = self.db.augments.get(id);
                OwnedAugmentView {
                    id: id.clone(),
                    name: meta.map(|m| m.name.clone()).unwrap_or_else(|| id.clone()),
                    rarity: meta.map(|m| m.rarity).unwrap_or(AugmentRarity::Gold),
                }
            })
            .collect();

        let state_view = MatchStateView {
            hero_id: self.state.hero_id.clone(),
            band: self.state.band,
            stage: self.state.stage,
            owned_augments,
            offered_augments: self.state.offered_augments.clone(),
            last_offered_augments,
            selected_track_id: self.state.selected_track_id.clone(),
            board: BoardView {
                game_time_seconds: self.state.board.game_time_seconds,
                current_gold: self.state.board.current_gold,
                is_dead: self.state.board.is_dead,
                respawn_timer: self.state.board.respawn_timer,
                owned_items,
                ally_has_anti_heal: self.state.board.ally_has_anti_heal,
                enemies,
                enemy_melee_override: self.state.board.enemy_melee_override,
                enemy_threat_tags: self.state.board.enemy_threat_tags.clone(),
            },
            has_live_match: self.has_live_match,
        };

        let skill_order = plan
            .mayhem_profile
            .as_ref()
            .map(|p| p.skill_order.clone())
            .unwrap_or_else(|| "以流派/英雄主技能为准".to_string());
        let skill_priority_note = plan
            .locked_track
            .as_ref()
            .map(|t| t.skill_priority_note.clone())
            .unwrap_or_default();

        let core_items = plan
            .core_item_ids
            .iter()
            .map(|id| self.build_item_slot(id))
            .collect();
        let flex_items = plan
            .flex_item_ids
            .iter()
            .map(|id| self.build_item_slot(id))
            .collect();
        let counter_alerts = plan
            .counter_alerts
            .iter()
            .map(|a| CounterAlertView {
                id: a.id.clone(),
                badge: a.badge.clone(),
                reason: a.reason.clone(),
                recommended_items: a
                    .recommended_item_ids
                    .iter()
                    .map(|id| self.build_item_slot(id))
                    .collect(),
            })
            .collect();

        let best_id = plan.best_card_id.as_deref();
        let scored_cards = plan
            .evaluated_cards
            .iter()
            .enumerate()
            .map(|(idx, c)| {
                let slot_index = self
                    .state
                    .offered_augments
                    .iter()
                    .position(|id| id == &c.augment_id)
                    .unwrap_or(idx);
                let tag = match c.tag_type {
                    CardTagType::Pivot if best_id == Some(c.augment_id.as_str()) => "best_pivot",
                    CardTagType::Pivot => "pivot",
                    CardTagType::Synergy => "synergy",
                    CardTagType::Trap => "trap",
                    CardTagType::StatHigh => "stat_high",
                    CardTagType::Quest => "quest",
                    CardTagType::Neutral => "neutral",
                };
                ScoredCardView {
                    slot_index,
                    augment_id: c.augment_id.clone(),
                    name: c.name.clone(),
                    rarity: c.rarity,
                    score: c.score,
                    win_rate: c.win_rate.unwrap_or(plan.hero_base_win_rate),
                    delta_win_rate: c.delta_vs_hero_base,
                    games: c.games,
                    low_sample: c.low_sample,
                    opgg_endorsed: c.opgg_mayhem_endorsed,
                    opgg_tier: if c.opgg_mayhem_endorsed { Some(1) } else { None },
                    tag: tag.to_string(),
                    badge: c.badge.clone(),
                    rationale: c.reason.clone(),
                }
            })
            .collect();

        let damage_profile = match plan.damage_profile {
            DamageProfile::Ad => "AD",
            DamageProfile::Ap => "AP",
            DamageProfile::Tank => "Tank",
        }
        .to_string();

        let sp = &plan.shopping_plan;
        let deducted_gold: u32 = sp.deducted_owned_components.iter().map(|c| c.total).sum();
        let rationale = if sp.can_complete_now {
            format!("金币足够，可直接合成「{}」", sp.target_item_name)
        } else if sp.tear_early_buy_recommended {
            "优先补女神之泪尽早叠层，再按配方补齐散件".to_string()
        } else if sp.urgent_counter_item.is_some() {
            "优先购买对局克制散件，再补主核配方".to_string()
        } else {
            format!(
                "距「{}」还差 {}g，已按当前金币给出最优散件组合",
                sp.target_item_name, sp.remaining_gold_to_finish
            )
        };

        let plan_view = TacticalPlanView {
            hero_id: plan.hero_id.clone(),
            hero_name: plan.hero_name,
            hero_title: plan.hero_title,
            hero_icon_url: StatsDb::hero_icon_url(&plan.hero_id),
            hero_base_win_rate: plan.hero_base_win_rate,
            damage_profile,
            active_track: plan.locked_track.as_ref().map(|t| {
                let detail = plan
                    .recommended_track_details
                    .iter()
                    .find(|d| d.track.id == t.id);
                let (score, reason) = detail
                    .map(|d| (d.affinity_score, d.live_reason.clone()))
                    .unwrap_or_else(|| (85.0, "手动锁定流派".to_string()));
                self.build_track_summary(t, score, reason)
            }),
            recommended_tracks: plan
                .recommended_track_details
                .iter()
                .map(|d| {
                    self.build_track_summary(&d.track, d.affinity_score, d.live_reason.clone())
                })
                .collect(),
            scored_cards,
            should_reroll: plan.should_reroll,
            reroll_reason: plan.reroll_advice,
            skill_order,
            skill_priority_note,
            core_items,
            core_build_win_rate: plan.core_build_win_rate,
            core_build_pick_rate: plan.core_build_pick_rate,
            core_build_source: plan.core_build_source,
            flex_items,
            counter_alerts,
            late_game_decay_warning: plan.late_game_decay_warning,
            shopping_plan: ShoppingPlanView {
                target_item: sp
                    .target_item_id
                    .as_deref()
                    .map(|id| self.build_item_slot(id)),
                urgent_counter_item: sp
                    .urgent_counter_item
                    .as_ref()
                    .map(|c| self.build_item_slot(&c.id)),
                can_complete_now: sp.can_complete_now,
                remaining_gold_to_finish: sp.remaining_gold_to_finish,
                deducted_gold,
                immediate_buys: sp
                    .recommended_buys
                    .iter()
                    .map(|c| self.build_item_slot(&c.id))
                    .collect(),
                rationale,
            },
            heartsteel_advice: HeartsteelAdviceView {
                verdict: plan.heartsteel_advice.verdict,
                badge: plan.heartsteel_advice.badge,
                enemy_melee_count: plan.heartsteel_advice.enemy_melee_count,
                source: plan.heartsteel_advice.source,
                reason: plan.heartsteel_advice.reason,
                recommended_alt_item: plan
                    .heartsteel_advice
                    .recommended_alt_item_id
                    .as_deref()
                    .map(|id| self.build_item_slot(id)),
            },
            build_phase_label: plan.build_phase_label,
            pivot_reforge_hint: plan.pivot_reforge_hint,
        };

        SessionProjection {
            state: state_view,
            plan: plan_view,
            ui: UiStateView {
                show_hud: self.show_hud,
                show_drawer: self.show_drawer,
                drawer_pinned: self.drawer_pinned,
                drawer_offset_x: self.drawer_offset_x,
                drawer_offset_y: self.drawer_offset_y,
                overlay_interactive: self.overlay_interactive,
                coach_tip: self.coach_tip.clone(),
                byok_configured: self.byok_configured,
            },
            sensors: self.sensors.clone(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::roi::resolve_project_root;

    fn make_session() -> TacticalSession {
        let root = resolve_project_root();
        let db = Arc::new(StatsDb::load_from_root(&root).expect("StatsDb load"));
        TacticalSession::new(db, "test")
    }

    #[test]
    fn session_starts_clean_without_fake_offers_and_preserves_enemies_on_select_hero() {
        let mut session = make_session();
        let p0 = session.projection();
        assert!(p0.state.offered_augments.is_empty());
        assert_eq!(session.catalog().presets.len(), 5);

        session.apply_command(SessionCommand::UpdateBoard {
            patch: BoardPatchInput {
                current_gold: Some(2100.0),
                enemies: Some(vec![EnemyHeroView {
                    champion_name: "索拉卡".to_string(),
                    kills: 6,
                    item_ids: vec!["3084".to_string()],
                }]),
                ..BoardPatchInput::default()
            },
        });

        let p1 = session.apply_command(SessionCommand::SelectHero {
            hero_id: "1".to_string(),
        });
        assert_eq!(p1.state.hero_id, "1");
        assert_eq!(p1.state.board.current_gold, 2100.0);
        assert_eq!(p1.state.board.enemies.len(), 1);
        assert_eq!(p1.state.board.enemies[0].champion_name, "索拉卡");
    }

    #[test]
    fn ts_ipc_session_commands_and_projections_match_camel_case_contract() {
        let ts_payloads = [
            r#"{"type":"select_hero","heroId":"96"}"#,
            r#"{"type":"set_band","band":"top"}"#,
            r#"{"type":"select_track","trackId":"onhit_attack_speed"}"#,
            r#"{"type":"select_track","trackId":null}"#,
            r#"{"type":"cycle_track"}"#,
            r#"{"type":"lock_augment","augmentId":"1029"}"#,
            r#"{"type":"remove_augment","augmentId":"1029"}"#,
            r#"{"type":"offer_cards","augmentIds":["1029","1045","1058"],"isReroll":true}"#,
            r#"{"type":"toggle_owned_item","itemId":"3084"}"#,
            r#"{"type":"set_enemy_melee_count","count":3}"#,
            r#"{"type":"set_enemy_melee_count","count":null}"#,
            r#"{"type":"dismiss_offer"}"#,
            r#"{"type":"update_board","patch":{"currentGold":1650,"isDead":true,"ownedItemIds":["1043"],"enemies":[{"championName":"索拉卡","kills":5,"itemIds":["3084"]}]}}"#,
            r#"{"type":"load_preset","presetId":"kogmaw_prismatic_open"}"#,
            r#"{"type":"toggle_hud"}"#,
            r#"{"type":"toggle_drawer"}"#,
            r#"{"type":"set_drawer_pinned","pinned":true}"#,
            r#"{"type":"set_drawer_pinned","pinned":false}"#,
            r#"{"type":"nudge_drawer_offset","dx":-120,"dy":80}"#,
            r#"{"type":"nudge_drawer_offset","reset":true}"#,
            r#"{"type":"set_overlay_interactive"}"#,
            r#"{"type":"set_overlay_interactive","interactive":true}"#,
            r#"{"type":"trigger_rescan"}"#,
            r#"{"type":"reset_match"}"#,
        ];

        let mut session = make_session();
        for raw in ts_payloads {
            let cmd: SessionCommand = serde_json::from_str(raw)
                .unwrap_or_else(|e| panic!("failed to deserialize TS command `{raw}`: {e}"));
            let proj = session.apply_command(cmd);
            let json = serde_json::to_value(&proj).expect("serialize SessionProjection");
            assert!(json.get("state").and_then(|v| v.get("heroId")).is_some());
            assert!(json.get("plan").and_then(|v| v.get("shoppingPlan")).is_some());
            assert!(json
                .get("ui")
                .and_then(|v| v.get("overlayInteractive"))
                .is_some());
            assert!(json
                .get("sensors")
                .and_then(|v| v.get("visionStatus"))
                .is_some());
        }

        let catalog_json = serde_json::to_value(session.catalog()).expect("serialize Catalog");
        assert!(catalog_json.get("heroes").is_some());
        assert!(catalog_json
            .get("presets")
            .and_then(|p| p.get(0))
            .and_then(|p0| p0.get("label"))
            .is_some());
    }

    #[test]
    fn toggle_owned_item_dismiss_offer_melee_override_and_click_first_defaults() {
        let mut session = make_session();
        let p0 = session.projection();
        // Click-First default: overlay_interactive is true
        assert!(p0.ui.overlay_interactive);
        // TrackSummaryView populates up to 3 core_item_previews
        assert!(!p0.plan.recommended_tracks.is_empty());
        assert!(!p0.plan.recommended_tracks[0].core_item_previews.is_empty());
        assert!(p0.plan.recommended_tracks[0].core_item_previews.len() <= 3);

        // ToggleOwnedItem adds up to 6 and removes when clicked again
        let p1 = session.apply_command(SessionCommand::ToggleOwnedItem {
            item_id: "3084".to_string(),
        });
        assert_eq!(p1.state.board.owned_items.len(), 1);
        assert_eq!(p1.state.board.owned_items[0].id, "3084");
        let p2 = session.apply_command(SessionCommand::ToggleOwnedItem {
            item_id: "3084".to_string(),
        });
        assert!(p2.state.board.owned_items.is_empty());

        // DismissOffer clears offered_augments without locking
        session.apply_command(SessionCommand::OfferCards {
            augment_ids: vec!["1029".to_string(), "1045".to_string(), "1058".to_string()],
            is_reroll: false,
        });
        let p3 = session.apply_command(SessionCommand::DismissOffer);
        assert!(p3.state.offered_augments.is_empty());
        assert!(p3.state.owned_augments.is_empty());

        // SetEnemyMeleeCount persists across UpdateBoard when patch.enemy_melee_override is None, resets on ResetMatch
        let p4 = session.apply_command(SessionCommand::SetEnemyMeleeCount { count: Some(4) });
        assert_eq!(p4.state.board.enemy_melee_override, Some(4));
        assert_eq!(p4.plan.heartsteel_advice.verdict, "strong_buy");
        let p5 = session.apply_command(SessionCommand::UpdateBoard {
            patch: BoardPatchInput {
                current_gold: Some(1800.0),
                ..BoardPatchInput::default()
            },
        });
        assert_eq!(p5.state.board.enemy_melee_override, Some(4));
        let p6 = session.apply_command(SessionCommand::ResetMatch);
        assert_eq!(p6.state.board.enemy_melee_override, None);
    }

    #[test]
    fn switching_tracks_recalculates_non_whitelist_candidate_augment_scores_and_reasons() {
        let mut session = make_session();
        session.apply_command(SessionCommand::SelectHero {
            hero_id: "96".to_string(),
        });

        // Pick 2 opposite-archetype tracks (AD on-hit vs AP mage) and 3 non-whitelist augments
        let db = Arc::clone(&session.db);
        let ta = db
            .comp_tracks
            .tracks
            .iter()
            .find(|t| {
                t.core_item_ids
                    .iter()
                    .any(|id| id == "3153" || id == "3124" || id == "3031")
            })
            .expect("AD track");
        let tb = db
            .comp_tracks
            .tracks
            .iter()
            .find(|t| {
                t.id != ta.id
                    && t.core_item_ids
                        .iter()
                        .any(|id| id == "6653" || id == "3089" || id == "6655")
            })
            .expect("AP track");
        let track_a = ta.id.as_str();
        let track_b = tb.id.as_str();

        let mut scored_non_whitelist: Vec<(String, f64)> = db
            .augment_item_fit
            .keys()
            .filter(|id| {
                !ta.pivot_augment_ids.contains(id)
                    && !ta.synergy_augment_ids.contains(id)
                    && !ta.anti_trap_augment_ids.contains(id)
                    && !tb.pivot_augment_ids.contains(id)
                    && !tb.synergy_augment_ids.contains(id)
                    && !tb.anti_trap_augment_ids.contains(id)
                    && db.augments.contains_key(*id)
            })
            .map(|id| {
                let (fa, _) = db.track_augment_empirical_fit("96", id, &ta.core_item_ids);
                let (fb, _) = db.track_augment_empirical_fit("96", id, &tb.core_item_ids);
                (id.clone(), (fa - fb).abs())
            })
            .collect();
        scored_non_whitelist
            .sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal));
        let non_whitelist: Vec<String> = scored_non_whitelist
            .into_iter()
            .take(3)
            .map(|(id, _)| id)
            .collect();
        assert_eq!(non_whitelist.len(), 3);

        session.apply_command(SessionCommand::OfferCards {
            augment_ids: non_whitelist.clone(),
            is_reroll: false,
        });

        let p_ad = session.apply_command(SessionCommand::SelectTrack {
            track_id: Some(track_a.to_string()),
        });
        let p_ap = session.apply_command(SessionCommand::SelectTrack {
            track_id: Some(track_b.to_string()),
        });

        let mut any_score_changed = false;
        let mut any_reason_changed = false;
        for aug_id in &non_whitelist {
            let ca = p_ad
                .plan
                .scored_cards
                .iter()
                .find(|c| &c.augment_id == aug_id)
                .unwrap();
            let cb = p_ap
                .plan
                .scored_cards
                .iter()
                .find(|c| &c.augment_id == aug_id)
                .unwrap();
            if (ca.score - cb.score).abs() >= 0.25 {
                any_score_changed = true;
            }
            if ca.rationale != cb.rationale {
                any_reason_changed = true;
            }
        }
        assert!(
            any_score_changed,
            "switching tracks must change scores of non-whitelist candidate augments"
        );
        assert!(
            any_reason_changed,
            "switching tracks must update rationale of non-whitelist candidate augments"
        );
    }

    #[test]
    fn smart_auto_recommended_tracks_use_dynamic_affinity_and_live_reason() {
        let mut session = make_session();
        let p0 = session.projection();
        assert!(p0.plan.recommended_tracks.len() >= 3);
        // Must NOT be hardcoded 100, 92, 84
        let scores0: Vec<f64> = p0
            .plan
            .recommended_tracks
            .iter()
            .map(|t| t.affinity_score)
            .collect();
        assert_ne!(scores0, vec![100.0, 92.0, 84.0]);
        assert!(!p0.plan.recommended_tracks[0].live_reason.is_empty());

        // Lock an augment and toggle an owned item -> affinity and live_reason update dynamically
        let p1 = session.apply_command(SessionCommand::LockAugment {
            augment_id: "1029".to_string(),
        });
        let p2 = session.apply_command(SessionCommand::ToggleOwnedItem {
            item_id: "3153".to_string(),
        });
        let p3 = session.apply_command(SessionCommand::SetEnemyMeleeCount { count: Some(4) });

        assert_ne!(
            p0.plan.recommended_tracks[0].affinity_score,
            p1.plan.recommended_tracks[0].affinity_score
        );
        assert!(
            p2.plan.recommended_tracks[0].live_reason.contains("已拿")
                || p2.plan.recommended_tracks[0].live_reason.contains("已出"),
            "expected live_reason to reflect owned augment/item, got: {}",
            p2.plan.recommended_tracks[0].live_reason
        );
        assert!(p3.plan.active_track.is_some());
    }

    #[test]
    fn drawer_auto_collapses_after_pick_or_dismiss_unless_pinned() {
        let mut session = make_session();

        // Expand drawer + offer cards -> LockAugment auto-collapses when unpinned
        let p_open = session.apply_command(SessionCommand::ToggleDrawer);
        assert!(p_open.ui.show_drawer);
        assert!(!p_open.ui.drawer_pinned);
        session.apply_command(SessionCommand::OfferCards {
            augment_ids: vec!["1029".to_string(), "1045".to_string(), "1058".to_string()],
            is_reroll: false,
        });
        let p_after_lock = session.apply_command(SessionCommand::LockAugment {
            augment_id: "1029".to_string(),
        });
        assert!(!p_after_lock.ui.show_drawer);

        // Expand drawer + offer cards -> DismissOffer auto-collapses when unpinned
        session.apply_command(SessionCommand::ToggleDrawer);
        session.apply_command(SessionCommand::OfferCards {
            augment_ids: vec!["1045".to_string(), "1058".to_string(), "1088".to_string()],
            is_reroll: false,
        });
        let p_after_dismiss = session.apply_command(SessionCommand::DismissOffer);
        assert!(!p_after_dismiss.ui.show_drawer);

        // Pin drawer -> LockAugment & DismissOffer keep show_drawer == true
        let p_pin = session.apply_command(SessionCommand::SetDrawerPinned { pinned: Some(true) });
        assert!(p_pin.ui.drawer_pinned);
        assert!(p_pin.ui.show_drawer);
        session.apply_command(SessionCommand::OfferCards {
            augment_ids: vec!["1045".to_string(), "1058".to_string(), "1088".to_string()],
            is_reroll: false,
        });
        let p_pinned_lock = session.apply_command(SessionCommand::LockAugment {
            augment_id: "1045".to_string(),
        });
        assert!(p_pinned_lock.ui.show_drawer);
        session.apply_command(SessionCommand::OfferCards {
            augment_ids: vec!["1058".to_string(), "1088".to_string(), "1129".to_string()],
            is_reroll: false,
        });
        let p_pinned_dismiss = session.apply_command(SessionCommand::DismissOffer);
        assert!(p_pinned_dismiss.ui.show_drawer);
    }

    #[test]
    fn manual_lock_blocks_late_auto_pick_and_replace_last_augment_swaps_card() {
        let mut session = make_session();

        let p_offer = session.apply_command(SessionCommand::OfferCards {
            augment_ids: vec!["1029".to_string(), "1045".to_string(), "1058".to_string()],
            is_reroll: false,
        });
        assert_eq!(p_offer.state.last_offered_augments.len(), 3);

        // User manually locks "1029"
        let p_lock = session.apply_command(SessionCommand::LockAugment {
            augment_id: "1029".to_string(),
        });
        assert_eq!(p_lock.state.owned_augments.len(), 1);
        assert_eq!(p_lock.state.owned_augments[0].id, "1029");
        assert_eq!(p_lock.state.last_offered_augments.len(), 3);

        // Delayed 320ms vision CardAutoPicked must NOT inject a second augment in the same stage
        let p_after_auto = session.apply_sensor_event(crate::sensor::GameEvent::CardAutoPicked {
            augment_id: "1058".to_string(),
        });
        assert_eq!(p_after_auto.state.owned_augments.len(), 1);
        assert_eq!(p_after_auto.state.owned_augments[0].id, "1029");

        // ReplaceLastAugment swaps the last owned augment cleanly
        let p_replaced = session.apply_command(SessionCommand::ReplaceLastAugment {
            augment_id: "1045".to_string(),
        });
        assert_eq!(p_replaced.state.owned_augments.len(), 1);
        assert_eq!(p_replaced.state.owned_augments[0].id, "1045");
        assert!(p_replaced.state.offered_augments.is_empty());
    }

    #[test]
    fn manual_select_track_switches_corki_items_and_populates_target_augments() {
        let mut session = make_session();
        let p_default = session.apply_command(SessionCommand::SelectHero {
            hero_id: "42".to_string(), // 库奇
        });
        let default_ids: Vec<String> = p_default.plan.core_items.iter().map(|i| i.id.clone()).collect();

        let p_burn = session.apply_command(SessionCommand::SelectTrack {
            track_id: Some("infernal_conduit_burn".to_string()),
        });
        let burn_ids: Vec<String> = p_burn.plan.core_items.iter().map(|i| i.id.clone()).collect();
        assert_ne!(
            default_ids, burn_ids,
            "Manual SelectTrack on Corki to infernal_conduit_burn must immediately update core_items"
        );
        let active_track = p_burn.plan.active_track.expect("active track");
        assert_eq!(active_track.id, "infernal_conduit_burn");
        assert!(
            !active_track.target_augments.is_empty(),
            "TrackSummaryView.target_augments must be non-empty"
        );
        assert!(active_track.target_augments.len() <= 5);
    }

    #[test]
    fn toggle_threat_tag_tank_stack_boosts_giant_slayer_and_emits_counter_alert() {
        let mut session = make_session();
        session.apply_command(SessionCommand::SelectHero {
            hero_id: "96".to_string(),
        });
        let p_base = session.apply_command(SessionCommand::OfferCards {
            augment_ids: vec!["1195".to_string(), "1037".to_string(), "1058".to_string()],
            is_reroll: false,
        });
        let base_score = p_base
            .plan
            .scored_cards
            .iter()
            .find(|c| c.augment_id == "1195")
            .map(|c| c.score)
            .expect("1195 card");

        let p_tank = session.apply_command(SessionCommand::ToggleThreatTag {
            tag: "tank_stack".to_string(),
        });
        assert!(p_tank.state.board.enemy_threat_tags.contains(&"tank_stack".to_string()));
        let boosted_card = p_tank
            .plan
            .scored_cards
            .iter()
            .find(|c| c.augment_id == "1195")
            .expect("1195 card");
        assert!(
            boosted_card.score > base_score + 2.0,
            "tank_stack threat tag must boost 1195 (巨人杀手) score: base={base_score}, boosted={}",
            boosted_card.score
        );
        assert!(
            p_tank
                .plan
                .counter_alerts
                .iter()
                .any(|a| a.id == "anti_heartsteel_stack"),
            "tank_stack must emit anti_heartsteel_stack counter alert"
        );
    }
}
