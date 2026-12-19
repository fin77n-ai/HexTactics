use hextactics_lib::domain::{
    BoardSnapshot, EnemyPlayerSnapshot, MatchState, RatingBand, StatBand,
};
use hextactics_lib::engine::TacticsEngine;
use hextactics_lib::liveclient::{normalize_riot_item_id, parse_allgamedata_json};
use hextactics_lib::roi::{
    compute_cards_hud_physical_bounds, convert_norm_rect, resolve_project_root, HotRoiLoader,
};
use hextactics_lib::session::{
    BoardPatchInput, EnemyHeroView, SessionCommand, SessionProjection, TacticalSession,
};
use hextactics_lib::stats_db::StatsDb;
use hextactics_lib::vision::ocr::{clean_ocr_text, MockTitleOcrAdapter, TitleOcrAdapter};
use hextactics_lib::vision::tracker::{
    detect_candidate_layouts, IconSignature, OfferTrackerPipeline, TitleFingerprint,
};
use image::{Rgba, RgbaImage};
use std::sync::{Arc, Mutex};
use std::thread;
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

fn load_db() -> Arc<StatsDb> {
    let root = resolve_project_root();
    Arc::new(StatsDb::load_from_root(&root).expect("StatsDb must load"))
}

fn assert_projection_invariants(proj: &SessionProjection) {
    assert!(!proj.state.hero_id.is_empty(), "hero_id must not be empty");
    assert!(
        (1..=6).contains(&proj.state.stage),
        "stage must stay in 1..=6, got {}",
        proj.state.stage
    );
    assert!(
        proj.state.owned_augments.len() <= 6,
        "owned_augments must stay bounded <= 6, got {}",
        proj.state.owned_augments.len()
    );
    assert!(
        proj.plan.scored_cards.len() <= 4,
        "scored cards must stay bounded <= 4, got {}",
        proj.plan.scored_cards.len()
    );
    assert!(
        proj.plan.counter_alerts.len() <= 16,
        "counter_alerts must stay bounded, got {}",
        proj.plan.counter_alerts.len()
    );
    for card in &proj.plan.scored_cards {
        assert!(card.score.is_finite(), "card score must be finite");
        assert!(card.win_rate.is_finite(), "card win_rate must be finite");
    }
}

