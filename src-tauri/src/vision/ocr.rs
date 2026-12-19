use crate::domain::{AugmentMeta, AugmentRarity};
use crate::roi::PixelRect;
#[cfg(windows)]
use image::imageops::{resize, FilterType};
#[cfg(windows)]
use image::Rgba;
use image::RgbaImage;
use std::collections::HashMap;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MatchedCardSlot {
    pub slot: usize,
    pub detected_tier: Option<AugmentRarity>,
    pub ocr_clean: String,
    pub augment_id: String,
    pub augment_name: String,
}

#[derive(Debug, Clone)]
pub struct FrameRecognitionResult {
    pub layout_name: Option<String>,
    pub cards: Vec<MatchedCardSlot>,
    pub elapsed_ms: f64,
}

#[derive(Debug, Clone)]
pub(crate) struct AugmentDictEntry {
    pub id: String,
    pub name: String,
    pub rarity: AugmentRarity,
}

/// Deep module seam for title OCR:
/// `slots` is a slice of `(PixelRect, tier_hint)` where `tier_hint` is `"prismatic"`, `"gold"`,
/// `"silver"`, or `""`.
pub trait TitleOcrAdapter: Send {
    fn recognize_titles(
        &self,
        frame: &RgbaImage,
        slots: &[(PixelRect, String)],
    ) -> Vec<Option<MatchedCardSlot>>;
}

pub fn tier_to_hint(tier: Option<AugmentRarity>) -> String {
    match tier {
        Some(AugmentRarity::Prismatic) => "prismatic".to_string(),
        Some(AugmentRarity::Gold) => "gold".to_string(),
        Some(AugmentRarity::Silver) => "silver".to_string(),
        None => String::new(),
    }
}

pub fn parse_tier_hint(hint: &str) -> Option<AugmentRarity> {
    match hint {
        "prismatic" => Some(AugmentRarity::Prismatic),
        "gold" => Some(AugmentRarity::Gold),
        "silver" => Some(AugmentRarity::Silver),
        _ => None,
    }
}

/// Normalize WinRT zh-CN OCR text:
/// - Strip all whitespace (WinRT inserts spaces between CJK characters)
/// - Normalize ASCII `!`, `:`, `,`, `(`, `)` to fullwidth CJK punctuation (`！`, `：`, `，`, `（`, `）`)
/// - Normalize trailing OCR misreads (`|`, `l`, `I`, `1`, `¡`) immediately following CJK/！
///   into fullwidth `！` so exclamation-mark twin augments (`罪恶快感！`, `小蜜蜂！！！`) disambiguate cleanly.
pub fn clean_ocr_text(raw: &str) -> String {
    let mut chars: Vec<char> = raw
        .chars()
        .filter(|c| !c.is_whitespace())
        .map(|c| match c {
            '!' | '¡' => '\u{FF01}',
            ':' => '\u{FF1A}',
            ',' => '\u{FF0C}',
            '(' => '\u{FF08}',
            ')' => '\u{FF09}',
            _ => c,
        })
        .collect();

    // Walk from the end: if the prefix contains CJK characters, convert trailing vertical-bar
    // OCR misreads (`|`, `l`, `I`, `1`) into fullwidth `！`.
    let has_cjk = chars
        .iter()
        .any(|&c| ('\u{4E00}'..='\u{9FFF}').contains(&c));
    if has_cjk {
        for ch in chars.iter_mut().rev() {
            match *ch {
                '\u{FF01}' => continue,
                '|' | 'l' | 'I' | '1' => *ch = '\u{FF01}',
                _ => break,
            }
        }
    }

    chars.into_iter().collect()
}

fn is_cjk_lookalike(a: char, b: char) -> bool {
    const PAIRS: &[(char, char)] = &[
        ('于', '手'),
        ('料', '科'),
        ('例', '倒'),
        ('菅', '管'),
        ('埙', '损'),
        ('刃', '刀'),
        ('练', '炼'),
        ('己', '已'),
        ('玉', '王'),
        ('免', '兔'),
        ('扳', '板'),
        ('扳', '拔'),
        ('兹', '慈'),
        ('兹', '滋'),
        ('夺', '奇'),
        ('压', '庄'),
        ('锅', '祸'),
        ('拳', '卷'),
        ('钢', '刚'),
        ('魂', '魄'),
    ];
    PAIRS
        .iter()
        .any(|&(x, y)| (a == x && b == y) || (a == y && b == x))
}

pub(crate) fn weighted_char_edit_distance(a: &str, b: &str) -> f64 {
    let ac: Vec<char> = a.chars().collect();
    let bc: Vec<char> = b.chars().collect();
    let n = ac.len();
    let m = bc.len();
    if n == 0 {
        return m as f64;
    }
    if m == 0 {
        return n as f64;
    }
    let mut prev: Vec<f64> = (0..=m).map(|j| j as f64).collect();
    let mut curr = vec![0.0f64; m + 1];

    for i in 1..=n {
        curr[0] = i as f64;
        for j in 1..=m {
            let cost = if ac[i - 1] == bc[j - 1] {
                0.0
            } else if is_cjk_lookalike(ac[i - 1], bc[j - 1]) {
                0.35
            } else {
                1.0
            };
            let del = prev[j] + 1.0;
            let ins = curr[j - 1] + 1.0;
            let sub = prev[j - 1] + cost;
            curr[j] = del.min(ins).min(sub);
        }
        std::mem::swap(&mut prev, &mut curr);
    }
    prev[m]
}

fn count_char_or_lookalike_overlap(a: &str, b: &str) -> usize {
    b.chars()
        .filter(|&cb| a.chars().any(|ca| ca == cb || is_cjk_lookalike(ca, cb)))
        .count()
}

pub(crate) fn build_dict(augments: &HashMap<String, AugmentMeta>) -> Vec<AugmentDictEntry> {
    let mut dict: Vec<AugmentDictEntry> = augments
        .iter()
        .map(|(id, meta)| AugmentDictEntry {
            id: id.clone(),
            name: meta.name.clone(),
            rarity: meta.rarity,
        })
        .collect();
    dict.sort_by(|a, b| a.id.cmp(&b.id));
    dict
}

