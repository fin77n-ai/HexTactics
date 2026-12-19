use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq)]
pub struct NormBox {
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CardSlotRoi {
    pub slot: usize,
    pub card_box: NormBox,
    pub title_box: NormBox,
    pub tier_box: NormBox,
    pub icon_box: NormBox,
    pub hud_anchor: NormBox,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OwnedHudSlotRoi {
    pub slot: usize,
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
}

impl OwnedHudSlotRoi {
    pub fn as_norm_box(&self) -> NormBox {
        NormBox {
            x: self.x,
            y: self.y,
            w: self.w,
            h: self.h,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RoiConfig {
    pub schema_version: u32,
    #[serde(default)]
    pub description: String,
    pub header_gate_box: NormBox,
    pub layouts: HashMap<String, Vec<CardSlotRoi>>,
    pub owned_hud_slots: Vec<OwnedHudSlotRoi>,
    pub tactics_drawer_anchor: NormBox,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PixelRect {
    pub x: i32,
    pub y: i32,
    pub w: u32,
    pub h: u32,
}

/// Convert a normalized centered-16:9 box into physical window-relative pixel coordinates.
/// Supports 16:9 (`1920x1080`, `2560x1440`, `4K`), 21:9 ultrawide (`3440x1440`),
/// and 16:10 gaming laptops (`2560x1600`, `1920x1200`) via symmetric centered 16:9 viewport:
///   virtual_w = min(W, H * 16 / 9)
///   virtual_h = min(H, W * 9 / 16)
///   offset_x  = (W - virtual_w) / 2
///   offset_y  = (H - virtual_h) / 2
pub fn convert_norm_rect(norm: &NormBox, win_w: u32, win_h: u32) -> PixelRect {
    let w_f = win_w as f64;
    let h_f = win_h as f64;
    let virt_w = w_f.min(h_f * 16.0 / 9.0);
    let virt_h = h_f.min(w_f * 9.0 / 16.0);
    let off_x = (w_f - virt_w) / 2.0;
    let off_y = (h_f - virt_h) / 2.0;

    let rx = (off_x + norm.x * virt_w).round().max(0.0) as i32;
    let ry = (off_y + norm.y * virt_h).round().max(0.0) as i32;

    let max_w = (win_w as i32 - rx).max(1) as u32;
    let max_h = (win_h as i32 - ry).max(1) as u32;

    let rw = ((norm.w * virt_w).round().max(1.0) as u32).min(max_w);
    let rh = ((norm.h * virt_h).round().max(1.0) as u32).min(max_h);

    PixelRect {
        x: rx,
        y: ry,
        w: rw,
        h: rh,
    }
}

fn draw_rect_outline(img: &mut image::RgbaImage, rect: PixelRect, color: image::Rgba<u8>, thickness: u32) {
    let w = img.width() as i32;
    let h = img.height() as i32;
    let x0 = rect.x.max(0);
    let y0 = rect.y.max(0);
    let x1 = (rect.x + rect.w as i32 - 1).min(w - 1);
    let y1 = (rect.y + rect.h as i32 - 1).min(h - 1);
    if x0 >= x1 || y0 >= y1 {
        return;
    }
    let t = thickness.max(1) as i32;
    for d in 0..t {
        let top = (y0 + d).min(y1);
        let bot = (y1 - d).max(y0);
        for x in x0..=x1 {
            img.put_pixel(x as u32, top as u32, color);
            img.put_pixel(x as u32, bot as u32, color);
        }
        let left = (x0 + d).min(x1);
        let right = (x1 - d).max(x0);
        for y in y0..=y1 {
            img.put_pixel(left as u32, y as u32, color);
            img.put_pixel(right as u32, y as u32, color);
        }
    }
}

/// Render an annotated ROI diagnostic PNG showing `header_gate_box` (bright green),
/// `cards_3` title boxes (cyan), `cards_4` title boxes (amber), and `tactics_drawer_anchor` (gold).
pub fn render_annotated_roi_png(
    frame: &image::RgbaImage,
    roi: &RoiConfig,
    out_path: &Path,
) -> Result<String, String> {
    let mut canvas = frame.clone();
    let w = canvas.width();
    let h = canvas.height();

    // Bright green: header_gate_box
    draw_rect_outline(
        &mut canvas,
        convert_norm_rect(&roi.header_gate_box, w, h),
        image::Rgba([34, 235, 110, 255]),
        2,
    );

    // Cyan: cards_3 title_boxes
    if let Some(slots) = roi.layouts.get("cards_3") {
        for slot in slots {
            draw_rect_outline(
                &mut canvas,
                convert_norm_rect(&slot.title_box, w, h),
                image::Rgba([0, 230, 255, 255]),
                2,
            );
        }
    }

    // Amber: cards_4 title_boxes
    if let Some(slots) = roi.layouts.get("cards_4") {
        for slot in slots {
            draw_rect_outline(
                &mut canvas,
                convert_norm_rect(&slot.title_box, w, h),
                image::Rgba([255, 165, 30, 255]),
                2,
            );
        }
    }

    // Gold: tactics_drawer_anchor
    draw_rect_outline(
        &mut canvas,
        convert_norm_rect(&roi.tactics_drawer_anchor, w, h),
        image::Rgba([245, 200, 66, 255]),
        2,
    );

    canvas
        .save(out_path)
        .map_err(|e| format!("Failed to save ROI diagnostic PNG {}: {e}", out_path.display()))?;
    Ok(out_path.to_string_lossy().to_string())
}

pub const CARDS_HUD_HEIGHT_NORMAL: f64 = 66.0;
pub const CARDS_HUD_HEIGHT_WITH_BANNER: f64 = 68.0;
pub const TACTICS_DRAWER_WIDTH: f64 = 396.0;
pub const TACTICS_DRAWER_HEIGHT: f64 = 636.0;
pub const TACTICS_CAPSULE_WIDTH: f64 = 236.0;
pub const TACTICS_CAPSULE_HEIGHT: f64 = 48.0;

/// Compute screen-space physical pixel bounds for the compact `cards-hud` top strip
/// tightly wrapping the union of active 3-card or 4-card `hud_anchor` boxes above `card_box`.
/// Zero-occlusion guarantee: `y + h <= card_box.y` across all resolutions & DPI scales.
#[allow(clippy::too_many_arguments)]
pub fn compute_cards_hud_physical_bounds(
    roi: &RoiConfig,
    card_count: usize,
    win_origin_x: i32,
    win_origin_y: i32,
    win_w: u32,
    win_h: u32,
    target_scale_factor: f64,
    has_reroll_banner: bool,
) -> Option<PixelRect> {
    let key = if card_count == 4 { "cards_4" } else { "cards_3" };
    let slots = roi.layouts.get(key)?;
    if slots.is_empty() {
        return None;
    }

    let first = convert_norm_rect(&slots[0].hud_anchor, win_w, win_h);
    let last = convert_norm_rect(&slots[slots.len() - 1].hud_anchor, win_w, win_h);
    let card_top = convert_norm_rect(&slots[0].card_box, win_w, win_h);

    let phys_left = win_origin_x + first.x;
    let phys_top = win_origin_y + first.y;
    let phys_right = win_origin_x + last.x + last.w as i32;
    let phys_w = (phys_right - phys_left).max(240) as u32;

    let union_h = slots
        .iter()
        .map(|s| {
            let r = convert_norm_rect(&s.hud_anchor, win_w, win_h);
            (r.y + r.h as i32 - first.y).max(1) as u32
        })
        .max()
        .unwrap_or(first.h.max(1));

    let max_non_occluding_h = (card_top.y - first.y).max(1) as u32;
    let _ = (target_scale_factor, has_reroll_banner);
    let phys_h = union_h.min(max_non_occluding_h);

    Some(PixelRect {
        x: phys_left,
        y: phys_top,
        w: phys_w,
        h: phys_h,
    })
}

/// Compute screen-space physical pixel bounds for the right-side `tactics-drawer` window.
/// Clamps physical height to `(win_h - 32).max(320)` so 720p/900p windows never overflow the game client.
pub fn compute_drawer_physical_bounds(
    roi: &RoiConfig,
    win_origin_x: i32,
    win_origin_y: i32,
    win_w: u32,
    win_h: u32,
    target_scale_factor: f64,
) -> PixelRect {
    compute_tactics_window_physical_bounds(
        roi,
        win_origin_x,
        win_origin_y,
        win_w,
        win_h,
        target_scale_factor,
        true,
    )
}

/// Compute screen-space physical pixel bounds for `tactics-drawer` in either:
/// - `drawer_expanded == true`: full `420×740` (scaled) right-side tactical drawer
/// - `drawer_expanded == false`: compact `296×76` (scaled) top-right floating capsule aligned
///   with the expanded drawer's right edge inside the client rect.
pub fn compute_tactics_window_physical_bounds(
    roi: &RoiConfig,
    win_origin_x: i32,
    win_origin_y: i32,
    win_w: u32,
    win_h: u32,
    target_scale_factor: f64,
    drawer_expanded: bool,
) -> PixelRect {
    compute_tactics_window_physical_bounds_with_offset(
        roi,
        win_origin_x,
        win_origin_y,
        win_w,
        win_h,
        target_scale_factor,
        drawer_expanded,
        0,
        0,
    )
}

#[allow(clippy::too_many_arguments)]
pub fn compute_tactics_window_physical_bounds_with_offset(
    roi: &RoiConfig,
    win_origin_x: i32,
    win_origin_y: i32,
    win_w: u32,
    win_h: u32,
    target_scale_factor: f64,
    drawer_expanded: bool,
    offset_x: i32,
    offset_y: i32,
) -> PixelRect {
    let rect = convert_norm_rect(&roi.tactics_drawer_anchor, win_w, win_h);
    let sf = if target_scale_factor > 0.1 {
        target_scale_factor
    } else {
        1.0
    };
    let expanded_w = (TACTICS_DRAWER_WIDTH * sf).round().max(1.0) as u32;
    let client_right = win_origin_x + win_w as i32;
    let expanded_x = (win_origin_x + rect.x)
        .min(client_right - expanded_w as i32 - 8)
        .max(win_origin_x);

    let base = if drawer_expanded {
        let desired_h = (TACTICS_DRAWER_HEIGHT * sf).round().max(1.0) as u32;
        let base_y = win_origin_y + rect.y;
        let minimap_ceiling_y = win_origin_y + ((win_h as f64 * 0.715).round() as i32);
        let max_h_above_minimap = (minimap_ceiling_y - base_y).max(300) as u32;
        let max_h = win_h.saturating_sub(32).max(300).min(max_h_above_minimap);
        PixelRect {
            x: expanded_x,
            y: base_y,
            w: expanded_w,
            h: desired_h.min(max_h),
        }
    } else {
        let capsule_w = (TACTICS_CAPSULE_WIDTH * sf).round().max(1.0) as u32;
        let capsule_h = (TACTICS_CAPSULE_HEIGHT * sf).round().max(1.0) as u32;
        let min_capsule_x = win_origin_x + 8;
        let max_capsule_x = (client_right - capsule_w as i32 - 8).max(min_capsule_x);
        let capsule_x = (win_origin_x + ((win_w as f64 * 0.28).round() as i32))
            .clamp(min_capsule_x, max_capsule_x);
        let capsule_y = win_origin_y + ((win_h as f64 * 0.012).round() as i32).max(8);
        PixelRect {
            x: capsule_x,
            y: capsule_y,
            w: capsule_w,
            h: capsule_h,
        }
    };

    if offset_x == 0 && offset_y == 0 {
        return base;
    }

    let min_x = win_origin_x + 4;
    let max_x = (client_right - base.w as i32 - 4).max(min_x);
    let min_y = win_origin_y + 4;
    let max_y = (win_origin_y + win_h as i32 - base.h as i32 - 4).max(min_y);

    PixelRect {
        x: (base.x + offset_x).clamp(min_x, max_x),
        y: (base.y + offset_y).clamp(min_y, max_y),
        w: base.w,
        h: base.h,
    }
}

/// Hot-reloading ROI configuration holder (zero Rust recompile on `config/rois.json` tweak).
pub struct HotRoiLoader {
    path: PathBuf,
    last_modified: Option<SystemTime>,
    cached: RoiConfig,
}

impl HotRoiLoader {
    pub fn load(path: impl AsRef<Path>) -> Result<Self, String> {
        let p = path.as_ref().to_path_buf();
        let meta = fs::metadata(&p).map_err(|e| format!("Failed to stat {}: {e}", p.display()))?;
        let mtime = meta.modified().ok();
        let raw = fs::read_to_string(&p)
            .map_err(|e| format!("Failed to read {}: {e}", p.display()))?;
        let cached: RoiConfig = serde_json::from_str(&raw)
            .map_err(|e| format!("Invalid ROI JSON {}: {e}", p.display()))?;
        Ok(Self {
            path: p,
            last_modified: mtime,
            cached,
        })
    }

    pub fn get(&mut self) -> &RoiConfig {
        if let Ok(meta) = fs::metadata(&self.path) {
            let mtime = meta.modified().ok();
            if mtime.is_some() && mtime != self.last_modified {
                if let Ok(raw) = fs::read_to_string(&self.path) {
                    if let Ok(parsed) = serde_json::from_str::<RoiConfig>(&raw) {
                        self.cached = parsed;
                        self.last_modified = mtime;
                    }
                }
            }
        }
        &self.cached
    }
}

fn is_valid_project_root(dir: &Path) -> bool {
    dir.join("config").join("rois.json").exists()
        && dir
            .join("data")
            .join("aramhex")
            .join("meta.json")
            .exists()
}

pub fn resolve_project_root() -> PathBuf {
    if let Ok(custom) = std::env::var("HEXTACTICS_ROOT") {
        let p = PathBuf::from(custom);
        if is_valid_project_root(&p) {
            return p;
        }
    }
    #[cfg(test)]
    {
        let manifest_parent = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .map(Path::to_path_buf)
            .unwrap_or_else(|| PathBuf::from("."));
        if is_valid_project_root(&manifest_parent) {
            return manifest_parent;
        }
    }
    if let Ok(exe) = std::env::current_exe() {
        if let Some(exe_dir) = exe.parent() {
            for candidate in [
                exe_dir.join("resources"),
                exe_dir.join("_up_"),
                exe_dir.to_path_buf(),
            ] {
                if is_valid_project_root(&candidate) {
                    return candidate;
                }
            }
        }
        let mut cur = exe.parent().map(Path::to_path_buf);
        while let Some(dir) = cur {
            if is_valid_project_root(&dir) {
                return dir;
            }
            cur = dir.parent().map(Path::to_path_buf);
        }
    }
    let manifest_parent = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .map(Path::to_path_buf)
        .unwrap_or_else(|| PathBuf::from("."));
    if is_valid_project_root(&manifest_parent) {
        return manifest_parent;
    }
    std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_centered_16_9_virtual_viewport_1080p_and_21_9_ultrawide() {
        let root = resolve_project_root();
        let mut loader = HotRoiLoader::load(root.join("config").join("rois.json"))
            .expect("config/rois.json must load");
        let roi = loader.get().clone();

        // 1080p (1920x1080): virtual_w = 1920, offset_x = 0
        let gate_1080 = convert_norm_rect(&roi.header_gate_box, 1920, 1080);
        assert_eq!(gate_1080.x, 768);
        assert_eq!(gate_1080.y, 140);
        assert_eq!(gate_1080.w, 384);
        assert_eq!(gate_1080.h, 49);

        // 21:9 ultrawide (3440x1440): virtual_w = 2560, offset_x = (3440 - 2560)/2 = 440
        // header_gate_box.x = 0.40 -> 440 + 0.40 * 2560 = 1464
        let gate_21_9 = convert_norm_rect(&roi.header_gate_box, 3440, 1440);
        assert_eq!(gate_21_9.x, 1464);
        assert_eq!(gate_21_9.y, 187);
        assert_eq!(gate_21_9.w, 512);
        assert_eq!(gate_21_9.h, 65);

        // 4K 150% DPI physical HUD anchor check: tightly wraps hud_anchor above card_box.y
        let hud_4k = compute_cards_hud_physical_bounds(&roi, 3, 0, 0, 3840, 2160, 1.5, false)
            .expect("3-card HUD bounds");
        let card_4k = convert_norm_rect(&roi.layouts["cards_3"][0].card_box, 3840, 2160);
        assert!(hud_4k.y + hud_4k.h as i32 <= card_4k.y);
        assert!(hud_4k.x > 750 && hud_4k.w > 1050);

        let hud_4k_reroll =
            compute_cards_hud_physical_bounds(&roi, 3, 0, 0, 3840, 2160, 1.5, true)
                .expect("3-card HUD reroll bounds");
        assert!(hud_4k_reroll.y + hud_4k_reroll.h as i32 <= card_4k.y);

        // Multi-monitor physical placement preserves secondary monitor physical origin
        let hud_sec = compute_cards_hud_physical_bounds(
            &roi, 3, 2560, 0, 1920, 1080, 1.25, true,
        )
        .expect("secondary monitor physical HUD bounds");
        let card_1080 = convert_norm_rect(&roi.layouts["cards_3"][0].card_box, 1920, 1080);
        assert!(hud_sec.x > 2560);
        assert!((62..=68).contains(&hud_sec.h));
        assert!(hud_sec.y + hud_sec.h as i32 <= card_1080.y);

        let drawer = compute_drawer_physical_bounds(&roi, 0, 0, 1920, 1080, 1.0);
        assert_eq!(drawer.w, TACTICS_DRAWER_WIDTH as u32);
        assert_eq!(drawer.h, TACTICS_DRAWER_HEIGHT as u32);
        assert!(drawer.y + drawer.h as i32 <= (1080.0_f64 * 0.715).round() as i32);

        let capsule = compute_tactics_window_physical_bounds(&roi, 0, 0, 1920, 1080, 1.0, false);
        assert_eq!(capsule.w, TACTICS_CAPSULE_WIDTH as u32);
        assert_eq!(capsule.h, TACTICS_CAPSULE_HEIGHT as u32);
        assert_eq!(capsule.x, (1920.0_f64 * 0.28).round() as i32);
        assert_eq!(capsule.y, (1080.0_f64 * 0.012).round() as i32);

        // 720p drawer clamping: physical bottom must stay above minimap ceiling (0.715 * H)
        let drawer_720p = compute_drawer_physical_bounds(&roi, 0, 0, 1280, 720, 1.5);
        assert!(drawer_720p.y + drawer_720p.h as i32 <= (720.0_f64 * 0.715).round() as i32);
        assert!(drawer_720p.h >= 300);

        // 16:10 gaming laptop (2560x1600): virtual_w = 2560, virtual_h = 1440, off_x = 0, off_y = 80
        let gate_16_10 = convert_norm_rect(&roi.header_gate_box, 2560, 1600);
        assert_eq!(gate_16_10.x, 1024);
        assert_eq!(gate_16_10.y, 80 + (roi.header_gate_box.y * 1440.0).round() as i32);
        assert_eq!(gate_16_10.w, 512);
        assert_eq!(gate_16_10.h, 65);
    }

    #[test]
    fn test_render_annotated_roi_png_writes_valid_png() {
        let root = resolve_project_root();
        let mut loader = HotRoiLoader::load(root.join("config").join("rois.json"))
            .expect("config/rois.json must load");
        let roi = loader.get().clone();

        let frame = image::RgbaImage::from_pixel(1920, 1080, image::Rgba([14, 18, 28, 255]));
        let out_path = std::env::temp_dir().join("hextactics_test_roi_diag.png");
        let saved = render_annotated_roi_png(&frame, &roi, &out_path)
            .expect("render_annotated_roi_png should succeed");
        assert_eq!(saved, out_path.to_string_lossy());
        let loaded = image::open(&out_path)
            .expect("saved PNG must be readable")
            .to_rgba8();
        assert_eq!(loaded.dimensions(), (1920, 1080));
        let _ = fs::remove_file(&out_path);
    }

    #[test]
    fn test_zero_occlusion_cards_hud_across_resolutions() {
        let root = resolve_project_root();
        let mut loader = HotRoiLoader::load(root.join("config").join("rois.json"))
            .expect("config/rois.json must load");
        let roi = loader.get().clone();

        assert_eq!(roi.layouts["cards_3"].len(), 3);
        assert_eq!(roi.layouts["cards_4"].len(), 4);

        for (win_w, win_h) in [(1920, 1080), (2560, 1440), (3440, 1440), (2560, 1600)] {
            for card_count in [3usize, 4usize] {
                let key = if card_count == 4 { "cards_4" } else { "cards_3" };
                let slots = &roi.layouts[key];
                let hud = compute_cards_hud_physical_bounds(&roi, card_count, 0, 0, win_w, win_h, 1.0, false)
                    .expect("HUD bounds");
                let card_top = convert_norm_rect(&slots[0].card_box, win_w, win_h).y;
                assert!(
                    hud.y + hud.h as i32 <= card_top,
                    "{win_w}x{win_h} {key}: HUD bottom {} overlaps card_box.y {}",
                    hud.y + hud.h as i32,
                    card_top
                );
                if win_w == 1920 && win_h == 1080 {
                    assert!(
                        (62..=68).contains(&hud.h),
                        "1080p cards-hud height should be 62..=68px, got {}",
                        hud.h
                    );
                }
            }
        }
    }
}