#[test]
fn test_1_full_173_hero_high_throughput_latency_benchmark() {
    let db = load_db();
    let mut hero_ids: Vec<String> = db.heroes_all.keys().cloned().collect();
    hero_ids.sort();
    assert!(
        hero_ids.len() >= 170,
        "expected >= 170 heroes, got {}",
        hero_ids.len()
    );

    let mut aug_ids: Vec<String> = db.augments.keys().cloned().collect();
    aug_ids.sort();

    let item_pool = ["3084", "3153", "3089", "3031", "3115", "3075", "3033", "3165"];
    let enemy_champs = ["Aatrox", "Soraka", "Karma", "Leona", "Zed", "Mordekaiser", "Jinx"];

    let mut rng = XorShift64(0xCAFE_BABE_1337_0001);
    let total_cycles = 5_000usize;
    let mut latencies_us: Vec<u64> = Vec::with_capacity(total_cycles);

    let bench_start = Instant::now();
    for cycle in 0..total_cycles {
        let hero_id = hero_ids[cycle % hero_ids.len()].clone();
        let stage = ((cycle % 4) + 1) as u8;
        let band = if cycle % 2 == 0 {
            StatBand::Top
        } else {
            StatBand::All
        };

        let owned_count = (stage as usize).saturating_sub(1);
        let mut owned_augments = Vec::with_capacity(owned_count);
        for _ in 0..owned_count {
            owned_augments.push(aug_ids[rng.next_usize(aug_ids.len())].clone());
        }

        let card_count = if cycle % 4 == 0 { 4 } else { 3 };
        let mut offered_augments = Vec::with_capacity(card_count);
        for _ in 0..card_count {
            offered_augments.push(aug_ids[rng.next_usize(aug_ids.len())].clone());
        }

        let owned_items: Vec<String> = (0..(cycle % 5))
            .map(|i| item_pool[(cycle + i) % item_pool.len()].to_string())
            .collect();

        let enemies: Vec<EnemyPlayerSnapshot> = (0..5)
            .map(|e| EnemyPlayerSnapshot {
                champion_name: enemy_champs[(cycle + e) % enemy_champs.len()].to_string(),
                kills: (rng.next_usize(18)) as u32,
                items: vec![
                    item_pool[(cycle + e) % item_pool.len()].to_string(),
                    item_pool[(cycle + e + 3) % item_pool.len()].to_string(),
                ],
            })
            .collect();

        let state = MatchState {
            hero_id: hero_id.clone(),
            stage,
            owned_augments,
            offered_augments,
            last_offered_augments: Vec::new(),
            stage_manually_locked: false,
            band,
            selected_track_id: None,
            provisional_auto_lock_id: None,
            last_offer_ms: Some((cycle as u64) * 500),
            reroll_count_in_stage: (cycle % 2) as u32,
            board: BoardSnapshot {
                hero_id,
                current_gold: (rng.next_usize(5000)) as f64,
                game_time_seconds: (stage as f64) * 240.0,
                is_dead: cycle % 5 == 0,
                respawn_timer: if cycle % 5 == 0 { 18.5 } else { 0.0 },
                owned_item_ids: owned_items,
                ally_has_anti_heal: cycle % 3 == 0,
                enemies,
                enemy_melee_override: None,
                enemy_threat_tags: Vec::new(),
            },
        };

        let t0 = Instant::now();
        let plan = TacticsEngine::evaluate(&state, &db);
        let elapsed_us = t0.elapsed().as_micros() as u64;
        latencies_us.push(elapsed_us);

        assert_eq!(plan.evaluated_cards.len(), card_count);
        for c in &plan.evaluated_cards {
            assert!(c.score.is_finite());
        }
    }
    let total_elapsed = bench_start.elapsed();

    latencies_us.sort_unstable();
    let p50 = latencies_us[total_cycles * 50 / 100];
    let p95 = latencies_us[total_cycles * 95 / 100];
    let p99 = latencies_us[total_cycles * 99 / 100];
    let max_us = *latencies_us.last().unwrap();
    let ops_per_sec = (total_cycles as f64) / total_elapsed.as_secs_f64();

    println!(
        "[TEST 1] 5,000 full evals across {} heroes in {:.2}ms | {:.0} ops/s | P50={}us P95={}us P99={}us MAX={}us",
        hero_ids.len(),
        total_elapsed.as_secs_f64() * 1000.0,
        ops_per_sec,
        p50,
        p95,
        p99,
        max_us
    );

    assert!(
        p99 < 5_000,
        "P99 latency must be < 5000us (5ms), got {}us",
        p99
    );
}