fn is_ui_chrome_noise(cleaned: &str) -> bool {
    matches!(
        cleaned,
        "海克斯"
            | "海克斯科技"
            | "海克斯强化"
            | "海克斯科技强化"
            | "海克斯大乱斗"
            | "海克斯科技大乱斗"
            | "选择一个"
            | "选择强化"
            | "选择一个强化"
            | "选择一个海克斯"
            | "选择一个海克斯强化"
            | "选择一个海克斯科技强化"
            | "白银"
            | "黄金"
            | "棱彩"
            | "刷新"
            | "重新随机"
            | "龙魂"
    )
}

/// Detect ARAM Mayhem / Arena Stat Anvil & Stat Shard banners/options so OCR & tracker
/// silently ignore them without emitting bogus `CardOffer` or `OfferDismissed` events.
pub fn is_stat_shard_banner_or_option(raw: &str) -> bool {
    let cleaned = clean_ocr_text(raw);
    if cleaned.is_empty() {
        return false;
    }
    const STAT_SHARD_TOKENS: &[&str] = &[
        "属性锻造",
        "锻体",
        "属性碎片",
        "锻造器",
        "适应之力",
        "技能急速",
        "基础生命值",
        "护甲与魔抗",
        "法术穿透",
        "穿甲",
        "攻击速度",
        "暴击几率",
        "移动速度",
        "治疗和护盾强度",
    ];
    STAT_SHARD_TOKENS.iter().any(|tok| cleaned.contains(tok))
}

const RIOT_CATEGORY_TAGS: &[&str] = &[
    "召唤师技能",
    "技能急速",
    "复原力",
    "伤害",
    "功能",
    "防御",
    "治疗",
    "护盾",
    "控制",
    "移动",
    "自动",
    "强化",
    "速度",
    "综合",
    "攻击",
    "法术",
    "生命",
    "暴击",
    "护甲",
    "魔抗",
    "棱彩",
    "黄金",
    "白银",
];

fn count_cjk_or_alnum(s: &str) -> usize {
    s.chars()
        .filter(|&c| ('\u{4E00}'..='\u{9FFF}').contains(&c) || c.is_ascii_alphanumeric())
        .count()
}

fn has_viable_stripped_title(s: &str) -> bool {
    let n = count_cjk_or_alnum(s);
    n >= 2 || (n == 1 && s.contains('\u{FF01}'))
}

pub(crate) fn canonical_root(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        if c.is_whitespace()
            || matches!(
                c,
                '-' | '—'
                    | '·'
                    | '!'
                    | '！'
                    | ':'
                    | '：'
                    | ','
                    | '，'
                    | '('
                    | ')'
                    | '（'
                    | '）'
                    | '“'
                    | '”'
                    | '"'
                    | '\''
            )
        {
            continue;
        }
        out.push(c.to_ascii_uppercase());
    }
    out.replace("0K", "OK")
}

fn push_unique_candidate(out: &mut Vec<String>, cand: String) {
    if !cand.is_empty() && !out.iter().any(|existing| existing == &cand) {
        out.push(cand);
    }
}

fn strip_trailing_category_tags(cleaned: &str) -> Option<String> {
    let mut cur = cleaned.to_string();
    let mut stripped_any = false;
    loop {
        let mut matched_tag = false;
        for &tag in RIOT_CATEGORY_TAGS {
            if let Some(prefix) = cur.strip_suffix(tag) {
                if has_viable_stripped_title(prefix) {
                    cur = prefix.to_string();
                    stripped_any = true;
                    matched_tag = true;
                    break;
                }
            }
        }
        if !matched_tag {
            break;
        }
    }
    stripped_any.then_some(cur)
}

fn strip_whitespace_separated_tags(raw: &str) -> Option<String> {
    let tokens: Vec<&str> = raw.split_whitespace().collect();
    if tokens.len() <= 1 {
        return None;
    }
    let kept: Vec<&str> = tokens
        .into_iter()
        .filter(|tok| {
            let norm = clean_ocr_text(tok);
            !RIOT_CATEGORY_TAGS.contains(&norm.as_str())
        })
        .collect();
    if kept.is_empty() {
        return None;
    }
    let joined = clean_ocr_text(&kept.join(""));
    has_viable_stripped_title(&joined).then_some(joined)
}

/// Build ordered OCR candidate strings from raw text:
/// 1. Full normalized text and first non-empty line (`\n` / `\r` split).
/// 2. Sub-tag stripped candidates (whitespace-separated or trailing Riot card category pills)
///    whenever stripping leaves >= 2 CJK/alphanumeric characters.
pub(crate) fn extract_ocr_candidates(raw: &str) -> Vec<String> {
    let mut candidates = Vec::new();
    let full = clean_ocr_text(raw);
    push_unique_candidate(&mut candidates, full.clone());

    let first_line = raw
        .split(['\n', '\r'])
        .map(str::trim)
        .find(|line| !line.is_empty());

    if let Some(line) = first_line {
        let line_clean = clean_ocr_text(line);
        push_unique_candidate(&mut candidates, line_clean.clone());
        if let Some(stripped_ws) = strip_whitespace_separated_tags(line) {
            push_unique_candidate(&mut candidates, stripped_ws);
        }
        if let Some(stripped_suffix) = strip_trailing_category_tags(&line_clean) {
            push_unique_candidate(&mut candidates, stripped_suffix);
        }
    }

    if let Some(stripped_ws) = strip_whitespace_separated_tags(raw) {
        push_unique_candidate(&mut candidates, stripped_ws);
    }
    if let Some(stripped_suffix) = strip_trailing_category_tags(&full) {
        push_unique_candidate(&mut candidates, stripped_suffix);
    }

    candidates
}

