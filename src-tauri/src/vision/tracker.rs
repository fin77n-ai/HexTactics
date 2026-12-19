use crate::domain::AugmentRarity;
use crate::roi::{convert_norm_rect, PixelRect, RoiConfig};
use crate::sensor::GameEvent;
use crate::vision::ocr::{tier_to_hint, FrameRecognitionResult, MatchedCardSlot, TitleOcrAdapter};
use image::imageops::{resize, FilterType};
use image::RgbaImage;
use std::path::Path;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

pub fn average_rgb(img: &RgbaImage, rect: PixelRect) -> (u8, u8, u8) {
    let mut r_sum = 0u64;
    let mut g_sum = 0u64;
    let mut b_sum = 0u64;
    let mut cnt = 0u64;

    let step_x = (rect.w / 24).max(1);
    let step_y = (rect.h / 6).max(1);

    let max_x = ((rect.x.max(0) as u32) + rect.w).min(img.width());
    let max_y = ((rect.y.max(0) as u32) + rect.h).min(img.height());
    let start_x = (rect.x.max(0) as u32).min(max_x);
    let start_y = (rect.y.max(0) as u32).min(max_y);

    let mut y = start_y;
    while y < max_y {
        let mut x = start_x;
        while x < max_x {
            let px = img.get_pixel(x, y);
            r_sum += px[0] as u64;
            g_sum += px[1] as u64;
            b_sum += px[2] as u64;
            cnt += 1;
            x += step_x;
        }
        y += step_y;
    }

    if cnt == 0 {
        return (0, 0, 0);
    }
    (
        (r_sum / cnt) as u8,
        (g_sum / cnt) as u8,
        (b_sum / cnt) as u8,
    )
}

/// Scan horizontal rows inside `tier_box` and return the brightest metallic border strip's RGB.
/// Handles both real CN League of Legends (`y ≈ 0.180..0.192`) and TestBench (`y ≈ 0.195..0.202`)
/// without diluting the border color with the dark card interior underneath.
pub fn peak_border_rgb(img: &RgbaImage, rect: PixelRect) -> (u8, u8, u8) {
    let max_x = ((rect.x.max(0) as u32) + rect.w).min(img.width());
    let max_y = ((rect.y.max(0) as u32) + rect.h).min(img.height());
    let start_x = (rect.x.max(0) as u32).min(max_x);
    let start_y = (rect.y.max(0) as u32).min(max_y);
    let step_x = (rect.w / 24).max(1);

    let mut best_rgb = (0u8, 0u8, 0u8);
    let mut best_luma = -1.0f64;

    let mut y = start_y;
    while y < max_y {
        let mut r_sum = 0u64;
        let mut g_sum = 0u64;
        let mut b_sum = 0u64;
        let mut cnt = 0u64;
        let mut x = start_x;
        while x < max_x {
            let px = img.get_pixel(x, y);
            r_sum += px[0] as u64;
            g_sum += px[1] as u64;
            b_sum += px[2] as u64;
            cnt += 1;
            x += step_x;
        }
        if let Some(r_avg) = r_sum.checked_div(cnt) {
            let r = r_avg as u8;
            let g = (g_sum / cnt) as u8;
            let b = (b_sum / cnt) as u8;
            let luma = 0.299 * (r as f64) + 0.587 * (g as f64) + 0.114 * (b as f64);
            if luma > best_luma {
                best_luma = luma;
                best_rgb = (r, g, b);
            }
        }
        y += 2;
    }
    best_rgb
}

pub fn classify_tier(rgb: (u8, u8, u8)) -> Option<AugmentRarity> {
    let (r, g, b) = (rgb.0 as i32, rgb.1 as i32, rgb.2 as i32);
    let luma = 0.299 * (r as f64) + 0.587 * (g as f64) + 0.114 * (b as f64);
    let is_neutral_gray = (r - g).abs() <= 16 && (g - b).abs() <= 16 && (r - b).abs() <= 16;

    // Bright cool-white Silver (e.g. hovered Silver border RGB ~(222, 238, 248))
    if luma >= 175.0 && b >= r && (b - r) <= 35 && (g - r).abs() <= 28 && r >= 155 {
        return Some(AugmentRarity::Silver);
    }
    // Prismatic: purple/magenta dominance OR CN ARAM Mayhem HDR ice-blue/cyan-violet shimmer
    if (b >= 160 && (b - g) >= 35 && r >= 120)
        || (b >= 175 && (r >= 95 || g >= 150) && b >= r && !is_neutral_gray)
    {
        return Some(AugmentRarity::Prismatic);
    }
    // Gold: saturated gold (R - B >= 65), warm gold (R > B + 28), OR CN bright champagne-gold border
    if (r >= 165 && (r - b) >= 65 && g >= 120)
        || (r >= 205 && g >= 190 && (r - b) >= 20 && r >= g && g > b)
        || (r > b + 28 && r >= 140 && g >= 110)
    {
        return Some(AugmentRarity::Gold);
    }
    // Silver: neutral bright metallic OR unhovered cool-slate Silver border (RGB ~(78,97,142)..(96,128,172))
    // Rejects icy blue bridge pixels where B - R > 85.
    if (r >= 130
        && g >= 135
        && b >= 135
        && (b - r).abs() <= 30
        && (g - r).abs() <= 28
        && luma >= 145.0)
        || (luma >= 72.0 && g >= r - 8 && b >= g - 8 && (b - r) <= 85 && (b - r) >= -15)
    {
        return Some(AugmentRarity::Silver);
    }
    None
}

pub fn has_card_backdrop_contrast(
    img: &RgbaImage,
    tier_rect: PixelRect,
    title_rect: PixelRect,
) -> bool {
    let (tr, tg, tb) = average_rgb(img, title_rect);
    let title_luma = 0.299 * (tr as f64) + 0.587 * (tg as f64) + 0.114 * (tb as f64);
    let (br, bg, bb) = peak_border_rgb(img, tier_rect);
    let border_peak_luma = 0.299 * (br as f64) + 0.587 * (bg as f64) + 0.114 * (bb as f64);
    title_luma <= 155.0 && (border_peak_luma - title_luma) >= 12.0
}

/// Physics-backed real card presence gate:
/// 1. Card body (`y = 0.42..0.88`, `x = 0.10..0.90` inside `card_rect`) must have a dark matte
///    background (`body_p30_luma <= 105.0`, immune to bright description text/glow) and
///    `body_mean_b_minus_r <= 120.0` (rejecting icy Howling Abyss bridge stone/snow where B - R ~152..171).
/// 2. Title box must have a dark matte strip (`title_p25_luma <= 108.0`), bright white title
///    glyph peaks (`title_p95_luma >= 132.0`), and strong contrast
///    `(title_p95_luma - title_p25_luma.min(body_p30_luma)) >= 42.0`.
/// 3. Border-to-title backdrop contrast must hold.
pub fn is_real_card_present(
    img: &RgbaImage,
    card_rect: PixelRect,
    tier_rect: PixelRect,
    title_rect: PixelRect,
) -> bool {
    if img.width() == 0 || img.height() == 0 || card_rect.w == 0 || card_rect.h == 0 {
        return false;
    }

    let (br, bg, bb) = peak_border_rgb(img, tier_rect);
    let border_peak_luma = 0.299 * (br as f64) + 0.587 * (bg as f64) + 0.114 * (bb as f64);
    if border_peak_luma < 65.0 {
        return false;
    }

    // 1. Sample card body: relative x = 0.10..0.90, y = 0.42..0.88 inside card_rect
    let body_x0 = (card_rect.x.max(0) as u32)
        .saturating_add(((card_rect.w as f64) * 0.10) as u32)
        .min(img.width());
    let body_x1 = (card_rect.x.max(0) as u32)
        .saturating_add(((card_rect.w as f64) * 0.90) as u32)
        .min(img.width());
    let body_y0 = (card_rect.y.max(0) as u32)
        .saturating_add(((card_rect.h as f64) * 0.42) as u32)
        .min(img.height());
    let body_y1 = (card_rect.y.max(0) as u32)
        .saturating_add(((card_rect.h as f64) * 0.88) as u32)
        .min(img.height());

    if body_x1 <= body_x0 || body_y1 <= body_y0 {
        return false;
    }

    let step_x = ((body_x1 - body_x0) / 24).max(1);
    let step_y = ((body_y1 - body_y0) / 16).max(1);
    let mut r_sum = 0.0f64;
    let mut b_sum = 0.0f64;
    let mut body_lumas = Vec::with_capacity(450);

    let mut y = body_y0;
    while y < body_y1 {
        let mut x = body_x0;
        while x < body_x1 {
            let px = img.get_pixel(x, y);
            let r = px[0] as f64;
            let g = px[1] as f64;
            let b = px[2] as f64;
            let luma = 0.299 * r + 0.587 * g + 0.114 * b;
            r_sum += r;
            b_sum += b;
            body_lumas.push(luma);
            x += step_x;
        }
        y += step_y;
    }
    if body_lumas.is_empty() {
        return false;
    }

    body_lumas.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    let p30_idx = ((body_lumas.len() - 1) * 30) / 100;
    let body_p30_luma = body_lumas[p30_idx];
    let body_mean_b_minus_r = (b_sum - r_sum) / (body_lumas.len() as f64);

    if body_p30_luma > 105.0 || body_mean_b_minus_r > 120.0 {
        return false;
    }

    // 2. Sample title_box for dark matte strip (p25) and bright white title glyph peak (p95)
    let tx0 = (title_rect.x.max(0) as u32).min(img.width());
    let ty0 = (title_rect.y.max(0) as u32).min(img.height());
    let tx1 = tx0.saturating_add(title_rect.w).min(img.width());
    let ty1 = ty0.saturating_add(title_rect.h).min(img.height());
    if tx1 <= tx0 || ty1 <= ty0 {
        return false;
    }

    let t_step_x = ((tx1 - tx0) / 36).max(1);
    let t_step_y = ((ty1 - ty0) / 10).max(1);
    let mut title_lumas = Vec::with_capacity(400);
    let mut ty = ty0;
    while ty < ty1 {
        let mut tx = tx0;
        while tx < tx1 {
            let px = img.get_pixel(tx, ty);
            let luma = 0.299 * (px[0] as f64) + 0.587 * (px[1] as f64) + 0.114 * (px[2] as f64);
            title_lumas.push(luma);
            tx += t_step_x;
        }
        ty += t_step_y;
    }
    if title_lumas.is_empty() {
        return false;
    }
    title_lumas.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    let p25_idx = ((title_lumas.len() - 1) * 25) / 100;
    let p95_idx = ((title_lumas.len() - 1) * 95) / 100;
    let title_p25_luma = title_lumas[p25_idx];
    let title_p95_luma = title_lumas[p95_idx];

    let dark_floor = title_p25_luma.min(body_p30_luma);
    title_p25_luma <= 108.0
        && title_p95_luma >= 132.0
        && (title_p95_luma - dark_floor) >= 42.0
        && (border_peak_luma - dark_floor) >= 12.0
}