#[test]
fn test_2_multithreaded_session_hammer_16k_ops() {
    let db = load_db();
    let hero_ids: Arc<Vec<String>> = Arc::new({
        let mut v: Vec<String> = db.heroes_all.keys().cloned().collect();
        v.sort();
        v
    });
    let aug_ids: Arc<Vec<String>> = Arc::new({
        let mut v: Vec<String> = db.augments.keys().cloned().collect();
        v.sort();
        v
    });

    let session = Arc::new(Mutex::new(TacticalSession::new(
        Arc::clone(&db),
        "stress-test",
    )));

    let num_threads = 8usize;
    let ops_per_thread = 2_000usize;
    let start = Instant::now();

    let mut handles = Vec::with_capacity(num_threads);
    for tid in 0..num_threads {
        let session = Arc::clone(&session);
        let db = Arc::clone(&db);
        let hero_ids = Arc::clone(&hero_ids);
        let aug_ids = Arc::clone(&aug_ids);

        handles.push(thread::spawn(move || {
            let mut rng = XorShift64(0xDEAD_BEEF_0000_0001 ^ ((tid as u64 + 1) * 0x9E37_79B9));
            for op in 0..ops_per_thread {
                let action = rng.next_usize(9);
                let proj = {
                    let mut guard = session.lock().expect("session mutex poisoned");
                    match action {
                        0 => {
                            let hid = hero_ids[rng.next_usize(hero_ids.len())].clone();
                            guard.apply_command(SessionCommand::SelectHero { hero_id: hid })
                        }
                        1 => {
                            let cn_items = [223084u64, 223153, 443089, 3031, 3075];
                            let owned = vec![
                                normalize_riot_item_id(cn_items[op % cn_items.len()], &db),
                                normalize_riot_item_id(cn_items[(op + 1) % cn_items.len()], &db),
                            ];
                            let enemies = (0..5)
                                .map(|i| EnemyHeroView {
                                    champion_name: format!("Enemy{i}"),
                                    kills: (op % 15) as u32,
                                    item_ids: vec!["3084".to_string(), "3075".to_string()],
                                })
                                .collect();
                            guard.apply_command(SessionCommand::UpdateBoard {
                                patch: BoardPatchInput {
                                    hero_id: None,
                                    current_gold: Some((op % 4500) as f64),
                                    game_time_seconds: Some((op % 1800) as f64),
                                    is_dead: Some(op % 4 == 0),
                                    respawn_timer: Some(if op % 4 == 0 { 15.0 } else { 0.0 }),
                                    owned_item_ids: Some(owned),
                                    ally_has_anti_heal: Some(op % 2 == 0),
                                    enemies: Some(enemies),
                                    enemy_melee_override: None,
                                },
                            })
                        }
                        2 => {
                            let count = if op % 3 == 0 { 4 } else { 3 };
                            let ids: Vec<String> = (0..count)
                                .map(|_| aug_ids[rng.next_usize(aug_ids.len())].clone())
                                .collect();
                            guard.apply_command(SessionCommand::OfferCards {
                                augment_ids: ids,
                                is_reroll: op % 5 == 0,
                            })
                        }
                        3 => {
                            let aid = aug_ids[rng.next_usize(aug_ids.len())].clone();
                            guard.apply_command(SessionCommand::LockAugment { augment_id: aid })
                        }
                        4 => {
                            let aid = aug_ids[rng.next_usize(aug_ids.len())].clone();
                            guard.apply_command(SessionCommand::RemoveAugment { augment_id: aid })
                        }
                        5 => guard.apply_command(SessionCommand::CycleTrack),
                        6 => {
                            let band = if op % 2 == 0 {
                                RatingBand::Top
                            } else {
                                RatingBand::All
                            };
                            guard.apply_command(SessionCommand::SetBand { band })
                        }
                        7 => guard.apply_command(SessionCommand::ResetMatch),
                        _ => guard.projection(),
                    }
                };
                assert_projection_invariants(&proj);
            }
        }));
    }

    for h in handles {
        h.join().expect("worker thread panicked");
    }

    let elapsed = start.elapsed();
    let total_ops = num_threads * ops_per_thread;
    println!(
        "[TEST 2] {} threads x {} ops = {} concurrent ops in {:.2}ms ({:.0} ops/s)",
        num_threads,
        ops_per_thread,
        total_ops,
        elapsed.as_secs_f64() * 1000.0,
        (total_ops as f64) / elapsed.as_secs_f64()
    );
}