fn match_augment_single(
    ocr_clean: &str,
    detected_tier: Option<AugmentRarity>,
    dict: &[AugmentDictEntry],
) -> Option<(String, String, f64)> {
    let ocr_char_len = ocr_clean.chars().count();
    if ocr_char_len == 0 || ocr_char_len > 64 || dict.is_empty() || is_ui_chrome_noise(ocr_clean) {
        return None;
    }
    if is_stat_shard_banner_or_option(ocr_clean) && !dict.iter().any(|e| e.name == ocr_clean) {
        return None;
    }
    let bang_ocr = ocr_clean.chars().filter(|c| *c == '\u{FF01}').count() as isize;
    let ocr_canon = canonical_root(ocr_clean);

    let mut best: Option<(&AugmentDictEntry, f64)> = None;
    for entry in dict {
        if entry.name.ends_with("龙魂") && !ocr_clean.contains('龙') && !ocr_clean.contains('魂') {
            continue;
        }
        let entry_canon = canonical_root(&entry.name);
        let canon_dist = if !ocr_canon.is_empty() && !entry_canon.is_empty() {
            weighted_char_edit_distance(&ocr_canon, &entry_canon)
        } else {
            f64::INFINITY
        };
        let exact_canon = canon_dist == 0.0;

        let entry_char_len = entry.name.chars().count();
        let overlap_chars = count_char_or_lookalike_overlap(ocr_clean, &entry.name);
        if !exact_canon {
            if entry_char_len <= 4 && overlap_chars == 0 {
                continue;
            }
            if entry_char_len >= 4
                && (ocr_char_len < 2
                    || ocr_char_len < entry_char_len.div_ceil(2)
                    || overlap_chars < 2)
            {
                continue;
            }
        }
        let raw_dist = weighted_char_edit_distance(ocr_clean, &entry.name);
        let dist = raw_dist.min(canon_dist);
        if !exact_canon && entry_char_len >= 4 {
            let max_dist = (entry_char_len as f64 * 0.34).clamp(1.5, 2.2);
            if dist > max_dist {
                continue;
            }
        }
        let has_canon_twin = exact_canon
            && dict
                .iter()
                .filter(|other| canonical_root(&other.name) == entry_canon)
                .count()
                > 1;
        let tier_penalty = if exact_canon {
            match detected_tier {
                Some(t) if t != entry.rarity && has_canon_twin => 0.05,
                _ => 0.0,
            }
        } else {
            match detected_tier {
                Some(t) if t != entry.rarity => 0.55,
                _ => 0.0,
            }
        };
        let bang_ref = entry.name.chars().filter(|c| *c == '\u{FF01}').count() as isize;
        let bang_penalty = if exact_canon && !has_canon_twin {
            0.0
        } else {
            (bang_ocr - bang_ref).unsigned_abs() as f64 * 1.25
        };
        let total_cost = dist + tier_penalty + bang_penalty;

        if best.map(|(_, s)| total_cost < s).unwrap_or(true) {
            best = Some((entry, total_cost));
        }
    }

    if let Some((entry, cost)) = best {
        let char_len = entry.name.chars().count();
        let max_cost = if char_len <= 2 {
            1.0
        } else if char_len == 3 {
            1.35
        } else {
            (char_len as f64 * 0.38).clamp(1.8, 2.5)
        };
        if cost <= max_cost {
            return Some((entry.id.clone(), entry.name.clone(), cost));
        }
    }
    None
}

fn is_ordered_subsequence(needle: &[char], haystack: &[char]) -> bool {
    let mut ni = 0usize;
    for &hc in haystack {
        if ni < needle.len() && needle[ni] == hc {
            ni += 1;
        }
    }
    ni == needle.len()
}

/// Cursor-occlusion subsequence fallback:
/// When a mouse cursor covers 1–2 middle characters (e.g. `濒道` or `濒死道` for `濒死悟道`),
/// match an ordered 2..=4 CJK subsequence against canonical 3..=6 char augment roots
/// ONLY when there is a unique best match (or clear margin over runner-up).
fn match_augment_subsequence_fallback(
    ocr_clean: &str,
    detected_tier: Option<AugmentRarity>,
    dict: &[AugmentDictEntry],
) -> Option<(String, String, f64)> {
    if is_ui_chrome_noise(ocr_clean)
        || (is_stat_shard_banner_or_option(ocr_clean) && !dict.iter().any(|e| e.name == ocr_clean))
    {
        return None;
    }
    let ocr_canon = canonical_root(ocr_clean);
    let ocr_chars: Vec<char> = ocr_canon.chars().collect();
    if ocr_chars.len() < 2
        || ocr_chars.len() > 4
        || !ocr_chars.iter().all(|c| ('\u{4E00}'..='\u{9FFF}').contains(c))
    {
        return None;
    }

    let mut matches: Vec<(&AugmentDictEntry, f64)> = Vec::new();
    for entry in dict {
        if entry.name.ends_with("龙魂") && !ocr_clean.contains('龙') && !ocr_clean.contains('魂') {
            continue;
        }
        let entry_canon = canonical_root(&entry.name);
        let entry_chars: Vec<char> = entry_canon.chars().collect();
        if entry_chars.len() < 3
            || entry_chars.len() > 6
            || entry_chars.len() <= ocr_chars.len()
        {
            continue;
        }
        let missing = entry_chars.len() - ocr_chars.len();
        if missing > 2 || !is_ordered_subsequence(&ocr_chars, &entry_chars) {
            continue;
        }
        let matches_endpoints =
            ocr_chars[0] == entry_chars[0] && ocr_chars.last() == entry_chars.last();
        let tier_penalty = match detected_tier {
            Some(t) if t != entry.rarity => 0.45,
            _ => 0.0,
        };
        let endpoint_penalty = if matches_endpoints { 0.0 } else { 0.35 };
        let cost = (missing as f64) * 0.55 + endpoint_penalty + tier_penalty;
        matches.push((entry, cost));
    }

    if matches.is_empty() {
        return None;
    }
    matches.sort_by(|a, b| a.1.partial_cmp(&b.1).unwrap_or(std::cmp::Ordering::Equal));
    let (best_entry, best_cost) = matches[0];
    if let Some(&(runner_entry, runner_cost)) = matches.get(1) {
        if runner_entry.id != best_entry.id && (runner_cost - best_cost) < 0.35 {
            return None;
        }
    }
    Some((best_entry.id.clone(), best_entry.name.clone(), best_cost))
}

