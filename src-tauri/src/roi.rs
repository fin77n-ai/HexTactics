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

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LogicalRect {
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
}

/// Convert a normalized centered-16:9 box into physical window-relative pixel coordinates.
/// Formula (SPEC §2 Closed-Loop C):
///   virtual_w = min(W, H * 16 / 9)
///   offset_x  = (W - virtual_w) / 2
///   x_phys    = offset_x + norm.x * virtual_w
///   y_phys    = norm.y * H
pub fn convert_norm_rect(norm: &NormBox, win_w: u32, win_h: u32) -> PixelRect {
    let w_f = win_w as f64;
    let h_f = win_h as f64;
    let virt_w = w_f.min(h_f * 16.0 / 9.0);
    let off_x = (w_f - virt_w) / 2.0;

    let rx = (off_x + norm.x * virt_w).round().max(0.0) as i32;
    let ry = (norm.y * h_f).round().max(0.0) as i32;

    let max_w = (win_w as i32 - rx).max(1) as u32;
    let max_h = (win_h as i32 - ry).max(1) as u32;

    let rw = ((norm.w * virt_w).round().max(1.0) as u32).min(max_w);
    let rh = ((norm.h * h_f).round().max(1.0) as u32).min(max_h);

    PixelRect {
        x: rx,
        y: ry,
        w: rw,
        h: rh,
    }
}

/// Compute screen-space logical bounds for the 48px-tall compact `cards-hud` top bar
/// spanning across the active 3-card or 4-card `hud_anchor` boxes.
pub fn compute_cards_hud_logical_bounds(
    roi: &RoiConfig,
    card_count: usize,
    win_origin_x: i32,
    win_origin_y: i32,
    win_w: u32,
    win_h: u32,
    scale_factor: f64,
) -> Option<LogicalRect> {
    let key = if card_count == 4 { "cards_4" } else { "cards_3" };
    let slots = roi.layouts.get(key)?;
    if slots.is_empty() {
        return None;
    }

    let first = convert_norm_rect(&slots[0].hud_anchor, win_w, win_h);
    let last = convert_norm_rect(&slots[slots.len() - 1].hud_anchor, win_w, win_h);

    let phys_left = win_origin_x + first.x;
    let phys_top = win_origin_y + first.y;
    let phys_right = win_origin_x + last.x + last.w as i32;
    let phys_w = (phys_right - phys_left).max(240) as f64;

    let sf = if scale_factor > 0.1 { scale_factor } else { 1.0 };
    Some(LogicalRect {
        x: phys_left as f64 / sf,
        y: phys_top as f64 / sf,
        w: phys_w / sf,
        h: 78.0,
    })
}

/// Compute screen-space logical bounds for the right-side `tactics-drawer` compact window.
pub fn compute_drawer_logical_bounds(
    roi: &RoiConfig,
    win_origin_x: i32,
    win_origin_y: i32,
    win_w: u32,
    win_h: u32,
    scale_factor: f64,
) -> LogicalRect {
    let rect = convert_norm_rect(&roi.tactics_drawer_anchor, win_w, win_h);
    let sf = if scale_factor > 0.1 { scale_factor } else { 1.0 };
    LogicalRect {
        x: (win_origin_x + rect.x) as f64 / sf,
        y: (win_origin_y + rect.y) as f64 / sf,
        w: 360.0,
        h: 520.0,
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

pub fn resolve_project_root() -> PathBuf {
    if let Ok(custom) = std::env::var("HEXTACTICS_ROOT") {
        let p = PathBuf::from(custom);
        if p.join("config").join("rois.json").exists() {
            return p;
        }
    }
    if let Ok(exe) = std::env::current_exe() {
        let mut cur = exe.parent().map(Path::to_path_buf);
        while let Some(dir) = cur {
            if dir.join("config").join("rois.json").exists() {
                return dir;
            }
            cur = dir.parent().map(Path::to_path_buf);
        }
    }
    let manifest_parent = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .map(Path::to_path_buf)
        .unwrap_or_else(|| PathBuf::from("."));
    if manifest_parent.join("config").join("rois.json").exists() {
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

        // 4K 150% DPI logical HUD anchor check
        let hud_4k = compute_cards_hud_logical_bounds(&roi, 3, 0, 0, 3840, 2160, 1.5)
            .expect("3-card HUD bounds");
        assert_eq!(hud_4k.h, 78.0);
        assert!(hud_4k.x > 500.0 && hud_4k.w > 700.0);
    }
}
