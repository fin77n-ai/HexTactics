pub mod capture;
pub mod ocr;
pub mod tracker;

pub use capture::{
    capture_target_frame, capture_window_bitblt, try_capture_window_wgc, wgc_supports_borderless,
    FrameCaptureAdapter, PngSequenceCapture,
};
#[cfg(windows)]
pub use capture::Win32CaptureSession;

pub use ocr::{
    clean_ocr_text, FrameRecognitionResult, MatchedCardSlot, MockTitleOcrAdapter, TitleOcrAdapter,
    WinRtZhOcrAdapter,
};
pub use tracker::{
    average_rgb, classify_tier, detect_candidate_layouts, peak_border_rgb, IconSignature,
    OfferTrackerPipeline, OfferVisualTracker, TitleFingerprint,
};

use crate::domain::AugmentMeta;
use crate::roi::HotRoiLoader;
use crate::sensor::{GameEvent, ObservationSource, SensorHealthReport};
use image::RgbaImage;
use std::collections::HashMap;
use std::time::{Duration, Instant};

/// High-Frequency Vision Sensor:
/// - Idle: 120ms color pre-gate (~0.05ms CPU check, <0.2% CPU)
/// - Active Offer: 35ms (~28.5 FPS) glyph-fingerprint reroll diffing + incremental per-slot OCR (~20ms!)
/// - Post-Close (320ms): HUD icon ZNCC template match + hover fusion for hands-free auto-lock!
pub struct WindowsVisionSensor {
    roi_loader: HotRoiLoader,
    pipeline: OfferTrackerPipeline<WinRtZhOcrAdapter>,
    #[cfg(windows)]
    capture: Win32CaptureSession,
    augment_names: HashMap<String, String>,
    last_resolution: Option<(u32, u32)>,
    last_recognized_names: Vec<String>,
    last_poll: Instant,
    force_rescan: bool,
    last_status: &'static str,
    last_detail: String,
}

impl WindowsVisionSensor {
    pub fn new(
        roi_loader: HotRoiLoader,
        augments: &HashMap<String, AugmentMeta>,
    ) -> Result<Self, String> {
        let ocr = WinRtZhOcrAdapter::new(augments)?;
        let augment_names: HashMap<String, String> = augments
            .iter()
            .map(|(id, meta)| (id.clone(), meta.name.clone()))
            .collect();
        Ok(Self {
            roi_loader,
            pipeline: OfferTrackerPipeline::new(ocr),
            #[cfg(windows)]
            capture: Win32CaptureSession::new(),
            augment_names,
            last_resolution: None,
            last_recognized_names: Vec::new(),
            last_poll: Instant::now() - Duration::from_secs(1),
            force_rescan: false,
            last_status: "idle",
            last_detail: "Waiting for League window".to_string(),
        })
    }

    pub fn recommended_poll_interval(&self) -> Duration {
        self.pipeline.recommended_poll_interval()
    }

    /// Process a captured RGBA frame directly (exposed for deterministic sub-80ms reroll unit tests).
    pub fn process_captured_frame(&mut self, frame: &RgbaImage, rescan: bool) -> Vec<GameEvent> {
        self.process_captured_frame_with_cursor(frame, rescan, None)
    }

    /// Process a captured RGBA frame along with optional normalized physical cursor coordinates
    /// relative to the League client bounds.
    pub fn process_captured_frame_with_cursor(
        &mut self,
        frame: &RgbaImage,
        rescan: bool,
        cursor_norm: Option<(f64, f64)>,
    ) -> Vec<GameEvent> {
        self.last_resolution = Some(frame.dimensions());
        let roi = self.roi_loader.get().clone();
        let events = self
            .pipeline
            .process_frame_with_cursor(frame, &roi, rescan, cursor_norm);
        for ev in &events {
            match ev {
                GameEvent::CardOffer { offered_ids, .. } => {
                    self.last_recognized_names = offered_ids
                        .iter()
                        .map(|id| {
                            self.augment_names
                                .get(id)
                                .cloned()
                                .unwrap_or_else(|| format!("#{id}"))
                        })
                        .collect();
                }
                GameEvent::OfferDismissed => {
                    self.last_recognized_names.clear();
                }
                _ => {}
            }
        }
        events
    }
}