#[test]
fn test_3_ocr_and_vision_tracker_25k_frame_soak_and_fuzz() {
    let db = load_db();
    let root = resolve_project_root();
    let mut roi_loader =
        HotRoiLoader::load(root.join("config").join("rois.json")).expect("rois.json load");
    let roi = roi_loader.get().clone();

    let huge_garbage = "🔥中文垃圾ABC\u{200B}\u{FEFF}!".repeat(600); // > 10KB UTF-8
    let adversarial_strings: Vec<String> = vec![
        "".to_string(),
        "   \t\n  ".to_string(),
        huge_garbage,
        "😀🎉🚀⚡💀".to_string(),
        "罪 恶 快 感 |".to_string(),
        "小蜜蜂111".to_string(),
        "易埙".to_string(),
        "a\u{200B}b\u{200D}c\u{FEFF}中文:!(test)".to_string(),
        "魔鬼之舞".to_string(),
        "不存在的强化符文名称测试超长字符串".to_string(),
    ];

    let resolutions: &[(u32, u32)] = &[
        (1920, 1080),
        (2560, 1600),
        (3440, 1440),
        (1, 1),
        (0, 0),
    ];

    // Pre-allocate small synthetic frames per resolution (for 0x0 and 1x1 we test exact sizes;
    // for large resolutions we test ROI math + a representative small frame for fast 25k soak).
    let frame_0x0 = RgbaImage::new(0, 0);
    let frame_1x1 = RgbaImage::from_pixel(1, 1, Rgba([240, 210, 140, 255]));
    let frame_64x36_idle = RgbaImage::from_pixel(64, 36, Rgba([18, 22, 30, 255]));
    let frame_64x36_gold = RgbaImage::from_pixel(64, 36, Rgba([235, 200, 110, 255]));

    let mock_ocr = MockTitleOcrAdapter::new(&db.augments, Vec::new());
    let mut pipeline = OfferTrackerPipeline::new(mock_ocr);

    let start = Instant::now();
    let total_frames = 25_000usize;
    let mut rng = XorShift64(0x50A4_F022_0000_2500);

    for i in 0..total_frames {
        let (w, h) = resolutions[i % resolutions.len()];

        // 1. Stress ROI coordinate conversion & HUD physical bounds across all resolutions including 0x0 / 1x1
        let _hdr = convert_norm_rect(&roi.header_gate_box, w, h);
        let card_count = if i % 2 == 0 { 3 } else { 4 };
        let _hud = compute_cards_hud_physical_bounds(&roi, card_count, -1920, 0, w, h, 1.25, i % 3 == 0);

        // 2. Stress UTF-8 OCR cleaning + matching on adversarial strings
        let raw = &adversarial_strings[rng.next_usize(adversarial_strings.len())];
        let cleaned = clean_ocr_text(raw);
        assert!(cleaned.is_char_boundary(cleaned.len()));

        // 3. Stress IconSignature & TitleFingerprint on 0x0, 1x1, and normal frames
        let frame = match i % 5 {
            0 => &frame_0x0,
            1 => &frame_1x1,
            2 => &frame_64x36_idle,
            _ => &frame_64x36_gold,
        };
        let rect = convert_norm_rect(&roi.header_gate_box, frame.width(), frame.height());
        let sig = IconSignature::from_rect(frame, rect);
        let fp = TitleFingerprint::from_rect(frame, rect);
        assert!(sig.zncc_similarity(&sig).is_finite());
        assert!(fp.glyph_diff(&fp).is_finite());

        // 4. Stress OfferTrackerPipeline with rapid 3-card <-> 4-card flicker & adversarial OCR
        let _layout = detect_candidate_layouts(frame, &roi);
        pipeline.ocr().push_response(vec![
            adversarial_strings[i % adversarial_strings.len()].clone(),
            adversarial_strings[(i + 1) % adversarial_strings.len()].clone(),
            adversarial_strings[(i + 2) % adversarial_strings.len()].clone(),
            adversarial_strings[(i + 3) % adversarial_strings.len()].clone(),
        ]);
        let _events = pipeline.process_frame(frame, &roi, false);
    }

    // Also test MockTitleOcrAdapter directly with 10KB garbage to verify fast O(1) rejection
    let dummy_slots = vec![(
        convert_norm_rect(&roi.header_gate_box, 1920, 1080),
        "gold".to_string(),
    )];
    pipeline.ocr().push_response(vec![adversarial_strings[2].clone()]);
    let res = pipeline.ocr().recognize_titles(&frame_64x36_gold, &dummy_slots);
    assert_eq!(res.len(), 1);
    assert!(res[0].is_none(), "10KB garbage must not match any augment");

    let elapsed = start.elapsed();
    println!(
        "[TEST 3] {} adversarial OCR + VisionTracker frames in {:.2}ms ({:.0} frames/s)",
        total_frames,
        elapsed.as_secs_f64() * 1000.0,
        (total_frames as f64) / elapsed.as_secs_f64()
    );
}