pub(crate) fn match_augment(
    raw_or_clean: &str,
    detected_tier: Option<AugmentRarity>,
    dict: &[AugmentDictEntry],
) -> Option<(String, String, f64)> {
    let candidates = extract_ocr_candidates(raw_or_clean);
    let mut best: Option<(String, String, f64)> = None;
    for cand in &candidates {
        if let Some(hit) = match_augment_single(cand, detected_tier, dict) {
            if best.as_ref().map(|b| hit.2 < b.2).unwrap_or(true) {
                best = Some(hit);
            }
        }
    }
    if best.is_some() {
        return best;
    }
    for cand in &candidates {
        if let Some(hit) = match_augment_subsequence_fallback(cand, detected_tier, dict) {
            if best.as_ref().map(|b| hit.2 < b.2).unwrap_or(true) {
                best = Some(hit);
            }
        }
    }
    best
}

/// Stretch luminance contrast for washed-out prismatic cyan/white or silver metallic titles:
/// maps dark background (< 95) toward 18 and bright glyph strokes (> 155) toward 248,
/// with a smooth linear ramp in between to preserve crisp antialiased edges.
#[cfg_attr(not(windows), allow(dead_code))]
pub(crate) fn enhance_contrast_rgba(crop: &RgbaImage) -> RgbaImage {
    let mut out = RgbaImage::new(crop.width(), crop.height());
    for (x, y, px) in crop.enumerate_pixels() {
        let luma = 0.299 * (px[0] as f64) + 0.587 * (px[1] as f64) + 0.114 * (px[2] as f64);
        let mapped = if luma <= 95.0 {
            18.0
        } else if luma >= 155.0 {
            248.0
        } else {
            18.0 + ((luma - 95.0) / 60.0) * (248.0 - 18.0)
        };
        let v = mapped.round().clamp(0.0, 255.0) as u8;
        out.put_pixel(x, y, image::Rgba([v, v, v, 255]));
    }
    out
}

/// Crop title region, upscale 2x with bicubic (CatmullRom) interpolation,
/// pad with 16px dark border `(16, 22, 32, 255)`, and output raw BGRA8 bytes.
#[cfg(windows)]
pub(crate) fn build_upscaled_bgra_crop(
    src: &RgbaImage,
    rect: PixelRect,
    high_contrast: bool,
) -> (u32, u32, Vec<u8>) {
    let sx = (rect.x.max(0) as u32).min(src.width().saturating_sub(1));
    let sy = (rect.y.max(0) as u32).min(src.height().saturating_sub(1));
    let sw = rect.w.min(src.width().saturating_sub(sx)).max(1);
    let sh = rect.h.min(src.height().saturating_sub(sy)).max(1);

    let sub = image::imageops::crop_imm(src, sx, sy, sw, sh).to_image();
    let pre = if high_contrast {
        enhance_contrast_rgba(&sub)
    } else {
        sub
    };
    let up_inner = resize(&pre, sw * 2, sh * 2, FilterType::CatmullRom);

    let pad = 16u32;
    let out_w = sw * 2 + pad * 2;
    let out_h = sh * 2 + pad * 2;
    let mut canvas = RgbaImage::from_pixel(out_w, out_h, Rgba([16, 22, 32, 255]));
    image::imageops::replace(&mut canvas, &up_inner, pad as i64, pad as i64);

    // Convert RGBA -> BGRA8 for direct zero-PNG WinRT SoftwareBitmap creation
    let mut bgra = canvas.into_raw();
    for px in bgra.chunks_exact_mut(4) {
        px.swap(0, 2);
    }
    (out_w, out_h, bgra)
}

/// Cross-platform mock OCR adapter for deterministic unit & pipeline tests on macOS/Linux/Windows.
/// Returns pre-configured raw OCR strings (run through real `clean_ocr_text` + `match_augment`!)
/// keyed by slot index or queued per call.
pub struct MockTitleOcrAdapter {
    dict: Vec<AugmentDictEntry>,
    /// Queue of responses (one Vec<String> per `recognize_titles` call).
    responses: std::sync::Mutex<std::collections::VecDeque<Vec<String>>>,
}

impl MockTitleOcrAdapter {
    pub fn new(augments: &HashMap<String, AugmentMeta>, responses: Vec<Vec<String>>) -> Self {
        Self {
            dict: build_dict(augments),
            responses: std::sync::Mutex::new(responses.into()),
        }
    }

    pub fn push_response(&self, texts: Vec<String>) {
        if let Ok(mut q) = self.responses.lock() {
            q.push_back(texts);
        }
    }
}

impl TitleOcrAdapter for MockTitleOcrAdapter {
    fn recognize_titles(
        &self,
        _frame: &RgbaImage,
        slots: &[(PixelRect, String)],
    ) -> Vec<Option<MatchedCardSlot>> {
        let texts = self
            .responses
            .lock()
            .ok()
            .and_then(|mut q| q.pop_front())
            .unwrap_or_default();

        slots
            .iter()
            .enumerate()
            .map(|(idx, (_rect, tier_hint))| {
                let raw = texts.get(idx)?;
                let clean = clean_ocr_text(raw);
                let tier = parse_tier_hint(tier_hint);
                let (aug_id, aug_name, _) = match_augment(raw, tier, &self.dict)?;
                Some(MatchedCardSlot {
                    slot: idx + 1,
                    detected_tier: tier,
                    ocr_clean: clean,
                    augment_id: aug_id,
                    augment_name: aug_name,
                })
            })
            .collect()
    }
}

