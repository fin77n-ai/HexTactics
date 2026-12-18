use crate::domain::{
    AugmentMeta, AugmentRarity, CardTagType, CompTrack, CounterAlert, DamageProfile, EvaluatedCard,
    GrayscreenBrief, MatchState, MayhemHeroProfile, RecipeComponent, StatBand, TacticalPlan,
};
use crate::stats_db::StatsDb;
use std::collections::HashSet;

pub const REROLL_GUARD_WINDOW_MS: u64 = 25_000;
const BAYESIAN_PRIOR_GAMES: f64 = 1500.0;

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

pub fn process_card_offer(
    prev: &MatchState,
    offered_ids: Vec<String>,
    now_ms: u64,
) -> MatchState {
    let is_reroll = prev
        .last_offer_ms
        .map(|last| now_ms.saturating_sub(last) <= REROLL_GUARD_WINDOW_MS)
        .unwrap_or(false);

    let next_stage = if is_reroll || prev.last_offer_ms.is_none() {
        prev.stage
    } else {
        (prev.stage + 1).min(3)
    };

    let mut next = prev.clone();
    if is_reroll {
        if let Some(ref prov_id) = prev.provisional_auto_lock_id {
            next.owned_augments.retain(|x| x != prov_id);
        }
    }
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
    if !next.owned_augments.iter().any(|x| x == augment_id) {
        next.owned_augments.push(augment_id.to_string());
    }
    next.offered_augments.clear();
    next.provisional_auto_lock_id = None;
    next
}