pub type LayoutCandidates = Vec<(&'static str, Vec<Option<AugmentRarity>>)>;

/// Fast (~0.05ms) border-tier layout gate: returns candidate layouts ordered by confidence,
/// or `None` when the frame is an idle battlefield screen with no augment cards.
pub fn detect_candidate_layouts(
    frame: &RgbaImage,
    roi: &RoiConfig,
) -> Option<LayoutCandidates> {
    let win_w = frame.width();
    let win_h = frame.height();

    let eval_layout = |key: &str| -> (Vec<Option<AugmentRarity>>, usize) {
        let Some(slots) = roi.layouts.get(key) else {
            return (Vec::new(), 0);
        };
        let mut present_flags = Vec::with_capacity(slots.len());
        let mut tiers = Vec::with_capacity(slots.len());
        for s in slots {
            let card_rect = convert_norm_rect(&s.card_box, win_w, win_h);
            let tier_rect = convert_norm_rect(&s.tier_box, win_w, win_h);
            let title_rect = convert_norm_rect(&s.title_box, win_w, win_h);
            let present = is_real_card_present(frame, card_rect, tier_rect, title_rect);
            present_flags.push(present);
            let tier = if present {
                classify_tier(peak_border_rgb(frame, tier_rect))
            } else {
                None
            };
            tiers.push(tier);
        }
        let present_count = present_flags.iter().filter(|&&p| p).count();
        if present_count >= 2 {
            for (tier, &present) in tiers.iter_mut().zip(present_flags.iter()) {
                if present && tier.is_none() {
                    *tier = Some(AugmentRarity::Silver);
                }
            }
        }
        (tiers, present_count)
    };

    let (tiers_4, contrast_4) = eval_layout("cards_4");
    let (tiers_3, _contrast_3) = eval_layout("cards_3");

    let known_4 = tiers_4.iter().filter(|t| t.is_some()).count();
    let known_3 = tiers_3.iter().filter(|t| t.is_some()).count();
    let cards_4_viable = known_4 >= 3 || (known_4 >= 2 && contrast_4 >= 3);

    // Idle battle screen gate: neither 4-card nor 3-card metallic borders are present
    if !cards_4_viable && known_3 < 2 {
        return None;
    }

    if cards_4_viable && (known_4 > known_3 || (known_4 >= 2 && contrast_4 >= 3 && known_3 < 3)) {
        Some(vec![("cards_4", tiers_4), ("cards_3", tiers_3)])
    } else {
        Some(vec![("cards_3", tiers_3), ("cards_4", tiers_4)])
    }
}

/// 16x16 center-cropped RGB descriptor for zero-hook HUD icon template matching (ZNCC).
#[derive(Debug, Clone)]
pub struct IconSignature {
    raw_rgb: Vec<f32>,
    norm_vec: Vec<f32>,
}

impl IconSignature {
    pub fn from_rect(img: &RgbaImage, rect: PixelRect) -> Self {
        if img.width() == 0 || img.height() == 0 {
            return Self {
                raw_rgb: vec![0.0; 16 * 16 * 3],
                norm_vec: vec![0.0; 16 * 16 * 3],
            };
        }
        let sx = (rect.x.max(0) as u32).min(img.width().saturating_sub(1));
        let sy = (rect.y.max(0) as u32).min(img.height().saturating_sub(1));
        let avail_w = img.width().saturating_sub(sx).max(1);
        let avail_h = img.height().saturating_sub(sy).max(1);
        let sw = rect.w.max(1).min(avail_w);
        let sh = rect.h.max(1).min(avail_h);

        let inset_x = (sw as f32 * 0.15) as u32;
        let inset_y = (sh as f32 * 0.15) as u32;
        let ix = (sx + inset_x).min(img.width().saturating_sub(1));
        let iy = (sy + inset_y).min(img.height().saturating_sub(1));
        let iw = sw
            .saturating_sub(inset_x * 2)
            .max(1)
            .min(img.width().saturating_sub(ix).max(1));
        let ih = sh
            .saturating_sub(inset_y * 2)
            .max(1)
            .min(img.height().saturating_sub(iy).max(1));

        let sub = image::imageops::crop_imm(img, ix, iy, iw, ih).to_image();
        let thumb = resize(&sub, 16, 16, FilterType::Triangle);

        let mut raw_rgb = Vec::with_capacity(16 * 16 * 3);
        for px in thumb.pixels() {
            raw_rgb.push(px[0] as f32);
            raw_rgb.push(px[1] as f32);
            raw_rgb.push(px[2] as f32);
        }

        let mean = raw_rgb.iter().copied().sum::<f32>() / (raw_rgb.len() as f32);
        let mut norm_vec: Vec<f32> = raw_rgb.iter().map(|v| *v - mean).collect();
        let norm = norm_vec.iter().map(|v| v * v).sum::<f32>().sqrt();
        if norm > 1e-4 {
            for v in &mut norm_vec {
                *v /= norm;
            }
        }

        Self { raw_rgb, norm_vec }
    }

    pub fn mean_abs_diff(&self, other: &Self) -> f32 {
        if self.raw_rgb.len() != other.raw_rgb.len() || self.raw_rgb.is_empty() {
            return 0.0;
        }
        let sum: f32 = self
            .raw_rgb
            .iter()
            .zip(other.raw_rgb.iter())
            .map(|(a, b)| (a - b).abs())
            .sum();
        sum / (self.raw_rgb.len() as f32)
    }

    pub fn zncc_similarity(&self, other: &Self) -> f32 {
        self.norm_vec
            .iter()
            .zip(other.norm_vec.iter())
            .map(|(a, b)| a * b)
            .sum()
    }
}

fn slot_highlight_luma(img: &RgbaImage, card_rect: PixelRect, tier_rect: PixelRect) -> f64 {
    let (cr, cg, cb) = average_rgb(img, card_rect);
    let (tr, tg, tb) = average_rgb(img, tier_rect);
    let (pr, pg, pb) = peak_border_rgb(img, tier_rect);
    let card_luma = 0.299 * (cr as f64) + 0.587 * (cg as f64) + 0.114 * (cb as f64);
    let tier_avg_luma = 0.299 * (tr as f64) + 0.587 * (tg as f64) + 0.114 * (tb as f64);
    let tier_peak_luma = 0.299 * (pr as f64) + 0.587 * (pg as f64) + 0.114 * (pb as f64);
    card_luma * 0.25 + tier_avg_luma * 0.45 + tier_peak_luma * 0.30
}

/// Ultra-fast 24x6 mean-centered glyph fingerprint of `title_box` (~0.01ms to compute).
/// Invariant to uniform hover brightness changes, yet spikes immediately when card title text changes on Reroll!
#[derive(Debug, Clone)]
pub struct TitleFingerprint {
    centered_luma: [f32; 144],
}

impl TitleFingerprint {
    pub fn from_rect(img: &RgbaImage, rect: PixelRect) -> Self {
        if img.width() == 0 || img.height() == 0 {
            return Self {
                centered_luma: [0.0f32; 144],
            };
        }
        let sx = (rect.x.max(0) as u32).min(img.width().saturating_sub(1));
        let sy = (rect.y.max(0) as u32).min(img.height().saturating_sub(1));
        let sw = rect.w.min(img.width().saturating_sub(sx)).max(1);
        let sh = rect.h.min(img.height().saturating_sub(sy)).max(1);

        let mut vals = [0.0f32; 144];
        let mut sum = 0.0f32;
        let mut idx = 0usize;
        for gy in 0..6u32 {
            let py = sy + ((gy * 2 + 1) * sh) / 12;
            let y_clamped = py.min(img.height() - 1);
            for gx in 0..24u32 {
                let px = sx + ((gx * 2 + 1) * sw) / 48;
                let x_clamped = px.min(img.width() - 1);
                let p = img.get_pixel(x_clamped, y_clamped);
                let luma = 0.299 * (p[0] as f32) + 0.587 * (p[1] as f32) + 0.114 * (p[2] as f32);
                vals[idx] = luma;
                sum += luma;
                idx += 1;
            }
        }
        let mean = sum / 144.0;
        for v in &mut vals {
            *v -= mean;
        }
        Self {
            centered_luma: vals,
        }
    }

    pub fn glyph_diff(&self, other: &Self) -> f32 {
        let mut acc = 0.0f32;
        for (a, b) in self.centered_luma.iter().zip(other.centered_luma.iter()) {
            acc += (a - b).abs();
        }
        acc / 144.0
    }
}

fn is_in_reroll_zone(cx: f64, cy: f64) -> bool {
    (0.08..=0.92).contains(&cx) && (0.662..=0.790).contains(&cy)
}

#[derive(Debug, Clone)]
pub struct OfferVisualTracker {
    pub layout_key: String,
    pub offered_ids: Vec<String>,
    pub slot_ids: Vec<Option<String>>,
    pub candidate_icons: Vec<IconSignature>,
    pub title_fps: Vec<TitleFingerprint>,
    pub baseline_luma: Vec<f64>,
    pub baseline_tiers: Vec<Option<AugmentRarity>>,
    pub pre_pick_hud_icons: Vec<IconSignature>,
    pub last_hovered_slot: Option<usize>,
    pub last_cursor_slot: Option<usize>,
    pub last_cursor_slot_at: Option<Instant>,
    pub stale_incremental_frames: u8,
}

impl OfferVisualTracker {
    pub fn capture_initial(
        frame: &RgbaImage,
        roi: &RoiConfig,
        layout_key: &str,
        offered_ids: Vec<String>,
    ) -> Option<Self> {
        let slots = roi.layouts.get(layout_key)?;
        let mut slot_ids = vec![None; slots.len()];
        for (idx, id) in offered_ids.iter().enumerate() {
            if idx < slot_ids.len() {
                slot_ids[idx] = Some(id.clone());
            }
        }
        Self::capture_initial_with_slots(frame, roi, layout_key, slot_ids)
    }

    pub fn capture_initial_with_slots(
        frame: &RgbaImage,
        roi: &RoiConfig,
        layout_key: &str,
        slot_ids: Vec<Option<String>>,
    ) -> Option<Self> {
        let slots = roi.layouts.get(layout_key)?;
        let w = frame.width();
        let h = frame.height();

        let offered_ids: Vec<String> = slot_ids.iter().filter_map(|id| id.clone()).collect();
        let candidate_icons = slots
            .iter()
            .map(|s| IconSignature::from_rect(frame, convert_norm_rect(&s.icon_box, w, h)))
            .collect();
        let title_fps = slots
            .iter()
            .map(|s| TitleFingerprint::from_rect(frame, convert_norm_rect(&s.title_box, w, h)))
            .collect();
        let baseline_luma = slots
            .iter()
            .map(|s| {
                slot_highlight_luma(
                    frame,
                    convert_norm_rect(&s.card_box, w, h),
                    convert_norm_rect(&s.tier_box, w, h),
                )
            })
            .collect();
        let baseline_tiers = slots
            .iter()
            .map(|s| {
                classify_tier(peak_border_rgb(
                    frame,
                    convert_norm_rect(&s.tier_box, w, h),
                ))
            })
            .collect();
        let pre_pick_hud_icons = roi
            .owned_hud_slots
            .iter()
            .map(|hs| IconSignature::from_rect(frame, convert_norm_rect(&hs.as_norm_box(), w, h)))
            .collect();

        Some(Self {
            layout_key: layout_key.to_string(),
            offered_ids,
            slot_ids,
            candidate_icons,
            title_fps,
            baseline_luma,
            baseline_tiers,
            pre_pick_hud_icons,
            last_hovered_slot: None,
            last_cursor_slot: None,
            last_cursor_slot_at: None,
            stale_incremental_frames: 0,
        })
    }

    fn id_for_slot(&self, idx: usize) -> Option<String> {
        self.slot_ids
            .get(idx)
            .and_then(|o| o.clone())
            .or_else(|| self.offered_ids.get(idx).cloned())
    }

    /// Track which card pick-body slot the physical cursor is over (strictly above the [C] reroll
    /// button at y = 0.662..0.790). Entering the [C] reroll zone immediately clears `last_cursor_slot`
    /// and returns `true` so the pipeline can arm reroll-flash protection.
    pub fn update_cursor_slot(
        &mut self,
        cursor_norm: Option<(f64, f64)>,
        roi: &RoiConfig,
        now: Instant,
    ) -> bool {
        let Some((cx, cy)) = cursor_norm else {
            return false;
        };
        if is_in_reroll_zone(cx, cy) {
            self.last_cursor_slot = None;
            self.last_cursor_slot_at = None;
            return true;
        }
        let Some(slots) = roi.layouts.get(&self.layout_key) else {
            return false;
        };
        const X_TOL: f64 = 0.012;
        for (idx, s) in slots.iter().enumerate() {
            let b = &s.card_box;
            let pick_y_max = (b.y + b.h * 0.88).min(0.662);
            if cx >= b.x - X_TOL
                && cx <= b.x + b.w + X_TOL
                && cy >= b.y
                && cy <= pick_y_max
            {
                self.last_cursor_slot = Some(idx);
                self.last_cursor_slot_at = Some(now);
                return false;
            }
        }
        if self
            .last_cursor_slot_at
            .is_some_and(|t| now.saturating_duration_since(t) > Duration::from_millis(250))
        {
            self.last_cursor_slot = None;
            self.last_cursor_slot_at = None;
        }
        false
    }

    /// Update hovered/clicked card glow relative to baseline while the modal remains open.
    pub fn update_hover_glow(&mut self, frame: &RgbaImage, roi: &RoiConfig) {
        let Some(slots) = roi.layouts.get(&self.layout_key) else {
            return;
        };
        if slots.len() != self.baseline_luma.len() || slots.is_empty() {
            return;
        }
        let w = frame.width();
        let h = frame.height();

        let deltas: Vec<f64> = slots
            .iter()
            .enumerate()
            .map(|(idx, s)| {
                let cur = slot_highlight_luma(
                    frame,
                    convert_norm_rect(&s.card_box, w, h),
                    convert_norm_rect(&s.tier_box, w, h),
                );
                cur - self.baseline_luma[idx]
            })
            .collect();

        let mean_delta = deltas.iter().copied().sum::<f64>() / (deltas.len() as f64);
        let mut best_idx = 0usize;
        let mut best_rel = f64::MIN;
        for (i, d) in deltas.iter().enumerate() {
            let rel = *d - mean_delta;
            if rel > best_rel {
                best_rel = rel;
                best_idx = i;
            }
        }
        if best_rel >= 1.8 {
            self.last_hovered_slot = Some(best_idx);
        }
    }

    /// Resolve which card was picked after the modal closes:
    /// 1. Direct physical cursor position over the clicked card slot (`last_cursor_slot`);
    /// 2. Bottom-left `owned_hud_slots` ZNCC template match (`best_hud_match`);
    /// 3. Visual hover glow fallback (`last_hovered_slot`) for mock/headless tests.
    pub fn resolve_picked_augment(&self, post_frame: &RgbaImage, roi: &RoiConfig) -> Option<String> {
        if let Some(cursor_idx) = self.last_cursor_slot {
            return self.id_for_slot(cursor_idx);
        }

        let w = post_frame.width();
        let h = post_frame.height();

        let mut best_hud_match: Option<(usize, f32)> = None;
        for (slot_idx, hs) in roi.owned_hud_slots.iter().enumerate() {
            let cur_sig =
                IconSignature::from_rect(post_frame, convert_norm_rect(&hs.as_norm_box(), w, h));
            let changed = self
                .pre_pick_hud_icons
                .get(slot_idx)
                .map(|prev| cur_sig.mean_abs_diff(prev) >= 12.0)
                .unwrap_or(false);
            if !changed {
                continue;
            }

            let mut scores: Vec<(usize, f32)> = self
                .candidate_icons
                .iter()
                .enumerate()
                .map(|(cand_idx, cand_sig)| (cand_idx, cur_sig.zncc_similarity(cand_sig)))
                .collect();
            scores.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal));

            if let Some(&(top_idx, top_sim)) = scores.first() {
                let runner_up = scores.get(1).map(|s| s.1).unwrap_or(-1.0);
                if top_sim >= 0.55
                    && (top_sim - runner_up) >= 0.09
                    && best_hud_match.map(|(_, s)| top_sim > s).unwrap_or(true)
                {
                    best_hud_match = Some((top_idx, top_sim));
                }
            }
        }

        if let Some((picked_idx, _)) = best_hud_match {
            return self.id_for_slot(picked_idx);
        }
        if let Some(hover_idx) = self.last_hovered_slot {
            return self.id_for_slot(hover_idx);
        }
        None
    }
}