/// Fast in-process WinRT `Windows.Media.Ocr (zh-CN)` adapter.
pub struct WinRtZhOcrAdapter {
    dict: Vec<AugmentDictEntry>,
    #[cfg(windows)]
    engine: windows::Media::Ocr::OcrEngine,
}

impl WinRtZhOcrAdapter {
    pub fn new(augments: &HashMap<String, AugmentMeta>) -> Result<Self, String> {
        let dict = build_dict(augments);

        #[cfg(windows)]
        {
            use windows::core::h;
            use windows::Globalization::Language;
            use windows::Media::Ocr::OcrEngine;
            use windows::Win32::System::WinRT::{RoInitialize, RO_INIT_MULTITHREADED};

            unsafe {
                let _ = RoInitialize(RO_INIT_MULTITHREADED);
            }
            let lang = Language::CreateLanguage(h!("zh-CN"))
                .map_err(|e| format!("CreateLanguage(zh-CN) failed: {e}"))?;
            let supported = OcrEngine::IsLanguageSupported(&lang)
                .map_err(|e| format!("IsLanguageSupported failed: {e}"))?;
            if !supported {
                return Err("Windows.Media.Ocr zh-CN language pack is not installed".to_string());
            }
            let engine = OcrEngine::TryCreateFromLanguage(&lang)
                .map_err(|e| format!("TryCreateFromLanguage(zh-CN) failed: {e}"))?;
            Ok(Self { dict, engine })
        }

        #[cfg(not(windows))]
        {
            Ok(Self { dict })
        }
    }

    #[cfg(windows)]
    fn create_software_bitmap(
        up_w: u32,
        up_h: u32,
        bgra: &[u8],
    ) -> Result<windows::Graphics::Imaging::SoftwareBitmap, String> {
        use windows::Graphics::Imaging::{BitmapPixelFormat, SoftwareBitmap};
        use windows::Storage::Streams::DataWriter;

        let writer = DataWriter::new().map_err(|e| format!("DataWriter::new: {e}"))?;
        writer
            .WriteBytes(bgra)
            .map_err(|e| format!("WriteBytes: {e}"))?;
        let ibuf = writer
            .DetachBuffer()
            .map_err(|e| format!("DetachBuffer: {e}"))?;
        SoftwareBitmap::CreateCopyFromBuffer(
            &ibuf,
            BitmapPixelFormat::Bgra8,
            up_w as i32,
            up_h as i32,
        )
        .map_err(|e| format!("CreateCopyFromBuffer: {e}"))
    }

    #[cfg(windows)]
    fn start_ocr_async(
        &self,
        frame: &RgbaImage,
        rect: PixelRect,
        high_contrast: bool,
    ) -> Result<windows::Foundation::IAsyncOperation<windows::Media::Ocr::OcrResult>, String> {
        let (up_w, up_h, bgra) = build_upscaled_bgra_crop(frame, rect, high_contrast);
        let soft_bmp = Self::create_software_bitmap(up_w, up_h, &bgra)?;
        self.engine
            .RecognizeAsync(&soft_bmp)
            .map_err(|e| format!("RecognizeAsync: {e}"))
    }

    #[cfg(windows)]
    fn recognize_single_slot(
        &self,
        frame: &RgbaImage,
        slot_num: usize,
        rect: PixelRect,
        tier: Option<AugmentRarity>,
        high_contrast: bool,
    ) -> Option<MatchedCardSlot> {
        let raw = self
            .start_ocr_async(frame, rect, high_contrast)
            .ok()
            .and_then(|op| op.get().ok())
            .and_then(|r| r.Text().ok())
            .map(|h| h.to_string_lossy())
            .unwrap_or_default();
        let res = clean_ocr_text(&raw);
        match_augment(&raw, tier, &self.dict).map(|(id, nm, _)| MatchedCardSlot {
            slot: slot_num,
            detected_tier: tier,
            ocr_clean: res,
            augment_id: id,
            augment_name: nm,
        })
    }