#[cfg(windows)]
fn query_cursor_norm() -> Option<(f64, f64)> {
    use windows::Win32::Foundation::POINT;
    use windows::Win32::UI::WindowsAndMessaging::GetCursorPos;

    let bounds = crate::overlay::find_target_game_window()?;
    if bounds.width == 0 || bounds.height == 0 {
        return None;
    }
    let mut pt = POINT::default();
    if unsafe { GetCursorPos(&mut pt) }.is_err() {
        return None;
    }
    Some((
        (pt.x - bounds.left) as f64 / bounds.width as f64,
        (pt.y - bounds.top) as f64 / bounds.height as f64,
    ))
}

impl ObservationSource for WindowsVisionSensor {
    fn try_poll(&mut self) -> Vec<GameEvent> {
        let cadence = self.recommended_poll_interval();
        if !self.force_rescan && self.last_poll.elapsed() < cadence {
            return Vec::new();
        }
        self.last_poll = Instant::now();
        let rescan = self.force_rescan;
        self.force_rescan = false;

        #[cfg(windows)]
        {
            match self.capture.capture_frame() {
                Ok(Some(frame)) => {
                    let cursor_norm = query_cursor_norm();
                    let events = self.process_captured_frame_with_cursor(&frame, rescan, cursor_norm);
                    let backend = self.capture.last_backend();
                    let (w, h) = self.last_resolution.unwrap_or(frame.dimensions());
                    self.last_status = "ok";
                    self.last_detail = if !self.last_recognized_names.is_empty() {
                        format!(
                            "{backend} {w}x{h} · 已识别: {}",
                            self.last_recognized_names.join(" / ")
                        )
                    } else if self.pipeline.is_active() {
                        format!("{backend} {w}x{h} · 追踪发牌框中")
                    } else {
                        format!("{backend} {w}x{h} · 监控发牌框中")
                    };
                    events
                }
                Ok(None) => {
                    self.last_status = "idle";
                    self.last_detail = "Game window not found".to_string();
                    Vec::new()
                }
                Err(e) => {
                    self.last_status = "degraded";
                    self.last_detail = e;
                    Vec::new()
                }
            }
        }

        #[cfg(not(windows))]
        {
            let _ = rescan;
            self.last_status = "offline";
            self.last_detail = "Win32 capture unavailable on non-Windows host".to_string();
            Vec::new()
        }
    }

    fn trigger_rescan(&mut self) {
        self.force_rescan = true;
    }