#[test]
fn test_4_malformed_liveclient_2999_json_fuzz() {
    let db = load_db();

    let mut payloads: Vec<String> = vec![
        "".to_string(),
        "{}".to_string(),
        "null".to_string(),
        "[]".to_string(),
        "{invalid json".to_string(),
        r#"{"allPlayers":[]}"#.to_string(),
        r#"{"activePlayer":null,"allPlayers":[{"summonerName":"A"}]}"#.to_string(),
        // Negative gold, negative gameTime, negative respawnTimer
        r#"{"activePlayer":{"summonerName":"P#1","currentGold":-99999.5},"gameData":{"gameTime":-42.0},"allPlayers":[{"summonerName":"P#1","championName":"Aatrox","team":"ORDER","isDead":true,"respawnTimer":-10.5,"items":[]}]}"#.to_string(),
        // Huge finite numbers
        r#"{"activePlayer":{"summonerName":"P#1","currentGold":1e308},"gameData":{"gameTime":1e308},"allPlayers":[{"summonerName":"P#1","championName":"Aatrox","team":"ORDER","respawnTimer":1e308,"items":[{"itemID":18446744073709551615}]}]}"#.to_string(),
        // Negative itemID (must fail deserialization cleanly, no panic)
        r#"{"activePlayer":{"summonerName":"P#1"},"allPlayers":[{"summonerName":"P#1","items":[{"itemID":-1}]}]}"#.to_string(),
        // Unicode summoner names with multiple '#' or empty
        r#"{"activePlayer":{"summonerName":"测试#CN1#EXTRA","riotId":"测试#CN1#EXTRA"},"allPlayers":[{"summonerName":"测试#CN1#EXTRA","riotIdGameName":"测试","championName":"盲僧","team":"ORDER","items":[{"itemID":223084},{"itemID":0}]}]}"#.to_string(),
        r####"{"activePlayer":{"summonerName":"###","riotId":""},"allPlayers":[{"summonerName":"###","riotIdGameName":"","championName":"UnknownHero","team":"","items":[]}]}"####.to_string(),
        r#"{"activePlayer":{"summonerName":"","riotId":"","riotIdGameName":""},"allPlayers":[{"summonerName":"","championName":"Ahri","team":"ORDER","items":[]}]}"#.to_string(),
        // 0 enemies
        r#"{"activePlayer":{"summonerName":"Solo#1","currentGold":1500},"gameData":{"gameTime":120},"allPlayers":[{"summonerName":"Solo#1","championName":"Jinx","team":"ORDER","items":[{"itemID":223031}]}]}"#.to_string(),
        // 20 enemies
        {
            let mut players = vec![
                r#"{"summonerName":"Me#1","championName":"Jinx","team":"ORDER","items":[{"itemID":223084}]}"#.to_string(),
            ];
            for i in 0..20 {
                players.push(format!(
                    r#"{{"summonerName":"E{i}#1","championName":"Enemy{i}","team":"CHAOS","scores":{{"kills":{i}}},"items":[{{"itemID":223075}},{{"itemID":999999999}}]}}"#
                ));
            }
            format!(
                r#"{{"activePlayer":{{"summonerName":"Me#1","currentGold":3200}},"gameData":{{"gameTime":600}},"allPlayers":[{}]}}"#,
                players.join(",")
            )
        },
    ];

    // Pad up to 50 adversarial payloads with fuzz variations
    let mut rng = XorShift64(0x2999_F022_1234_5678);
    while payloads.len() < 50 {
        let idx = payloads.len();
        let p = match idx % 5 {
            0 => format!(r#"{{"activePlayer":{{"summonerName":"U{idx}#A#B","currentGold":{}}},"allPlayers":[{{"summonerName":"U{idx}#A#B","championName":"Hero{idx}","team":"ORDER","items":[{{"itemID":{}}}]}}]}}"#, -(idx as f64) * 100.0, rng.next_u64() % 999_999),
            1 => format!(r#"{{"activePlayer":{{"riotId":"🔥{idx}#CN"}},"allPlayers":[{{"riotId":"🔥{idx}#CN","championName":"🔥","team":"CHAOS","isDead":true,"respawnTimer":{}}}]}}"#, (idx as f64) * 1.5),
            2 => r#"{"activePlayer":{"summonerName":"X"},"gameData":{"gameTime":"not_a_number"},"allPlayers":[]}"#.to_string(),
            3 => format!(r#"{{"activePlayer":{{"riotIdGameName":"中文名{idx}"}},"allPlayers":[{{"riotIdGameName":"中文名{idx}","rawChampionName":"game_character_displayname_Aatrox","team":"ORDER","items":[{{"itemID":443089}},{{"itemID":223153}}]}}]}}"#),
            _ => format!(r#"{{"allPlayers":[{{"summonerName":"Orphan{idx}"}}]}}"#),
        };
        payloads.push(p);
    }

    assert_eq!(payloads.len(), 50);
    let mut ok_count = 0usize;
    let mut err_count = 0usize;
    for (i, raw) in payloads.iter().enumerate() {
        match parse_allgamedata_json(raw, &db) {
            Ok(patch) => {
                ok_count += 1;
                assert!(
                    patch.respawn_timer >= 0.0 || patch.respawn_timer.is_nan(),
                    "payload {i} respawn_timer invariant"
                );
            }
            Err(_) => {
                err_count += 1;
            }
        }
    }
    println!(
        "[TEST 4] 50 adversarial LiveClient 2999 JSON payloads parsed with 0 panics (ok={}, graceful_err={})",
        ok_count, err_count
    );
    assert!(ok_count > 0 && err_count > 0);
}