    /// Recognize a subset of title boxes in ONE single vertically-stitched WinRT OCR pass (~18-30ms),
    /// with instant per-slot fallback + high-contrast second pass if any row is merged or missed.
    #[cfg(windows)]
    pub fn recognize_title_rects_fast(
        &self,
        frame: &RgbaImage,
        rects_and_tiers: &[(usize, PixelRect, Option<AugmentRarity>)],
    ) -> Vec<Option<MatchedCardSlot>> {
        if rects_and_tiers.is_empty() {
            return Vec::new();
        }
        if rects_and_tiers.len() == 1 {
            let (slot_num, rect, tier) = rects_and_tiers[0];
            let matched = self
                .recognize_single_slot(frame, slot_num, rect, tier, false)
                .or_else(|| self.recognize_single_slot(frame, slot_num, rect, tier, true));
            return vec![matched];
        }

        let crops: Vec<(u32, u32, Vec<u8>)> = rects_and_tiers
            .iter()
            .map(|(_, r, _)| build_upscaled_bgra_crop(frame, *r, false))
            .collect();
        let max_w = crops.iter().map(|c| c.0).max().unwrap_or(64);
        let row_h = crops.iter().map(|c| c.1).max().unwrap_or(64);
        let gap = 28u32;
        let stride_y = row_h + gap;
        let total_h = stride_y * (crops.len() as u32);

        let mut canvas_bgra = vec![0u8; (max_w * total_h * 4) as usize];
        for px in canvas_bgra.chunks_exact_mut(4) {
            px[0] = 32; // B
            px[1] = 22; // G
            px[2] = 16; // R
            px[3] = 255;
        }

        for (idx, (cw, ch, cbuf)) in crops.iter().enumerate() {
            let y_off = (idx as u32) * stride_y;
            for y in 0..*ch {
                let dst_row_start = (((y_off + y) * max_w) * 4) as usize;
                let src_row_start = ((y * (*cw)) * 4) as usize;
                let byte_len = ((*cw) * 4) as usize;
                canvas_bgra[dst_row_start..dst_row_start + byte_len]
                    .copy_from_slice(&cbuf[src_row_start..src_row_start + byte_len]);
            }
        }

        let mut row_texts = vec![String::new(); rects_and_tiers.len()];
        if let Ok(soft_bmp) = Self::create_software_bitmap(max_w, total_h, &canvas_bgra) {
            if let Ok(op) = self.engine.RecognizeAsync(&soft_bmp) {
                if let Ok(ocr_res) = op.get() {
                    if let Ok(lines) = ocr_res.Lines() {
                        let line_count = lines.Size().unwrap_or(0);
                        for li in 0..line_count {
                            if let Ok(line) = lines.GetAt(li) {
                                let center_y = line
                                    .Words()
                                    .ok()
                                    .and_then(|w| w.GetAt(0).ok())
                                    .and_then(|w0| w0.BoundingRect().ok())
                                    .map(|r| r.Y + r.Height * 0.5)
                                    .unwrap_or(0.0);
                                let row_idx = ((center_y.max(0.0) as u32) / stride_y)
                                    .min((rects_and_tiers.len() - 1) as u32)
                                    as usize;
                                if let Ok(txt) = line.Text() {
                                    if !row_texts[row_idx].is_empty() {
                                        row_texts[row_idx].push('\n');
                                    }
                                    row_texts[row_idx].push_str(&txt.to_string_lossy());
                                }
                            }
                        }
                    }
                }
            }
        }

        let mut results = Vec::with_capacity(rects_and_tiers.len());
        let mut fallback_indices = Vec::new();

        for (i, &(slot_num, _rect, tier)) in rects_and_tiers.iter().enumerate() {
            let clean = clean_ocr_text(&row_texts[i]);
            if let Some((aug_id, aug_name, _)) = match_augment(&row_texts[i], tier, &self.dict) {
                results.push(Some(MatchedCardSlot {
                    slot: slot_num,
                    detected_tier: tier,
                    ocr_clean: clean,
                    augment_id: aug_id,
                    augment_name: aug_name,
                }));
            } else {
                results.push(None);
                fallback_indices.push(i);
            }
        }

        if !fallback_indices.is_empty() {
            let mut ops = Vec::new();
            for &i in &fallback_indices {
                let (_, rect, _) = rects_and_tiers[i];
                if let Ok(op) = self.start_ocr_async(frame, rect, false) {
                    ops.push((i, op));
                }
            }
            for (i, op) in ops {
                let (slot_num, rect, tier) = rects_and_tiers[i];
                if let Ok(res) = op.get() {
                    let raw = res.Text().map(|h| h.to_string_lossy()).unwrap_or_default();
                    let clean = clean_ocr_text(&raw);
                    if let Some((aug_id, aug_name, _)) = match_augment(&raw, tier, &self.dict) {
                        results[i] = Some(MatchedCardSlot {
                            slot: slot_num,
                            detected_tier: tier,
                            ocr_clean: clean,
                            augment_id: aug_id,
                            augment_name: aug_name,
                        });
                    }
                }
                if results[i].is_none() {
                    results[i] = self.recognize_single_slot(frame, slot_num, rect, tier, true);
                }
            }
        }

        results
    }

    #[cfg(not(windows))]
    pub fn recognize_title_rects_fast(
        &self,
        _frame: &RgbaImage,
        rects_and_tiers: &[(usize, PixelRect, Option<AugmentRarity>)],
    ) -> Vec<Option<MatchedCardSlot>> {
        let _ = &self.dict;
        vec![None; rects_and_tiers.len()]
    }
}