pub fn auto_lock_augment(prev: &MatchState, augment_id: &str) -> MatchState {
    let mut next = prev.clone();
    let already_owned = next.owned_augments.iter().any(|x| x == augment_id);
    if !already_owned {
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

fn find_conflict_track<'a>(
    candidate_id: &str,
    owned_augments: &[String],
    tracks: &'a [CompTrack],
) -> Option<&'a CompTrack> {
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

pub fn compute_shopping_plan(
    target_core_item_ids: &[String],
    owned_item_ids: &[String],
    current_gold_f: f64,
    db: &StatsDb,
) -> GrayscreenBrief {
    let current_gold = current_gold_f.max(0.0).floor() as u32;
    let mut owned_bag: Vec<String> = owned_item_ids.to_vec();
    let mut take_from_bag = |id: &str| -> bool {
        if let Some(pos) = owned_bag.iter().position(|x| x == id) {
            owned_bag.remove(pos);
            true
        } else {
            false
        }
    };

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
        return GrayscreenBrief {
            target_item_id: None,
            target_item_name: "核心三件套已成型".to_string(),
            target_item_total: 0,
            remaining_gold_to_finish: 0,
            can_complete_now: false,
            deducted_owned_components: Vec::new(),
            recommended_buys: Vec::new(),
            tear_early_buy_recommended,
            gold_left_after_buys: current_gold,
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
    let mut missing_components = Vec::new();

    if let Some(recipe) = target_recipe {
        for comp in &recipe.components {
            if take_from_bag(&comp.id) {
                deducted_owned.push(comp.clone());
            } else {
                missing_components.push(comp.clone());
            }
        }
    }

    let deducted_gold: u32 = deducted_owned.iter().map(|c| c.total).sum();
    let remaining_gold_to_finish = target_item_total.saturating_sub(deducted_gold);
    let can_complete_now = current_gold >= remaining_gold_to_finish;

    if can_complete_now {
        return GrayscreenBrief {
            target_item_id: Some(target_id.clone()),
            target_item_name: target_item_name.clone(),
            target_item_total,
            remaining_gold_to_finish,
            can_complete_now: true,
            deducted_owned_components: deducted_owned,
            recommended_buys: vec![RecipeComponent {
                id: target_id,
                name: format!("{target_item_name} (直接合成)"),
                total: remaining_gold_to_finish,
            }],
            tear_early_buy_recommended: false,
            gold_left_after_buys: current_gold - remaining_gold_to_finish,
        };
    }

    let mut gold_left = current_gold;
    let mut recommended_buys = Vec::new();

    if tear_early_buy_recommended && !missing_components.iter().any(|c| c.id == "3070") {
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

    missing_components.sort_by_key(|a| std::cmp::Reverse(a.total));
    for comp in &missing_components {
        if comp.total <= gold_left {
            recommended_buys.push(comp.clone());
            gold_left -= comp.total;
        } else if let Some(sub_recipe) = db.item_recipes.get(&comp.id) {
            let mut subs = sub_recipe.components.clone();
            subs.sort_by_key(|a| std::cmp::Reverse(a.total));
            for sub in subs {
                if take_from_bag(&sub.id) {
                    deducted_owned.push(sub);
                    continue;
                }
                if sub.total <= gold_left {
                    recommended_buys.push(sub.clone());
                    gold_left -= sub.total;
                }
            }
        }
    }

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
    }
}

pub struct TacticsEngine;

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
        let low_sample_threshold = db.meta.low_sample_threshold.max(1);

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
        let mut scored_tracks: Vec<(&CompTrack, f64)> = tracks
            .iter()
            .map(|t| {
                let mut affinity = 0.0f64;
                if let Some(amap) = hero_aug_map {
                    for pid in &t.pivot_augment_ids {
                        if let Some(s) = amap.get(pid) {
                            if s.games >= 300 {
                                affinity += 2.0 + (s.win_rate - hero_base_wr) * 80.0;
                            }
                        }
                    }
                    for sid in &t.synergy_augment_ids {
                        if let Some(s) = amap.get(sid) {
                            if s.games >= 300 {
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
            .into_iter()
            .take(3)
            .map(|(t, _)| t.clone())
            .collect();

        let selected_track = state
            .selected_track_id
            .as_deref()
            .and_then(|sid| tracks.iter().find(|t| t.id == sid).cloned());
        let auto_locked = tracks
            .iter()
            .find(|t| {
                t.pivot_augment_ids
                    .iter()
                    .any(|pid| state.owned_augments.contains(pid))
            })
            .cloned();
        let locked_track = selected_track.or(auto_locked);

        // 2. Collect blocked items from locked track
        let blocked_item_ids: Vec<String> = locked_track
            .as_ref()
            .map(|t| t.anti_trap_item_ids.clone())
            .unwrap_or_default();
        let blocked_item_set: HashSet<String> = blocked_item_ids.iter().cloned().collect();

        // 3. Layer 1 Core Build (ordered 1->2->3) + Layer 2 CompTrack override
        let hero_core_builds = db.core_builds.get(&state.hero_id);
        let top_ordered_build = hero_core_builds.and_then(|list| {
            list.iter()
                .find(|b| b.ordered && b.items.iter().all(|id| !blocked_item_set.contains(id)))
                .or_else(|| list.first())
        });

        let core_item_ids: Vec<String> = if let Some(ref track) = locked_track {
            track.core_item_ids.iter().take(3).cloned().collect()
        } else if let Some(b) = top_ordered_build {
            b.items.iter().take(3).cloned().collect()
        } else {
            Vec::new()
        };

        // Synergy item boosts from hero_augment_items.json (control vs baseline delta >= 1.5%)
        let mut synergy_item_boosts = Vec::new();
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
                        if blocked_item_set.contains(&entry.item) {
                            continue;
                        }
                        let entry_wr = if entry.games > 0 {
                            entry.wins as f64 / entry.games as f64
                        } else {
                            0.0
                        };
                        let ctrl_wr = entry
                            .control
                            .as_ref()
                            .filter(|c| c.games > 0)
                            .map(|c| c.wins as f64 / c.games as f64)
                            .unwrap_or(baseline_wr);
                        if entry_wr - ctrl_wr >= 0.015 && !core_item_ids.contains(&entry.item) {
                            synergy_item_boosts.push(entry.item.clone());
                        }
                    }
                }
            }
        }

        // Flex items from hero_item_recommendations.json
        let mut flex_item_ids = synergy_item_boosts;
        if let Some(rec_map) = db.hero_items.get(&state.hero_id) {
            let mut rec_entries: Vec<(&String, f64)> = rec_map
                .iter()
                .filter_map(|(id, stat)| {
                    if core_item_ids.contains(id)
                        || blocked_item_set.contains(id)
                        || flex_item_ids.contains(id)
                    {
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
                flex_item_ids.push(id.clone());
            }
        }
        flex_item_ids.truncate(4);

        let damage_profile = infer_damage_profile(&core_item_ids, db);

        // Pure OP.GG aram-mayhem profile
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
            MayhemHeroProfile {
                mayhem_tier: raw.tier,
                mayhem_rank: raw.rank,
                skill_order,
                summoner_spells: raw.summoner_spells.iter().map(|s| s.name.clone()).collect(),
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

        let opgg_id_set: HashSet<String> = mayhem_profile
            .as_ref()
            .map(|p| p.opgg_top_augment_ids.iter().cloned().collect())
            .unwrap_or_default();
        let opgg_name_set: HashSet<String> = mayhem_profile
            .as_ref()
            .map(|p| p.opgg_top_augment_names.iter().cloned().collect())
            .unwrap_or_default();

        // 4. Evaluate offered cards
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
                let excluded = excluded_aug_ids.contains(aug_id);

                let raw_delta = win_rate.map(|wr| wr - hero_base_wr).unwrap_or(0.0);
                let shrunk_delta = if games > 0 {
                    (games as f64 / (games as f64 + BAYESIAN_PRIOR_GAMES)) * raw_delta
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

                let conflict_track = find_conflict_track(aug_id, &state.owned_augments, tracks);
                let pivot_track = tracks
                    .iter()
                    .find(|t| t.pivot_augment_ids.contains(aug_id));
                let is_synergy_for_locked = locked_track
                    .as_ref()
                    .map(|t| t.synergy_augment_ids.contains(aug_id))
                    .unwrap_or(false);

                if let Some(ct) = conflict_track {
                    score -= 120.0;
                    tag_type = CardTagType::Trap;
                    badge = "⛔ 废卡冲突警告".to_string();
                    reason = format!("与「{}」硬性冲突，严禁拿取！", ct.name);
                    matched_track_id = Some(ct.id.clone());
                    matched_track_name = Some(ct.name.clone());
                } else if is_synergy_for_locked {
                    if let Some(ref lt) = locked_track {
                        score += 4.5;
                        tag_type = CardTagType::Synergy;
                        badge = "✨ 体系强联动".to_string();
                        reason = format!("「{}」核心联动拼图，产生乘算质变", lt.name);
                        matched_track_id = Some(lt.id.clone());
                        matched_track_name = Some(lt.name.clone());
                    }
                } else if let Some(pt) = pivot_track {
                    if locked_track.as_ref().map(|lt| lt.id == pt.id).unwrap_or(true) {
                        score += if state.stage <= 2 { 5.0 } else { 2.5 };
                        // Equipment de-bias bonus recognition when card alters equipment track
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

                if excluded {
                    score -= 50.0;
                    badge = "⚠️ 去偏排除卡".to_string();
                }

                let opgg_mayhem_endorsed =
                    opgg_id_set.contains(aug_id) || opgg_name_set.contains(&aug_meta.name);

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

        // 5. Reroll EV Signal
        let has_good_track_piece = evaluated_cards
            .iter()
            .any(|c| matches!(c.tag_type, CardTagType::Pivot | CardTagType::Synergy));
        let should_reroll = !evaluated_cards.is_empty()
            && !has_good_track_piece
            && evaluated_cards
                .iter()
                .all(|c| c.delta_vs_hero_base <= -0.005 || c.tag_type == CardTagType::Trap);

        let reroll_advice = if should_reroll {
            "🎲 当前候选均劣于英雄基准，建议摇骰子找高胜率卡！".to_string()
        } else if let Some(bc) = best_card {
            format!("✅ 建议直接拿「{}」({})", bc.name, bc.badge)
        } else {
            "等待局内海克斯发牌...".to_string()
        };

        // 6. Enemy CounterTrigger Engine
        let mut counter_alerts = Vec::new();
        let rules = &db.comp_tracks.global_rules;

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
                let injected = if damage_profile == DamageProfile::Ap {
                    hs_rule.inject_ap_item_ids.clone()
                } else {
                    hs_rule.inject_ad_item_ids.clone()
                };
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

        if let Some(ah_rule) = rules
            .counter_triggers
            .iter()
            .find(|r| r.id == "anti_heal_urgent")
        {
            if !state.board.ally_has_anti_heal {
                let has_fed_healer = state
                    .board
                    .enemies
                    .iter()
                    .any(|e| is_healer_champion(&e.champion_name));
                if has_fed_healer {
                    let injected = match damage_profile {
                        DamageProfile::Ap => ah_rule.inject_ap_item_ids.clone(),
                        DamageProfile::Tank => ah_rule.inject_tank_item_ids.clone(),
                        DamageProfile::Ad => ah_rule.inject_ad_item_ids.clone(),
                    };
                    counter_alerts.push(CounterAlert {
                        id: ah_rule.id.clone(),
                        badge: "800g 小重伤刚需警报".to_string(),
                        reason: ah_rule.reason.clone(),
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

        // 7. GrayscreenBrief Shopping Plan
        let shopping_plan = compute_shopping_plan(
            &core_item_ids,
            &state.board.owned_item_ids,
            state.board.current_gold,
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
            core_build_win_rate: top_ordered_build.map(|b| b.win),
            core_build_pick_rate: top_ordered_build.map(|b| b.pick),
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
        assert!(plan.reroll_advice.contains("摇骰子"));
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
    fn t02_5_reroll_guard_25s_window_prevents_stage_skip() {
        let s0 = MatchState::default();
        let s1 = process_card_offer(
            &s0,
            vec!["1029".to_string(), "1045".to_string(), "1058".to_string()],
            1_000,
        );
        assert_eq!(s1.stage, 1);
        assert_eq!(s1.reroll_count_in_stage, 0);

        let s2 = process_card_offer(
            &s1,
            vec!["1004".to_string(), "1015".to_string(), "1134".to_string()],
            15_000,
        );
        assert_eq!(s2.stage, 1);
        assert_eq!(s2.reroll_count_in_stage, 1);

        let s3 = process_card_offer(
            &s2,
            vec!["1048".to_string(), "1156".to_string(), "3086".to_string()],
            45_000,
        );
        assert_eq!(s3.stage, 2);
        assert_eq!(s3.reroll_count_in_stage, 0);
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
        // With 1650g and 1043 owned, missing components of 3153 (破败) are 1053 (900g) and 1037 (875g):
        // greedy picks 1053 (900g), leaving 750g -> picks subcomponent of 1053/1037 or leaves remainder, never 1043!
        assert!(buy_ids.contains(&"1053"));
        assert!(!buy_ids.contains(&"1043"));
        assert!(plan.shopping_plan.gold_left_after_buys <= 750);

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
}