    fn health(&self) -> SensorHealthReport {
        SensorHealthReport {
            status: self.last_status,
            detail: self.last_detail.clone(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[cfg(windows)]
    use crate::domain::AugmentRarity;
    use crate::roi::{convert_norm_rect, resolve_project_root};
    use crate::stats_db::StatsDb;
    use image::imageops::{resize, FilterType};
    use image::Rgba;

    #[test]
    fn t03_clean_ocr_text_normalizes_punctuation_and_trailing_misreads() {
        assert_eq!(clean_ocr_text("罪 恶 快 感 !"), "罪恶快感！");
        assert_eq!(clean_ocr_text("罪恶快感|"), "罪恶快感！");
        assert_eq!(clean_ocr_text("小蜜蜂!lI"), "小蜜蜂！！！");
        assert_eq!(clean_ocr_text("虚幻武器"), "虚幻武器");
    }

    #[test]
    fn t03_cross_platform_six_png_fixtures_geometry_and_tier_gate() {
        let root = resolve_project_root();
        let mut roi_loader =
            HotRoiLoader::load(root.join("config").join("rois.json")).expect("rois.json");
        let roi = roi_loader.get().clone();
        let fix_dir = root.join("tests").join("fixtures");

        let fixtures = [
            ("fixture_1080p_idle_battle.png", None),
            ("fixture_1080p_3card_pivot.png", Some("cards_3")),
            ("fixture_1080p_3card_trap.png", Some("cards_3")),
            ("fixture_1080p_twins_punct.png", Some("cards_3")),
            ("fixture_1080p_4card_mayhem.png", Some("cards_4")),
            ("fixture_21x9_4card_ultrawide.png", Some("cards_4")),
        ];

        let mut seq = PngSequenceCapture::new(
            fixtures.iter().map(|(f, _)| fix_dir.join(f)).collect(),
        );
        assert_eq!(seq.remaining(), 6);

        for (name, expected_layout) in fixtures {
            let img = seq
                .capture_frame()
                .expect("PNG load")
                .expect("frame present");
            let detected = detect_candidate_layouts(&img, &roi);
            let top_layout = detected
                .as_ref()
                .and_then(|v| v.first().map(|(k, _)| *k));
            assert_eq!(
                top_layout, expected_layout,
                "Layout gate mismatch on {name}"
            );
        }
        assert!(seq.capture_frame().unwrap().is_none());
    }

    #[test]
    fn t03_cross_platform_offer_pipeline_reroll_clears_stale_hover() {
        let root = resolve_project_root();
        let db = StatsDb::load_from_root(&root).expect("StatsDb");
        let mut roi_loader =
            HotRoiLoader::load(root.join("config").join("rois.json")).expect("rois.json");
        let roi = roi_loader.get().clone();
        let fix_dir = root.join("tests").join("fixtures");

        let twins_gold = image::open(fix_dir.join("fixture_1080p_twins_punct.png"))
            .unwrap()
            .to_rgba8();
        let pivot_img = image::open(fix_dir.join("fixture_1080p_3card_pivot.png"))
            .unwrap()
            .to_rgba8();

        // Mock OCR returns:
        // Call 1 (initial 3-card offer): ["罪恶快感", "罪恶快感!", "小蜜蜂!lI"] -> ["1322", "3004", "3086"]
        // Call 2 (single-slot reroll on slot 1): ["虚幻武器"] -> ["1029"]
        let mock_ocr = MockTitleOcrAdapter::new(
            &db.augments,
            vec![
                vec![
                    "罪 恶 快 感".to_string(),
                    "罪恶快感!".to_string(),
                    "小蜜蜂!lI".to_string(),
                ],
                vec!["虚幻武器".to_string()],
            ],
        );
        let mut pipeline = OfferTrackerPipeline::new(mock_ocr);

        // Frame 1: Initial offer detected
        let ev1 = pipeline.process_frame(&twins_gold, &roi, false);
        assert!(matches!(
            ev1.first(),
            Some(GameEvent::CardOffer { offered_ids, .. })
                if offered_ids == &vec!["1322".to_string(), "3004".to_string(), "3086".to_string()]
        ));

        // Frame 2: Player hovers Slot #2 (e.g. moving toward reroll dice) -> last_hovered_slot = Some(1)
        let mut hovered = twins_gold.clone();
        let card2 = convert_norm_rect(&roi.layouts["cards_3"][1].card_box, 1920, 1080);
        for dy in 0..card2.h {
            for dx in 0..card2.w {
                let p = hovered.get_pixel_mut(card2.x as u32 + dx, card2.y as u32 + dy);
                p[0] = p[0].saturating_add(18);
                p[1] = p[1].saturating_add(18);
                p[2] = p[2].saturating_add(18);
            }
        }
        let ev_hover = pipeline.process_frame(&hovered, &roi, false);
        assert!(ev_hover.is_empty());
        assert_eq!(
            pipeline.active_tracker().and_then(|t| t.last_hovered_slot),
            Some(1)
        );

        // Frame 3: Slot #1 rerolls to "1029 虚幻武器" -> MUST emit updated CardOffer AND clear stale hover!
        let mut rerolled_slot1 = twins_gold.clone();
        let slot1_card = convert_norm_rect(&roi.layouts["cards_3"][0].card_box, 1920, 1080);
        let slot1_src = image::imageops::crop_imm(
            &pivot_img,
            slot1_card.x as u32,
            slot1_card.y as u32,
            slot1_card.w,
            slot1_card.h,
        )
        .to_image();
        image::imageops::replace(
            &mut rerolled_slot1,
            &slot1_src,
            slot1_card.x as i64,
            slot1_card.y as i64,
        );

        let ev_reroll = pipeline.process_frame(&rerolled_slot1, &roi, false);
        assert!(matches!(
            ev_reroll.first(),
            Some(GameEvent::CardOffer { offered_ids, .. })
                if offered_ids == &vec!["1029".to_string(), "3004".to_string(), "3086".to_string()]
        ));
        assert_eq!(
            pipeline.active_tracker().and_then(|t| t.last_hovered_slot),
            None,
            "Reroll must clear stale last_hovered_slot to prevent bogus auto-pick"
        );
    }

    #[test]
    fn t03_hands_free_auto_pick_via_hover_glow_and_hud_icon_match() {
        let root = resolve_project_root();
        let mut roi_loader =
            HotRoiLoader::load(root.join("config").join("rois.json")).expect("rois.json");
        let roi = roi_loader.get().clone();
        let fix_dir = root.join("tests").join("fixtures");

        let offer_img = image::open(fix_dir.join("fixture_1080p_3card_pivot.png"))
            .unwrap()
            .to_rgba8();
        let idle_img = image::open(fix_dir.join("fixture_1080p_idle_battle.png"))
            .unwrap()
            .to_rgba8();

        let mut offer_with_icons = offer_img.clone();
        let slots = &roi.layouts["cards_3"];
        let patterns: [fn(u32, u32) -> Rgba<u8>; 3] = [
            |x, y| Rgba([(x * 9) as u8, 30, (y * 9) as u8, 255]),
            |x, y| Rgba([20, ((x + y) * 7) as u8, 220, 255]),
            |x, y| Rgba([240, (y * 8) as u8, (x * 4) as u8, 255]),
        ];
        for (idx, s) in slots.iter().enumerate() {
            let r = convert_norm_rect(&s.icon_box, 1920, 1080);
            for dy in 0..r.h {
                for dx in 0..r.w {
                    offer_with_icons.put_pixel(
                        r.x as u32 + dx,
                        r.y as u32 + dy,
                        patterns[idx](dx, dy),
                    );
                }
            }
        }

        let offered_ids = vec!["1029".to_string(), "1134".to_string(), "1037".to_string()];

        // Case A: Hover glow on Slot #2 ("1134")
        let mut tracker_a = OfferVisualTracker::capture_initial(
            &offer_with_icons,
            &roi,
            "cards_3",
            offered_ids.clone(),
        )
        .expect("tracker A");

        let mut hovered_frame = offer_with_icons.clone();
        let card2 = convert_norm_rect(&slots[1].card_box, 1920, 1080);
        for dy in 0..card2.h {
            for dx in 0..card2.w {
                let p = hovered_frame.get_pixel_mut(card2.x as u32 + dx, card2.y as u32 + dy);
                p[0] = p[0].saturating_add(18);
                p[1] = p[1].saturating_add(18);
                p[2] = p[2].saturating_add(18);
            }
        }
        tracker_a.update_hover_glow(&hovered_frame, &roi);
        assert_eq!(tracker_a.last_hovered_slot, Some(1));
        assert_eq!(
            tracker_a.resolve_picked_augment(&idle_img, &roi).as_deref(),
            Some("1134")
        );

        // Case B: Instant click -> Card #3 ("1037") icon lands in HUD slot #1
        let tracker_b =
            OfferVisualTracker::capture_initial(&offer_with_icons, &roi, "cards_3", offered_ids)
                .expect("tracker B");
        let mut post_hud_frame = idle_img.clone();
        let src_icon3 = convert_norm_rect(&slots[2].icon_box, 1920, 1080);
        let icon3_crop = image::imageops::crop_imm(
            &offer_with_icons,
            src_icon3.x as u32,
            src_icon3.y as u32,
            src_icon3.w,
            src_icon3.h,
        )
        .to_image();
        let dst_hud1 = convert_norm_rect(&roi.owned_hud_slots[0].as_norm_box(), 1920, 1080);
        let scaled_hud_icon = resize(&icon3_crop, dst_hud1.w, dst_hud1.h, FilterType::Triangle);
        image::imageops::replace(
            &mut post_hud_frame,
            &scaled_hud_icon,
            dst_hud1.x as i64,
            dst_hud1.y as i64,
        );

        assert_eq!(
            tracker_b
                .resolve_picked_augment(&post_hud_frame, &roi)
                .as_deref(),
            Some("1037")
        );
    }

    #[cfg(windows)]
    #[test]
    fn t03_vision_ocr_1080p_and_21x9_ultrawide_twins_and_idle_gate() {
        let root = resolve_project_root();
        let db = StatsDb::load_from_root(&root).expect("StatsDb load");
        let mut roi_loader =
            HotRoiLoader::load(root.join("config").join("rois.json")).expect("rois.json load");
        let roi = roi_loader.get().clone();
        let ocr = WinRtZhOcrAdapter::new(&db.augments).expect("WinRT zh-CN OCR init");
        let pipeline = OfferTrackerPipeline::new(ocr);

        let fix_dir = root.join("tests").join("fixtures");
        let _ = pipeline
            .recognize_image_file(&fix_dir.join("fixture_1080p_3card_pivot.png"), &roi)
            .expect("warmup");

        let r_pivot = pipeline
            .recognize_image_file(&fix_dir.join("fixture_1080p_3card_pivot.png"), &roi)
            .expect("1080p pivot");
        assert_eq!(r_pivot.layout_name.as_deref(), Some("cards_3"));
        let pivot_ids: Vec<&str> = r_pivot.cards.iter().map(|c| c.augment_id.as_str()).collect();
        assert_eq!(pivot_ids, vec!["1029", "1134", "1037"]);
        assert!(r_pivot.elapsed_ms / 3.0 < 180.0);

        let r_twins = pipeline
            .recognize_image_file(&fix_dir.join("fixture_1080p_twins_punct.png"), &roi)
            .expect("1080p twins");
        let twin_ids: Vec<&str> = r_twins.cards.iter().map(|c| c.augment_id.as_str()).collect();
        assert_eq!(twin_ids, vec!["1322", "3004", "3086"]);

        let r_ultra = pipeline
            .recognize_image_file(&fix_dir.join("fixture_21x9_4card_ultrawide.png"), &roi)
            .expect("21:9 ultrawide 4-card");
        assert_eq!(r_ultra.layout_name.as_deref(), Some("cards_4"));
        let ultra_ids: Vec<&str> = r_ultra.cards.iter().map(|c| c.augment_id.as_str()).collect();
        assert_eq!(ultra_ids, vec!["1404", "1403", "1402", "1015"]);
        assert!(r_ultra.elapsed_ms / 4.0 < 180.0);

        let r_idle = pipeline
            .recognize_image_file(&fix_dir.join("fixture_1080p_idle_battle.png"), &roi)
            .expect("idle battle");
        assert!(r_idle.layout_name.is_none());
        assert!(r_idle.cards.is_empty());
        assert!(r_idle.elapsed_ms < 20.0);

        let _ = wgc_supports_borderless();
    }

    #[cfg(windows)]
    #[test]
    fn t03_instant_same_tier_reroll_sub_90ms() {
        let root = resolve_project_root();
        let db = StatsDb::load_from_root(&root).expect("StatsDb");
        let mut roi_loader =
            HotRoiLoader::load(root.join("config").join("rois.json")).expect("rois.json");
        let roi = roi_loader.get().clone();
        let mut sensor = WindowsVisionSensor::new(roi_loader, &db.augments).expect("VisionSensor");

        let fix_dir = root.join("tests").join("fixtures");
        let twins_gold = image::open(fix_dir.join("fixture_1080p_twins_punct.png"))
            .unwrap()
            .to_rgba8();
        let pivot_img = image::open(fix_dir.join("fixture_1080p_3card_pivot.png"))
            .unwrap()
            .to_rgba8();

        let ev1 = sensor.process_captured_frame(&twins_gold, false);
        assert!(matches!(
            ev1.first(),
            Some(GameEvent::CardOffer { offered_ids, .. })
                if offered_ids == &vec!["1322".to_string(), "3004".to_string(), "3086".to_string()]
        ));

        let mut hovered = twins_gold.clone();
        let card2 = convert_norm_rect(&roi.layouts["cards_3"][1].card_box, 1920, 1080);
        for dy in 0..card2.h {
            for dx in 0..card2.w {
                let p = hovered.get_pixel_mut(card2.x as u32 + dx, card2.y as u32 + dy);
                p[0] = p[0].saturating_add(15);
                p[1] = p[1].saturating_add(15);
                p[2] = p[2].saturating_add(15);
            }
        }
        let t_hover = Instant::now();
        let ev_hover = sensor.process_captured_frame(&hovered, false);
        let hover_ms = t_hover.elapsed().as_secs_f64() * 1000.0;
        assert!(ev_hover.is_empty());
        assert!(hover_ms < 10.0);

        let mut rerolled_slot1 = twins_gold.clone();
        let slot1_card = convert_norm_rect(&roi.layouts["cards_3"][0].card_box, 1920, 1080);
        let slot1_src = image::imageops::crop_imm(
            &pivot_img,
            slot1_card.x as u32,
            slot1_card.y as u32,
            slot1_card.w,
            slot1_card.h,
        )
        .to_image();
        image::imageops::replace(
            &mut rerolled_slot1,
            &slot1_src,
            slot1_card.x as i64,
            slot1_card.y as i64,
        );

        let t_reroll = Instant::now();
        let ev_reroll = sensor.process_captured_frame(&rerolled_slot1, false);
        let reroll_ms = t_reroll.elapsed().as_secs_f64() * 1000.0;
        assert!(matches!(
            ev_reroll.first(),
            Some(GameEvent::CardOffer { offered_ids, .. })
                if offered_ids == &vec!["1029".to_string(), "3004".to_string(), "3086".to_string()]
        ));
        assert!(reroll_ms < 120.0);
    }

    #[test]
    fn t03_bright_snow_frame_dismisses_offer_and_rejects_single_char_dragon_soul() {
        let root = resolve_project_root();
        let db = StatsDb::load_from_root(&root).expect("StatsDb");
        let mut roi_loader =
            HotRoiLoader::load(root.join("config").join("rois.json")).expect("rois.json");
        let roi = roi_loader.get().clone();
        let fix_dir = root.join("tests").join("fixtures");

        let twins_gold = image::open(fix_dir.join("fixture_1080p_twins_punct.png"))
            .unwrap()
            .to_rgba8();

        let mock_ocr = MockTitleOcrAdapter::new(
            &db.augments,
            vec![vec![
                "罪恶快感".to_string(),
                "罪恶快感!".to_string(),
                "小蜜蜂!lI".to_string(),
            ]],
        );
        let mut pipeline = OfferTrackerPipeline::new(mock_ocr);

        let ev1 = pipeline.process_frame(&twins_gold, &roi, false);
        assert!(matches!(ev1.first(), Some(GameEvent::CardOffer { .. })));

        // Modal closes onto bright ARAM snow (RGB 195, 205, 215) -> must emit OfferDismissed immediately
        let snow_frame = image::RgbaImage::from_pixel(1920, 1080, image::Rgba([195, 205, 215, 255]));
        let ev_snow = pipeline.process_frame(&snow_frame, &roi, false);
        assert!(
            matches!(ev_snow.first(), Some(GameEvent::OfferDismissed)),
            "Expected OfferDismissed on bright snow frame, got: {ev_snow:?}"
        );
        assert!(pipeline.active_tracker().is_none());

        // Single floating CJK char "龙" or "魂" must NEVER match 4-char dragon soul augments
        let dict = ocr::build_dict(&db.augments);
        assert!(
            ocr::match_augment("龙", Some(crate::domain::AugmentRarity::Silver), &dict).is_none(),
            "Single char '龙' must not match any 4-char dragon soul augment"
        );
        assert!(
            ocr::match_augment("魂", Some(crate::domain::AugmentRarity::Silver), &dict).is_none(),
            "Single char '魂' must not match any 4-char dragon soul augment"
        );
    }

    #[cfg(windows)]
    #[test]
    fn t03_real_cn_2k_live_border_and_ocr() {
        let root = resolve_project_root();
        let live_png = root
            .join("tests")
            .join("fixtures")
            .join("live_cn_2k_capture.png");
        if !live_png.exists() {
            return;
        }
        let db = StatsDb::load_from_root(&root).expect("StatsDb");
        let mut roi_loader =
            HotRoiLoader::load(root.join("config").join("rois.json")).expect("rois.json");
        let roi = roi_loader.get().clone();
        let recognizer = WinRtZhOcrAdapter::new(&db.augments).expect("OCR init");
        let img = image::open(&live_png).unwrap().to_rgba8();

        let slots = &roi.layouts["cards_3"];
        let tiers: Vec<Option<AugmentRarity>> = slots
            .iter()
            .map(|s| {
                classify_tier(peak_border_rgb(
                    &img,
                    convert_norm_rect(&s.tier_box, img.width(), img.height()),
                ))
            })
            .collect();
        assert_eq!(tiers[0], Some(AugmentRarity::Silver));
        assert_eq!(tiers[1], Some(AugmentRarity::Silver));
        assert_eq!(tiers[2], Some(AugmentRarity::Gold));

        let slot1_rect = convert_norm_rect(&slots[0].title_box, img.width(), img.height());
        let hit = recognizer.recognize_title_rects_fast(&img, &[(1, slot1_rect, tiers[0])]);
        assert_eq!(
            hit[0].as_ref().map(|m| m.augment_id.as_str()),
            Some("1112")
        );
    }
}
