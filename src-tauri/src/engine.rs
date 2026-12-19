use crate::domain::{
    AugmentMeta, AugmentRarity, CardTagType, CompTrack, CounterAlert, DamageProfile, EvaluatedCard,
    GrayscreenBrief, MatchState, MayhemHeroProfile, RecipeComponent, StatBand, TacticalPlan,
};
use crate::stats_db::StatsDb;
use std::collections::HashSet;

pub const REROLL_GUARD_WINDOW_MS: u64 = 25_000;
const MAX_AUGMENT_STAGE: u8 = 6;
const BAYESIAN_PRIOR_ALL: f64 = 1500.0;
const BAYESIAN_PRIOR_TOP: f64 = 250.0;
const LOW_SAMPLE_THRESHOLD_TOP: u64 = 300;

fn is_healer_champion(name: &str) -> bool {
    let lower = name.trim().to_lowercase();
    matches!(
        lower.as_str(),
        "aatrox"
            | "剑魔"
            | "暗裔剑魔"
            | "soraka"
            | "索拉卡"
            | "众星之子"
            | "drmundo"
            | "mundo"
            | "蒙多"
            | "祖安狂人"
            | "briar"
            | "贝蕾亚"
            | "狂厄蔷薇"
            | "swain"
            | "斯维因"
            | "诺克萨斯统领"
            | "vladimir"
            | "弗拉基米尔"
            | "猩红收割者"
            | "warwick"
            | "沃里克"
            | "祖安怒兽"
            | "sylas"
            | "塞拉斯"
            | "解脱者"
            | "yuumi"
            | "悠米"
            | "魔法猫咪"
    )
}

fn is_sustain_core_item(item_id: &str) -> bool {
    matches!(
        item_id,
        "3072" // 饮血剑
            | "3153" // 破败王者之刃
            | "3074" // 贪欲九头蛇
            | "6610" // 裂天
            | "4633" // 峡谷制造者
            | "3065" // 振奋盔甲
            | "6333" // 死亡之舞
    )
}

fn is_shield_champion(name: &str) -> bool {
    let lower = name.trim().to_lowercase();
    matches!(
        lower.as_str(),
        "lulu"
            | "璐璐"
            | "仙灵女巫"
            | "karma"
            | "卡尔玛"
            | "天启者"
            | "sett"
            | "瑟提"
            | "腕豪"
            | "tahmkench"
            | "tahm"
            | "塔姆"
            | "河流之王"
            | "shen"
            | "慎"
            | "暮光之眼"
            | "janna"
            | "迦娜"
            | "风暴之怒"
            | "seraphine"
            | "萨勒芬妮"
            | "星籁歌姬"
            | "mordekaiser"
            | "莫德凯撒"
            | "铁铠冥魂"
            | "ivern"
            | "艾翁"
            | "翠神"
            | "nautilus"
            | "诺提勒斯"
            | "深海泰坦"
    )
}

fn is_shield_core_item(item_id: &str) -> bool {
    matches!(
        item_id,
        "3053" // 斯特拉克的挑战护手
            | "3190" // 钢铁烈阳之匣
            | "3107" // 救赎
            | "3119" // 凛冬之临
    )
}

fn is_hard_cc_champion(name: &str) -> bool {
    let lower = name.trim().to_lowercase();
    matches!(
        lower.as_str(),
        "leona"
            | "蕾欧娜"
            | "曙光女神"
            | "nautilus"
            | "诺提勒斯"
            | "深海泰坦"
            | "amumu"
            | "阿木木"
            | "殇之木乃伊"
            | "malzahar"
            | "玛尔扎哈"
            | "虚空先知"
            | "lissandra"
            | "丽桑卓"
            | "冰霜女巫"
            | "morgana"
            | "莫甘娜"
            | "堕落天使"
            | "veigar"
            | "维迦"
            | "邪恶小法师"
            | "sejuani"
            | "瑟庄妮"
            | "北地之怒"
            | "ashe"
            | "艾希"
            | "寒冰射手"
            | "rammus"
            | "拉莫斯"
            | "披甲龙龟"
            | "maokai"
            | "茂凯"
            | "扭曲树精"
            | "blitzcrank"
            | "布里茨"
            | "蒸汽机器人"
            | "thresh"
            | "锤石"
            | "魂锁典狱长"
    )
}

fn is_grievous_item(item_id: &str) -> bool {
    matches!(
        item_id,
        "3123" // 死刑宣告
            | "3916" // 湮灭宝珠
            | "3076" // 棘刺背心
            | "3033" // 凡性的提醒
            | "3165" // 莫雷洛秘典
            | "3075" // 荆棘之甲
            | "6609" // 炼金朋克链锯剑
    )
}

fn filter_existing_items(ids: &[&str], db: &StatsDb) -> Vec<String> {
    ids.iter()
        .filter(|id| db.item_metadata.contains_key(**id))
        .map(|id| (*id).to_string())
        .collect()
}

pub fn process_card_offer(
    prev: &MatchState,
    offered_ids: Vec<String>,
    now_ms: u64,
) -> MatchState {
    process_card_offer_with_flag(prev, offered_ids, now_ms, false)
}

pub fn process_card_offer_with_flag(
    prev: &MatchState,
    offered_ids: Vec<String>,
    now_ms: u64,
    explicit_reroll: bool,
) -> MatchState {
    let within_reroll_window = prev
        .last_offer_ms
        .map(|last| now_ms.saturating_sub(last) <= REROLL_GUARD_WINDOW_MS)
        .unwrap_or(false);

    let unresolved_active_offer =
        prev.last_offer_ms.is_some() && !prev.offered_augments.is_empty();
    let quick_provisional_rollback =
        prev.provisional_auto_lock_id.is_some() && within_reroll_window;
    let stage_not_yet_picked =
        prev.last_offer_ms.is_some() && (prev.owned_augments.len() < prev.stage as usize);

    let is_reroll = explicit_reroll
        || unresolved_active_offer
        || quick_provisional_rollback
        || stage_not_yet_picked;

    let mut next = prev.clone();
    if is_reroll {
        if let Some(ref prov_id) = prev.provisional_auto_lock_id {
            next.owned_augments.retain(|x| x != prov_id);
        }
    }

    let next_stage = if is_reroll || prev.last_offer_ms.is_none() {
        prev.stage.clamp(1, MAX_AUGMENT_STAGE)
    } else {
        ((next.owned_augments.len() as u8) + 1).clamp(1, MAX_AUGMENT_STAGE)
    };

    next.stage = next_stage;
    next.offered_augments = offered_ids;
    next.last_offer_ms = Some(now_ms);
    next.reroll_count_in_stage = if is_reroll {
        prev.reroll_count_in_stage + 1
    } else {
        0
    };
    next.provisional_auto_lock_id = None;
    next
}

pub fn lock_augment(prev: &MatchState, augment_id: &str) -> MatchState {
    let mut next = prev.clone();
    if next.owned_augments.len() < 6 && !next.owned_augments.iter().any(|x| x == augment_id) {
        next.owned_augments.push(augment_id.to_string());
    }
    next.offered_augments.clear();
    next.provisional_auto_lock_id = None;
    next
}

pub fn auto_lock_augment(prev: &MatchState, augment_id: &str) -> MatchState {
    let mut next = prev.clone();
    if let Some(ref old_prov) = prev.provisional_auto_lock_id {
        if old_prov != augment_id {
            next.owned_augments.retain(|x| x != old_prov);
        }
    }
    let already_owned = next.owned_augments.iter().any(|x| x == augment_id);
    if !already_owned && next.owned_augments.len() < 6 {
        next.owned_augments.push(augment_id.to_string());
    }
    next.offered_augments.clear();
    next.provisional_auto_lock_id = if already_owned {
        None
    } else {
        Some(augment_id.to_string())
    };
    next
}

pub fn infer_damage_profile(core_item_ids: &[String], db: &StatsDb) -> DamageProfile {
    let mut ap = 0i32;
    let mut ad = 0i32;
    let mut tank = 0i32;
    for id in core_item_ids {
        if let Some(meta) = db.item_metadata.get(id) {
            if meta
                .types
                .iter()
                .any(|t| t == "SpellDamage" || t == "MagicPenetration")
            {
                ap += 2;
            }
            if meta
                .types
                .iter()
                .any(|t| t == "Damage" || t == "AttackSpeed" || t == "CriticalStrike")
            {
                ad += 2;
            }
            if meta
                .types
                .iter()
                .any(|t| t == "Health" || t == "Armor" || t == "SpellBlock")
            {
                tank += 1;
            }
        }
    }
    if ap > ad && ap >= tank {
        DamageProfile::Ap
    } else if ad >= ap && ad >= tank {
        DamageProfile::Ad
    } else {
        DamageProfile::Tank
    }
}

pub fn hero_default_damage_profile(hero_id: &str, db: &StatsDb) -> DamageProfile {
    let hero_default_items: Vec<String> = db
        .core_builds
        .get(hero_id)
        .and_then(|list| list.iter().find(|b| b.ordered).or_else(|| list.first()))
        .map(|b| b.items.iter().take(3).cloned().collect())
        .unwrap_or_default();
    infer_damage_profile(&hero_default_items, db)
}

fn is_pure_ap_item(item_id: &str) -> bool {
    matches!(item_id, "3089" | "4645" | "3135" | "3157")
}

fn is_pure_ad_crit_item(item_id: &str) -> bool {
    matches!(item_id, "3031" | "3036" | "6676")
}

