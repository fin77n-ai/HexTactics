use hextactics_lib::domain::{
    AugmentRarity, BoardSnapshot, CardTagType, DamageProfile, EnemyPlayerSnapshot, MatchState,
    StatBand,
};
use hextactics_lib::engine::{infer_damage_profile, TacticsEngine};
use hextactics_lib::roi::resolve_project_root;
use hextactics_lib::stats_db::StatsDb;
use std::collections::{HashMap, HashSet};
use std::time::Instant;

struct XorShift64(u64);

impl XorShift64 {
    fn next_u64(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.0 = x;
        x
    }

    fn next_usize(&mut self, bound: usize) -> usize {
        if bound == 0 {
            0
        } else {
            (self.next_u64() as usize) % bound
        }
    }
}

fn shrunk_delta(games: u64, win_rate: f64, hero_base_wr: f64, band: StatBand) -> f64 {
    if games == 0 {
        return 0.0;
    }
    let prior = match band {
        StatBand::Top => 250.0,
        StatBand::All => 1500.0,
    };
    (games as f64 / (games as f64 + prior)) * (win_rate - hero_base_wr)
}

fn reference_pool_ev(
    hero_id: &str,
    rarity: AugmentRarity,
    excluded_ids: &HashSet<String>,
    band: StatBand,
    db: &StatsDb,
) -> f64 {
    let hero_base_wr = match band {
        StatBand::Top => db.heroes_top.get(hero_id).or_else(|| db.heroes_all.get(hero_id)),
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
        sum += shrunk_delta(stat.games, stat.win_rate, hero_base_wr, band);
        count += 1;
    }
    if count == 0 {
        0.0
    } else {
        sum / count as f64
    }
}

fn eval_oracle_band(db: &StatsDb, band: StatBand, seed: u64) -> (f64, f64, usize) {
    let mut rng = XorShift64(seed);
    let mut hero_ids: Vec<String> = db.heroes_all.keys().cloned().collect();
    hero_ids.sort();

    let rarities = [
        AugmentRarity::Silver,
        AugmentRarity::Gold,
        AugmentRarity::Prismatic,
    ];

    let mut total_oracle_delta = 0.0;
    let mut total_engine_delta = 0.0;
    let mut bad_track_override_regressions = 0usize;
    let mut evaluated_offers = 0usize;

    let mut attempts = 0usize;
    while evaluated_offers < 500 && attempts < 5000 {
        attempts += 1;
        let hero_id = &hero_ids[rng.next_usize(hero_ids.len())];
        let rarity = rarities[rng.next_usize(rarities.len())];
        let card_count = if rng.next_usize(4) == 0 { 4 } else { 3 };

        let hero_base_wr = match band {
            StatBand::Top => db.heroes_top.get(hero_id).or_else(|| db.heroes_all.get(hero_id)),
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
            continue;
        };

        let mut pool: Vec<String> = amap
            .iter()
            .filter(|(aid, s)| {
                !db.meta.excluded_augments.contains_key(*aid)
                    && s.games >= 50
                    && db.augments.get(*aid).map(|m| m.rarity == rarity).unwrap_or(false)
            })
            .map(|(aid, _)| aid.clone())
            .collect();
        pool.sort();
        if pool.len() < card_count {
            continue;
        }

        let mut offer = Vec::with_capacity(card_count);
        for _ in 0..card_count {
            let idx = rng.next_usize(pool.len());
            offer.push(pool.swap_remove(idx));
        }

        let state = MatchState {
            hero_id: hero_id.clone(),
            band,
            stage: (rng.next_usize(4) as u8) + 1,
            offered_augments: offer.clone(),
            ..MatchState::default()
        };
        let plan = TacticsEngine::evaluate(&state, db);
        let Some(best_id) = plan.best_card_id.as_ref() else {
            continue;
        };

        let card_deltas: HashMap<&str, f64> = offer
            .iter()
            .map(|aid| {
                let s = &amap[aid];
                (
                    aid.as_str(),
                    shrunk_delta(s.games, s.win_rate, hero_base_wr, band),
                )
            })
            .collect();

        let oracle_best = card_deltas
            .values()
            .copied()
            .fold(f64::NEG_INFINITY, f64::max);
        let engine_pick = card_deltas.get(best_id.as_str()).copied().unwrap_or(0.0);

        total_oracle_delta += oracle_best;
        total_engine_delta += engine_pick;
        evaluated_offers += 1;

        let picked_card = plan
            .evaluated_cards
            .iter()
            .find(|c| c.augment_id == *best_id);
        let is_track_pick = picked_card
            .map(|c| matches!(c.tag_type, CardTagType::Pivot | CardTagType::Synergy))
            .unwrap_or(false);
        if is_track_pick && engine_pick < -0.025 && oracle_best > 0.025 {
            bad_track_override_regressions += 1;
        }
    }

    (
        total_engine_delta / evaluated_offers.max(1) as f64,
        total_oracle_delta / evaluated_offers.max(1) as f64,
        bad_track_override_regressions,
    )
}