impl TitleOcrAdapter for WinRtZhOcrAdapter {
    fn recognize_titles(
        &self,
        frame: &RgbaImage,
        slots: &[(PixelRect, String)],
    ) -> Vec<Option<MatchedCardSlot>> {
        let mapped: Vec<(usize, PixelRect, Option<AugmentRarity>)> = slots
            .iter()
            .enumerate()
            .map(|(idx, (rect, hint))| (idx + 1, *rect, parse_tier_hint(hint)))
            .collect();
        self.recognize_title_rects_fast(frame, &mapped)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_dict() -> Vec<AugmentDictEntry> {
        vec![
            AugmentDictEntry {
                id: "1001".to_string(),
                name: "易损".to_string(),
                rarity: AugmentRarity::Gold,
            },
            AugmentDictEntry {
                id: "1002".to_string(),
                name: "升级：风暴狂涌".to_string(),
                rarity: AugmentRarity::Prismatic,
            },
            AugmentDictEntry {
                id: "1003".to_string(),
                name: "罪恶快感".to_string(),
                rarity: AugmentRarity::Silver,
            },
            AugmentDictEntry {
                id: "1004".to_string(),
                name: "罪恶快感！".to_string(),
                rarity: AugmentRarity::Gold,
            },
        ]
    }

    #[test]
    fn ocr_rejects_zero_overlap_2char_false_positives() {
        let dict = sample_dict();
        for noise in ["商店", "设置", "确定"] {
            let clean = clean_ocr_text(noise);
            assert!(
                match_augment(&clean, None, &dict).is_none(),
                "noise `{noise}` should not false-match 2-char augment"
            );
        }
    }

    #[test]
    fn ocr_matches_cjk_visual_lookalike() {
        let dict = sample_dict();
        let clean = clean_ocr_text("易 埙");
        let matched = match_augment(&clean, Some(AugmentRarity::Gold), &dict)
            .expect("visual lookalike 易埙 should match 易损");
        assert_eq!(matched.0, "1001");
        assert_eq!(matched.1, "易损");
        assert!(matched.2 < 0.5);
    }

    #[test]
    fn ocr_normalizes_ascii_punctuation_to_fullwidth_zero_cost() {
        let dict = sample_dict();
        let clean = clean_ocr_text("升级: 风暴狂涌");
        assert_eq!(clean, "升级：风暴狂涌");
        let matched = match_augment(&clean, Some(AugmentRarity::Prismatic), &dict)
            .expect("ASCII colon should match fullwidth colon");
        assert_eq!(matched.0, "1002");
        assert_eq!(matched.2, 0.0);
    }

    #[test]
    fn ocr_twin_exclamation_disambiguation_holds() {
        let dict = sample_dict();
        let with_bar = clean_ocr_text("罪恶快感|");
        let m1 = match_augment(&with_bar, None, &dict).expect("should match 罪恶快感！");
        assert_eq!(m1.0, "1004");

        let plain = clean_ocr_text("罪恶快感");
        let m2 = match_augment(&plain, None, &dict).expect("should match 罪恶快感");
        assert_eq!(m2.0, "1003");
    }

    #[test]
    fn ocr_enhance_contrast_rgba_stretches_low_contrast_prismatic_glyphs() {
        let mut crop = RgbaImage::from_pixel(4, 2, image::Rgba([80, 88, 92, 255]));
        // Low-contrast bright glyph pixels (luma ~162)
        crop.put_pixel(1, 0, image::Rgba([160, 165, 170, 255]));
        // Mid-tone antialiased edge pixel (luma ~125)
        crop.put_pixel(2, 0, image::Rgba([125, 125, 125, 255]));

        let enhanced = enhance_contrast_rgba(&crop);
        assert_eq!(enhanced.dimensions(), (4, 2));
        assert_eq!(enhanced.get_pixel(0, 0)[0], 18);
        assert_eq!(enhanced.get_pixel(1, 0)[0], 248);
        let mid = enhanced.get_pixel(2, 0)[0];
        assert!(mid > 100 && mid < 165, "antialiased edge preserved: {mid}");
    }

    #[test]
    fn ocr_rejects_ui_banner_chrome_noise() {
        let mut dict = sample_dict();
        dict.extend([
            AugmentDictEntry {
                id: "1416".to_string(),
                name: "海克斯科技龙魂".to_string(),
                rarity: AugmentRarity::Silver,
            },
            AugmentDictEntry {
                id: "1046".to_string(),
                name: "炼狱龙魂".to_string(),
                rarity: AugmentRarity::Silver,
            },
            AugmentDictEntry {
                id: "1308".to_string(),
                name: "火狐".to_string(),
                rarity: AugmentRarity::Silver,
            },
        ]);

        for noise in [
            "海克斯科技",
            "海克斯科技强化",
            "选择一个海克斯",
            "海克斯大乱斗",
            "龙魂",
            "棱彩",
        ] {
            let clean = clean_ocr_text(noise);
            assert!(
                match_augment(&clean, None, &dict).is_none(),
                "UI banner noise `{noise}` must return None"
            );
        }
    }

    #[test]
    fn ocr_still_matches_dragon_souls_and_short_augments() {
        let mut dict = sample_dict();
        dict.extend([
            AugmentDictEntry {
                id: "1416".to_string(),
                name: "海克斯科技龙魂".to_string(),
                rarity: AugmentRarity::Silver,
            },
            AugmentDictEntry {
                id: "1046".to_string(),
                name: "炼狱龙魂".to_string(),
                rarity: AugmentRarity::Silver,
            },
            AugmentDictEntry {
                id: "1308".to_string(),
                name: "火狐".to_string(),
                rarity: AugmentRarity::Silver,
            },
        ]);

        for (raw, expected_id) in [
            ("海克斯科技龙魂", "1416"),
            ("海克斯科龙魂", "1416"),
            ("炼狱龙魂", "1046"),
            ("火狐", "1308"),
        ] {
            let clean = clean_ocr_text(raw);
            let matched = match_augment(&clean, Some(AugmentRarity::Silver), &dict)
                .unwrap_or_else(|| panic!("expected `{raw}` to match `{expected_id}`"));
            assert_eq!(matched.0, expected_id);
        }
    }

    #[test]
    fn ocr_silently_filters_stat_anvil_and_stat_shard_options() {
        let dict = sample_dict();
        for stat_text in [
            "属性锻造",
            "锻体",
            "属性碎片",
            "锻造器",
            "适应之力 +25",
            "技能急速 +15",
            "基础生命值",
            "护甲与魔抗",
            "法术穿透",
            "穿甲",
            "攻击速度 +20%",
            "暴击几率",
            "移动速度",
            "治疗和护盾强度",
        ] {
            assert!(
                is_stat_shard_banner_or_option(stat_text),
                "`{stat_text}` must be detected as stat shard"
            );
            let clean = clean_ocr_text(stat_text);
            assert!(
                match_augment(&clean, None, &dict).is_none(),
                "stat shard `{stat_text}` must return None from match_augment"
            );
        }
        assert!(!is_stat_shard_banner_or_option("罪恶快感！"));
        assert!(!is_stat_shard_banner_or_option("升级：风暴狂涌"));
    }

    #[test]
    fn ocr_strips_riot_category_tags_and_resolves_live_cn_offers() {
        let dict = vec![
            AugmentDictEntry {
                id: "2102".to_string(),
                name: "高压锅".to_string(),
                rarity: AugmentRarity::Silver,
            },
            AugmentDictEntry {
                id: "2001".to_string(),
                name: "扳机炼狱".to_string(),
                rarity: AugmentRarity::Prismatic,
            },
            AugmentDictEntry {
                id: "2002".to_string(),
                name: "利刃华尔兹".to_string(),
                rarity: AugmentRarity::Prismatic,
            },
            AugmentDictEntry {
                id: "2003".to_string(),
                name: "夺金".to_string(),
                rarity: AugmentRarity::Prismatic,
            },
        ];

        for (raw, tier, expected_id, expected_name) in [
            ("高压锅\n伤害", Some(AugmentRarity::Silver), "2102", "高压锅"),
            ("高压锅 自动", Some(AugmentRarity::Gold), "2102", "高压锅"),
            ("扳机炼狱\n伤害", Some(AugmentRarity::Prismatic), "2001", "扳机炼狱"),
            ("板机炼狱 伤害", Some(AugmentRarity::Silver), "2001", "扳机炼狱"),
            ("利刃华尔兹\n伤害 功能", Some(AugmentRarity::Prismatic), "2002", "利刃华尔兹"),
            ("夺金\n功能", Some(AugmentRarity::Prismatic), "2003", "夺金"),
            ("夺金 功能", Some(AugmentRarity::Silver), "2003", "夺金"),
        ] {
            let matched = match_augment(raw, tier, &dict)
                .unwrap_or_else(|| panic!("expected `{raw}` to match `{expected_name}`"));
            assert_eq!(matched.0, expected_id, "raw=`{raw}`");
            assert_eq!(matched.1, expected_name, "raw=`{raw}`");
        }
    }

    #[test]
    fn all_238_augments_match_100_percent_under_subtags_and_tier_shift() {
        let root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .expect("project root")
            .to_path_buf();
        let db = crate::stats_db::StatsDb::load_from_root(&root).expect("StatsDb");
        let dict = build_dict(&db.augments);
        assert!(
            dict.len() >= 238,
            "Expected at least 238 augments in data/aramhex/augments.json, got {}",
            dict.len()
        );

        let mut canon_counts: HashMap<String, usize> = HashMap::new();
        for entry in &dict {
            *canon_counts.entry(canonical_root(&entry.name)).or_insert(0) += 1;
        }

        for entry in &dict {
            let wrong_tier = match entry.rarity {
                AugmentRarity::Silver => AugmentRarity::Gold,
                AugmentRarity::Gold | AugmentRarity::Prismatic => AugmentRarity::Silver,
            };

            // (a) exact name with wrong DetectedTier
            let hit_a = match_augment(&entry.name, Some(wrong_tier), &dict).unwrap_or_else(|| {
                panic!(
                    "(a) exact name with wrong tier failed for {} ({})",
                    entry.id, entry.name
                )
            });
            assert_eq!(
                hit_a.0, entry.id,
                "(a) wrong ID for {} ({}): got {} ({})",
                entry.id, entry.name, hit_a.0, hit_a.1
            );

            // (b) name + "\n伤害", name + " 功能", name + "\n自动"
            for suffix in ["\n伤害", " 功能", "\n自动"] {
                let raw = format!("{}{}", entry.name, suffix);
                let hit_b = match_augment(&raw, Some(wrong_tier), &dict).unwrap_or_else(|| {
                    panic!(
                        "(b) subtag `{suffix}` failed for {} ({})",
                        entry.id, entry.name
                    )
                });
                assert_eq!(
                    hit_b.0, entry.id,
                    "(b) subtag `{suffix}` wrong ID for {} ({}): got {} ({})",
                    entry.id, entry.name, hit_b.0, hit_b.1
                );
            }

            // (c) punctuation-stripped / lowercase variant (for unique canonical roots)
            let is_unique_canon = canon_counts
                .get(&canonical_root(&entry.name))
                .copied()
                .unwrap_or(0)
                == 1;
            if is_unique_canon
                && (entry.name.contains('-')
                    || entry.name.contains('！')
                    || entry.name.contains('：')
                    || entry.name.contains("OK"))
            {
                let stripped = canonical_root(&entry.name).to_ascii_lowercase();
                let hit_c =
                    match_augment(&stripped, Some(wrong_tier), &dict).unwrap_or_else(|| {
                        panic!(
                            "(c) stripped/lower `{stripped}` failed for {} ({})",
                            entry.id, entry.name
                        )
                    });
                assert_eq!(
                    hit_c.0, entry.id,
                    "(c) stripped/lower `{stripped}` wrong ID for {} ({}): got {} ({})",
                    entry.id, entry.name, hit_c.0, hit_c.1
                );
            }
        }

        // Explicit canonical lookalike & punctuation edge cases
        for (raw, expected_id) in [
            ("纯粹主义者术师", "2018"),
            ("回力0k镖", "1061"),
            ("回力ok镖", "1061"),
        ] {
            let hit = match_augment(raw, Some(AugmentRarity::Silver), &dict)
                .unwrap_or_else(|| panic!("expected `{raw}` to match `{expected_id}`"));
            assert_eq!(hit.0, expected_id, "raw=`{raw}`");
        }
        let bang_hit = match_augment("邦", Some(AugmentRarity::Silver), &dict)
            .expect("expected `邦` to match `邦！`");
        assert_eq!(bang_hit.1, "邦！");
    }

    #[test]
    fn ocr_cursor_occlusion_subsequence_and_live_cn_subtags() {
        let root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .expect("project root")
            .to_path_buf();
        let db = crate::stats_db::StatsDb::load_from_root(&root).expect("StatsDb");
        let dict = build_dict(&db.augments);

        for (raw, tier, expected_name) in [
            ("濒道", Some(AugmentRarity::Prismatic), "濒死悟道"),
            ("濒死道", Some(AugmentRarity::Prismatic), "濒死悟道"),
            ("濒死悟道\n伤害 复原力", Some(AugmentRarity::Prismatic), "濒死悟道"),
            ("尤里卡\n速度", Some(AugmentRarity::Prismatic), "尤里卡"),
            ("回归基本功\n综合", Some(AugmentRarity::Prismatic), "回归基本功"),
            ("终极不可阻挡\n复原力", Some(AugmentRarity::Silver), "终极不可阻挡"),
            ("双生火焰\n伤害", Some(AugmentRarity::Silver), "双生火焰"),
            ("升级：中娅\n功能", Some(AugmentRarity::Silver), "升级：中娅"),
        ] {
            let hit = match_augment(raw, tier, &dict)
                .unwrap_or_else(|| panic!("expected `{raw}` to match `{expected_name}`"));
            assert_eq!(hit.1, expected_name, "raw=`{raw}`");
        }
    }
}