fn is_item_compatible_with_profile(
    item_id: &str,
    hero_profile: DamageProfile,
    hero_id: &str,
    db: &StatsDb,
) -> bool {
    match hero_profile {
        DamageProfile::Ad if is_pure_ap_item(item_id) => return false,
        DamageProfile::Ap if is_pure_ad_crit_item(item_id) => return false,
        _ => {}
    }
    if let Some(imap) = db.hero_items.get(hero_id) {
        if imap.get(item_id).map(|s| s.games >= 300).unwrap_or(false) {
            return true;
        }
    }
    let Some(meta) = db.item_metadata.get(item_id) else {
        return true;
    };
    let has_ap = meta
        .types
        .iter()
        .any(|t| t == "SpellDamage" || t == "MagicPenetration");
    let has_ad = meta
        .types
        .iter()
        .any(|t| t == "Damage" || t == "AttackSpeed" || t == "CriticalStrike");
    match hero_profile {
        DamageProfile::Ad => !(has_ap && !has_ad),
        DamageProfile::Ap => !(has_ad && !has_ap),
        DamageProfile::Tank => true,
    }
}

pub fn pool_expected_shrunk_delta(
    hero_id: &str,
    rarity: AugmentRarity,
    excluded_ids: &HashSet<String>,
    band: StatBand,
    db: &StatsDb,
) -> f64 {
    let hero_base_wr = match band {
        StatBand::Top => db
            .heroes_top
            .get(hero_id)
            .or_else(|| db.heroes_all.get(hero_id)),
        StatBand::All => db.heroes_all.get(hero_id),
    }
    .map(|h| h.win_rate)
    .unwrap_or(0.5);

    let amap = match band {
        StatBand::Top => db
            .hero_augments_top
            .get(hero_id)
            .or_else(|| db.hero_augments_all.get(hero_id)),
        StatBand::All => db.hero_augments_all.get(hero_id),
    };
    let Some(amap) = amap else {
        return 0.0;
    };

    let prior = match band {
        StatBand::Top => BAYESIAN_PRIOR_TOP,
        StatBand::All => BAYESIAN_PRIOR_ALL,
    };

    let mut sum = 0.0;
    let mut count = 0usize;
    for (aug_id, stat) in amap {
        if excluded_ids.contains(aug_id) || db.meta.excluded_augments.contains_key(aug_id) {
            continue;
        }
        let Some(meta) = db.augments.get(aug_id) else {
            continue;
        };
        if meta.rarity != rarity || stat.games == 0 {
            continue;
        }
        let raw_delta = stat.win_rate - hero_base_wr;
        let shrunk = (stat.games as f64 / (stat.games as f64 + prior)) * raw_delta;
        sum += shrunk;
        count += 1;
    }

    if count == 0 {
        0.0
    } else {
        sum / count as f64
    }
}

fn find_conflict_track<'a>(
    candidate_id: &str,
    owned_augments: &[String],
    locked_track: Option<&'a CompTrack>,
    tracks: &'a [CompTrack],
) -> Option<&'a CompTrack> {
    if let Some(lt) = locked_track {
        if lt.anti_trap_augment_ids.iter().any(|id| id == candidate_id) {
            return Some(lt);
        }
    }
    for track in tracks {
        let owns_pivot = track
            .pivot_augment_ids
            .iter()
            .any(|id| owned_augments.contains(id));
        if owns_pivot
            && track
                .anti_trap_augment_ids
                .iter()
                .any(|id| id == candidate_id)
        {
            return Some(track);
        }
        let owns_trap = track
            .anti_trap_augment_ids
            .iter()
            .any(|id| owned_augments.contains(id));
        if owns_trap && track.pivot_augment_ids.iter().any(|id| id == candidate_id) {
            return Some(track);
        }
    }
    None
}

#[derive(Debug, Clone)]
struct MissingNode {
    comp: RecipeComponent,
    effective_cost: u32,
    children: Vec<MissingNode>,
}

fn take_from_bag(owned_bag: &mut Vec<String>, id: &str) -> bool {
    if let Some(pos) = owned_bag.iter().position(|x| x == id) {
        owned_bag.remove(pos);
        true
    } else {
        false
    }
}

fn deduct_recipe_node(
    comp: &RecipeComponent,
    owned_bag: &mut Vec<String>,
    deducted: &mut Vec<RecipeComponent>,
    db: &StatsDb,
    depth: u8,
) -> Option<MissingNode> {
    if take_from_bag(owned_bag, &comp.id) {
        deducted.push(comp.clone());
        return None;
    }
    if depth >= 4 {
        return Some(MissingNode {
            comp: comp.clone(),
            effective_cost: comp.total,
            children: Vec::new(),
        });
    }
    let Some(sub_recipe) = db.item_recipes.get(&comp.id) else {
        return Some(MissingNode {
            comp: comp.clone(),
            effective_cost: comp.total,
            children: Vec::new(),
        });
    };

    let before_len = deducted.len();
    let mut children = Vec::new();
    for sub in &sub_recipe.components {
        if let Some(missing_child) = deduct_recipe_node(sub, owned_bag, deducted, db, depth + 1) {
            children.push(missing_child);
        }
    }
    let sub_deducted_gold: u32 = deducted[before_len..].iter().map(|c| c.total).sum();
    let effective_cost = comp.total.saturating_sub(sub_deducted_gold);

    Some(MissingNode {
        comp: comp.clone(),
        effective_cost,
        children,
    })
}

fn greedy_buy_nodes(
    nodes: &[MissingNode],
    gold_left: &mut u32,
    recommended_buys: &mut Vec<RecipeComponent>,
) {
    let mut sorted = nodes.to_vec();
    sorted.sort_by_key(|n| std::cmp::Reverse(n.effective_cost));
    for node in &sorted {
        if node.effective_cost > 0 && node.effective_cost <= *gold_left {
            recommended_buys.push(RecipeComponent {
                id: node.comp.id.clone(),
                name: node.comp.name.clone(),
                total: node.effective_cost,
            });
            *gold_left -= node.effective_cost;
        } else if !node.children.is_empty() {
            greedy_buy_nodes(&node.children, gold_left, recommended_buys);
        }
    }
}

pub fn compute_shopping_plan(
    target_core_item_ids: &[String],
    owned_item_ids: &[String],
    current_gold_f: f64,
    db: &StatsDb,
) -> GrayscreenBrief {
    compute_shopping_plan_with_counter(target_core_item_ids, owned_item_ids, current_gold_f, None, db)
}

pub fn compute_shopping_plan_with_counter(
    target_core_item_ids: &[String],
    owned_item_ids: &[String],
    current_gold_f: f64,
    urgent_counter_item_id: Option<&str>,
    db: &StatsDb,
) -> GrayscreenBrief {
    let current_gold = current_gold_f.max(0.0).floor() as u32;
    let mut owned_bag: Vec<String> = owned_item_ids.to_vec();

    let urgent_counter_item = urgent_counter_item_id
        .filter(|cid| !owned_item_ids.iter().any(|o| o == cid))
        .map(|cid| {
            let meta = db.item_metadata.get(cid);
            let recipe = db.item_recipes.get(cid);
            RecipeComponent {
                id: cid.to_string(),
                name: meta
                    .map(|m| m.name.clone())
                    .or_else(|| recipe.map(|r| r.name.clone()))
                    .unwrap_or_else(|| cid.to_string()),
                total: recipe
                    .map(|r| r.total)
                    .or_else(|| meta.map(|m| m.total))
                    .unwrap_or(800),
            }
        });

    let tear_family = &db.comp_tracks.global_rules.tear_family_item_ids;
    let build_needs_tear = target_core_item_ids
        .iter()
        .any(|id| tear_family.contains(id));
    let player_has_tear = owned_item_ids.iter().any(|id| tear_family.contains(id));
    let tear_early_buy_recommended = build_needs_tear && !player_has_tear && current_gold >= 400;

    let target_item_id = target_core_item_ids
        .iter()
        .find(|id| !owned_item_ids.contains(id))
        .cloned();

    let Some(target_id) = target_item_id else {
        let mut gold_left = current_gold;
        let mut recommended_buys = Vec::new();
        if let Some(ref uc) = urgent_counter_item {
            if uc.total <= gold_left {
                recommended_buys.push(uc.clone());
                gold_left -= uc.total;
            }
        }
        return GrayscreenBrief {
            target_item_id: None,
            target_item_name: "核心三件套已成型".to_string(),
            target_item_total: 0,
            remaining_gold_to_finish: 0,
            can_complete_now: false,
            deducted_owned_components: Vec::new(),
            recommended_buys,
            tear_early_buy_recommended,
            gold_left_after_buys: gold_left,
            urgent_counter_item,
        };
    };

    let target_recipe = db.item_recipes.get(&target_id);
    let target_meta = db.item_metadata.get(&target_id);
    let target_item_total = target_recipe
        .map(|r| r.total)
        .or_else(|| target_meta.map(|m| m.total))
        .unwrap_or(3000);
    let target_item_name = target_recipe
        .map(|r| r.name.clone())
        .or_else(|| target_meta.map(|m| m.name.clone()))
        .unwrap_or_else(|| target_id.clone());

    let mut deducted_owned = Vec::new();
    let mut missing_nodes = Vec::new();

    if let Some(recipe) = target_recipe {
        for comp in &recipe.components {
            if let Some(node) = deduct_recipe_node(comp, &mut owned_bag, &mut deducted_owned, db, 0)
            {
                missing_nodes.push(node);
            }
        }
    }

    let deducted_gold: u32 = deducted_owned.iter().map(|c| c.total).sum();
    let remaining_gold_to_finish = target_item_total.saturating_sub(deducted_gold);
    let can_complete_now = current_gold >= remaining_gold_to_finish;

    if can_complete_now {
        let mut gold_left = current_gold - remaining_gold_to_finish;
        let mut recommended_buys = vec![RecipeComponent {
            id: target_id.clone(),
            name: format!("{target_item_name} (直接合成)"),
            total: remaining_gold_to_finish,
        }];
        if let Some(ref uc) = urgent_counter_item {
            if uc.id != target_id && uc.total <= gold_left {
                recommended_buys.push(uc.clone());
                gold_left -= uc.total;
            }
        }
        return GrayscreenBrief {
            target_item_id: Some(target_id),
            target_item_name,
            target_item_total,
            remaining_gold_to_finish,
            can_complete_now: true,
            deducted_owned_components: deducted_owned,
            recommended_buys,
            tear_early_buy_recommended: false,
            gold_left_after_buys: gold_left,
            urgent_counter_item,
        };
    }

    let mut gold_left = current_gold;
    let mut recommended_buys = Vec::new();

    // Inject affordable urgent counter component (e.g. 800g anti-heal) first
    if let Some(ref uc) = urgent_counter_item {
        if uc.total <= 1000 && uc.total <= gold_left {
            recommended_buys.push(uc.clone());
            gold_left -= uc.total;
        }
    }

    if tear_early_buy_recommended
        && gold_left >= 400
        && !missing_nodes.iter().any(|n| n.comp.id == "3070")
    {
        let tear_name = db
            .item_metadata
            .get("3070")
            .map(|m| m.name.clone())
            .unwrap_or_else(|| "女神之泪".to_string());
        recommended_buys.push(RecipeComponent {
            id: "3070".to_string(),
            name: tear_name,
            total: 400,
        });
        gold_left -= 400;
    }

    greedy_buy_nodes(&missing_nodes, &mut gold_left, &mut recommended_buys);

    GrayscreenBrief {
        target_item_id: Some(target_id),
        target_item_name,
        target_item_total,
        remaining_gold_to_finish,
        can_complete_now: false,
        deducted_owned_components: deducted_owned,
        recommended_buys,
        tear_early_buy_recommended,
        gold_left_after_buys: gold_left,
        urgent_counter_item,
    }
}