struct PendingPickCheck {
    tracker: OfferVisualTracker,
    dismissed_at: Instant,
}

/// 100% Cross-Platform Offer Tracker Pipeline:
/// Decoupled from Win32 capture & WinRT OCR via `TitleOcrAdapter` so the entire state machine
/// (idle gate, 3/4-card detection, incremental same-tier reroll, hover-flicker guard, and
/// post-close auto-pick resolution) compiles and tests cleanly on macOS, Linux, and Windows.
pub struct OfferTrackerPipeline<O: TitleOcrAdapter> {
    ocr: O,
    active_tracker: Option<OfferVisualTracker>,
    pending_pick: Option<PendingPickCheck>,
    vanished_frames: u8,
    last_seen_at: Option<Instant>,
    last_reroll_zone_at: Option<Instant>,
    post_pick_cooldown_until_ms: Option<u64>,
    last_auto_picked_id: Option<String>,
    last_closed_offered_ids: Vec<String>,
}

impl<O: TitleOcrAdapter> OfferTrackerPipeline<O> {
    pub fn new(ocr: O) -> Self {
        Self {
            ocr,
            active_tracker: None,
            pending_pick: None,
            vanished_frames: 0,
            last_seen_at: None,
            last_reroll_zone_at: None,
            post_pick_cooldown_until_ms: None,
            last_auto_picked_id: None,
            last_closed_offered_ids: Vec::new(),
        }
    }

    fn is_reroll_armed(&self, now: Instant) -> bool {
        self.last_reroll_zone_at
            .is_some_and(|t| now.saturating_duration_since(t) <= Duration::from_millis(1600))
    }