#[test]
fn rsi_fitness_scorecard_173_heroes() {
    let root = resolve_project_root();
    let db = StatsDb::load_from_root(&root).expect("load StatsDb");
    assert_eq!(db.heroes_all.len(), 173);

    // Metric 1: Oracle Winrate Retention (all & top)
    let (all_eng, all_ora, all_reg) = eval_oracle_band(&db, StatBand::All, 0x5EED_CAFE_1234_5678);
    let (top_eng, top_ora, top_reg) = eval_oracle_band(&db, StatBand::Top, 0x9E37_79B9_7F4A_7C15);

    // Metric 2: Damage-Profile Build Purity (173 heroes x all tracks)
    let pure_ap_items: HashSet<&str> = ["3089", "4645", "3135", "3157"].into_iter().collect();
    let pure_ad_crit_items: HashSet<&str> = ["3031", "3036", "6676"].into_iter().collect();

    let mut hero_ids: Vec<String> = db.heroes_all.keys().cloned().collect();
    hero_ids.sort();

    let mut total_pairs = 0usize;
    let mut purity_mismatches = 0usize;
    let mut sample_mismatches: Vec<String> = Vec::new();

    for hero_id in &hero_ids {
        let default_items: Vec<String> = db
            .core_builds
            .get(hero_id)
            .and_then(|list| list.iter().find(|b| b.ordered).or_else(|| list.first()))
            .map(|b| b.items.iter().take(3).cloned().collect())
            .unwrap_or_default();
        if default_items.is_empty() {
            continue;
        }
        let hero_profile = infer_damage_profile(&default_items, &db);
        let hero_name = db
            .heroes_all
            .get(hero_id)
            .map(|h| h.name.as_str())
            .unwrap_or(hero_id.as_str());

        // Check if hero is strictly physical AD (none of its default core items have AP) or strictly AP
        let default_has_ap = default_items.iter().any(|id| {
            db.item_metadata
                .get(id)
                .map(|m| m.types.iter().any(|t| t == "SpellDamage" || t == "MagicPenetration"))
                .unwrap_or(false)
        });
        let default_has_ad = default_items.iter().any(|id| {
            db.item_metadata
                .get(id)
                .map(|m| {
                    m.types
                        .iter()
                        .any(|t| t == "Damage" || t == "AttackSpeed" || t == "CriticalStrike")
                })
                .unwrap_or(false)
        });
        let strictly_ad = hero_profile == DamageProfile::Ad && !default_has_ap;
        let strictly_ap = hero_profile == DamageProfile::Ap && !default_has_ad;

        for track in &db.comp_tracks.tracks {
            total_pairs += 1;
            let state = MatchState {
                hero_id: hero_id.clone(),
                selected_track_id: Some(track.id.clone()),
                ..MatchState::default()
            };
            let plan = TacticsEngine::evaluate(&state, &db);

            if strictly_ad {
                if let Some(bad) = plan
                    .core_item_ids
                    .iter()
                    .find(|id| pure_ap_items.contains(id.as_str()))
                {
                    purity_mismatches += 1;
                    if sample_mismatches.len() < 8 {
                        sample_mismatches.push(format!(
                            "AD hero {hero_name}({hero_id}) + track {} -> AP item {bad}",
                            track.id
                        ));
                    }
                }
            } else if strictly_ap {
                if let Some(bad) = plan
                    .core_item_ids
                    .iter()
                    .find(|id| pure_ad_crit_items.contains(id.as_str()))
                {
                    purity_mismatches += 1;
                    if sample_mismatches.len() < 8 {
                        sample_mismatches.push(format!(
                            "AP hero {hero_name}({hero_id}) + track {} -> AD crit item {bad}",
                            track.id
                        ));
                    }
                }
            }
        }
    }
    let purity_pct = 100.0 * (total_pairs.saturating_sub(purity_mismatches) as f64)
        / (total_pairs.max(1) as f64);

    // Metric 3: High-Playrate Augment Synergy Coverage (Top-80 by match volume)
    let mut aug_volumes: HashMap<String, u64> = HashMap::new();
    for amap in db.hero_augments_all.values() {
        for (aid, stat) in amap {
            if !db.meta.excluded_augments.contains_key(aid) {
                *aug_volumes.entry(aid.clone()).or_insert(0) += stat.games;
            }
        }
    }
    let mut vol_vec: Vec<(String, u64)> = aug_volumes.into_iter().collect();
    vol_vec.sort_by_key(|a| std::cmp::Reverse(a.1));
    let top80 = &vol_vec[..vol_vec.len().min(80)];

    let mut covered_set: HashSet<String> = HashSet::new();
    for t in &db.comp_tracks.tracks {
        for id in &t.pivot_augment_ids {
            covered_set.insert(id.clone());
        }
        for id in &t.synergy_augment_ids {
            covered_set.insert(id.clone());
        }
        for id in &t.anti_trap_augment_ids {
            covered_set.insert(id.clone());
        }
    }
    let top80_total_vol: u64 = top80.iter().map(|(_, v)| *v).sum();
    let top80_covered_count = top80.iter().filter(|(id, _)| covered_set.contains(id)).count();
    let top80_covered_vol: u64 = top80
        .iter()
        .filter(|(id, _)| covered_set.contains(id))
        .map(|(_, v)| *v)
        .sum();
    let top80_vol_pct = 100.0 * (top80_covered_vol as f64) / (top80_total_vol.max(1) as f64);

    // Metric 4: Reroll Decision Accuracy (Pool-EV Alignment)
    let pivot_set: HashSet<String> = db
        .comp_tracks
        .tracks
        .iter()
        .flat_map(|t| t.pivot_augment_ids.clone())
        .collect();
    let mut reroll_tp = 0usize;
    let mut reroll_pos_total = 0usize;
    let mut keep_tn = 0usize;
    let mut keep_neg_total = 0usize;

    for hero_id in hero_ids.iter().take(60) {
        let hero_base_wr = db.heroes_all[hero_id].win_rate;
        let Some(amap) = db.hero_augments_all.get(hero_id) else {
            continue;
        };
        for rarity in [
            AugmentRarity::Silver,
            AugmentRarity::Gold,
            AugmentRarity::Prismatic,
        ] {
            let empty_excl = HashSet::new();
            let base_pool_ev = reference_pool_ev(hero_id, rarity, &empty_excl, StatBand::All, &db);

            let mut weak_cards: Vec<String> = amap
                .iter()
                .filter(|(aid, s)| {
                    !pivot_set.contains(*aid)
                        && !db.meta.excluded_augments.contains_key(*aid)
                        && s.games >= 200
                        && db.augments.get(*aid).map(|m| m.rarity == rarity).unwrap_or(false)
                        && shrunk_delta(s.games, s.win_rate, hero_base_wr, StatBand::All)
                            <= base_pool_ev - 0.020
                })
                .map(|(aid, _)| aid.clone())
                .collect();
            weak_cards.sort();
            if weak_cards.len() >= 3 {
                let offer = weak_cards[..3].to_vec();
                let st = MatchState {
                    hero_id: hero_id.clone(),
                    offered_augments: offer,
                    ..MatchState::default()
                };
                let plan = TacticsEngine::evaluate(&st, &db);
                reroll_pos_total += 1;
                if plan.should_reroll {
                    reroll_tp += 1;
                }
            }

            let mut strong_cards: Vec<String> = amap
                .iter()
                .filter(|(aid, s)| {
                    !db.meta.excluded_augments.contains_key(*aid)
                        && s.games >= 200
                        && db.augments.get(*aid).map(|m| m.rarity == rarity).unwrap_or(false)
                        && shrunk_delta(s.games, s.win_rate, hero_base_wr, StatBand::All)
                            > base_pool_ev + 0.005
                })
                .map(|(aid, _)| aid.clone())
                .collect();
            strong_cards.sort();
            if strong_cards.len() >= 3 {
                let offer = strong_cards[..3].to_vec();
                let st = MatchState {
                    hero_id: hero_id.clone(),
                    offered_augments: offer,
                    ..MatchState::default()
                };
                let plan = TacticsEngine::evaluate(&st, &db);
                keep_neg_total += 1;
                if !plan.should_reroll {
                    keep_tn += 1;
                }
            }
        }
    }
    let reroll_acc = 100.0 * ((reroll_tp + keep_tn) as f64)
        / ((reroll_pos_total + keep_neg_total).max(1) as f64);

    // Metric 5: Latency for 1,000 full TacticsEngine::evaluate calls
    let mut bench_states = Vec::with_capacity(100);
    for (idx, hero_id) in hero_ids.iter().take(100).enumerate() {
        bench_states.push(MatchState {
            hero_id: hero_id.clone(),
            band: if idx % 2 == 0 {
                StatBand::All
            } else {
                StatBand::Top
            },
            stage: ((idx % 4) + 1) as u8,
            owned_augments: vec!["1029".to_string()],
            offered_augments: vec![
                "1045".to_string(),
                "1058".to_string(),
                "1225".to_string(),
            ],
            board: BoardSnapshot {
                hero_id: hero_id.clone(),
                is_dead: idx % 3 == 0,
                respawn_timer: 0.0,
                current_gold: 1850.0,
                game_time_seconds: 540.0,
                owned_item_ids: vec!["1043".to_string()],
                ally_has_anti_heal: false,
                enemies: vec![EnemyPlayerSnapshot {
                    champion_name: "Aatrox".to_string(),
                    kills: 5,
                    items: vec!["3084".to_string(), "3083".to_string()],
                }],
                enemy_melee_override: None,
                enemy_threat_tags: Vec::new(),
            },
            ..MatchState::default()
        });
    }
    let t0 = Instant::now();
    let mut checksum = 0usize;
    for i in 0..1000 {
        let plan = TacticsEngine::evaluate(&bench_states[i % bench_states.len()], &db);
        checksum += plan.evaluated_cards.len() + plan.core_item_ids.len();
    }
    let elapsed_ms = t0.elapsed().as_secs_f64() * 1000.0;
    assert!(checksum > 0);

    println!("\n================ RSI FITNESS SCORECARD ================");
    println!(
        "[Metric 1 · Oracle WR Retention (All)] engine={:+.3}% vs oracle={:+.3}% (gap={:.3}%), bad_track_override_regressions={}",
        all_eng * 100.0,
        all_ora * 100.0,
        (all_ora - all_eng) * 100.0,
        all_reg
    );
    println!(
        "[Metric 1 · Oracle WR Retention (Top)] engine={:+.3}% vs oracle={:+.3}% (gap={:.3}%), bad_track_override_regressions={}",
        top_eng * 100.0,
        top_ora * 100.0,
        (top_ora - top_eng) * 100.0,
        top_reg
    );
    println!(
        "[Metric 2 · Damage-Profile Purity]     {}/{} ({:.2}%), mismatches={}",
        total_pairs - purity_mismatches,
        total_pairs,
        purity_pct,
        purity_mismatches
    );
    for ex in &sample_mismatches {
        println!("    mismatch sample: {ex}");
    }
    println!(
        "[Metric 3 · Top-80 Aug Synergy Cov]    {}/80 augments, volume_weighted={:.2}%",
        top80_covered_count, top80_vol_pct
    );
    println!(
        "[Metric 4 · Reroll Pool-EV Accuracy]   overall={:.2}% (clear_reroll={}/{}, clear_keep={}/{})",
        reroll_acc, reroll_tp, reroll_pos_total, keep_tn, keep_neg_total
    );
    println!(
        "[Metric 5 · Latency (1000 evals)]      {:.2} ms",
        elapsed_ms
    );
    println!("=======================================================\n");

    // Hard RSI Invariants
    assert_eq!(all_reg, 0, "Bad Track Override Regressions (All) must be 0");
    assert_eq!(top_reg, 0, "Bad Track Override Regressions (Top) must be 0");
    assert_eq!(
        purity_mismatches, 0,
        "Damage-Profile Build Purity must be 100.0% (0 mismatches)"
    );
    assert!(
        top80_vol_pct >= 85.0,
        "Top-80 volume-weighted augment synergy coverage must be >= 85% (got {top80_vol_pct:.2}%)"
    );
    assert!(
        reroll_acc >= 99.0,
        "Reroll Pool-EV accuracy must be >= 99% (got {reroll_acc:.2}%)"
    );
    #[cfg(debug_assertions)]
    assert!(
        elapsed_ms < 450.0,
        "1000 evals debug latency must be < 450ms (got {elapsed_ms:.2}ms)"
    );
    #[cfg(not(debug_assertions))]
    assert!(
        elapsed_ms < 50.0,
        "1000 evals release latency must be < 50ms (got {elapsed_ms:.2}ms)"
    );
}