pub struct TacticsEngine;
pub type TacticalEvaluator = TacticsEngine;

impl TacticsEngine {
    pub fn evaluate(state: &MatchState, db: &StatsDb) -> TacticalPlan {
        let heroes_map = match state.band {
            StatBand::Top => &db.heroes_top,
            StatBand::All => &db.heroes_all,
        };
        let hero_aug_map = match state.band {
            StatBand::Top => db
                .hero_augments_top
                .get(&state.hero_id)
                .or_else(|| db.hero_augments_all.get(&state.hero_id)),
            StatBand::All => db.hero_augments_all.get(&state.hero_id),
        };

        let hero_stat = heroes_map
            .get(&state.hero_id)
            .or_else(|| db.heroes_all.get(&state.hero_id));
        let hero_base_wr = hero_stat.map(|h| h.win_rate).unwrap_or(0.5);

        let (bayesian_prior, low_sample_threshold) = match state.band {
            StatBand::Top => (BAYESIAN_PRIOR_TOP, LOW_SAMPLE_THRESHOLD_TOP),
            StatBand::All => (BAYESIAN_PRIOR_ALL, db.meta.low_sample_threshold.max(3000)),
        };

        let excluded_aug_ids: HashSet<String> = db.meta.excluded_augments.keys().cloned().collect();
        let equip_excluded_aug_ids: HashSet<String> = db
            .meta
            .equipment
            .as_ref()
            .map(|eq| {
                eq.excluded_augment_ids
                    .iter()
                    .map(|n| n.to_string())
                    .collect()
            })
            .unwrap_or_default();

        // 1. Rank Top-3 compatible CompTracks for this hero & resolve active track
        let tracks = &db.comp_tracks.tracks;
        let hero_items_map = db.hero_items.get(&state.hero_id);
        let min_affinity_games = match state.band {
            StatBand::Top => 100,
            StatBand::All => 300,
        };
        let mut scored_tracks: Vec<(&CompTrack, f64)> = tracks
            .iter()
            .map(|t| {
                let mut affinity = 0.0f64;
                if let Some(amap) = hero_aug_map {
                    for pid in &t.pivot_augment_ids {
                        if let Some(s) = amap.get(pid) {
                            if s.games >= min_affinity_games {
                                affinity += 2.0 + (s.win_rate - hero_base_wr) * 80.0;
                            }
                        }
                    }
                    for sid in &t.synergy_augment_ids {
                        if let Some(s) = amap.get(sid) {
                            if s.games >= min_affinity_games {
                                affinity += 0.6 + (s.win_rate - hero_base_wr).max(0.0) * 40.0;
                            }
                        }
                    }
                }
                if let Some(imap) = hero_items_map {
                    for item_id in &t.core_item_ids {
                        if let Some(is) = imap.get(item_id) {
                            if is.games >= 300 {
                                affinity += 1.4;
                            }
                        }
                    }
                }
                (t, affinity)
            })
            .collect();
        scored_tracks.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal));
        let recommended_tracks: Vec<CompTrack> = scored_tracks
            .iter()
            .take(3)
            .map(|(t, _)| (*t).clone())
            .collect();

        let selected_track = state
            .selected_track_id
            .as_deref()
            .and_then(|sid| tracks.iter().find(|t| t.id == sid).cloned());
        let auto_locked = if selected_track.is_some() {
            None
        } else {
            scored_tracks
                .iter()
                .filter_map(|(t, affinity)| {
                    let pivot_matches = t
                        .pivot_augment_ids
                        .iter()
                        .filter(|pid| state.owned_augments.contains(pid))
                        .count();
                    if pivot_matches == 0 {
                        return None;
                    }
                    let synergy_matches = t
                        .synergy_augment_ids
                        .iter()
                        .filter(|sid| state.owned_augments.contains(sid))
                        .count();
                    let score =
                        (pivot_matches as f64 * 6.0) + (synergy_matches as f64 * 2.5) + affinity;
                    Some((*t, score))
                })
                .max_by(|a, b| a.1.partial_cmp(&b.1).unwrap_or(std::cmp::Ordering::Equal))
                .map(|(t, _)| t.clone())
        };
        let locked_track = selected_track.or(auto_locked);

        // 2. Collect blocked items from locked track
        let blocked_item_ids: Vec<String> = locked_track
            .as_ref()
            .map(|t| t.anti_trap_item_ids.clone())
            .unwrap_or_default();
        let blocked_item_set: HashSet<String> = blocked_item_ids.iter().cloned().collect();

        // 3. Layer 1 Core Build (ordered 1->2->3) + Damage-Profile-Safe Layer 2 CompTrack blending
        let hero_core_builds = db.core_builds.get(&state.hero_id);
        let top_ordered_build = hero_core_builds.and_then(|list| {
            list.iter()
                .find(|b| b.ordered && b.items.iter().all(|id| !blocked_item_set.contains(id)))
                .or_else(|| list.first())
        });
        let hero_default_items: Vec<String> = top_ordered_build
            .map(|b| b.items.iter().take(3).cloned().collect())
            .unwrap_or_default();
        let hero_base_profile = infer_damage_profile(&hero_default_items, db);

        // Multi-augment pairwise item lift aggregation from hero_augment_items.json
        // Weighted by empirical sample confidence games / (games + 150.0) so items shining
        // across multiple owned augments surface first.
        let mut item_lift_acc: std::collections::HashMap<String, (f64, usize)> =
            std::collections::HashMap::new();
        if let Some(aug_groups) = db.hero_augment_items.get(&state.hero_id) {
            for owned_aug in &state.owned_augments {
                if excluded_aug_ids.contains(owned_aug) {
                    continue;
                }
                if let Some(group) = aug_groups.get(owned_aug) {
                    let baseline_wr = group
                        .baseline
                        .as_ref()
                        .filter(|b| b.games > 0)
                        .map(|b| b.wins as f64 / b.games as f64)
                        .unwrap_or(hero_base_wr);
                    for entry in &group.items {
                        if blocked_item_set.contains(&entry.item) || entry.games == 0 {
                            continue;
                        }
                        if !hero_default_items.is_empty()
                            && !is_item_compatible_with_profile(
                                &entry.item,
                                hero_base_profile,
                                &state.hero_id,
                                db,
                            )
                        {
                            continue;
                        }
                        let entry_wr = entry.wins as f64 / entry.games as f64;
                        let ctrl_wr = entry
                            .control
                            .as_ref()
                            .filter(|c| c.games > 0)
                            .map(|c| c.wins as f64 / c.games as f64)
                            .unwrap_or(baseline_wr);
                        let raw_lift = entry_wr - ctrl_wr;
                        if raw_lift >= 0.010 {
                            let confidence = entry.games as f64 / (entry.games as f64 + 150.0);
                            let weighted_lift = raw_lift * confidence;
                            let slot = item_lift_acc.entry(entry.item.clone()).or_insert((0.0, 0));
                            slot.0 += weighted_lift;
                            slot.1 += 1;
                        }
                    }
                }
            }
        }
        let mut ranked_synergy_items: Vec<(String, f64, usize)> = item_lift_acc
            .into_iter()
            .filter(|(_, (lift, _))| *lift >= 0.012)
            .map(|(id, (lift, cnt))| (id, lift, cnt))
            .collect();
        ranked_synergy_items.sort_by(|a, b| {
            (b.2 >= 2)
                .cmp(&(a.2 >= 2))
                .then_with(|| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal))
                .then_with(|| a.0.cmp(&b.0))
        });
        let synergy_item_boosts: Vec<String> = ranked_synergy_items
            .into_iter()
            .map(|(id, _, _)| id)
            .collect();

        let (core_item_ids, core_build_source, core_build_win_rate, core_build_pick_rate) =
            if let Some(ref track) = locked_track {
                let mut blended = Vec::new();
                let mut seen = HashSet::new();

                // Compatible track core items first
                let mut skipped_any_track_item = false;
                for item_id in &track.core_item_ids {
                    if blocked_item_set.contains(item_id) || seen.contains(item_id) {
                        continue;
                    }
                    if hero_default_items.is_empty()
                        || is_item_compatible_with_profile(
                            item_id,
                            hero_base_profile,
                            &state.hero_id,
                            db,
                        )
                    {
                        seen.insert(item_id.clone());
                        blended.push(item_id.clone());
                    } else {
                        skipped_any_track_item = true;
                    }
                    if blended.len() >= 3 {
                        break;
                    }
                }
                // Fill remaining slots with hero_augment_items boosts, then hero default core
                for item_id in &synergy_item_boosts {
                    if blended.len() >= 3 {
                        break;
                    }
                    if !blocked_item_set.contains(item_id) && seen.insert(item_id.clone()) {
                        blended.push(item_id.clone());
                    }
                }
                for item_id in &hero_default_items {
                    if blended.len() >= 3 {
                        break;
                    }
                    if !blocked_item_set.contains(item_id) && seen.insert(item_id.clone()) {
                        blended.push(item_id.clone());
                    }
                }
                let src = if skipped_any_track_item || blended != track.core_item_ids.iter().take(3).cloned().collect::<Vec<_>>() {
                    "track_blended"
                } else {
                    "track_core"
                };
                (blended, src.to_string(), None, None)
            } else {
                (
                    hero_default_items,
                    "hero_core".to_string(),
                    top_ordered_build.map(|b| b.win),
                    top_ordered_build.map(|b| b.pick),
                )
            };

        // Flex items: deduplicated synergy boosts + hero_item_recommendations.json, excluding core_item_ids
        let mut flex_item_ids = Vec::new();
        let mut flex_seen: HashSet<String> = core_item_ids.iter().cloned().collect();
        for item_id in synergy_item_boosts {
            if !blocked_item_set.contains(&item_id) && flex_seen.insert(item_id.clone()) {
                flex_item_ids.push(item_id);
            }
        }
        if let Some(rec_map) = db.hero_items.get(&state.hero_id) {
            let mut rec_entries: Vec<(&String, f64)> = rec_map
                .iter()
                .filter_map(|(id, stat)| {
                    if flex_seen.contains(id) || blocked_item_set.contains(id) {
                        return None;
                    }
                    let is_complete = db
                        .item_metadata
                        .get(id)
                        .map(|m| m.category == "complete_equipment")
                        .unwrap_or(false);
                    if is_complete && stat.games >= 500 {
                        Some((id, stat.win_rate))
                    } else {
                        None
                    }
                })
                .collect();
            rec_entries.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal));
            for (id, _) in rec_entries {
                if flex_item_ids.len() >= 4 {
                    break;
                }
                if flex_seen.insert(id.clone()) {
                    flex_item_ids.push(id.clone());
                }
            }
        }
        flex_item_ids.truncate(4);

        let damage_profile = infer_damage_profile(&core_item_ids, db);

        // Pure OP.GG aram-mayhem profile (with hero_spells fallback for summoner spells)
        let mayhem_profile = db.mayhem_champions.champions.get(&state.hero_id).map(|raw| {
            let resolve_item_name = |id: &str| -> String {
                db.item_metadata
                    .get(id)
                    .map(|m| m.name.clone())
                    .or_else(|| db.mayhem_champions.extra_items_zh.get(id).cloned())
                    .unwrap_or_else(|| id.to_string())
            };
            let skill_order = if !raw.skill_order_str.trim().is_empty() {
                raw.skill_order_str
                    .split('>')
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .collect::<Vec<_>>()
                    .join(" > ")
            } else {
                "以流派/英雄主技能为准".to_string()
            };
            let summoner_spells = if !raw.summoner_spells.is_empty() {
                raw.summoner_spells.iter().map(|s| s.name.clone()).collect()
            } else {
                db.top_summoner_spells(&state.hero_id, state.band)
            };
            MayhemHeroProfile {
                mayhem_tier: raw.tier,
                mayhem_rank: raw.rank,
                skill_order,
                summoner_spells,
                starter_builds: raw
                    .starter_builds
                    .iter()
                    .map(|b| b.iter().map(|id| resolve_item_name(id)).collect())
                    .collect(),
                recommended_boots: raw.boots.iter().map(|id| resolve_item_name(id)).collect(),
                opgg_top_augment_ids: raw.top_augments.iter().map(|a| a.id.to_string()).collect(),
                opgg_top_augment_names: raw.top_augments.iter().map(|a| a.name.clone()).collect(),
            }
        });

        let opgg_tier = mayhem_profile.as_ref().map(|p| p.mayhem_tier).unwrap_or(0);
        let opgg_id_set: HashSet<String> = mayhem_profile
            .as_ref()
            .map(|p| p.opgg_top_augment_ids.iter().cloned().collect())
            .unwrap_or_default();
        let opgg_name_set: HashSet<String> = mayhem_profile
            .as_ref()
            .map(|p| p.opgg_top_augment_names.iter().cloned().collect())
            .unwrap_or_default();

        // 4. Evaluate offered cards
        let max_hand_shrunk_delta: f64 = state
            .offered_augments
            .iter()
            .filter(|aug_id| !db.meta.excluded_augments.contains_key(*aug_id))
            .filter_map(|aug_id| hero_aug_map.and_then(|m| m.get(aug_id)))
            .filter(|s| s.games > 0)
            .map(|s| {
                let rd = s.win_rate - hero_base_wr;
                (s.games as f64 / (s.games as f64 + bayesian_prior)) * rd
            })
            .fold(f64::NEG_INFINITY, f64::max);

        let owned_item_set: HashSet<&str> = state
            .board
            .owned_item_ids
            .iter()
            .map(String::as_str)
            .collect();

        let evaluated_cards: Vec<EvaluatedCard> = state
            .offered_augments
            .iter()
            .map(|aug_id| {
                let fallback_meta = AugmentMeta {
                    name: format!("海克斯 #{aug_id}"),
                    rarity: AugmentRarity::Gold,
                };
                let aug_meta = db.augments.get(aug_id).unwrap_or(&fallback_meta);
                let stat = hero_aug_map.and_then(|m| m.get(aug_id));
                let games = stat.map(|s| s.games).unwrap_or(0);
                let win_rate = stat.map(|s| s.win_rate);
                let low_sample = games < low_sample_threshold;
                let excluded_reason = db.meta.excluded_augments.get(aug_id);
                let excluded = excluded_reason.is_some();
                let is_quest_augment = aug_id == "1337"
                    || excluded_reason
                        .map(|r| r.contains("任务"))
                        .unwrap_or(false);

                let raw_delta = win_rate.map(|wr| wr - hero_base_wr).unwrap_or(0.0);
                let shrunk_delta = if games > 0 {
                    (games as f64 / (games as f64 + bayesian_prior)) * raw_delta
                } else {
                    0.0
                };

                let mut score = shrunk_delta * 100.0;
                let mut tag_type = CardTagType::Neutral;
                let mut badge = "📊 常规过渡".to_string();
                let mut reason = if let Some(wr) = win_rate {
                    let sign = if raw_delta >= 0.0 { "+" } else { "" };
                    format!(
                        "胜率 {:.1}% ({sign}{:.1}%)",
                        wr * 100.0,
                        raw_delta * 100.0
                    )
                } else {
                    "暂无该英雄样本，按流派机制评估".to_string()
                };
                let mut matched_track_id = None;
                let mut matched_track_name = None;

                let conflict_track =
                    find_conflict_track(aug_id, &state.owned_augments, locked_track.as_ref(), tracks);
                let is_pivot_for_selected = locked_track
                    .as_ref()
                    .map(|t| t.pivot_augment_ids.contains(aug_id))
                    .unwrap_or(false);
                let pivot_track = if is_pivot_for_selected {
                    locked_track.as_ref()
                } else {
                    tracks.iter().find(|t| t.pivot_augment_ids.contains(aug_id))
                };
                let is_synergy_for_locked = locked_track
                    .as_ref()
                    .map(|t| t.synergy_augment_ids.contains(aug_id))
                    .unwrap_or(false);

                let scale_track_bonus = |base_bonus: f64| -> f64 {
                    if shrunk_delta < -0.025 {
                        base_bonus * 0.15
                    } else if shrunk_delta < 0.0 {
                        base_bonus * 0.55
                    } else {
                        base_bonus
                    }
                };

                if let Some(ct) = conflict_track {
                    score -= 120.0;
                    tag_type = CardTagType::Trap;
                    badge = "⛔ 废卡冲突警告".to_string();
                    reason = format!("与「{}」硬性冲突，严禁拿取！", ct.name);
                    matched_track_id = Some(ct.id.clone());
                    matched_track_name = Some(ct.name.clone());
                } else if is_pivot_for_selected {
                    if let Some(ref lt) = locked_track {
                        score += scale_track_bonus(5.0);
                        if equip_excluded_aug_ids.contains(aug_id) {
                            score += 0.25;
                        }
                        tag_type = CardTagType::Pivot;
                        badge = "🔥 流派转职核".to_string();
                        reason = format!("锁定「{}」：{}", lt.name, lt.archetype_hint);
                        matched_track_id = Some(lt.id.clone());
                        matched_track_name = Some(lt.name.clone());
                    }
                } else if is_synergy_for_locked {
                    if let Some(ref lt) = locked_track {
                        score += scale_track_bonus(4.5);
                        tag_type = CardTagType::Synergy;
                        badge = "✨ 体系强联动".to_string();
                        reason = format!("「{}」核心联动拼图，产生乘算质变", lt.name);
                        matched_track_id = Some(lt.id.clone());
                        matched_track_name = Some(lt.name.clone());
                    }
                } else if let Some(pt) = pivot_track {
                    if locked_track.as_ref().map(|lt| lt.id == pt.id).unwrap_or(true) {
                        let base_bonus = if state.stage <= 2 { 5.0 } else { 2.5 };
                        let mut pivot_bonus = scale_track_bonus(base_bonus);
                        if locked_track.is_none()
                            && max_hand_shrunk_delta.is_finite()
                            && (max_hand_shrunk_delta - shrunk_delta) > 0.020
                        {
                            pivot_bonus *= 0.35;
                        }
                        score += pivot_bonus;
                        if equip_excluded_aug_ids.contains(aug_id) {
                            score += 0.25;
                        }
                        tag_type = CardTagType::Pivot;
                        badge = "🔥 流派转职核".to_string();
                        reason = format!("锁定「{}」：{}", pt.name, pt.archetype_hint);
                        matched_track_id = Some(pt.id.clone());
                        matched_track_name = Some(pt.name.clone());
                    }
                } else if raw_delta >= 0.015 && !low_sample {
                    tag_type = CardTagType::StatHigh;
                    badge = "📊 英雄高胜率单卡".to_string();
                    if let Some(wr) = win_rate {
                        reason = format!(
                            "单卡胜率 {:.1}% (+{:.1}%)",
                            wr * 100.0,
                            raw_delta * 100.0
                        );
                    }
                }

                // Reverse Item -> Augment empirical synergy (owned_items -> candidate augment)
                if !owned_item_set.is_empty()
                    && tag_type != CardTagType::Trap
                    && !is_quest_augment
                {
                    if let Some(group) = db
                        .hero_augment_items
                        .get(&state.hero_id)
                        .and_then(|m| m.get(aug_id))
                    {
                        let base_wr = group
                            .baseline
                            .as_ref()
                            .filter(|b| b.games > 0)
                            .map(|b| b.wins as f64 / b.games as f64)
                            .unwrap_or(hero_base_wr);
                        let mut total_weighted_lift = 0.0_f64;
                        let mut top_item_lift = 0.0_f64;
                        let mut top_item_name: Option<String> = None;

                        for entry in &group.items {
                            if entry.games < 30 || !owned_item_set.contains(entry.item.as_str()) {
                                continue;
                            }
                            let ctrl_wr = entry
                                .control
                                .as_ref()
                                .filter(|c| c.games > 0)
                                .map(|c| c.wins as f64 / c.games as f64)
                                .unwrap_or(base_wr);
                            let raw_lift = (entry.wins as f64 / entry.games as f64) - ctrl_wr;
                            let confidence = entry.games as f64 / (entry.games as f64 + 120.0);
                            let weighted = raw_lift * confidence;
                            if weighted > 0.0 {
                                total_weighted_lift += weighted;
                                if weighted > top_item_lift {
                                    top_item_lift = weighted;
                                    top_item_name = Some(entry.name.clone());
                                }
                            }
                        }

                        if total_weighted_lift >= 0.012 {
                            score += (total_weighted_lift * 65.0).min(3.2);
                            if tag_type == CardTagType::Neutral {
                                tag_type = CardTagType::Synergy;
                                badge = "⚔️ 已购装强联动".to_string();
                            }
                            if let Some(ref item_name) = top_item_name {
                                reason.push_str(&format!(" · 契合已出「{item_name}」"));
                            }
                        }
                    }
                }

                let opgg_mayhem_endorsed =
                    opgg_id_set.contains(aug_id) || opgg_name_set.contains(&aug_meta.name);
                if opgg_mayhem_endorsed && tag_type != CardTagType::Trap {
                    let opgg_boost = if shrunk_delta < 0.0 {
                        0.0
                    } else {
                        match opgg_tier {
                            1 => 0.55,
                            2 => 0.30,
                            _ => 0.15,
                        }
                    };
                    score += opgg_boost;
                }

                if is_quest_augment {
                    tag_type = CardTagType::Quest;
                    badge = "🎯 任务转化".to_string();
                    score = if score < -1.0 { 0.5 } else { score.min(2.0) };
                    let note = excluded_reason
                        .map(String::as_str)
                        .unwrap_or("任务完成后替换成其他强化，结算存在幸存者偏差");
                    reason = format!("任务转化强化（{note}），按当前局势选择");
                } else if excluded {
                    score -= 50.0;
                    tag_type = CardTagType::Trap;
                    badge = "⚠️ 内部标记/非可选".to_string();
                }

                EvaluatedCard {
                    augment_id: aug_id.clone(),
                    name: aug_meta.name.clone(),
                    rarity: aug_meta.rarity,
                    score: (score * 100.0).round() / 100.0,
                    win_rate,
                    delta_vs_hero_base: raw_delta,
                    games,
                    low_sample,
                    excluded,
                    tag_type,
                    badge,
                    reason,
                    matched_track_id,
                    matched_track_name,
                    opgg_mayhem_endorsed,
                }
            })
            .collect();

        let mut sorted_cards = evaluated_cards.clone();
        sorted_cards.sort_by(|a, b| {
            b.score
                .partial_cmp(&a.score)
                .unwrap_or(std::cmp::Ordering::Equal)
        });
        let best_card = sorted_cards.first();

        // 5. Rarity-Conditional Pool Expected Value (EV) Reroll Signal (with Reroll-Spent Guard)
        let has_good_track_piece = evaluated_cards.iter().any(|c| {
            matches!(c.tag_type, CardTagType::Pivot | CardTagType::Synergy)
                && c.delta_vs_hero_base >= -0.025
        });
        let all_traps =
            !evaluated_cards.is_empty() && evaluated_cards.iter().all(|c| c.tag_type == CardTagType::Trap);
        let reroll_used = state.reroll_count_in_stage > 0;

        let (should_reroll, reroll_advice) = if evaluated_cards.is_empty() {
            (false, "等待局内海克斯发牌...".to_string())
        } else if reroll_used {
            let advice = if let Some(bc) = best_card {
                format!("🎲 本轮骰子已用，建议选「{}」稳住战力", bc.name)
            } else {
                "🎲 本轮骰子已用，请直接锁定最优卡".to_string()
            };
            (false, advice)
        } else if all_traps {
            (true, "当前候选均为冲突/废卡，建议直接刷新".to_string())
        } else if has_good_track_piece {
            let advice = if let Some(bc) = best_card {
                format!("✅ 建议直接拿「{}」({})", bc.name, bc.badge)
            } else {
                "等待局内海克斯发牌...".to_string()
            };
            (false, advice)
        } else {
            let offer_rarity = evaluated_cards[0].rarity;
            let mut pool_excluded: HashSet<String> = state.owned_augments.iter().cloned().collect();
            for aid in &state.offered_augments {
                pool_excluded.insert(aid.clone());
            }
            let pool_ev = pool_expected_shrunk_delta(
                &state.hero_id,
                offer_rarity,
                &pool_excluded,
                state.band,
                db,
            );
            let best_shrunk_delta = evaluated_cards
                .iter()
                .filter(|c| c.tag_type != CardTagType::Trap)
                .map(|c| {
                    if c.games > 0 {
                        (c.games as f64 / (c.games as f64 + bayesian_prior)) * c.delta_vs_hero_base
                    } else {
                        0.0
                    }
                })
                .fold(f64::NEG_INFINITY, f64::max);
            let best_shrunk_delta = if best_shrunk_delta.is_finite() {
                best_shrunk_delta
            } else {
                0.0
            };
            let ev_gain = pool_ev - best_shrunk_delta;
            let do_reroll =
                ev_gain >= 0.012 || (best_shrunk_delta <= -0.008 && ev_gain > 0.0);
            let rarity_zh = match offer_rarity {
                AugmentRarity::Silver => "白银",
                AugmentRarity::Gold => "黄金",
                AugmentRarity::Prismatic => "棱彩",
            };
            let advice = if do_reroll {
                format!("低于{rarity_zh}池均值，刷新期望 +{:.1}% EV", ev_gain * 100.0)
            } else if let Some(bc) = best_card {
                format!("✅ 建议直接拿「{}」({})", bc.name, bc.badge)
            } else {
                "等待局内海克斯发牌...".to_string()
            };
            (do_reroll, advice)
        };

        // 6. Challenger-Grade Role-Aware Enemy CounterTrigger Engine (with Already-Owned Suppression)
        let mut counter_alerts = Vec::new();
        let mut urgent_counter_item_id: Option<String> = None;
        let rules = &db.comp_tracks.global_rules;
        let owned_item_set: HashSet<&str> = state
            .board
            .owned_item_ids
            .iter()
            .map(String::as_str)
            .collect();
        let player_owns_grievous = owned_item_set.iter().any(|id| is_grievous_item(id));

        // 6a. Anti-Heartsteel / HP Stack
        if let Some(hs_rule) = rules
            .counter_triggers
            .iter()
            .find(|r| r.id == "anti_heartsteel_stack")
        {
            let watch_set: HashSet<&str> = if hs_rule.watch_enemy_item_ids.is_empty() {
                ["3084", "3083"].into_iter().collect()
            } else {
                hs_rule
                    .watch_enemy_item_ids
                    .iter()
                    .map(String::as_str)
                    .collect()
            };
            let mut hp_stack_count = 0usize;
            for enemy in &state.board.enemies {
                for item_id in &enemy.items {
                    if watch_set.contains(item_id.as_str()) {
                        hp_stack_count += 1;
                    }
                }
            }
            if hp_stack_count >= 2 {
                let raw_injected: Vec<String> = match damage_profile {
                    DamageProfile::Ap => hs_rule.inject_ap_item_ids.clone(),
                    DamageProfile::Tank => {
                        if !hs_rule.inject_tank_item_ids.is_empty() {
                            hs_rule.inject_tank_item_ids.clone()
                        } else {
                            filter_existing_items(&["3075", "6653"], db)
                        }
                    }
                    DamageProfile::Ad => hs_rule.inject_ad_item_ids.clone(),
                };
                let injected: Vec<String> = raw_injected
                    .into_iter()
                    .filter(|id| db.item_metadata.contains_key(id))
                    .collect();
                let already_owned = injected.iter().any(|id| owned_item_set.contains(id.as_str()));
                if !injected.is_empty() && !already_owned {
                    if urgent_counter_item_id.is_none() {
                        urgent_counter_item_id = injected.first().cloned();
                    }
                    counter_alerts.push(CounterAlert {
                        id: hs_rule.id.clone(),
                        badge: "破钢打坦警报".to_string(),
                        reason: format!(
                            "敌方已成型 {hp_stack_count} 件心之钢/狂徒，百分比削血装优先级置顶"
                        ),
                        recommended_item_ids: injected,
                    });
                }
            }
        }

        // 6b. Role-Aware Anti-Heal
        if let Some(ah_rule) = rules
            .counter_triggers
            .iter()
            .find(|r| r.id == "anti_heal_urgent")
        {
            if !state.board.ally_has_anti_heal && !player_owns_grievous {
                let healer_count = state
                    .board
                    .enemies
                    .iter()
                    .filter(|e| is_healer_champion(&e.champion_name))
                    .count();
                let has_fed_healer = state
                    .board
                    .enemies
                    .iter()
                    .any(|e| is_healer_champion(&e.champion_name) && e.kills >= 4);
                let sustain_core_count: usize = state
                    .board
                    .enemies
                    .iter()
                    .flat_map(|e| e.items.iter())
                    .filter(|id| is_sustain_core_item(id))
                    .count();

                if has_fed_healer || healer_count >= 2 || sustain_core_count >= 2 {
                    let (injected, urgent_800g) = match damage_profile {
                        DamageProfile::Tank => (filter_existing_items(&["3075", "3076"], db), "3076"),
                        DamageProfile::Ap => (filter_existing_items(&["3165", "3916"], db), "3916"),
                        DamageProfile::Ad => (filter_existing_items(&["3033", "6609", "3123"], db), "3123"),
                    };
                    if !injected.is_empty() {
                        if db.item_metadata.contains_key(urgent_800g) {
                            urgent_counter_item_id = Some(urgent_800g.to_string());
                        } else if let Some(first_ah) = injected.first() {
                            urgent_counter_item_id = Some(first_ah.clone());
                        }
                        counter_alerts.push(CounterAlert {
                            id: ah_rule.id.clone(),
                            badge: "重伤反制刚需警报".to_string(),
                            reason: ah_rule.reason.clone(),
                            recommended_item_ids: injected,
                        });
                    }
                }
            }
        }

        // 6c. Shield-Breaker Alert (`anti_shield_breaker`)
        {
            let shield_champ_count = state
                .board
                .enemies
                .iter()
                .filter(|e| is_shield_champion(&e.champion_name))
                .count();
            let shield_item_count: usize = state
                .board
                .enemies
                .iter()
                .flat_map(|e| e.items.iter())
                .filter(|id| is_shield_core_item(id))
                .count();
            if shield_champ_count >= 2 || shield_item_count >= 2 {
                let injected = match damage_profile {
                    DamageProfile::Ap => filter_existing_items(&["4645"], db),
                    DamageProfile::Ad => filter_existing_items(&["6695"], db),
                    DamageProfile::Tank => Vec::new(),
                };
                let already_owned = injected.iter().any(|id| owned_item_set.contains(id.as_str()));
                if !injected.is_empty() && !already_owned {
                    counter_alerts.push(CounterAlert {
                        id: "anti_shield_breaker".to_string(),
                        badge: "破盾反制警报".to_string(),
                        reason: format!(
                            "敌方高护盾阵容（{}名护盾英雄/{}件护盾装），建议补破盾装克制",
                            shield_champ_count, shield_item_count
                        ),
                        recommended_item_ids: injected,
                    });
                }
            }
        }

        // 6d. Hard-CC Chain Alert (`anti_cc_chain`)
        {
            let cc_champ_count = state
                .board
                .enemies
                .iter()
                .filter(|e| is_hard_cc_champion(&e.champion_name))
                .count();
            if cc_champ_count >= 3 {
                let injected = match damage_profile {
                    DamageProfile::Ad => filter_existing_items(&["3111", "3139"], db),
                    DamageProfile::Ap => filter_existing_items(&["3111", "3157"], db),
                    DamageProfile::Tank => filter_existing_items(&["3111"], db),
                };
                let already_owned = injected.iter().any(|id| owned_item_set.contains(id.as_str()));
                if !injected.is_empty() && !already_owned {
                    counter_alerts.push(CounterAlert {
                        id: "anti_cc_chain".to_string(),
                        badge: "强控链水银警报".to_string(),
                        reason: format!(
                            "敌方存在 {cc_champ_count} 名强控英雄，建议补水银/金身防连控秒杀"
                        ),
                        recommended_item_ids: injected,
                    });
                }
            }
        }

        let late_game_decay_warning = if state.board.game_time_seconds
            > rules.scaling_decay_after_seconds
            && core_item_ids.iter().any(|id| {
                rules.late_game_decay_item_ids.contains(id)
                    && !state.board.owned_item_ids.contains(id)
            }) {
            Some(format!(
                "当前对局已超 {} 分钟，未买心之钢/女神泪建议跳过叠层装直接出即战力！",
                (rules.scaling_decay_after_seconds / 60.0).floor() as u32
            ))
        } else {
            None
        };

        // 7. GrayscreenBrief Shopping Plan (with urgent counter injection + recursive tree deduction)
        let shopping_plan = compute_shopping_plan_with_counter(
            &core_item_ids,
            &state.board.owned_item_ids,
            state.board.current_gold,
            urgent_counter_item_id.as_deref(),
            db,
        );

        let candidate_tracks = if let Some(ref lt) = locked_track {
            vec![lt.clone()]
        } else {
            tracks
                .iter()
                .filter(|t| {
                    evaluated_cards.iter().any(|c| {
                        c.matched_track_id.as_deref() == Some(t.id.as_str())
                            && c.tag_type == CardTagType::Pivot
                    })
                })
                .cloned()
                .collect()
        };

        TacticalPlan {
            hero_id: state.hero_id.clone(),
            hero_name: hero_stat
                .map(|h| h.name.clone())
                .unwrap_or_else(|| format!("英雄 #{}", state.hero_id)),
            hero_title: hero_stat.map(|h| h.title.clone()).unwrap_or_default(),
            hero_base_win_rate: hero_base_wr,
            band: state.band,
            stage: state.stage,
            damage_profile,
            locked_track,
            candidate_tracks,
            recommended_tracks,
            evaluated_cards,
            best_card_id: best_card.map(|c| c.augment_id.clone()),
            should_reroll,
            reroll_advice,
            core_item_ids,
            core_build_win_rate,
            core_build_pick_rate,
            core_build_source,
            flex_item_ids,
            blocked_item_ids,
            counter_alerts,
            shopping_plan,
            late_game_decay_warning,
            mayhem_profile,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::{BoardSnapshot, EnemyPlayerSnapshot};
    use crate::roi::resolve_project_root;

    fn load_db() -> StatsDb {
        let root = resolve_project_root();
        StatsDb::load_from_root(&root).expect("StatsDb must load all 173 heroes and 26 CompTracks")
    }

    #[test]
    fn t02_1_ordinary_hero_default_ordered_build_and_band_switch() {
        let db = load_db();
        assert_eq!(db.heroes_all.len(), 173);
        assert_eq!(db.mayhem_champions.champions.len(), 173);

        let mut st_all = MatchState {
            hero_id: "1".to_string(), // 安妮
            band: StatBand::All,
            ..MatchState::default()
        };
        let plan_all = TacticsEngine::evaluate(&st_all, &db);
        assert_eq!(plan_all.hero_name, "安妮");
        assert_eq!(plan_all.core_item_ids.len(), 3);
        assert_eq!(plan_all.core_build_source, "hero_core");
        assert!(!plan_all.flex_item_ids.is_empty());

        st_all.band = StatBand::Top;
        let plan_top = TacticsEngine::evaluate(&st_all, &db);
        assert!((plan_all.hero_base_win_rate - plan_top.hero_base_win_rate).abs() > 1e-6);
    }

    #[test]
    fn t02_2_pivot_1029_ethereal_weapon_locks_track_and_boosts_round2_synergy() {
        let db = load_db();
        let s0 = MatchState {
            hero_id: "96".to_string(),
            ..MatchState::default()
        };
        let mut s1 = lock_augment(&s0, "1029");
        s1.stage = 2;
        s1.offered_augments = vec!["1225".to_string(), "1037".to_string()];

        let plan = TacticsEngine::evaluate(&s1, &db);
        assert_eq!(
            plan.locked_track.as_ref().map(|t| t.id.as_str()),
            Some("ethereal_on_hit")
        );
        assert_eq!(plan.core_item_ids, vec!["3153", "3124", "3115"]);
        assert!(plan.core_build_win_rate.is_none());

        let syn_card = plan
            .evaluated_cards
            .iter()
            .find(|c| c.augment_id == "1225")
            .expect("1225 card");
        assert_eq!(syn_card.tag_type, CardTagType::Synergy);
    }

    #[test]
    fn t02_3_three_weak_candidates_trigger_reroll_ev_signal() {
        let db = load_db();
        let hero_base = db.heroes_all["1"].win_rate;
        let pivot_set: HashSet<String> = db
            .comp_tracks
            .tracks
            .iter()
            .flat_map(|t| t.pivot_augment_ids.clone())
            .collect();

        let weak_augs: Vec<String> = db.hero_augments_all["1"]
            .iter()
            .filter(|(id, s)| {
                !pivot_set.contains(*id) && s.games >= 3000 && (s.win_rate - hero_base) < -0.02
            })
            .take(3)
            .map(|(id, _)| id.clone())
            .collect();
        assert_eq!(weak_augs.len(), 3);

        let st = MatchState {
            hero_id: "1".to_string(),
            offered_augments: weak_augs,
            ..MatchState::default()
        };
        let plan = TacticsEngine::evaluate(&st, &db);
        assert!(plan.should_reroll);
        assert!(plan.reroll_advice.contains("刷新期望"));
    }

    #[test]
    fn t02_4_back_to_basics_1004_blocks_6696_3118_and_ult_augments() {
        let db = load_db();
        let st = MatchState {
            hero_id: "42".to_string(),
            owned_augments: vec!["1004".to_string()],
            offered_augments: vec!["1349".to_string(), "1088".to_string(), "1058".to_string()],
            ..MatchState::default()
        };
        let plan = TacticsEngine::evaluate(&st, &db);
        assert!(plan.blocked_item_ids.contains(&"6696".to_string()));
        assert!(plan.blocked_item_ids.contains(&"3118".to_string()));
        for ult_aug in ["1349", "1088"] {
            let card = plan
                .evaluated_cards
                .iter()
                .find(|c| c.augment_id == ult_aug)
                .unwrap();
            assert_eq!(card.tag_type, CardTagType::Trap);
        }
    }

    #[test]
    fn t02_5_reroll_40s_delay_stays_same_stage_and_supports_stage_4_to_6() {
        let s0 = MatchState::default();
        let s1 = process_card_offer(
            &s0,
            vec!["1029".to_string(), "1045".to_string(), "1058".to_string()],
            1_000,
        );
        assert_eq!(s1.stage, 1);

        // Player thinks 40s without picking, then rerolls -> MUST stay Stage 1!
        let s2 = process_card_offer(
            &s1,
            vec!["1004".to_string(), "1015".to_string(), "1134".to_string()],
            41_000,
        );
        assert_eq!(s2.stage, 1);
        assert_eq!(s2.reroll_count_in_stage, 1);

        // Player picks 1004, then next offer advances to Stage 2
        let s3 = lock_augment(&s2, "1004");
        let s4 = process_card_offer(
            &s3,
            vec!["1048".to_string(), "1156".to_string(), "3086".to_string()],
            100_000,
        );
        assert_eq!(s4.stage, 2);
        assert_eq!(s4.reroll_count_in_stage, 0);

        // Advance through Stage 3 to Stage 4
        let s5 = lock_augment(&s4, "1048");
        let s6 = process_card_offer(&s5, vec!["1129".to_string()], 200_000);
        assert_eq!(s6.stage, 3);
        let s7 = lock_augment(&s6, "1129");
        let s8 = process_card_offer(&s7, vec!["1068".to_string()], 300_000);
        assert_eq!(s8.stage, 4);
    }

    #[test]
    fn t02_6_grayscreen_1650g_greedy_components_and_enemy_counter_triggers() {
        let db = load_db();
        let st = MatchState {
            hero_id: "96".to_string(),
            owned_augments: vec!["1029".to_string()],
            board: BoardSnapshot {
                hero_id: "96".to_string(),
                is_dead: true,
                respawn_timer: 18.0,
                current_gold: 1650.0,
                game_time_seconds: 540.0,
                owned_item_ids: vec!["1043".to_string()], // already owns 反曲之弓 (700g)
                ally_has_anti_heal: false,
                enemies: vec![
                    EnemyPlayerSnapshot {
                        champion_name: "暗裔剑魔".to_string(),
                        kills: 8,
                        items: vec!["3084".to_string()],
                    },
                    EnemyPlayerSnapshot {
                        champion_name: "祖安狂人".to_string(),
                        kills: 5,
                        items: vec!["3084".to_string()],
                    },
                ],
            },
            ..MatchState::default()
        };
        let plan = TacticsEngine::evaluate(&st, &db);
        assert_eq!(plan.shopping_plan.target_item_id.as_deref(), Some("3153"));
        let buy_ids: Vec<&str> = plan
            .shopping_plan
            .recommended_buys
            .iter()
            .map(|c| c.id.as_str())
            .collect();
        // Urgent 800g anti-heal (3123) is injected into recommended_buys alongside core components!
        assert!(buy_ids.contains(&"3123"));
        assert!(!buy_ids.contains(&"1043"));
        assert!(plan.shopping_plan.urgent_counter_item.is_some());

        let alert_ids: Vec<&str> = plan.counter_alerts.iter().map(|a| a.id.as_str()).collect();
        assert!(alert_ids.contains(&"anti_heartsteel_stack"));
        assert!(alert_ids.contains(&"anti_heal_urgent"));
    }

    #[test]
    fn t02_7_auto_lock_augment_and_reroll_rollback() {
        let s0 = MatchState::default();
        let s1 = process_card_offer(
            &s0,
            vec!["1029".to_string(), "1134".to_string(), "1037".to_string()],
            1_000,
        );
        let s2 = auto_lock_augment(&s1, "1029");
        assert_eq!(s2.owned_augments, vec!["1029"]);

        // Reroll 1.5s later rolls back provisional 1029
        let s3 = process_card_offer(
            &s2,
            vec!["3086".to_string(), "1045".to_string(), "1058".to_string()],
            2_500,
        );
        assert!(s3.owned_augments.is_empty());
        assert_eq!(s3.stage, 1);

        // Real pick 3086 survives when Stage 2 arrives 40s later
        let s4 = auto_lock_augment(&s3, "3086");
        let s5 = process_card_offer(
            &s4,
            vec!["1129".to_string(), "1068".to_string(), "1388".to_string()],
            45_000,
        );
        assert_eq!(s5.owned_augments, vec!["3086"]);
        assert_eq!(s5.stage, 2);
    }

    #[test]
    fn t02_8_recursive_second_tier_long_sword_deduction_for_botrk() {
        let db = load_db();
        // 3153 BotRK (3200g) contains 1053 Vamp Scepter (900g), which contains 1036 Long Sword (350g).
        let base = compute_shopping_plan(&["3153".to_string()], &[], 1000.0, &db);
        let with_ls =
            compute_shopping_plan(&["3153".to_string()], &["1036".to_string()], 1000.0, &db);
        assert_eq!(
            base.remaining_gold_to_finish - with_ls.remaining_gold_to_finish,
            350
        );
        assert!(with_ls
            .deducted_owned_components
            .iter()
            .any(|c| c.id == "1036"));
    }

    #[test]
    fn t02_9_top_band_adaptive_prior_preserves_high_wr_signal() {
        let db = load_db();
        let hero_base_top = db.heroes_top["96"].win_rate;
        let top_good = db.hero_augments_top["96"]
            .iter()
            .find(|(_, s)| s.games >= 300 && s.games <= 1200 && (s.win_rate - hero_base_top) >= 0.03)
            .map(|(id, _)| id.clone())
            .expect("Kog'Maw Top 5% should have a mid-sample high-WR augment");

        let st = MatchState {
            hero_id: "96".to_string(),
            band: StatBand::Top,
            offered_augments: vec![top_good.clone()],
            ..MatchState::default()
        };
        let plan = TacticsEngine::evaluate(&st, &db);
        let card = &plan.evaluated_cards[0];
        assert!(!card.low_sample);
        assert!(card.score >= 1.5, "Top 5% prior=250 should preserve strong WR signal, got {}", card.score);
    }

    #[test]
    fn t02_10_quest_augment_1337_not_penalized_minus_50() {
        let db = load_db();
        let st = MatchState {
            hero_id: "96".to_string(),
            offered_augments: vec!["1337".to_string(), "3176".to_string()],
            ..MatchState::default()
        };
        let plan = TacticsEngine::evaluate(&st, &db);
        let c1337 = plan
            .evaluated_cards
            .iter()
            .find(|c| c.augment_id == "1337")
            .unwrap();
        assert_eq!(c1337.tag_type, CardTagType::Quest);
        assert!(c1337.score > -5.0, "1337 must NOT receive -50 penalty");

        let c3176 = plan
            .evaluated_cards
            .iter()
            .find(|c| c.augment_id == "3176")
            .unwrap();
        assert_eq!(c3176.tag_type, CardTagType::Trap);
        assert!(c3176.score <= -40.0);
    }

    #[test]
    fn t02_11_anti_heal_ignores_0_10_soraka_but_triggers_on_5_1_soraka() {
        let db = load_db();
        let st_cold = MatchState {
            hero_id: "96".to_string(),
            board: BoardSnapshot {
                hero_id: "96".to_string(),
                current_gold: 1000.0,
                ally_has_anti_heal: false,
                enemies: vec![EnemyPlayerSnapshot {
                    champion_name: "索拉卡".to_string(),
                    kills: 0,
                    items: vec![],
                }],
                ..BoardSnapshot::default()
            },
            ..MatchState::default()
        };
        let plan_cold = TacticsEngine::evaluate(&st_cold, &db);
        assert!(!plan_cold
            .counter_alerts
            .iter()
            .any(|a| a.id == "anti_heal_urgent"));

        let st_fed = MatchState {
            hero_id: "96".to_string(),
            board: BoardSnapshot {
                hero_id: "96".to_string(),
                current_gold: 1000.0,
                ally_has_anti_heal: false,
                enemies: vec![EnemyPlayerSnapshot {
                    champion_name: "索拉卡".to_string(),
                    kills: 5,
                    items: vec![],
                }],
                ..BoardSnapshot::default()
            },
            ..MatchState::default()
        };
        let plan_fed = TacticsEngine::evaluate(&st_fed, &db);
        assert!(plan_fed
            .counter_alerts
            .iter()
            .any(|a| a.id == "anti_heal_urgent"));
        assert!(plan_fed
            .shopping_plan
            .recommended_buys
            .iter()
            .any(|b| b.id == "3123" || b.id == "3916" || b.id == "3076"));
    }

    #[test]
    fn t02_11_reroll_spent_guard_suppresses_should_reroll() {
        let db = load_db();
        let hero_base = db.heroes_all["1"].win_rate;
        let pivot_set: HashSet<String> = db
            .comp_tracks
            .tracks
            .iter()
            .flat_map(|t| t.pivot_augment_ids.clone())
            .collect();
        let weak_cards: Vec<String> = db.hero_augments_all["1"]
            .iter()
            .filter(|(id, s)| {
                !pivot_set.contains(*id) && s.games >= 3000 && (s.win_rate - hero_base) < -0.02
            })
            .take(3)
            .map(|(id, _)| id.clone())
            .collect();
        assert_eq!(weak_cards.len(), 3);

        let fresh = process_card_offer_with_flag(
            &MatchState {
                hero_id: "1".to_string(),
                ..MatchState::default()
            },
            weak_cards.clone(),
            10_000,
            false,
        );
        assert_eq!(fresh.reroll_count_in_stage, 0);
        let plan_fresh = TacticsEngine::evaluate(&fresh, &db);
        assert!(plan_fresh.should_reroll, "fresh weak hand should suggest reroll");
        assert!(!plan_fresh.reroll_advice.contains("建议摇骰子"));

        // After player spends their reroll in this stage (`explicit_reroll: true`)
        let rerolled = process_card_offer_with_flag(&fresh, weak_cards, 12_000, true);
        assert_eq!(rerolled.reroll_count_in_stage, 1);
        let plan_rerolled = TacticsEngine::evaluate(&rerolled, &db);
        assert!(
            !plan_rerolled.should_reroll,
            "spent reroll must suppress should_reroll"
        );
        assert!(plan_rerolled.reroll_advice.contains("本轮骰子已用"));
    }

    #[test]
    fn t02_12_challenger_counter_engine_tank_anti_heal_shield_cc_and_owned_suppression() {
        let db = load_db();

        // 1. Tank (Dr. Mundo = 36) vs fed healer -> recommends 3075 (Thornmail)
        let st_tank = MatchState {
            hero_id: "36".to_string(),
            board: BoardSnapshot {
                hero_id: "36".to_string(),
                current_gold: 1200.0,
                ally_has_anti_heal: false,
                enemies: vec![EnemyPlayerSnapshot {
                    champion_name: "索拉卡".to_string(),
                    kills: 6,
                    items: vec![],
                }],
                ..BoardSnapshot::default()
            },
            ..MatchState::default()
        };
        let plan_tank = TacticsEngine::evaluate(&st_tank, &db);
        let ah_alert = plan_tank
            .counter_alerts
            .iter()
            .find(|a| a.id == "anti_heal_urgent")
            .expect("tank should get anti_heal_urgent");
        assert_eq!(ah_alert.recommended_item_ids.first().map(String::as_str), Some("3075"));

        // 2. Already-Owned Suppression: owning 3076 (Bramble Vest) suppresses anti_heal_urgent
        let mut st_tank_owned = st_tank.clone();
        st_tank_owned.board.owned_item_ids = vec!["3076".to_string()];
        let plan_tank_owned = TacticsEngine::evaluate(&st_tank_owned, &db);
        assert!(
            !plan_tank_owned
                .counter_alerts
                .iter()
                .any(|a| a.id == "anti_heal_urgent"),
            "owning 3076 should suppress anti_heal_urgent"
        );

        // 3. Shield-Breaker (AD Caitlyn = 51 -> 6695 Serpent's Fang; AP Lux = 99 -> 4645 Shadowflame)
        let shield_enemies = vec![
            EnemyPlayerSnapshot {
                champion_name: "璐璐".to_string(),
                kills: 1,
                items: vec!["3190".to_string()],
            },
            EnemyPlayerSnapshot {
                champion_name: "卡尔玛".to_string(),
                kills: 1,
                items: vec!["3107".to_string()],
            },
        ];
        let st_ad_shield = MatchState {
            hero_id: "51".to_string(),
            board: BoardSnapshot {
                hero_id: "51".to_string(),
                enemies: shield_enemies.clone(),
                ..BoardSnapshot::default()
            },
            ..MatchState::default()
        };
        let plan_ad_shield = TacticsEngine::evaluate(&st_ad_shield, &db);
        let sb_ad = plan_ad_shield
            .counter_alerts
            .iter()
            .find(|a| a.id == "anti_shield_breaker")
            .expect("AD should get anti_shield_breaker");
        assert_eq!(sb_ad.recommended_item_ids, vec!["6695"]);

        // Already owning 6695 suppresses anti_shield_breaker
        let mut st_ad_shield_owned = st_ad_shield.clone();
        st_ad_shield_owned.board.owned_item_ids = vec!["6695".to_string()];
        assert!(!TacticsEngine::evaluate(&st_ad_shield_owned, &db)
            .counter_alerts
            .iter()
            .any(|a| a.id == "anti_shield_breaker"));

        let st_ap_shield = MatchState {
            hero_id: "99".to_string(),
            board: BoardSnapshot {
                hero_id: "99".to_string(),
                enemies: shield_enemies,
                ..BoardSnapshot::default()
            },
            ..MatchState::default()
        };
        let plan_ap_shield = TacticsEngine::evaluate(&st_ap_shield, &db);
        let sb_ap = plan_ap_shield
            .counter_alerts
            .iter()
            .find(|a| a.id == "anti_shield_breaker")
            .expect("AP should get anti_shield_breaker");
        assert_eq!(sb_ap.recommended_item_ids, vec!["4645"]);

        // 4. Hard-CC Chain (>= 3 hard-CC enemies) -> 3111 / 3139 for AD
        let st_cc = MatchState {
            hero_id: "96".to_string(),
            board: BoardSnapshot {
                hero_id: "96".to_string(),
                enemies: vec![
                    EnemyPlayerSnapshot {
                        champion_name: "蕾欧娜".to_string(),
                        kills: 0,
                        items: vec![],
                    },
                    EnemyPlayerSnapshot {
                        champion_name: "诺提勒斯".to_string(),
                        kills: 0,
                        items: vec![],
                    },
                    EnemyPlayerSnapshot {
                        champion_name: "阿木木".to_string(),
                        kills: 0,
                        items: vec![],
                    },
                ],
                ..BoardSnapshot::default()
            },
            ..MatchState::default()
        };
        let plan_cc = TacticsEngine::evaluate(&st_cc, &db);
        let cc_alert = plan_cc
            .counter_alerts
            .iter()
            .find(|a| a.id == "anti_cc_chain")
            .expect("3 hard-CC enemies should trigger anti_cc_chain");
        assert!(cc_alert.recommended_item_ids.contains(&"3111".to_string()));
    }

    #[test]
    fn t02_13_reverse_owned_items_boost_synergistic_candidate_augment() {
        let db = load_db();
        // Find a real (hero_id, aug_id, item_id) triple in hero_augment_items with strong positive lift (>= 0.012)
        let mut found: Option<(String, String, String, String)> = None;
        for (hero_id, aug_map) in &db.hero_augment_items {
            for (aug_id, group) in aug_map {
                if db.meta.excluded_augments.contains_key(aug_id) {
                    continue;
                }
                let base_wr = group
                    .baseline
                    .as_ref()
                    .filter(|b| b.games > 0)
                    .map(|b| b.wins as f64 / b.games as f64)
                    .unwrap_or(0.5);
                for entry in &group.items {
                    if entry.games < 30 {
                        continue;
                    }
                    let ctrl_wr = entry
                        .control
                        .as_ref()
                        .filter(|c| c.games > 0)
                        .map(|c| c.wins as f64 / c.games as f64)
                        .unwrap_or(base_wr);
                    let raw_lift = (entry.wins as f64 / entry.games as f64) - ctrl_wr;
                    let conf = entry.games as f64 / (entry.games as f64 + 120.0);
                    if raw_lift * conf >= 0.015 {
                        found = Some((
                            hero_id.clone(),
                            aug_id.clone(),
                            entry.item.clone(),
                            entry.name.clone(),
                        ));
                        break;
                    }
                }
                if found.is_some() {
                    break;
                }
            }
            if found.is_some() {
                break;
            }
        }
        let (hero_id, aug_id, item_id, item_name) =
            found.expect("hero_augment_items should contain at least one positive-lift pair");

        let st_bare = MatchState {
            hero_id: hero_id.clone(),
            offered_augments: vec![aug_id.clone()],
            board: BoardSnapshot {
                hero_id: hero_id.clone(),
                owned_item_ids: vec![],
                ..BoardSnapshot::default()
            },
            ..MatchState::default()
        };
        let st_with_item = MatchState {
            hero_id: hero_id.clone(),
            offered_augments: vec![aug_id.clone()],
            board: BoardSnapshot {
                hero_id,
                owned_item_ids: vec![item_id],
                ..BoardSnapshot::default()
            },
            ..MatchState::default()
        };

        let bare_card = &TacticsEngine::evaluate(&st_bare, &db).evaluated_cards[0];
        let boosted_card = &TacticsEngine::evaluate(&st_with_item, &db).evaluated_cards[0];
        assert!(
            boosted_card.score > bare_card.score + 0.5,
            "Owning synergistic item `{item_name}` should boost candidate augment score (bare={}, boosted={})",
            bare_card.score,
            boosted_card.score
        );
        assert!(
            boosted_card.reason.contains(&format!("契合已出「{item_name}」")),
            "Reason should cite owned item synergy: {}",
            boosted_card.reason
        );
    }
}