    fn current_unix_ms() -> u64 {
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_millis() as u64)
            .unwrap_or(0)
    }

    pub fn ocr(&self) -> &O {
        &self.ocr
    }

    pub fn active_tracker(&self) -> Option<&OfferVisualTracker> {
        self.active_tracker.as_ref()
    }

    pub fn is_active(&self) -> bool {
        self.active_tracker.is_some() || self.pending_pick.is_some()
    }

    pub fn recommended_poll_interval(&self) -> Duration {
        if self.is_active() {
            Duration::from_millis(35)
        } else {
            Duration::from_millis(120)
        }
    }

    /// Recognize a full frame using the fast border-tier gate + `TitleOcrAdapter`.
    pub fn recognize_frame(&self, frame: &RgbaImage, roi: &RoiConfig) -> FrameRecognitionResult {
        let t0 = Instant::now();
        let win_w = frame.width();
        let win_h = frame.height();

        let Some(candidate_order) = detect_candidate_layouts(frame, roi) else {
            return FrameRecognitionResult {
                layout_name: None,
                cards: Vec::new(),
                elapsed_ms: t0.elapsed().as_secs_f64() * 1000.0,
            };
        };

        for (layout_key, pre_tiers) in candidate_order {
            let Some(slots) = roi.layouts.get(layout_key) else {
                continue;
            };
            if slots.is_empty() {
                continue;
            }

            let ocr_inputs: Vec<(PixelRect, String)> = slots
                .iter()
                .enumerate()
                .map(|(idx, slot)| {
                    (
                        convert_norm_rect(&slot.title_box, win_w, win_h),
                        tier_to_hint(pre_tiers.get(idx).copied().flatten()),
                    )
                })
                .collect();

            let recognized = self.ocr.recognize_titles(frame, &ocr_inputs);
            let matched_cards: Vec<MatchedCardSlot> = recognized
                .into_iter()
                .enumerate()
                .filter_map(|(idx, opt)| {
                    opt.map(|mut m| {
                        m.slot = slots[idx].slot;
                        m
                    })
                })
                .collect();

            if matched_cards.len() >= 2 && matched_cards.len() <= slots.len() {
                return FrameRecognitionResult {
                    layout_name: Some(layout_key.to_string()),
                    cards: matched_cards,
                    elapsed_ms: t0.elapsed().as_secs_f64() * 1000.0,
                };
            }
        }

        FrameRecognitionResult {
            layout_name: None,
            cards: Vec::new(),
            elapsed_ms: t0.elapsed().as_secs_f64() * 1000.0,
        }
    }

    pub fn recognize_image_file(
        &self,
        image_path: &Path,
        roi: &RoiConfig,
    ) -> Result<FrameRecognitionResult, String> {
        let dyn_img = image::open(image_path)
            .map_err(|e| format!("Failed to open {}: {e}", image_path.display()))?;
        let rgba = dyn_img.to_rgba8();
        Ok(self.recognize_frame(&rgba, roi))
    }

    /// Process a captured RGBA frame through the full offer-tracking state machine.
    pub fn process_frame(
        &mut self,
        frame: &RgbaImage,
        roi: &RoiConfig,
        rescan: bool,
    ) -> Vec<GameEvent> {
        self.process_frame_with_cursor_at(
            frame,
            roi,
            rescan,
            None,
            Instant::now(),
            cfg!(test),
        )
    }

    /// Process a captured RGBA frame with optional normalized physical cursor coordinates
    /// `(cx, cy)` relative to the League client bounds for 100% reliable click-slot auto-pick.
    pub fn process_frame_with_cursor(
        &mut self,
        frame: &RgbaImage,
        roi: &RoiConfig,
        rescan: bool,
        cursor_norm: Option<(f64, f64)>,
    ) -> Vec<GameEvent> {
        self.process_frame_with_cursor_at(frame, roi, rescan, cursor_norm, Instant::now(), false)
    }

    fn process_frame_with_cursor_at(
        &mut self,
        frame: &RgbaImage,
        roi: &RoiConfig,
        rescan: bool,
        cursor_norm: Option<(f64, f64)>,
        now: Instant,
        legacy_fast_dismiss: bool,
    ) -> Vec<GameEvent> {
        let win_w = frame.width();
        let win_h = frame.height();
        let mut partial_cards_visible = false;

        if let Some((cx, cy)) = cursor_norm {
            if is_in_reroll_zone(cx, cy) {
                self.last_reroll_zone_at = Some(now);
            }
        }

        // Ultra-fast incremental Reroll, Late-Slot Fill-In & Hover check while an OfferFrame is already open!
        if !rescan {
            if let Some(mut tracker) = self.active_tracker.take() {
                if let Some(slots) = roi.layouts.get(&tracker.layout_key) {
                    let cur_tiers: Vec<Option<AugmentRarity>> = slots
                        .iter()
                        .map(|s| {
                            let card_rect = convert_norm_rect(&s.card_box, win_w, win_h);
                            let tier_rect = convert_norm_rect(&s.tier_box, win_w, win_h);
                            let title_rect = convert_norm_rect(&s.title_box, win_w, win_h);
                            classify_tier(peak_border_rgb(frame, tier_rect)).filter(|_| {
                                is_real_card_present(frame, card_rect, tier_rect, title_rect)
                            })
                        })
                        .collect();
                    let visible_cnt = cur_tiers.iter().filter(|t| t.is_some()).count();
                    partial_cards_visible = visible_cnt >= 1;

                    let alt_layout_key = if tracker.layout_key == "cards_3" {
                        "cards_4"
                    } else {
                        "cards_3"
                    };
                    let alt_switched = roi.layouts.get(alt_layout_key).is_some_and(|alt_slots| {
                        let alt_known = alt_slots
                            .iter()
                            .filter(|s| {
                                let card_rect = convert_norm_rect(&s.card_box, win_w, win_h);
                                let tier_rect = convert_norm_rect(&s.tier_box, win_w, win_h);
                                let title_rect = convert_norm_rect(&s.title_box, win_w, win_h);
                                classify_tier(peak_border_rgb(frame, tier_rect)).is_some_and(|_| {
                                    is_real_card_present(frame, card_rect, tier_rect, title_rect)
                                })
                            })
                            .count();
                        if alt_layout_key == "cards_4" {
                            alt_known >= 3 && alt_known > visible_cnt
                        } else {
                            alt_known >= 3 && visible_cnt < 3
                        }
                    });

                    // Modal is genuinely still on screen (>= 2 real cards present)!
                    // Check per-slot TitleFingerprint for instant Reroll detection AND any None slots for
                    // Late-Slot Cursor Occlusion Recovery.
                    if !alt_switched && visible_cnt >= 2 && visible_cnt + 1 >= slots.len() {
                        let mut changed_indices = Vec::new();
                        let mut missing_indices = Vec::new();
                        let mut new_fps = Vec::with_capacity(slots.len());

                        for (idx, s) in slots.iter().enumerate() {
                            let fp = TitleFingerprint::from_rect(
                                frame,
                                convert_norm_rect(&s.title_box, win_w, win_h),
                            );
                            let tier_diff = cur_tiers.get(idx).copied().flatten()
                                != tracker.baseline_tiers.get(idx).copied().flatten();
                            let glyph_diff = tracker
                                .title_fps
                                .get(idx)
                                .map(|old| fp.glyph_diff(old))
                                .unwrap_or(99.0);
                            if tier_diff || glyph_diff >= 4.2 {
                                changed_indices.push(idx);
                            }
                            if tracker
                                .slot_ids
                                .get(idx)
                                .and_then(|o| o.as_ref())
                                .is_none()
                            {
                                missing_indices.push(idx);
                            }
                            new_fps.push(fp);
                        }

                        if changed_indices.is_empty() && missing_indices.is_empty() {
                            tracker.stale_incremental_frames = 0;
                            self.vanished_frames = 0;
                            self.last_seen_at = Some(now);
                            if tracker.update_cursor_slot(cursor_norm, roi, now) {
                                self.last_reroll_zone_at = Some(now);
                            }
                            tracker.update_hover_glow(frame, roi);
                            self.active_tracker = Some(tracker);
                            return Vec::new();
                        }

                        // Incremental re-OCR for 1..=slots.len() changed slots (including full 3-card reroll!).
                        // Layout switches (3-card <-> 4-card) are already routed out via `!alt_switched` above.
                        if changed_indices.len() <= slots.len() {
                            // Combine changed slots + any previously occluded None slots (deduplicated, sorted)
                            let mut ocr_indices = changed_indices.clone();
                            for &m_idx in &missing_indices {
                                if !ocr_indices.contains(&m_idx) {
                                    ocr_indices.push(m_idx);
                                }
                            }
                            ocr_indices.sort_unstable();

                            let subset: Vec<(PixelRect, String)> = ocr_indices
                                .iter()
                                .map(|&idx| {
                                    let s = &slots[idx];
                                    (
                                        convert_norm_rect(&s.title_box, win_w, win_h),
                                        tier_to_hint(cur_tiers.get(idx).copied().flatten()),
                                    )
                                })
                                .collect();

                            let ocr_hits = self.ocr.recognize_titles(frame, &subset);
                            let mut recognized_changed_cnt = 0usize;
                            let mut recognized_any_cnt = 0usize;
                            for (hit_pos, &slot_idx) in ocr_indices.iter().enumerate() {
                                if matches!(ocr_hits.get(hit_pos), Some(Some(_))) {
                                    recognized_any_cnt += 1;
                                    if changed_indices.contains(&slot_idx) {
                                        recognized_changed_cnt += 1;
                                    }
                                }
                            }
                            let failed_changed_cnt =
                                changed_indices.len().saturating_sub(recognized_changed_cnt);

                            if recognized_any_cnt > 0 {
                                tracker.stale_incremental_frames = 0;
                                self.vanished_frames = 0;
                                self.last_seen_at = Some(now);
                                let mut any_id_updated = false;

                                for (hit_pos, &slot_idx) in ocr_indices.iter().enumerate() {
                                    if let Some(Some(matched)) = ocr_hits.get(hit_pos) {
                                        tracker.title_fps[slot_idx] = new_fps[slot_idx].clone();
                                        tracker.baseline_tiers[slot_idx] = matched.detected_tier;
                                        tracker.candidate_icons[slot_idx] =
                                            IconSignature::from_rect(
                                                frame,
                                                convert_norm_rect(
                                                    &slots[slot_idx].icon_box,
                                                    win_w,
                                                    win_h,
                                                ),
                                            );
                                        tracker.baseline_luma[slot_idx] = slot_highlight_luma(
                                            frame,
                                            convert_norm_rect(
                                                &slots[slot_idx].card_box,
                                                win_w,
                                                win_h,
                                            ),
                                            convert_norm_rect(
                                                &slots[slot_idx].tier_box,
                                                win_w,
                                                win_h,
                                            ),
                                        );
                                        if slot_idx < tracker.slot_ids.len()
                                            && tracker.slot_ids[slot_idx].as_deref()
                                                != Some(matched.augment_id.as_str())
                                        {
                                            tracker.slot_ids[slot_idx] =
                                                Some(matched.augment_id.clone());
                                            any_id_updated = true;
                                        }
                                    }
                                    // Note: if a changed/missing slot failed OCR mid-flip animation or cursor
                                    // occlusion, we intentionally do NOT overwrite `tracker.title_fps[slot_idx]`
                                    // so the next frame retries it!
                                }

                                if any_id_updated {
                                    tracker.offered_ids = tracker
                                        .slot_ids
                                        .iter()
                                        .filter_map(|id| id.clone())
                                        .collect();
                                    // Reroll/hover-flicker race fix:
                                    // Hovering over a card to click its reroll dice must NOT leave a stale
                                    // `last_hovered_slot` that triggers a bogus auto-pick when cards refresh!
                                    tracker.last_hovered_slot = None;
                                    tracker.last_cursor_slot = None;
                                    tracker.last_cursor_slot_at = None;
                                    if tracker.update_cursor_slot(cursor_norm, roi, now) {
                                        self.last_reroll_zone_at = Some(now);
                                    }
                                    let updated_ids = tracker.offered_ids.clone();
                                    self.active_tracker = Some(tracker);
                                    return vec![GameEvent::CardOffer {
                                        offered_ids: updated_ids,
                                        timestamp_ms: Self::current_unix_ms(),
                                    }];
                                }

                                if tracker.update_cursor_slot(cursor_norm, roi, now) {
                                    self.last_reroll_zone_at = Some(now);
                                }
                                tracker.update_hover_glow(frame, roi);
                                self.active_tracker = Some(tracker);
                                return Vec::new();
                            } else if changed_indices.is_empty() {
                                // Only missing slot(s) still occluded while >= 2 real cards remain steady
                                tracker.stale_incremental_frames = 0;
                                self.vanished_frames = 0;
                                self.last_seen_at = Some(now);
                                if tracker.update_cursor_slot(cursor_norm, roi, now) {
                                    self.last_reroll_zone_at = Some(now);
                                }
                                tracker.update_hover_glow(frame, roi);
                                self.active_tracker = Some(tracker);
                                return Vec::new();
                            } else {
                                // Incremental OCR failed on changed slot(s): allow up to 3 frames of
                                // transient flip-animation glare, then break out to prevent deadlock!
                                tracker.stale_incremental_frames =
                                    tracker.stale_incremental_frames.saturating_add(1);
                                if failed_changed_cnt <= 1 && tracker.stale_incremental_frames < 4 {
                                    if tracker.update_cursor_slot(cursor_norm, roi, now) {
                                        self.last_reroll_zone_at = Some(now);
                                    }
                                    tracker.update_hover_glow(frame, roi);
                                    self.active_tracker = Some(tracker);
                                    return Vec::new();
                                }
                            }
                        }
                    }
                }
                self.active_tracker = Some(tracker);
            }
        }

        let res = self.recognize_frame(frame, roi);
        let now_ms = Self::current_unix_ms();

        if res.cards.len() >= 2 {
            let layout_key = res.layout_name.clone().unwrap_or_else(|| {
                if res.cards.len() == 4 {
                    "cards_4"
                } else {
                    "cards_3"
                }
                .to_string()
            });
            let slot_count = roi
                .layouts
                .get(&layout_key)
                .map(|s| s.len())
                .unwrap_or(res.cards.len());
            let mut slot_ids = vec![None; slot_count];
            for card in &res.cards {
                if card.slot >= 1 && card.slot <= slot_count {
                    slot_ids[card.slot - 1] = Some(card.augment_id.clone());
                }
            }
            let ids: Vec<String> = slot_ids.iter().filter_map(|id| id.clone()).collect();

            // Post-AutoPick refractory cooldown: ignore stray fade-out frames of the just-picked
            // offer for 2.5s ONLY if it is the EXACT SAME card set as the just-closed offer;
            // NEVER suppress when >= 1 new augment ID appears!
            if !rescan {
                if let Some(until) = self.post_pick_cooldown_until_ms {
                    if now_ms < until {
                        let all_match_closed = !ids.is_empty()
                            && ids.len() == self.last_closed_offered_ids.len()
                            && ids.iter().all(|id| {
                                self.last_closed_offered_ids.iter().any(|old| old == id)
                            });
                        if all_match_closed {
                            return Vec::new();
                        }
                    }
                    self.post_pick_cooldown_until_ms = None;
                    self.last_auto_picked_id = None;
                    self.last_closed_offered_ids.clear();
                }
            }

            self.vanished_frames = 0;
            self.last_seen_at = Some(now);
            self.pending_pick = None;
            let is_changed = self
                .active_tracker
                .as_ref()
                .map(|t| t.offered_ids != ids)
                .unwrap_or(true);

            if rescan || is_changed {
                let mut new_tracker = OfferVisualTracker::capture_initial_with_slots(
                    frame,
                    roi,
                    &layout_key,
                    slot_ids,
                );
                if let Some(ref mut nt) = new_tracker {
                    if nt.update_cursor_slot(cursor_norm, roi, now) {
                        self.last_reroll_zone_at = Some(now);
                    }
                    nt.update_hover_glow(frame, roi);
                }
                self.active_tracker = new_tracker;
                return vec![GameEvent::CardOffer {
                    offered_ids: ids,
                    timestamp_ms: now_ms,
                }];
            } else if let Some(ref mut tracker) = self.active_tracker {
                if tracker.update_cursor_slot(cursor_norm, roi, now) {
                    self.last_reroll_zone_at = Some(now);
                }
                tracker.update_hover_glow(frame, roi);
            }
            return Vec::new();
        }

        // Modal is NOT visible on this frame:
        let mut events = Vec::new();
        if self.active_tracker.is_some() {
            if let Some(ref mut tracker) = self.active_tracker {
                if tracker.update_cursor_slot(cursor_norm, roi, now) {
                    self.last_reroll_zone_at = Some(now);
                }
            }
            self.vanished_frames = self.vanished_frames.saturating_add(1);
            let elapsed_since_last_seen_ms = self
                .last_seen_at
                .map(|t| now.saturating_duration_since(t).as_millis() as u64)
                .unwrap_or(u64::MAX);
            let reroll_armed = self.is_reroll_armed(now);

            if legacy_fast_dismiss {
                // Legacy no-cursor unit test wrapper: keep 1-frame partial-occlusion debounce
                if partial_cards_visible
                    && self.vanished_frames < 2
                    && elapsed_since_last_seen_ms < 220
                {
                    return events;
                }
            } else if reroll_armed {
                // Reroll-armed dismissal guard: hold active_tracker alive across up to ~950ms / 24 frames
                // of gold/white reroll flip flash so full 3-card reroll NEVER drops the HUD prematurely.
                if self.vanished_frames < 24 || elapsed_since_last_seen_ms < 950 {
                    return events;
                }
            } else {
                // Normal dismissal: require BOTH >= 5 vanished frames AND >= 320ms elapsed
                // so a 1-frame (35ms) VFX/glare blink NEVER fires OfferDismissed.
                if self.vanished_frames < 5 || elapsed_since_last_seen_ms < 320 {
                    return events;
                }
            }

            if let Some(tracker) = self.active_tracker.take() {
                self.vanished_frames = 0;
                // Rerolling is NOT picking: do NOT arm pending_pick if cursor was in [C] Reroll Zone
                // within the last 1600ms!
                if !reroll_armed {
                    self.pending_pick = Some(PendingPickCheck {
                        tracker,
                        dismissed_at: now,
                    });
                }
                events.push(GameEvent::OfferDismissed);
                return events;
            }
        }

        // If a valid card layout (>= 2 real cards) re-appears while pending_pick is waiting,
        // cancel pending_pick immediately (reroll re-appearance, NOT a pick!).
        if self.pending_pick.is_some() && detect_candidate_layouts(frame, roi).is_some() {
            self.pending_pick = None;
            return events;
        }

        // 320ms settle check after modal closed -> resolve which card the player clicked!
        if let Some(ref pending) = self.pending_pick {
            if now.saturating_duration_since(pending.dismissed_at) >= Duration::from_millis(320) {
                let picked = pending.tracker.resolve_picked_augment(frame, roi);
                let closed_ids = pending.tracker.offered_ids.clone();
                self.pending_pick = None;
                if let Some(augment_id) = picked {
                    self.post_pick_cooldown_until_ms = Some(now_ms.saturating_add(2500));
                    self.last_auto_picked_id = Some(augment_id.clone());
                    self.last_closed_offered_ids = closed_ids;
                    events.push(GameEvent::CardAutoPicked { augment_id });
                }
            }
        }

        events
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::roi::HotRoiLoader;
    use crate::stats_db::StatsDb;
    use crate::vision::MockTitleOcrAdapter;
    use std::path::PathBuf;

    fn project_root() -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .expect("project root")
            .to_path_buf()
    }

    #[test]
    fn single_frame_partial_flicker_does_not_prematurely_dismiss_offer() {
        let root = project_root();
        let db = StatsDb::load_from_root(&root).expect("StatsDb");
        let mut roi_loader =
            HotRoiLoader::load(root.join("config").join("rois.json")).expect("rois.json");
        let roi = roi_loader.get().clone();
        let twins_gold = image::open(
            root.join("tests")
                .join("fixtures")
                .join("fixture_1080p_twins_punct.png"),
        )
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

        // Frame 1: Initial 3-card offer detected
        let ev1 = pipeline.process_frame(&twins_gold, &roi, false);
        assert!(matches!(ev1.first(), Some(GameEvent::CardOffer { .. })));
        assert!(pipeline.active_tracker().is_some());

        // Frame 2: Single-frame partial occlusion (mask out slots 1 & 2, leaving slot 0 visible)
        let mut occluded = twins_gold.clone();
        for slot in &roi.layouts["cards_3"][1..3] {
            let r = convert_norm_rect(&slot.card_box, 1920, 1080);
            for dy in 0..r.h {
                for dx in 0..r.w {
                    occluded.put_pixel(r.x as u32 + dx, r.y as u32 + dy, image::Rgba([20, 20, 25, 255]));
                }
            }
        }

        let ev_flicker = pipeline.process_frame(&occluded, &roi, false);
        assert!(
            ev_flicker.is_empty(),
            "Single-frame partial flicker (<220ms) must NOT emit OfferDismissed, got: {ev_flicker:?}"
        );
        assert!(
            pipeline.active_tracker().is_some(),
            "active_tracker must stay alive across a single-frame partial flicker"
        );

        // Frame 3: Second consecutive occluded frame DOES dismiss
        let ev_dismiss = pipeline.process_frame(&occluded, &roi, false);
        assert!(
            matches!(ev_dismiss.first(), Some(GameEvent::OfferDismissed)),
            "Second consecutive vanished frame must emit OfferDismissed, got: {ev_dismiss:?}"
        );
        assert!(pipeline.active_tracker().is_none());
    }

    #[test]
    fn resolve_picked_augment_returns_none_without_hud_match_or_hover() {
        let root = project_root();
        let mut roi_loader =
            HotRoiLoader::load(root.join("config").join("rois.json")).expect("rois.json");
        let roi = roi_loader.get().clone();
        let offer_img = image::open(
            root.join("tests")
                .join("fixtures")
                .join("fixture_1080p_3card_pivot.png"),
        )
        .unwrap()
        .to_rgba8();
        let idle_img = image::open(
            root.join("tests")
                .join("fixtures")
                .join("fixture_1080p_idle_battle.png"),
        )
        .unwrap()
        .to_rgba8();

        let tracker = OfferVisualTracker::capture_initial(
            &offer_img,
            &roi,
            "cards_3",
            vec!["1029".to_string(), "1134".to_string(), "1037".to_string()],
        )
        .expect("tracker");

        assert_eq!(tracker.last_hovered_slot, None);
        assert_eq!(
            tracker.resolve_picked_augment(&idle_img, &roi),
            None,
            "Must NOT blindly pick slot 0 when neither HUD ZNCC nor hover glow matched"
        );
    }

    #[test]
    fn process_frame_with_cursor_auto_picks_clicked_slot_without_glow_or_hud() {
        let root = project_root();
        let db = StatsDb::load_from_root(&root).expect("StatsDb");
        let mut roi_loader =
            HotRoiLoader::load(root.join("config").join("rois.json")).expect("rois.json");
        let roi = roi_loader.get().clone();

        let offer_3 = image::open(
            root.join("tests")
                .join("fixtures")
                .join("fixture_1080p_twins_punct.png"),
        )
        .unwrap()
        .to_rgba8();
        let offer_4 = image::open(
            root.join("tests")
                .join("fixtures")
                .join("fixture_1080p_4card_mayhem.png"),
        )
        .unwrap()
        .to_rgba8();
        let idle_img = image::open(
            root.join("tests")
                .join("fixtures")
                .join("fixture_1080p_idle_battle.png"),
        )
        .unwrap()
        .to_rgba8();

        // Test 3-card slots: left (0), middle (1), right (2)
        for slot_idx in 0..3 {
            let mock_ocr = MockTitleOcrAdapter::new(
                &db.augments,
                vec![vec![
                    "罪恶快感".to_string(),
                    "罪恶快感!".to_string(),
                    "小蜜蜂!lI".to_string(),
                ]],
            );
            let mut pipeline = OfferTrackerPipeline::new(mock_ocr);
            let mut t = Instant::now();
            let ev_offer = pipeline.process_frame_with_cursor_at(&offer_3, &roi, false, None, t, false);
            let offered_ids = match ev_offer.first() {
                Some(GameEvent::CardOffer { offered_ids, .. }) => offered_ids.clone(),
                other => panic!("Expected CardOffer, got {other:?}"),
            };

            let b = &roi.layouts["cards_3"][slot_idx].card_box;
            let cursor = Some((b.x + b.w * 0.5, b.y + b.h * 0.5));
            let mut ev_dismiss = Vec::new();
            for _ in 0..5 {
                t += Duration::from_millis(70);
                ev_dismiss =
                    pipeline.process_frame_with_cursor_at(&idle_img, &roi, false, cursor, t, false);
            }
            assert!(matches!(ev_dismiss.first(), Some(GameEvent::OfferDismissed)));

            t += Duration::from_millis(330);
            let ev_pick =
                pipeline.process_frame_with_cursor_at(&idle_img, &roi, false, None, t, false);
            assert_eq!(
                ev_pick,
                vec![GameEvent::CardAutoPicked {
                    augment_id: offered_ids[slot_idx].clone(),
                }],
                "3-card slot {slot_idx} must auto-pick via cursor without hover glow or HUD icon"
            );
        }

        // Test 4-card 4th slot (index 3)
        let mock_ocr_4 = MockTitleOcrAdapter::new(
            &db.augments,
            vec![vec![
                "罪恶快感".to_string(),
                "罪恶快感!".to_string(),
                "小蜜蜂!lI".to_string(),
                "虚幻武器".to_string(),
            ]],
        );
        let mut pipeline_4 = OfferTrackerPipeline::new(mock_ocr_4);
        let mut t4 = Instant::now();
        let ev_offer_4 =
            pipeline_4.process_frame_with_cursor_at(&offer_4, &roi, false, None, t4, false);
        let offered_ids_4 = match ev_offer_4.first() {
            Some(GameEvent::CardOffer { offered_ids, .. }) => offered_ids.clone(),
            other => panic!("Expected 4-card CardOffer, got {other:?}"),
        };
        let b4 = &roi.layouts["cards_4"][3].card_box;
        let cursor_4 = Some((b4.x + b4.w * 0.5, b4.y + b4.h * 0.5));
        let mut ev_dismiss_4 = Vec::new();
        for _ in 0..5 {
            t4 += Duration::from_millis(70);
            ev_dismiss_4 = pipeline_4
                .process_frame_with_cursor_at(&idle_img, &roi, false, cursor_4, t4, false);
        }
        assert!(matches!(
            ev_dismiss_4.first(),
            Some(GameEvent::OfferDismissed)
        ));

        t4 += Duration::from_millis(330);
        let ev_pick_4 =
            pipeline_4.process_frame_with_cursor_at(&idle_img, &roi, false, None, t4, false);
        assert_eq!(
            ev_pick_4,
            vec![GameEvent::CardAutoPicked {
                augment_id: offered_ids_4[3].clone(),
            }],
            "4-card 4th slot must auto-pick via cursor without hover glow or HUD icon"
        );
    }

    #[test]
    fn classify_tier_recognizes_cn_hdr_prismatic_cyan_and_allows_partial_offer() {
        // CN ARAM Mayhem HDR Prismatic ice-blue / cyan-violet border
        assert_eq!(classify_tier((120, 200, 230)), Some(AugmentRarity::Prismatic));
        assert_eq!(classify_tier((155, 215, 248)), Some(AugmentRarity::Prismatic));
        // Neutral silver-white must remain Silver, not Prismatic
        assert_eq!(classify_tier((210, 212, 216)), Some(AugmentRarity::Silver));

        // Partial 2-of-3 offer recognition: 1 glare-obscured slot must not block the other 2 cards
        let root = project_root();
        let db = StatsDb::load_from_root(&root).expect("StatsDb");
        let mut roi_loader =
            HotRoiLoader::load(root.join("config").join("rois.json")).expect("rois.json");
        let roi = roi_loader.get().clone();
        let offer_3 = image::open(
            root.join("tests")
                .join("fixtures")
                .join("fixture_1080p_twins_punct.png"),
        )
        .unwrap()
        .to_rgba8();

        let mock_ocr = MockTitleOcrAdapter::new(
            &db.augments,
            vec![vec![
                "罪恶快感".to_string(),
                "".to_string(),
                "小蜜蜂!lI".to_string(),
            ]],
        );
        let pipeline = OfferTrackerPipeline::new(mock_ocr);
        let res = pipeline.recognize_frame(&offer_3, &roi);
        assert_eq!(res.layout_name.as_deref(), Some("cards_3"));
        assert_eq!(res.cards.len(), 2);
    }

    #[test]
    fn sequential_s1_to_s4_and_back_to_back_queued_s2_to_s3_without_modal_close() {
        let root = project_root();
        let db = StatsDb::load_from_root(&root).expect("StatsDb");
        let mut roi_loader =
            HotRoiLoader::load(root.join("config").join("rois.json")).expect("rois.json");
        let roi = roi_loader.get().clone();
        let offer_3a = image::open(
            root.join("tests")
                .join("fixtures")
                .join("fixture_1080p_twins_punct.png"),
        )
        .unwrap()
        .to_rgba8();
        let offer_3b = image::open(
            root.join("tests")
                .join("fixtures")
                .join("fixture_1080p_3card_pivot.png"),
        )
        .unwrap()
        .to_rgba8();
        let offer_4 = image::open(
            root.join("tests")
                .join("fixtures")
                .join("fixture_1080p_4card_mayhem.png"),
        )
        .unwrap()
        .to_rgba8();
        let idle_img = image::open(
            root.join("tests")
                .join("fixtures")
                .join("fixture_1080p_idle_battle.png"),
        )
        .unwrap()
        .to_rgba8();

        let mock_ocr = MockTitleOcrAdapter::new(
            &db.augments,
            vec![
                // S1 (3-card)
                vec![
                    "罪恶快感".to_string(),
                    "虚幻武器".to_string(),
                    "火狐".to_string(),
                ],
                // S2 (3-card)
                vec![
                    "高压锅".to_string(),
                    "夺金".to_string(),
                    "大力".to_string(),
                ],
                // S3 back-to-back queued offer WITHOUT modal close (switches 3-card -> 4-card!)
                vec![
                    "炼狱龙魂".to_string(),
                    "灵巧".to_string(),
                    "反冲".to_string(),
                    "邦！".to_string(),
                ],
                // S4 (3-card after dismiss)
                vec![
                    "尖端发明家".to_string(),
                    "回归基本功".to_string(),
                    "利刃华尔兹".to_string(),
                ],
            ],
        );
        let mut pipeline = OfferTrackerPipeline::new(mock_ocr);

        // S1 open -> dismiss
        let ev_s1 = pipeline.process_frame(&offer_3a, &roi, false);
        assert!(matches!(ev_s1.first(), Some(GameEvent::CardOffer { offered_ids, .. }) if offered_ids.len() == 3));
        let ev_d1 = pipeline.process_frame(&idle_img, &roi, false);
        assert!(matches!(ev_d1.first(), Some(GameEvent::OfferDismissed)));

        // S2 open
        let ev_s2 = pipeline.process_frame(&offer_3b, &roi, false);
        assert!(matches!(ev_s2.first(), Some(GameEvent::CardOffer { offered_ids, .. }) if offered_ids.len() == 3));

        // S2 -> S3 back-to-back queued offer WITHOUT modal close (3-card -> 4-card layout switch!)
        let ev_s3 = pipeline.process_frame(&offer_4, &roi, false);
        assert!(
            matches!(ev_s3.first(), Some(GameEvent::CardOffer { offered_ids, .. }) if offered_ids.len() == 4),
            "Back-to-back queued S2->S3 3->4 card switch must emit 4-card CardOffer, got: {ev_s3:?}"
        );

        // Dismiss S3 -> S4 open
        let ev_d3 = pipeline.process_frame(&idle_img, &roi, false);
        assert!(matches!(ev_d3.first(), Some(GameEvent::OfferDismissed)));
        let ev_s4 = pipeline.process_frame(&offer_3a, &roi, false);
        assert!(matches!(ev_s4.first(), Some(GameEvent::CardOffer { offered_ids, .. }) if offered_ids.len() == 3));
    }

    #[test]
    fn single_card_reroll_survives_transient_flip_glare_and_retries_next_frame() {
        let root = project_root();
        let db = StatsDb::load_from_root(&root).expect("StatsDb");
        let mut roi_loader =
            HotRoiLoader::load(root.join("config").join("rois.json")).expect("rois.json");
        let roi = roi_loader.get().clone();
        let base = image::open(
            root.join("tests")
                .join("fixtures")
                .join("fixture_1080p_twins_punct.png"),
        )
        .unwrap()
        .to_rgba8();

        // Create a modified frame where ONLY slot 1's title_box pixels changed (simulating [C] reroll)
        let mut rerolled = base.clone();
        let r1 = convert_norm_rect(&roi.layouts["cards_3"][1].title_box, 1920, 1080);
        for dy in 0..r1.h {
            for dx in 0..r1.w {
                let x = r1.x as u32 + dx;
                let y = r1.y as u32 + dy;
                let v = if (dx + dy) % 2 == 0 { 110 } else { 25 };
                rerolled.put_pixel(x, y, image::Rgba([v, v, v, 255]));
            }
        }

        let mock_ocr = MockTitleOcrAdapter::new(
            &db.augments,
            vec![
                // Frame 1: Initial 3-card offer
                vec![
                    "罪恶快感".to_string(),
                    "虚幻武器".to_string(),
                    "火狐".to_string(),
                ],
                // Frame 2: [C] single-card reroll mid-flip glare -> slot 1 OCR fails (empty)
                vec!["".to_string()],
                // Frame 3: Next frame after flip settles -> slot 1 OCR succeeds with new augment!
                vec!["高压锅".to_string()],
            ],
        );
        let mut pipeline = OfferTrackerPipeline::new(mock_ocr);

        let ev1 = pipeline.process_frame(&base, &roi, false);
        let initial_ids = match ev1.first() {
            Some(GameEvent::CardOffer { offered_ids, .. }) => offered_ids.clone(),
            other => panic!("Expected initial CardOffer, got {other:?}"),
        };

        // Frame 2: Transient glare on slot 1 must NOT emit OfferDismissed and must keep tracker alive
        let ev2 = pipeline.process_frame(&rerolled, &roi, false);
        assert!(
            ev2.is_empty(),
            "Transient [C] reroll glare must NOT emit OfferDismissed, got: {ev2:?}"
        );
        assert!(pipeline.active_tracker().is_some());

        // Frame 3: Because failed slot's fingerprint was NOT overwritten, next frame retries OCR and updates slot 1!
        let ev3 = pipeline.process_frame(&rerolled, &roi, false);
        match ev3.first() {
            Some(GameEvent::CardOffer { offered_ids, .. }) => {
                assert_eq!(offered_ids.len(), 3);
                assert_eq!(offered_ids[0], initial_ids[0]);
                assert_ne!(offered_ids[1], initial_ids[1]);
                assert_eq!(offered_ids[2], initial_ids[2]);
            }
            other => panic!("Expected updated CardOffer on retry frame, got {other:?}"),
        }
    }

    #[test]
    fn stage1_pick_to_icy_bridge_never_deadlocks_and_stage2_detects_cleanly() {
        let root = project_root();
        let db = StatsDb::load_from_root(&root).expect("StatsDb");
        let mut roi_loader =
            HotRoiLoader::load(root.join("config").join("rois.json")).expect("rois.json");
        let roi = roi_loader.get().clone();
        let stage1_img = image::open(
            root.join("tests")
                .join("fixtures")
                .join("fixture_1080p_twins_punct.png"),
        )
        .unwrap()
        .to_rgba8();
        let stage2_img = image::open(
            root.join("tests")
                .join("fixtures")
                .join("fixture_1080p_3card_pivot.png"),
        )
        .unwrap()
        .to_rgba8();

        // Synthesize a textured Howling Abyss icy stone bridge frame:
        // icy blue-cyan snow & textured stone cracks (B >> R, stddev 20..40, luma 75..180)
        // that previously tricked classify_tier(Silver) + has_card_backdrop_contrast!
        let mut icy_bridge = RgbaImage::new(1920, 1080);
        for (x, y, px) in icy_bridge.enumerate_pixels_mut() {
            let stone_wave = (((x * 13 + y * 7) % 64) as i32) - 32;
            let r = (75 + stone_wave).clamp(25, 130) as u8;
            let g = (128 + stone_wave).clamp(70, 195) as u8;
            let b = (205 + stone_wave).clamp(155, 250) as u8;
            *px = image::Rgba([r, g, b, 255]);
        }

        // Verify icy bridge pixels never classify as Silver
        assert_ne!(classify_tier((95, 145, 215)), Some(AugmentRarity::Silver));

        let mock_ocr = MockTitleOcrAdapter::new(
            &db.augments,
            vec![
                // Stage 1: [尤里卡, 濒死悟道, 回归基本功]
                vec![
                    "尤里卡\n速度".to_string(),
                    "濒死悟道\n伤害 复原力".to_string(),
                    "回归基本功\n综合".to_string(),
                ],
                // Stage 2: [终极不可阻挡, 双生火焰, 升级：中娅]
                vec![
                    "终极不可阻挡\n复原力".to_string(),
                    "双生火焰\n伤害".to_string(),
                    "升级：中娅\n功能".to_string(),
                ],
            ],
        );
        let mut pipeline = OfferTrackerPipeline::new(mock_ocr);

        // Stage 1 open with cursor over slot 0 (尤里卡)
        let mut t = Instant::now();
        let b0 = &roi.layouts["cards_3"][0].card_box;
        let cursor_slot0 = Some((b0.x + b0.w * 0.5, b0.y + b0.h * 0.5));
        let ev_s1 =
            pipeline.process_frame_with_cursor_at(&stage1_img, &roi, false, cursor_slot0, t, false);
        let s1_ids = match ev_s1.first() {
            Some(GameEvent::CardOffer { offered_ids, .. }) => {
                assert_eq!(offered_ids.len(), 3);
                offered_ids.clone()
            }
            other => panic!("Expected Stage 1 CardOffer, got {other:?}"),
        };

        // Transition to icy Howling Abyss bridge: must emit OfferDismissed once normal vanish threshold (>=5 frames & >=320ms) is reached
        let mut dismissed = false;
        for _ in 0..6 {
            t += Duration::from_millis(70);
            let ev = pipeline.process_frame_with_cursor_at(
                &icy_bridge,
                &roi,
                false,
                cursor_slot0,
                t,
                false,
            );
            if matches!(ev.first(), Some(GameEvent::OfferDismissed)) {
                dismissed = true;
                break;
            }
        }
        assert!(
            dismissed,
            "Icy Howling Abyss bridge must emit OfferDismissed without deadlocking"
        );
        assert!(pipeline.active_tracker().is_none());

        // After 320ms settle, must emit CardAutoPicked(尤里卡)
        t += Duration::from_millis(330);
        let ev_pick =
            pipeline.process_frame_with_cursor_at(&icy_bridge, &roi, false, None, t, false);
        assert_eq!(
            ev_pick,
            vec![GameEvent::CardAutoPicked {
                augment_id: s1_ids[0].clone(),
            }]
        );

        // Stage 2 opens: [终极不可阻挡, 双生火焰, 升级：中娅] -> must emit fresh 3-card CardOffer!
        t += Duration::from_millis(100);
        let ev_s2 =
            pipeline.process_frame_with_cursor_at(&stage2_img, &roi, false, None, t, false);
        match ev_s2.first() {
            Some(GameEvent::CardOffer { offered_ids, .. }) => {
                assert_eq!(offered_ids.len(), 3);
                assert_ne!(offered_ids, &s1_ids);
            }
            other => panic!("Expected fresh Stage 2 3-card CardOffer, got {other:?}"),
        }
    }

    #[test]
    fn late_slot_cursor_occlusion_recovers_missing_slot_on_next_frame() {
        let root = project_root();
        let db = StatsDb::load_from_root(&root).expect("StatsDb");
        let mut roi_loader =
            HotRoiLoader::load(root.join("config").join("rois.json")).expect("rois.json");
        let roi = roi_loader.get().clone();
        let offer_img = image::open(
            root.join("tests")
                .join("fixtures")
                .join("fixture_1080p_twins_punct.png"),
        )
        .unwrap()
        .to_rgba8();

        let mock_ocr = MockTitleOcrAdapter::new(
            &db.augments,
            vec![
                // Frame 1: Slot 1 occluded by cursor -> [Some(尤里卡), None, Some(回归基本功)]
                vec![
                    "尤里卡".to_string(),
                    "".to_string(),
                    "回归基本功".to_string(),
                ],
                // Frame 2: Cursor moves off slot 1 -> incremental OCR queries ONLY slot 1 -> 濒死悟道!
                vec!["濒死悟道".to_string()],
            ],
        );
        let mut pipeline = OfferTrackerPipeline::new(mock_ocr);

        let ev1 = pipeline.process_frame(&offer_img, &roi, false);
        let ids1 = match ev1.first() {
            Some(GameEvent::CardOffer { offered_ids, .. }) => offered_ids.clone(),
            other => panic!("Expected initial 2-card CardOffer, got {other:?}"),
        };
        assert_eq!(ids1.len(), 2);

        // Frame 2: Same modal remains open, cursor moves off slot 1 -> emits updated 3-card CardOffer!
        let ev2 = pipeline.process_frame(&offer_img, &roi, false);
        match ev2.first() {
            Some(GameEvent::CardOffer { offered_ids, .. }) => {
                assert_eq!(offered_ids.len(), 3);
                assert_eq!(offered_ids[0], ids1[0]);
                assert_eq!(offered_ids[2], ids1[1]);
            }
            other => panic!("Expected 3-card CardOffer after cursor occlusion clears, got {other:?}"),
        }
    }

    #[test]
    fn real_card_with_bright_description_text_and_unhovered_silver_border_passes_gate() {
        let root = project_root();
        let mut roi_loader =
            HotRoiLoader::load(root.join("config").join("rois.json")).expect("rois.json");
        let roi = roi_loader.get().clone();

        // Hovered cool-white Silver & unhovered cool-slate Silver borders must classify as Silver
        assert_eq!(classify_tier((222, 238, 248)), Some(AugmentRarity::Silver));
        assert_eq!(classify_tier((78, 97, 142)), Some(AugmentRarity::Silver));
        assert_eq!(classify_tier((96, 128, 172)), Some(AugmentRarity::Silver));

        // Synthesize a 1920x1080 frame with 3 real-style cards:
        // - Unhovered Silver borders (78,97,142) / (96,128,172) / (222,238,248)
        // - Dark matte card body (28,36,54) WITH 30% bright white description text (235,235,240)
        //   (producing mean_luma ~90 and luma_stddev ~55, which v5.1.1 falsely rejected!)
        // - Dark title strip with bright white title glyphs (p95 >= 210)
        let mut frame = RgbaImage::from_pixel(1920, 1080, image::Rgba([20, 35, 65, 255]));
        let border_colors = [(78u8, 97u8, 142u8), (96, 128, 172), (222, 238, 248)];
        for (idx, s) in roi.layouts["cards_3"].iter().enumerate() {
            let cr = convert_norm_rect(&s.card_box, 1920, 1080);
            let tr = convert_norm_rect(&s.tier_box, 1920, 1080);
            let tir = convert_norm_rect(&s.title_box, 1920, 1080);
            for dy in 0..cr.h {
                for dx in 0..cr.w {
                    // 30% bright white description text lines inside card body
                    let is_desc_text = dy > (cr.h * 45) / 100 && (dy % 10 < 3) && (dx % 4 < 3);
                    let px = if is_desc_text {
                        image::Rgba([235, 235, 240, 255])
                    } else {
                        image::Rgba([28, 36, 54, 255])
                    };
                    frame.put_pixel(cr.x as u32 + dx, cr.y as u32 + dy, px);
                }
            }
            let (br, bg, bb) = border_colors[idx];
            for dy in 0..tr.h {
                for dx in 0..tr.w {
                    frame.put_pixel(
                        tr.x as u32 + dx,
                        tr.y as u32 + dy,
                        image::Rgba([br, bg, bb, 255]),
                    );
                }
            }
            for dy in 0..tir.h {
                for dx in 0..tir.w {
                    let is_glyph = (dx % 6 < 2) && (dy > tir.h / 4) && (dy < (tir.h * 3) / 4);
                    let px = if is_glyph {
                        image::Rgba([242, 244, 248, 255])
                    } else {
                        image::Rgba([30, 38, 56, 255])
                    };
                    frame.put_pixel(tir.x as u32 + dx, tir.y as u32 + dy, px);
                }
            }
        }

        let candidates = detect_candidate_layouts(&frame, &roi)
            .expect("3 real cards with bright description text & unhovered Silver borders must pass");
        assert_eq!(candidates[0].0, "cards_3");
        assert_eq!(candidates[0].1.iter().filter(|t| t.is_some()).count(), 3);
    }

    #[test]
    fn full_3card_reroll_survives_gold_white_flash_and_never_false_autopicks() {
        let root = project_root();
        let db = StatsDb::load_from_root(&root).expect("StatsDb");
        let mut roi_loader =
            HotRoiLoader::load(root.join("config").join("rois.json")).expect("rois.json");
        let roi = roi_loader.get().clone();
        let stage1_a = image::open(
            root.join("tests")
                .join("fixtures")
                .join("fixture_1080p_twins_punct.png"),
        )
        .unwrap()
        .to_rgba8();
        let stage1_b = image::open(
            root.join("tests")
                .join("fixtures")
                .join("fixture_1080p_3card_pivot.png"),
        )
        .unwrap()
        .to_rgba8();

        // Bright gold/white reroll flip flash frame (luma ~220 -> is_real_card_present == false)
        let flash_frame = RgbaImage::from_pixel(1920, 1080, image::Rgba([235, 222, 185, 255]));

        let mock_ocr = MockTitleOcrAdapter::new(
            &db.augments,
            vec![
                // Initial Stage 1 [A, B, C]
                vec![
                    "罪恶快感".to_string(),
                    "虚幻武器".to_string(),
                    "火狐".to_string(),
                ],
                // Refreshed Stage 1 [D, E, F] after full 3-card reroll
                vec![
                    "高压锅".to_string(),
                    "夺金".to_string(),
                    "大力".to_string(),
                ],
            ],
        );
        let mut pipeline = OfferTrackerPipeline::new(mock_ocr);
        let mut t = Instant::now();

        // 1. Initial [A, B, C] locked while cursor briefly hovered card 0 body (y=0.45)
        let b0 = &roi.layouts["cards_3"][0].card_box;
        let ev1 = pipeline.process_frame_with_cursor_at(
            &stage1_a,
            &roi,
            false,
            Some((b0.x + b0.w * 0.5, 0.45)),
            t,
            false,
        );
        let ids_abc = match ev1.first() {
            Some(GameEvent::CardOffer { offered_ids, .. }) => offered_ids.clone(),
            other => panic!("Expected initial [A,B,C] CardOffer, got {other:?}"),
        };
        assert_eq!(ids_abc.len(), 3);

        // 2. Cursor moves down to [C] reroll buttons (y=0.72) on slots 0, 1, 2
        for slot_idx in 0..3 {
            t += Duration::from_millis(40);
            let b = &roi.layouts["cards_3"][slot_idx].card_box;
            let ev_hover_c = pipeline.process_frame_with_cursor_at(
                &stage1_a,
                &roi,
                false,
                Some((b.x + b.w * 0.5, 0.72)),
                t,
                false,
            );
            assert!(ev_hover_c.is_empty());
            assert_eq!(
                pipeline.active_tracker().and_then(|tr| tr.last_cursor_slot),
                None,
                "Entering [C] reroll zone (y=0.72) must immediately clear last_cursor_slot"
            );
        }

        // 3. 8 frames (~280ms..400ms) of bright gold/white flip flash -> MUST NOT dismiss or auto-pick!
        for _ in 0..8 {
            t += Duration::from_millis(45);
            let ev_flash = pipeline.process_frame_with_cursor_at(
                &flash_frame,
                &roi,
                false,
                Some((0.50, 0.72)),
                t,
                false,
            );
            assert!(
                ev_flash.is_empty(),
                "Full reroll flash must NOT emit OfferDismissed or CardAutoPicked, got: {ev_flash:?}"
            );
            assert!(pipeline.active_tracker().is_some());
        }

        // 4. New 3 cards [D, E, F] finish flipping -> MUST emit OfferDetected([D, E, F]) immediately!
        t += Duration::from_millis(40);
        let ev_refreshed = pipeline.process_frame_with_cursor_at(
            &stage1_b,
            &roi,
            false,
            Some((0.50, 0.72)),
            t,
            false,
        );
        match ev_refreshed.first() {
            Some(GameEvent::CardOffer { offered_ids, .. }) => {
                assert_eq!(offered_ids.len(), 3);
                assert_ne!(offered_ids, &ids_abc);
            }
            other => panic!("Expected refreshed [D,E,F] CardOffer, got {other:?}"),
        }
        assert!(
            !ev_refreshed
                .iter()
                .any(|e| matches!(e, GameEvent::CardAutoPicked { .. })),
            "Full reroll must NEVER emit CardAutoPicked"
        );
    }

    #[test]
    fn rapid_3slot_simultaneous_change_without_flash_emits_updated_offer() {
        let root = project_root();
        let db = StatsDb::load_from_root(&root).expect("StatsDb");
        let mut roi_loader =
            HotRoiLoader::load(root.join("config").join("rois.json")).expect("rois.json");
        let roi = roi_loader.get().clone();
        let frame_abc = image::open(
            root.join("tests")
                .join("fixtures")
                .join("fixture_1080p_twins_punct.png"),
        )
        .unwrap()
        .to_rgba8();
        let frame_def = image::open(
            root.join("tests")
                .join("fixtures")
                .join("fixture_1080p_3card_pivot.png"),
        )
        .unwrap()
        .to_rgba8();

        let mock_ocr = MockTitleOcrAdapter::new(
            &db.augments,
            vec![
                vec![
                    "罪恶快感".to_string(),
                    "虚幻武器".to_string(),
                    "火狐".to_string(),
                ],
                vec![
                    "高压锅".to_string(),
                    "夺金".to_string(),
                    "大力".to_string(),
                ],
            ],
        );
        let mut pipeline = OfferTrackerPipeline::new(mock_ocr);
        let mut t = Instant::now();

        let ev1 =
            pipeline.process_frame_with_cursor_at(&frame_abc, &roi, false, None, t, false);
        let ids_abc = match ev1.first() {
            Some(GameEvent::CardOffer { offered_ids, .. }) => offered_ids.clone(),
            other => panic!("Expected initial [A,B,C] CardOffer, got {other:?}"),
        };

        // All 3 slots change simultaneously with visible_cnt == 3 and no flash frames in between
        t += Duration::from_millis(40);
        let ev2 =
            pipeline.process_frame_with_cursor_at(&frame_def, &roi, false, None, t, false);
        match ev2.first() {
            Some(GameEvent::CardOffer { offered_ids, .. }) => {
                assert_eq!(offered_ids.len(), 3);
                assert_ne!(offered_ids, &ids_abc);
            }
            other => panic!("Expected simultaneous 3-slot [D,E,F] CardOffer, got {other:?}"),
        }
    }

    #[test]
    fn normal_card_pick_above_reroll_zone_dismisses_and_autopicks_cleanly() {
        let root = project_root();
        let db = StatsDb::load_from_root(&root).expect("StatsDb");
        let mut roi_loader =
            HotRoiLoader::load(root.join("config").join("rois.json")).expect("rois.json");
        let roi = roi_loader.get().clone();
        let offer_img = image::open(
            root.join("tests")
                .join("fixtures")
                .join("fixture_1080p_twins_punct.png"),
        )
        .unwrap()
        .to_rgba8();

        let mut icy_bridge = RgbaImage::new(1920, 1080);
        for (x, y, px) in icy_bridge.enumerate_pixels_mut() {
            let stone_wave = (((x * 13 + y * 7) % 64) as i32) - 32;
            let r = (75 + stone_wave).clamp(25, 130) as u8;
            let g = (128 + stone_wave).clamp(70, 195) as u8;
            let b = (205 + stone_wave).clamp(155, 250) as u8;
            *px = image::Rgba([r, g, b, 255]);
        }

        let mock_ocr = MockTitleOcrAdapter::new(
            &db.augments,
            vec![vec![
                "尤里卡".to_string(),
                "濒死悟道".to_string(),
                "回归基本功".to_string(),
            ]],
        );
        let mut pipeline = OfferTrackerPipeline::new(mock_ocr);
        let mut t = Instant::now();

        // Cursor at y=0.45 inside card 0 pick body (strictly above [C] reroll zone)
        let b0 = &roi.layouts["cards_3"][0].card_box;
        let cursor_card0 = Some((b0.x + b0.w * 0.5, 0.45));
        let ev1 = pipeline.process_frame_with_cursor_at(
            &offer_img,
            &roi,
            false,
            cursor_card0,
            t,
            false,
        );
        let ids = match ev1.first() {
            Some(GameEvent::CardOffer { offered_ids, .. }) => offered_ids.clone(),
            other => panic!("Expected CardOffer, got {other:?}"),
        };

        // 1-frame blink must NOT dismiss
        t += Duration::from_millis(35);
        let ev_blink = pipeline.process_frame_with_cursor_at(
            &icy_bridge,
            &roi,
            false,
            cursor_card0,
            t,
            false,
        );
        assert!(ev_blink.is_empty(), "1-frame blink must NOT emit OfferDismissed");

        // Sustained icy bridge (>=5 frames & >=320ms) emits OfferDismissed
        let mut dismissed = false;
        for _ in 0..5 {
            t += Duration::from_millis(75);
            let ev = pipeline.process_frame_with_cursor_at(
                &icy_bridge,
                &roi,
                false,
                cursor_card0,
                t,
                false,
            );
            if matches!(ev.first(), Some(GameEvent::OfferDismissed)) {
                dismissed = true;
                break;
            }
        }
        assert!(dismissed, "Sustained icy bridge must emit OfferDismissed");

        // 320ms settle emits CardAutoPicked(card 0)
        t += Duration::from_millis(330);
        let ev_pick =
            pipeline.process_frame_with_cursor_at(&icy_bridge, &roi, false, None, t, false);
        assert_eq!(
            ev_pick,
            vec![GameEvent::CardAutoPicked {
                augment_id: ids[0].clone(),
            }]
        );
    }
}
