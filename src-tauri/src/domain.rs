use serde::{Deserialize, Serialize};
use std::collections::HashMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum StatBand {
    All,
    Top,
}

pub type RatingBand = StatBand;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum AugmentRarity {
    Silver,
    Gold,
    Prismatic,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum DamageProfile {
    Ad,
    Ap,
    Tank,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CardTagType {
    Pivot,
    Synergy,
    Trap,
    StatHigh,
    Quest,
    Neutral,
}

/// Candidate card snapshot from in-game augment selection screen (3-card or 4-card).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OfferFrame {
    pub augment_ids: Vec<String>,
    pub timestamp_ms: u64,
    pub is_opening_prismatic: bool,
}

/// Ordered list of augments owned in the current match (up to 4~6).
pub type OwnedAugments = Vec<String>;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HeroStat {
    pub name: String,
    pub title: String,
    pub games: u64,
    pub wins: u64,
    pub win_rate: f64,
    pub pick_rate: f64,
    pub rank: u32,
    #[serde(default)]
    pub low_sample: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AugmentMeta {
    pub name: String,
    pub rarity: AugmentRarity,
    #[serde(default)]
    pub desc: String,
    #[serde(default)]
    pub icon: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ItemMeta {
    pub name: String,
    #[serde(default)]
    pub total: u32,
    #[serde(default)]
    pub category: String,
    #[serde(default)]
    pub icon: String,
    #[serde(default)]
    pub into: Vec<String>,
    #[serde(default)]
    pub types: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RecipeComponent {
    pub id: String,
    pub name: String,
    pub total: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ItemRecipe {
    pub name: String,
    pub total: u32,
    #[serde(default)]
    pub components: Vec<RecipeComponent>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CoreBuildEntry {
    pub items: Vec<String>,
    pub ordered: bool,
    pub games: u64,
    pub wins: u64,
    pub win: f64,
    pub pick: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HeroAugmentStat {
    pub games: u64,
    pub wins: u64,
    pub win_rate: f64,
    #[serde(default)]
    pub low_sample: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HeroItemStat {
    pub games: u64,
    pub wins: u64,
    pub win_rate: f64,
    #[serde(default)]
    pub low_sample: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HeroSpellStat {
    pub games: u64,
    pub wins: u64,
    pub win_rate: f64,
    #[serde(default)]
    pub low_sample: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WinCountPair {
    pub games: u64,
    pub wins: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HeroAugmentItemEntry {
    pub item: String,
    pub name: String,
    pub games: u64,
    pub wins: u64,
    #[serde(default)]
    pub low_sample: bool,
    #[serde(default)]
    pub control: Option<WinCountPair>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HeroAugmentItemGroup {
    #[serde(default)]
    pub baseline: Option<WinCountPair>,
    #[serde(default)]
    pub items: Vec<HeroAugmentItemEntry>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CounterTrigger {
    pub id: String,
    pub condition: String,
    #[serde(default)]
    pub watch_enemy_item_ids: Vec<String>,
    #[serde(default)]
    pub team_grievous_item_ids: Vec<String>,
    #[serde(default)]
    pub inject_ad_item_ids: Vec<String>,
    #[serde(default)]
    pub inject_ap_item_ids: Vec<String>,
    #[serde(default)]
    pub inject_tank_item_ids: Vec<String>,
    pub badge: String,
    pub reason: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CompTrack {
    pub id: String,
    pub name: String,
    pub archetype_hint: String,
    pub pivot_augment_ids: Vec<String>,
    pub synergy_augment_ids: Vec<String>,
    pub anti_trap_augment_ids: Vec<String>,
    pub anti_trap_item_ids: Vec<String>,
    pub core_item_ids: Vec<String>,
    pub skill_priority_note: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GlobalCompRules {
    pub scaling_decay_after_seconds: f64,
    pub late_game_decay_item_ids: Vec<String>,
    pub tear_family_item_ids: Vec<String>,
    pub counter_triggers: Vec<CounterTrigger>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CompTracksConfig {
    pub schema_version: u32,
    pub patch_verified: String,
    pub global_rules: GlobalCompRules,
    pub tracks: Vec<CompTrack>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct EquipmentMetaConfig {
    #[serde(default)]
    pub excluded_augment_ids: Vec<u32>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AramhexMeta {
    pub patch: String,
    pub low_sample_threshold: u64,
    #[serde(default)]
    pub excluded_augments: HashMap<String, String>,
    #[serde(default)]
    pub equipment: Option<EquipmentMetaConfig>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OpggIdName {
    pub id: u32,
    pub name: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OpggMayhemChampion {
    pub slug: String,
    pub name: String,
    pub tier: u32,
    pub rank: u32,
    #[serde(default)]
    pub skill_priority: Vec<String>,
    #[serde(default)]
    pub skill_order_str: String,
    #[serde(default)]
    pub summoner_spells: Vec<OpggIdName>,
    #[serde(default)]
    pub starter_builds: Vec<Vec<String>>,
    #[serde(default)]
    pub boots: Vec<String>,
    #[serde(default)]
    pub core_builds: Vec<Vec<String>>,
    #[serde(default)]
    pub top_augments: Vec<OpggIdName>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OpggMeta {
    pub source: String,
    pub mode: String,
    pub patch: String,
    pub champion_count: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OpggMayhemDataset {
    pub meta: OpggMeta,
    #[serde(default)]
    pub extra_items_zh: HashMap<String, String>,
    pub champions: HashMap<String, OpggMayhemChampion>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EnemyPlayerSnapshot {
    pub champion_name: String,
    pub kills: u32,
    pub items: Vec<String>,
}

pub type EnemyHeroSnap = EnemyPlayerSnapshot;

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BoardSnapshotPatch {
    pub hero_id: Option<String>,
    pub is_dead: Option<bool>,
    #[serde(default)]
    pub respawn_timer: Option<f64>,
    pub current_gold: Option<f64>,
    pub game_time_seconds: Option<f64>,
    pub owned_item_ids: Option<Vec<String>>,
    pub ally_has_anti_heal: Option<bool>,
    pub enemies: Option<Vec<EnemyPlayerSnapshot>>,
    #[serde(default)]
    pub enemy_melee_override: Option<u8>,
}

/// 10-player board snapshot from `https://127.0.0.1:2999/liveclientdata/allgamedata`.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BoardSnapshot {
    pub hero_id: String,
    pub is_dead: bool,
    #[serde(default)]
    pub respawn_timer: f64,
    pub current_gold: f64,
    pub game_time_seconds: f64,
    pub owned_item_ids: Vec<String>,
    pub ally_has_anti_heal: bool,
    pub enemies: Vec<EnemyPlayerSnapshot>,
    #[serde(default)]
    pub enemy_melee_override: Option<u8>,
    #[serde(default)]
    pub enemy_threat_tags: Vec<String>,
}

impl Default for BoardSnapshot {
    fn default() -> Self {
        Self {
            hero_id: "96".to_string(),
            is_dead: false,
            respawn_timer: 0.0,
            current_gold: 1400.0,
            game_time_seconds: 0.0,
            owned_item_ids: Vec::new(),
            ally_has_anti_heal: false,
            enemies: Vec::new(),
            enemy_melee_override: None,
            enemy_threat_tags: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MatchState {
    pub hero_id: String,
    pub band: StatBand,
    pub stage: u8,
    pub owned_augments: OwnedAugments,
    pub offered_augments: Vec<String>,
    #[serde(default)]
    pub last_offered_augments: Vec<String>,
    #[serde(default)]
    pub stage_manually_locked: bool,
    pub last_offer_ms: Option<u64>,
    pub reroll_count_in_stage: u32,
    #[serde(default)]
    pub provisional_auto_lock_id: Option<String>,
    #[serde(default)]
    pub selected_track_id: Option<String>,
    pub board: BoardSnapshot,
}

impl Default for MatchState {
    fn default() -> Self {
        Self {
            hero_id: "96".to_string(),
            band: StatBand::All,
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
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EvaluatedCard {
    pub augment_id: String,
    pub name: String,
    pub rarity: AugmentRarity,
    pub score: f64,
    pub win_rate: Option<f64>,
    pub delta_vs_hero_base: f64,
    pub games: u64,
    pub low_sample: bool,
    pub excluded: bool,
    pub tag_type: CardTagType,
    pub badge: String,
    pub reason: String,
    pub matched_track_id: Option<String>,
    pub matched_track_name: Option<String>,
    pub opgg_mayhem_endorsed: bool,
    #[serde(default)]
    pub desc: String,
    #[serde(default)]
    pub icon_url: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CounterAlert {
    pub id: String,
    pub badge: String,
    pub reason: String,
    pub recommended_item_ids: Vec<String>,
}

/// Grayscreen fountain shopping brief solved via reverse item recipes and owned component deduction.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GrayscreenBrief {
    pub target_item_id: Option<String>,
    pub target_item_name: String,
    pub target_item_total: u32,
    pub remaining_gold_to_finish: u32,
    pub can_complete_now: bool,
    pub deducted_owned_components: Vec<RecipeComponent>,
    pub recommended_buys: Vec<RecipeComponent>,
    pub tear_early_buy_recommended: bool,
    pub gold_left_after_buys: u32,
    #[serde(default)]
    pub urgent_counter_item: Option<RecipeComponent>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MayhemHeroProfile {
    pub mayhem_tier: u32,
    pub mayhem_rank: u32,
    pub skill_order: String,
    pub summoner_spells: Vec<String>,
    pub starter_builds: Vec<Vec<String>>,
    pub recommended_boots: Vec<String>,
    pub opgg_top_augment_ids: Vec<String>,
    pub opgg_top_augment_names: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HeartsteelAdvice {
    pub verdict: String, // "strong_buy" | "situational" | "trap_avoid" | "unknown"
    pub badge: String,
    pub enemy_melee_count: Option<u8>,
    pub source: String, // "live2999" | "manual" | "none"
    pub reason: String,
    pub recommended_alt_item_id: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RecommendedTrackDetail {
    pub track: CompTrack,
    pub affinity_score: f64,
    pub live_reason: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TacticalPlan {
    pub hero_id: String,
    pub hero_name: String,
    pub hero_title: String,
    pub hero_base_win_rate: f64,
    pub band: StatBand,
    pub stage: u8,
    pub damage_profile: DamageProfile,
    pub locked_track: Option<CompTrack>,
    pub candidate_tracks: Vec<CompTrack>,
    pub recommended_tracks: Vec<CompTrack>,
    #[serde(default)]
    pub recommended_track_details: Vec<RecommendedTrackDetail>,
    pub evaluated_cards: Vec<EvaluatedCard>,
    pub best_card_id: Option<String>,
    pub should_reroll: bool,
    pub reroll_advice: String,
    pub core_item_ids: Vec<String>,
    pub core_build_win_rate: Option<f64>,
    pub core_build_pick_rate: Option<f64>,
    #[serde(default)]
    pub core_build_source: String,
    pub flex_item_ids: Vec<String>,
    pub blocked_item_ids: Vec<String>,
    pub counter_alerts: Vec<CounterAlert>,
    pub shopping_plan: GrayscreenBrief,
    pub late_game_decay_warning: Option<String>,
    pub mayhem_profile: Option<MayhemHeroProfile>,
    pub heartsteel_advice: HeartsteelAdvice,
    #[serde(default)]
    pub build_phase_label: String,
    #[serde(default)]
    pub pivot_reforge_hint: Option<String>,
}
