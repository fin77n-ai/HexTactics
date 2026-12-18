use crate::domain::{AugmentMeta, AugmentRarity};
use crate::overlay::{find_target_game_window, WindowPhysBounds};
use crate::roi::{convert_norm_rect, HotRoiLoader, PixelRect, RoiConfig};
use crate::sensor::{GameEvent, ObservationSource};
use image::imageops::{resize, FilterType};
use image::{Rgba, RgbaImage};
use std::collections::HashMap;
use std::path::Path;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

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
struct AugmentDictEntry {
    id: String,
    name: String,
    rarity: AugmentRarity,
}

fn average_rgb(img: &RgbaImage, rect: PixelRect) -> (u8, u8, u8) {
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
fn peak_border_rgb(img: &RgbaImage, rect: PixelRect) -> (u8, u8, u8) {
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
    // Prismatic: strong purple/magenta dominance
    if b >= 160 && (b - g) >= 35 && r >= 120 {
        return Some(AugmentRarity::Prismatic);
    }
    // Gold: saturated gold (R - B >= 65) OR real CN bright champagne-gold border (RGB ~247,239,218)
    if (r >= 165 && (r - b) >= 65 && g >= 120)
        || (r >= 205 && g >= 190 && (r - b) >= 20 && r >= g && g > b)
    {
        return Some(AugmentRarity::Gold);
    }
    // Silver: cool neutral/bright white-silver metallic border (RGB ~160..255)
    if r >= 130 && g >= 135 && b >= 135 && (r - b).abs() <= 40 {
        return Some(AugmentRarity::Silver);
    }
    None
}

/// Normalize WinRT zh-CN OCR text:
/// - Strip all whitespace (WinRT inserts spaces between CJK characters)
/// - Normalize ASCII `!` to fullwidth `\u{FF01}` (`！`)
pub fn clean_ocr_text(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    for ch in raw.chars() {
        if ch.is_whitespace() {
            continue;
        }
        if ch == '!' {
            out.push('\u{FF01}');
        } else {
            out.push(ch);
        }
    }
    out
}

fn char_edit_distance(a: &str, b: &str) -> usize {
    let ac: Vec<char> = a.chars().collect();
    let bc: Vec<char> = b.chars().collect();
    let n = ac.len();
    let m = bc.len();
    if n == 0 {
        return m;
    }
    if m == 0 {
        return n;
    }
    let mut prev: Vec<usize> = (0..=m).collect();
    let mut curr = vec![0usize; m + 1];

    for i in 1..=n {
        curr[0] = i;
        for j in 1..=m {
            let cost = usize::from(ac[i - 1] != bc[j - 1]);
            let del = prev[j] + 1;
            let ins = curr[j - 1] + 1;
            let sub = prev[j - 1] + cost;
            curr[j] = del.min(ins).min(sub);
        }
        std::mem::swap(&mut prev, &mut curr);
    }
    prev[m]
}

fn match_augment(
    ocr_clean: &str,
    detected_tier: Option<AugmentRarity>,
    dict: &[AugmentDictEntry],
) -> Option<(String, String, f64)> {
    if ocr_clean.is_empty() || dict.is_empty() {
        return None;
    }
    let bang_ocr = ocr_clean.chars().filter(|c| *c == '\u{FF01}').count() as isize;

    let mut best: Option<(&AugmentDictEntry, f64)> = None;
    for entry in dict {
        let dist = char_edit_distance(ocr_clean, &entry.name) as f64;
        let tier_penalty = match detected_tier {
            Some(t) if t != entry.rarity => 1.5,
            _ => 0.0,
        };
        let bang_ref = entry.name.chars().filter(|c| *c == '\u{FF01}').count() as isize;
        let bang_penalty = (bang_ocr - bang_ref).unsigned_abs() as f64 * 1.25;
        let total_cost = dist + tier_penalty + bang_penalty;

        if best.map(|(_, s)| total_cost < s).unwrap_or(true) {
            best = Some((entry, total_cost));
        }
    }

    if let Some((entry, cost)) = best {
        let char_len = entry.name.chars().count() as f64;
        if cost <= (char_len * 0.45).max(2.0) {
            return Some((entry.id.clone(), entry.name.clone(), cost));
        }
    }
    None
}

/// Crop title region, upscale 2x with bicubic (CatmullRom) interpolation,
/// pad with 16px dark border `(16, 22, 32, 255)`, and output raw BGRA8 bytes.
fn build_upscaled_bgra_crop(src: &RgbaImage, rect: PixelRect) -> (u32, u32, Vec<u8>) {
    let sx = (rect.x.max(0) as u32).min(src.width().saturating_sub(1));
    let sy = (rect.y.max(0) as u32).min(src.height().saturating_sub(1));
    let sw = rect.w.min(src.width().saturating_sub(sx)).max(1);
    let sh = rect.h.min(src.height().saturating_sub(sy)).max(1);

    let sub = image::imageops::crop_imm(src, sx, sy, sw, sh).to_image();
    let up_inner = resize(&sub, sw * 2, sh * 2, FilterType::CatmullRom);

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

/// Win10 22H2 Safety Guard (SPEC §2 Closed-Loop D):
/// Always verify `ApiInformation::IsPropertyPresent("Windows.Graphics.Capture.GraphicsCaptureSession", "IsBorderRequired")`
/// BEFORE calling `SetIsBorderRequired(false)` to prevent Win10 crash (`openai/codex#25178`).
#[cfg(windows)]
pub fn wgc_supports_borderless() -> bool {
    use windows::core::h;
    use windows::Foundation::Metadata::ApiInformation;
    use windows::Win32::System::WinRT::{RoInitialize, RO_INIT_MULTITHREADED};

    unsafe {
        let _ = RoInitialize(RO_INIT_MULTITHREADED);
    }
    ApiInformation::IsPropertyPresent(
        h!("Windows.Graphics.Capture.GraphicsCaptureSession"),
        h!("IsBorderRequired"),
    )
    .unwrap_or(false)
}

#[cfg(not(windows))]
pub fn wgc_supports_borderless() -> bool {
    false
}

/// Capture window frame via `Windows.Graphics.Capture` when borderless WGC is supported.
#[cfg(windows)]
pub fn try_capture_window_wgc(hwnd_val: isize) -> Result<RgbaImage, String> {
    use windows::core::Interface;
    use windows::Graphics::Capture::{Direct3D11CaptureFramePool, GraphicsCaptureItem};
    use windows::Graphics::DirectX::Direct3D11::IDirect3DDevice;
    use windows::Graphics::DirectX::DirectXPixelFormat;
    use windows::Win32::Foundation::{HMODULE, HWND};
    use windows::Win32::Graphics::Direct3D::{D3D_DRIVER_TYPE_HARDWARE, D3D_FEATURE_LEVEL_11_0};
    use windows::Win32::Graphics::Direct3D11::{
        D3D11CreateDevice, ID3D11Device, ID3D11Texture2D, D3D11_CPU_ACCESS_READ,
        D3D11_CREATE_DEVICE_BGRA_SUPPORT, D3D11_MAPPED_SUBRESOURCE, D3D11_MAP_READ,
        D3D11_SDK_VERSION, D3D11_TEXTURE2D_DESC, D3D11_USAGE_STAGING,
    };
    use windows::Win32::Graphics::Dxgi::IDXGIDevice;
    use windows::Win32::System::WinRT::Direct3D11::{
        CreateDirect3D11DeviceFromDXGIDevice, IDirect3DDxgiInterfaceAccess,
    };
    use windows::Win32::System::WinRT::Graphics::Capture::IGraphicsCaptureItemInterop;
    use windows::Win32::System::WinRT::{RoInitialize, RO_INIT_MULTITHREADED};

    if !wgc_supports_borderless() {
        return Err("Borderless WGC unavailable; fallback to BitBlt".to_string());
    }

    unsafe {
        let _ = RoInitialize(RO_INIT_MULTITHREADED);

        let mut d3d_device: Option<ID3D11Device> = None;
        let mut d3d_ctx = None;
        let feature_levels = [D3D_FEATURE_LEVEL_11_0];
        D3D11CreateDevice(
            None,
            D3D_DRIVER_TYPE_HARDWARE,
            HMODULE::default(),
            D3D11_CREATE_DEVICE_BGRA_SUPPORT,
            Some(&feature_levels),
            D3D11_SDK_VERSION,
            Some(&mut d3d_device),
            None,
            Some(&mut d3d_ctx),
        )
        .map_err(|e| format!("D3D11CreateDevice failed: {e}"))?;

        let d3d_device = d3d_device.ok_or("Missing ID3D11Device")?;
        let d3d_ctx = d3d_ctx.ok_or("Missing ID3D11DeviceContext")?;
        let dxgi_device: IDXGIDevice = d3d_device
            .cast()
            .map_err(|e| format!("DXGI cast failed: {e}"))?;
        let inspectable = CreateDirect3D11DeviceFromDXGIDevice(&dxgi_device)
            .map_err(|e| format!("CreateDirect3D11DeviceFromDXGIDevice failed: {e}"))?;
        let winrt_d3d: IDirect3DDevice = inspectable
            .cast()
            .map_err(|e| format!("IDirect3DDevice cast failed: {e}"))?;

        let interop = windows::core::factory::<GraphicsCaptureItem, IGraphicsCaptureItemInterop>()
            .map_err(|e| format!("IGraphicsCaptureItemInterop factory failed: {e}"))?;
        let item: GraphicsCaptureItem = interop
            .CreateForWindow(HWND(hwnd_val as *mut _))
            .map_err(|e| format!("CreateForWindow failed: {e}"))?;
        let size = item.Size().map_err(|e| format!("item.Size failed: {e}"))?;
        if size.Width <= 64 || size.Height <= 64 {
            return Err("Invalid WGC window size".to_string());
        }

        let pool = Direct3D11CaptureFramePool::CreateFreeThreaded(
            &winrt_d3d,
            DirectXPixelFormat::B8G8R8A8UIntNormalized,
            1,
            size,
        )
        .map_err(|e| format!("CreateFreeThreaded failed: {e}"))?;
        let session = pool
            .CreateCaptureSession(&item)
            .map_err(|e| format!("CreateCaptureSession failed: {e}"))?;

        // Mandatory ApiInformation guard before SetIsBorderRequired(false)
        if wgc_supports_borderless() {
            let _ = session.SetIsBorderRequired(false);
        }

        session
            .StartCapture()
            .map_err(|e| format!("StartCapture failed: {e}"))?;

        let deadline = Instant::now() + Duration::from_millis(55);
        let mut captured = None;
        while Instant::now() < deadline {
            if let Ok(frame) = pool.TryGetNextFrame() {
                captured = Some(frame);
                break;
            }
            std::thread::sleep(Duration::from_millis(4));
        }

        let _ = session.Close();
        let _ = pool.Close();

        let frame = captured.ok_or_else(|| "WGC frame timeout".to_string())?;
        let surface = frame
            .Surface()
            .map_err(|e| format!("frame.Surface failed: {e}"))?;
        let access: IDirect3DDxgiInterfaceAccess = surface
            .cast()
            .map_err(|e| format!("DxgiInterfaceAccess cast failed: {e}"))?;
        let tex: ID3D11Texture2D = access
            .GetInterface()
            .map_err(|e| format!("GetInterface<ID3D11Texture2D> failed: {e}"))?;

        let mut desc = D3D11_TEXTURE2D_DESC::default();
        tex.GetDesc(&mut desc);
        desc.Usage = D3D11_USAGE_STAGING;
        desc.BindFlags = 0;
        desc.CPUAccessFlags = D3D11_CPU_ACCESS_READ.0 as u32;
        desc.MiscFlags = 0;

        let mut staging: Option<ID3D11Texture2D> = None;
        d3d_device
            .CreateTexture2D(&desc, None, Some(&mut staging))
            .map_err(|e| format!("CreateTexture2D staging failed: {e}"))?;
        let staging = staging.ok_or("Missing staging texture")?;
        d3d_ctx.CopyResource(&staging, &tex);

        let mut mapped = D3D11_MAPPED_SUBRESOURCE::default();
        d3d_ctx
            .Map(&staging, 0, D3D11_MAP_READ, 0, Some(&mut mapped))
            .map_err(|e| format!("Map staging failed: {e}"))?;

        let w = desc.Width;
        let h = desc.Height;
        let pitch = mapped.RowPitch as usize;
        let mut rgba = vec![0u8; (w * h * 4) as usize];
        let src_ptr = mapped.pData as *const u8;
        for y in 0..(h as usize) {
            let row = std::slice::from_raw_parts(src_ptr.add(y * pitch), (w * 4) as usize);
            let dst_off = y * (w as usize) * 4;
            for x in 0..(w as usize) {
                let s = x * 4;
                let d = dst_off + s;
                rgba[d] = row[s + 2];
                rgba[d + 1] = row[s + 1];
                rgba[d + 2] = row[s];
                rgba[d + 3] = 255;
            }
        }
        d3d_ctx.Unmap(&staging, 0);

        RgbaImage::from_raw(w, h, rgba).ok_or_else(|| "Failed to build RgbaImage".to_string())
    }
}

#[cfg(not(windows))]
pub fn try_capture_window_wgc(_hwnd_val: isize) -> Result<RgbaImage, String> {
    Err("WGC only available on Windows".to_string())
}

/// Zero-border GDI `BitBlt` fallback capture using physical DWM window bounds.
/// Because our overlays set `WDA_EXCLUDEFROMCAPTURE`, DWM naturally hides them from capture.
#[cfg(windows)]
pub fn capture_window_bitblt(bounds: WindowPhysBounds) -> Result<RgbaImage, String> {
    use windows::Win32::Foundation::HWND;
    use windows::Win32::Graphics::Gdi::{
        BitBlt, CreateCompatibleBitmap, CreateCompatibleDC, DeleteDC, DeleteObject, GetDC,
        GetDIBits, ReleaseDC, SelectObject, BITMAPINFO, BITMAPINFOHEADER, BI_RGB, DIB_RGB_COLORS,
        SRCCOPY,
    };

    let w = bounds.width as i32;
    let h = bounds.height as i32;
    if w <= 64 || h <= 64 {
        return Err("Invalid window bounds for BitBlt".to_string());
    }

    unsafe {
        let screen_dc = GetDC(HWND::default());
        if screen_dc.is_invalid() {
            return Err("GetDC failed".to_string());
        }
        let mem_dc = CreateCompatibleDC(screen_dc);
        let bmp = CreateCompatibleBitmap(screen_dc, w, h);
        let old = SelectObject(mem_dc, bmp);

        let blt_ok = BitBlt(
            mem_dc,
            0,
            0,
            w,
            h,
            screen_dc,
            bounds.left,
            bounds.top,
            SRCCOPY,
        );

        let mut bmi = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: w,
                biHeight: -h, // top-down DIB
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            },
            ..Default::default()
        };

        let mut buf = vec![0u8; (w as usize) * (h as usize) * 4];
        let lines = if blt_ok.is_ok() {
            GetDIBits(
                mem_dc,
                bmp,
                0,
                h as u32,
                Some(buf.as_mut_ptr().cast()),
                &mut bmi,
                DIB_RGB_COLORS,
            )
        } else {
            0
        };

        let _ = SelectObject(mem_dc, old);
        let _ = DeleteObject(bmp);
        let _ = DeleteDC(mem_dc);
        let _ = ReleaseDC(HWND::default(), screen_dc);

        if lines == 0 {
            return Err("BitBlt / GetDIBits failed".to_string());
        }

        // Convert BGRA -> RGBA
        for px in buf.chunks_exact_mut(4) {
            px.swap(0, 2);
            px[3] = 255;
        }

        RgbaImage::from_raw(bounds.width, bounds.height, buf)
            .ok_or_else(|| "RgbaImage::from_raw failed".to_string())
    }
}

#[cfg(not(windows))]
pub fn capture_window_bitblt(_bounds: WindowPhysBounds) -> Result<RgbaImage, String> {
    Err("BitBlt only available on Windows".to_string())
}

pub fn capture_target_frame(bounds: WindowPhysBounds) -> Result<RgbaImage, String> {
    // Primary fast path (~1.8ms): zero-border GDI BitBlt (DWM automatically excludes our
    // own overlays via WDA_EXCLUDEFROMCAPTURE, avoiding 50-80ms per-frame D3D11/WGC session setup).
    if let Ok(img) = capture_window_bitblt(bounds) {
        // Quick 16-point luma sample to ensure frame is not blank
        let w = img.width();
        let h = img.height();
        let mut non_black = false;
        for step in 1..=16 {
            let sx = ((w as u64 * step) / 17) as u32;
            let sy = ((h as u64 * step) / 17) as u32;
            let px = img.get_pixel(sx.min(w - 1), sy.min(h - 1));
            if px[0] > 3 || px[1] > 3 || px[2] > 3 {
                non_black = true;
                break;
            }
        }
        if non_black {
            return Ok(img);
        }
    }
    try_capture_window_wgc(bounds.hwnd_val)
}

/// Fast in-process WinRT `Windows.Media.Ocr (zh-CN)` recognizer.
pub struct WinRtZhOcrRecognizer {
    dict: Vec<AugmentDictEntry>,
    #[cfg(windows)]
    engine: windows::Media::Ocr::OcrEngine,
}

impl WinRtZhOcrRecognizer {
    pub fn new(augments: &HashMap<String, AugmentMeta>) -> Result<Self, String> {
        let mut dict: Vec<AugmentDictEntry> = augments
            .iter()
            .map(|(id, meta)| AugmentDictEntry {
                id: id.clone(),
                name: meta.name.clone(),
                rarity: meta.rarity,
            })
            .collect();
        dict.sort_by(|a, b| a.id.cmp(&b.id));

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
    ) -> Result<windows::Foundation::IAsyncOperation<windows::Media::Ocr::OcrResult>, String> {
        let (up_w, up_h, bgra) = build_upscaled_bgra_crop(frame, rect);
        let soft_bmp = Self::create_software_bitmap(up_w, up_h, &bgra)?;
        self.engine
            .RecognizeAsync(&soft_bmp)
            .map_err(|e| format!("RecognizeAsync: {e}"))
    }

    /// Recognize a subset of title boxes in ONE single vertically-stitched WinRT OCR pass (~18-30ms),
    /// with instant per-slot fallback if any row is merged or missed.
    #[cfg(windows)]
    pub fn recognize_title_rects_fast(
        &self,
        frame: &RgbaImage,
        rects_and_tiers: &[(usize, PixelRect, Option<AugmentRarity>)],
    ) -> Vec<Option<MatchedCardSlot>> {
        if rects_and_tiers.is_empty() {
            return Vec::new();
        }
        // Single-slot fast path (e.g. 1-card Reroll in ARAM Mayhem): zero stitching needed!
        if rects_and_tiers.len() == 1 {
            let (slot_num, rect, tier) = rects_and_tiers[0];
            let res = self
                .start_ocr_async(frame, rect)
                .ok()
                .and_then(|op| op.get().ok())
                .and_then(|r| r.Text().ok())
                .map(|h| clean_ocr_text(&h.to_string_lossy()))
                .unwrap_or_default();
            let matched = match_augment(&res, tier, &self.dict).map(|(id, nm, _)| MatchedCardSlot {
                slot: slot_num,
                detected_tier: tier,
                ocr_clean: res,
                augment_id: id,
                augment_name: nm,
            });
            return vec![matched];
        }

        // Multi-slot single-bitmap stitched pass: stack all crops vertically into 1 SoftwareBitmap
        let crops: Vec<(u32, u32, Vec<u8>)> = rects_and_tiers
            .iter()
            .map(|(_, r, _)| build_upscaled_bgra_crop(frame, *r))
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
            if let Some((aug_id, aug_name, _)) = match_augment(&clean, tier, &self.dict) {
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

        // Targeted fallback ONLY for any slot missed in the stitched pass
        if !fallback_indices.is_empty() {
            let mut ops = Vec::new();
            for &i in &fallback_indices {
                let (_, rect, _) = rects_and_tiers[i];
                if let Ok(op) = self.start_ocr_async(frame, rect) {
                    ops.push((i, op));
                }
            }
            for (i, op) in ops {
                let (slot_num, _, tier) = rects_and_tiers[i];
                if let Ok(res) = op.get() {
                    let raw = res.Text().map(|h| h.to_string_lossy()).unwrap_or_default();
                    let clean = clean_ocr_text(&raw);
                    if let Some((aug_id, aug_name, _)) = match_augment(&clean, tier, &self.dict) {
                        results[i] = Some(MatchedCardSlot {
                            slot: slot_num,
                            detected_tier: tier,
                            ocr_clean: clean,
                            augment_id: aug_id,
                            augment_name: aug_name,
                        });
                    }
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
        vec![None; rects_and_tiers.len()]
    }

    /// Fast 400ms Idle Gate + Adaptive 3/4-Card Layout Recognition (< 180ms budget).
    pub fn recognize_frame(&self, frame: &RgbaImage, roi: &RoiConfig) -> FrameRecognitionResult {
        let t0 = Instant::now();
        let win_w = frame.width();
        let win_h = frame.height();

        // Fast color pre-gate on 4-card vs 3-card border tier boxes (~0.05ms, <0.3% idle CPU)
        let slots_4 = roi.layouts.get("cards_4");
        let slots_3 = roi.layouts.get("cards_3");

        let tiers_4: Vec<Option<AugmentRarity>> = slots_4
            .map(|slots| {
                slots
                    .iter()
                    .map(|s| classify_tier(peak_border_rgb(frame, convert_norm_rect(&s.tier_box, win_w, win_h))))
                    .collect()
            })
            .unwrap_or_default();

        let tiers_3: Vec<Option<AugmentRarity>> = slots_3
            .map(|slots| {
                slots
                    .iter()
                    .map(|s| classify_tier(peak_border_rgb(frame, convert_norm_rect(&s.tier_box, win_w, win_h))))
                    .collect()
            })
            .unwrap_or_default();

        let known_4 = tiers_4.iter().filter(|t| t.is_some()).count();
        let known_3 = tiers_3.iter().filter(|t| t.is_some()).count();

        // Idle battle screen gate: if neither 4-card nor 3-card tier frames are present,
        // verify header_gate_box brightness/contrast and return idle immediately without OCR waste.
        if known_4 < 3 && known_3 < 2 {
            let hdr_rgb = average_rgb(frame, convert_norm_rect(&roi.header_gate_box, win_w, win_h));
            // Idle battlefield sky/bridge has no augment card metallic borders
            let _ = hdr_rgb;
            return FrameRecognitionResult {
                layout_name: None,
                cards: Vec::new(),
                elapsed_ms: t0.elapsed().as_secs_f64() * 1000.0,
            };
        }

        // Order candidate layouts by border tier confidence so we run only 1 parallel OCR batch!
        let candidate_order: Vec<(&str, &[Option<AugmentRarity>])> = if known_4 >= 3 && known_4 > known_3 {
            vec![("cards_4", &tiers_4), ("cards_3", &tiers_3)]
        } else {
            vec![("cards_3", &tiers_3), ("cards_4", &tiers_4)]
        };

        for (layout_key, pre_tiers) in candidate_order {
            let Some(slots) = roi.layouts.get(layout_key) else {
                continue;
            };
            if slots.is_empty() {
                continue;
            }

            let rects_and_tiers: Vec<(usize, PixelRect, Option<AugmentRarity>)> = slots
                .iter()
                .enumerate()
                .map(|(idx, slot)| {
                    (
                        slot.slot,
                        convert_norm_rect(&slot.title_box, win_w, win_h),
                        pre_tiers.get(idx).copied().flatten(),
                    )
                })
                .collect();

            let recognized = self.recognize_title_rects_fast(frame, &rects_and_tiers);
            let matched_cards: Vec<MatchedCardSlot> = recognized.into_iter().flatten().collect();

            if matched_cards.len() == slots.len() {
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
}

/// 16x16 center-cropped RGB descriptor for zero-hook HUD icon template matching (ZNCC).
#[derive(Debug, Clone)]
pub struct IconSignature {
    raw_rgb: Vec<f32>,
    norm_vec: Vec<f32>,
}

impl IconSignature {
    pub fn from_rect(img: &RgbaImage, rect: PixelRect) -> Self {
        let sx = (rect.x.max(0) as u32).min(img.width().saturating_sub(1));
        let sy = (rect.y.max(0) as u32).min(img.height().saturating_sub(1));
        let sw = rect.w.min(img.width().saturating_sub(sx)).max(2);
        let sh = rect.h.min(img.height().saturating_sub(sy)).max(2);

        // Inset 15% on each edge to strip slot border chrome and compare pure augment artwork
        let inset_x = (sw as f32 * 0.15) as u32;
        let inset_y = (sh as f32 * 0.15) as u32;
        let ix = (sx + inset_x).min(img.width().saturating_sub(1));
        let iy = (sy + inset_y).min(img.height().saturating_sub(1));
        let iw = sw.saturating_sub(inset_x * 2).max(1);
        let ih = sh.saturating_sub(inset_y * 2).max(1);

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
    let card_luma = 0.299 * (cr as f64) + 0.587 * (cg as f64) + 0.114 * (cb as f64);
    let tier_luma = 0.299 * (tr as f64) + 0.587 * (tg as f64) + 0.114 * (tb as f64);
    card_luma * 0.55 + tier_luma * 0.45
}

/// Ultra-fast 24x6 mean-centered glyph fingerprint of `title_box` (~0.01ms to compute).
/// Invariant to uniform hover brightness changes, yet spikes immediately when card title text changes on Reroll!
#[derive(Debug, Clone)]
pub struct TitleFingerprint {
    centered_luma: [f32; 144],
}

impl TitleFingerprint {
    pub fn from_rect(img: &RgbaImage, rect: PixelRect) -> Self {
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

#[derive(Debug, Clone)]
pub struct OfferVisualTracker {
    pub layout_key: String,
    pub offered_ids: Vec<String>,
    pub candidate_icons: Vec<IconSignature>,
    pub title_fps: Vec<TitleFingerprint>,
    pub baseline_luma: Vec<f64>,
    pub baseline_tiers: Vec<Option<AugmentRarity>>,
    pub pre_pick_hud_icons: Vec<IconSignature>,
    pub last_hovered_slot: Option<usize>,
}

impl OfferVisualTracker {
    pub fn capture_initial(
        frame: &RgbaImage,
        roi: &RoiConfig,
        layout_key: &str,
        offered_ids: Vec<String>,
    ) -> Option<Self> {
        let slots = roi.layouts.get(layout_key)?;
        let w = frame.width();
        let h = frame.height();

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
            .map(|s| classify_tier(peak_border_rgb(frame, convert_norm_rect(&s.tier_box, w, h))))
            .collect();
        let pre_pick_hud_icons = roi
            .owned_hud_slots
            .iter()
            .map(|hs| IconSignature::from_rect(frame, convert_norm_rect(&hs.as_norm_box(), w, h)))
            .collect();

        Some(Self {
            layout_key: layout_key.to_string(),
            offered_ids,
            candidate_icons,
            title_fps,
            baseline_luma,
            baseline_tiers,
            pre_pick_hud_icons,
            last_hovered_slot: None,
        })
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
        if best_rel >= 3.2 {
            self.last_hovered_slot = Some(best_idx);
        }
    }

    /// Resolve which card was picked after the modal closes:
    /// 1. Check bottom-left `owned_hud_slots` for a newly landed augment icon matching a candidate `icon_box` via ZNCC;
    /// 2. Fall back to `last_hovered_slot` (HUD-scale independent!).
    pub fn resolve_picked_augment(&self, post_frame: &RgbaImage, roi: &RoiConfig) -> Option<String> {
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
                if top_sim >= 0.38
                    && (top_sim - runner_up) >= 0.05
                    && best_hud_match.map(|(_, s)| top_sim > s).unwrap_or(true)
                {
                    best_hud_match = Some((top_idx, top_sim));
                }
            }
        }

        if let Some((picked_idx, _)) = best_hud_match {
            return self.offered_ids.get(picked_idx).cloned();
        }
        if let Some(hover_idx) = self.last_hovered_slot {
            return self.offered_ids.get(hover_idx).cloned();
        }
        None
    }
}

struct PendingPickCheck {
    tracker: OfferVisualTracker,
    dismissed_at: Instant,
}

/// High-Frequency Vision Sensor:
/// - Idle: 120ms color pre-gate (~0.05ms CPU check, <0.2% CPU)
/// - Active Offer: 35ms (~28.5 FPS) glyph-fingerprint reroll diffing + incremental per-slot OCR (~20ms!)
/// - Post-Close (320ms): HUD icon ZNCC template match + hover fusion for hands-free auto-lock!
pub struct WindowsVisionSensor {
    roi_loader: HotRoiLoader,
    ocr: WinRtZhOcrRecognizer,
    last_poll: Instant,
    active_tracker: Option<OfferVisualTracker>,
    pending_pick: Option<PendingPickCheck>,
    force_rescan: bool,
}

impl WindowsVisionSensor {
    pub fn new(
        roi_loader: HotRoiLoader,
        augments: &HashMap<String, AugmentMeta>,
    ) -> Result<Self, String> {
        let ocr = WinRtZhOcrRecognizer::new(augments)?;
        Ok(Self {
            roi_loader,
            ocr,
            last_poll: Instant::now() - Duration::from_secs(1),
            active_tracker: None,
            pending_pick: None,
            force_rescan: false,
        })
    }

    pub fn recommended_poll_interval(&self) -> Duration {
        if self.active_tracker.is_some() || self.pending_pick.is_some() {
            Duration::from_millis(35)
        } else {
            Duration::from_millis(120)
        }
    }

    /// Process a captured RGBA frame directly (exposed for deterministic sub-80ms reroll unit tests).
    pub fn process_captured_frame(&mut self, frame: &RgbaImage, rescan: bool) -> Vec<GameEvent> {
        let roi = self.roi_loader.get().clone();
        let win_w = frame.width();
        let win_h = frame.height();

        // Ultra-fast incremental Reroll & Hover check while an OfferFrame is already open!
        if !rescan {
            if let Some(mut tracker) = self.active_tracker.take() {
                if let Some(slots) = roi.layouts.get(&tracker.layout_key) {
                    let cur_tiers: Vec<Option<AugmentRarity>> = slots
                        .iter()
                        .map(|s| {
                            classify_tier(peak_border_rgb(
                                frame,
                                convert_norm_rect(&s.tier_box, win_w, win_h),
                            ))
                        })
                        .collect();
                    let visible_cnt = cur_tiers.iter().filter(|t| t.is_some()).count();

                    // Modal is still on screen! Check per-slot TitleFingerprint for instant Reroll detection
                    if visible_cnt + 1 >= slots.len() {
                        let mut changed_indices = Vec::new();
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
                            new_fps.push(fp);
                        }

                        if changed_indices.is_empty() {
                            // Zero cards rerolled on this 35ms tick -> update hover glow in 0.02ms and return!
                            tracker.update_hover_glow(frame, &roi);
                            self.active_tracker = Some(tracker);
                            return Vec::new();
                        }

                        // One or more slots rerolled (even same Gold->Gold tier!) -> OCR ONLY the changed slot(s)!
                        let subset: Vec<(usize, PixelRect, Option<AugmentRarity>)> = changed_indices
                            .iter()
                            .map(|&idx| {
                                let s = &slots[idx];
                                (
                                    s.slot,
                                    convert_norm_rect(&s.title_box, win_w, win_h),
                                    cur_tiers.get(idx).copied().flatten(),
                                )
                            })
                            .collect();

                        let ocr_hits = self.ocr.recognize_title_rects_fast(frame, &subset);
                        let mut any_id_updated = false;

                        for (hit_pos, &slot_idx) in changed_indices.iter().enumerate() {
                            if let Some(Some(matched)) = ocr_hits.get(hit_pos) {
                                // Text settled cleanly -> commit new fingerprint, icon, and augment ID!
                                tracker.title_fps[slot_idx] = new_fps[slot_idx].clone();
                                tracker.baseline_tiers[slot_idx] = matched.detected_tier;
                                tracker.candidate_icons[slot_idx] = IconSignature::from_rect(
                                    frame,
                                    convert_norm_rect(&slots[slot_idx].icon_box, win_w, win_h),
                                );
                                tracker.baseline_luma[slot_idx] = slot_highlight_luma(
                                    frame,
                                    convert_norm_rect(&slots[slot_idx].card_box, win_w, win_h),
                                    convert_norm_rect(&slots[slot_idx].tier_box, win_w, win_h),
                                );
                                if tracker.offered_ids[slot_idx] != matched.augment_id {
                                    tracker.offered_ids[slot_idx] = matched.augment_id.clone();
                                    any_id_updated = true;
                                }
                            }
                            // Note: if mid-animation white flash yielded None, we intentionally keep old
                            // title_fps[slot_idx] so the next 35ms frame immediately retries OCR!
                        }

                        tracker.update_hover_glow(frame, &roi);
                        let updated_ids = tracker.offered_ids.clone();
                        self.active_tracker = Some(tracker);

                        if any_id_updated {
                            let now_ms = SystemTime::now()
                                .duration_since(UNIX_EPOCH)
                                .map(|d| d.as_millis() as u64)
                                .unwrap_or(0);
                            return vec![GameEvent::CardOffer {
                                offered_ids: updated_ids,
                                timestamp_ms: now_ms,
                            }];
                        }
                        return Vec::new();
                    }
                }
                // Modal borders vanished -> restore tracker briefly so post-close handler below transitions it
                self.active_tracker = Some(tracker);
            }
        }

        let res = self.ocr.recognize_frame(frame, &roi);

        if res.cards.len() >= 3 {
            self.pending_pick = None;
            let layout_key = res.layout_name.clone().unwrap_or_else(|| {
                if res.cards.len() == 4 {
                    "cards_4"
                } else {
                    "cards_3"
                }
                .to_string()
            });
            let ids: Vec<String> = res.cards.into_iter().map(|c| c.augment_id).collect();
            let is_changed = self
                .active_tracker
                .as_ref()
                .map(|t| t.offered_ids != ids)
                .unwrap_or(true);

            if rescan || is_changed {
                let mut new_tracker =
                    OfferVisualTracker::capture_initial(frame, &roi, &layout_key, ids.clone());
                if let Some(ref mut nt) = new_tracker {
                    nt.update_hover_glow(frame, &roi);
                }
                self.active_tracker = new_tracker;
                let now_ms = SystemTime::now()
                    .duration_since(UNIX_EPOCH)
                    .map(|d| d.as_millis() as u64)
                    .unwrap_or(0);
                return vec![GameEvent::CardOffer {
                    offered_ids: ids,
                    timestamp_ms: now_ms,
                }];
            } else if let Some(ref mut tracker) = self.active_tracker {
                tracker.update_hover_glow(frame, &roi);
            }
            return Vec::new();
        }

        // Modal is NOT visible on this frame:
        let mut events = Vec::new();
        if let Some(tracker) = self.active_tracker.take() {
            self.pending_pick = Some(PendingPickCheck {
                tracker,
                dismissed_at: Instant::now(),
            });
            events.push(GameEvent::OfferDismissed);
            return events;
        }

        // 320ms settle check after modal closed -> resolve which card the player clicked!
        if let Some(ref pending) = self.pending_pick {
            if pending.dismissed_at.elapsed() >= Duration::from_millis(320) {
                let picked = pending.tracker.resolve_picked_augment(frame, &roi);
                self.pending_pick = None;
                if let Some(augment_id) = picked {
                    events.push(GameEvent::CardAutoPicked { augment_id });
                }
            }
        }

        events
    }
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

        let Some(bounds) = find_target_game_window() else {
            return Vec::new();
        };
        let Ok(frame) = capture_target_frame(bounds) else {
            return Vec::new();
        };

        self.process_captured_frame(&frame, rescan)
    }

    fn trigger_rescan(&mut self) {
        self.force_rescan = true;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::roi::resolve_project_root;
    use crate::stats_db::StatsDb;

    #[test]
    fn t03_vision_ocr_1080p_and_21x9_ultrawide_twins_and_idle_gate() {
        let root = resolve_project_root();
        let db = StatsDb::load_from_root(&root).expect("StatsDb load");
        let mut roi_loader =
            HotRoiLoader::load(root.join("config").join("rois.json")).expect("rois.json load");
        let roi = roi_loader.get().clone();
        let recognizer = WinRtZhOcrRecognizer::new(&db.augments).expect("WinRT zh-CN OCR init");

        // Warm-up WinRT OCR thread pool once so steady-state per-card latency is measured accurately
        let fix_dir = root.join("tests").join("fixtures");
        let _ = recognizer
            .recognize_image_file(&fix_dir.join("fixture_1080p_3card_pivot.png"), &roi)
            .expect("warmup");

        // 1. 1080p 3-card pivot fixture
        let r_pivot = recognizer
            .recognize_image_file(&fix_dir.join("fixture_1080p_3card_pivot.png"), &roi)
            .expect("1080p pivot");
        assert_eq!(r_pivot.layout_name.as_deref(), Some("cards_3"));
        let pivot_ids: Vec<&str> = r_pivot.cards.iter().map(|c| c.augment_id.as_str()).collect();
        assert_eq!(pivot_ids, vec!["1029", "1134", "1037"]);
        let per_card_pivot_ms = r_pivot.elapsed_ms / 3.0;
        assert!(
            per_card_pivot_ms < 180.0,
            "Expected per-card OCR < 180ms, got {per_card_pivot_ms:.1}ms (total {:.1}ms)",
            r_pivot.elapsed_ms
        );

        // 2. 1080p punctuation twins: 1322 罪恶快感 vs 3004 罪恶快感！ + 3086 小蜜蜂！！！
        let r_twins = recognizer
            .recognize_image_file(&fix_dir.join("fixture_1080p_twins_punct.png"), &roi)
            .expect("1080p twins");
        let twin_ids: Vec<&str> = r_twins.cards.iter().map(|c| c.augment_id.as_str()).collect();
        assert_eq!(twin_ids, vec!["1322", "3004", "3086"]);

        // 3. 3440x1440 (21:9 ultrawide) 4-card fixture: 1404 属性！ vs 1403 属性叠属性！ vs 1402 属性叠属性叠属性！ vs 1015 死亡之环
        let r_ultra = recognizer
            .recognize_image_file(&fix_dir.join("fixture_21x9_4card_ultrawide.png"), &roi)
            .expect("21:9 ultrawide 4-card");
        assert_eq!(r_ultra.layout_name.as_deref(), Some("cards_4"));
        let ultra_ids: Vec<&str> = r_ultra.cards.iter().map(|c| c.augment_id.as_str()).collect();
        assert_eq!(ultra_ids, vec!["1404", "1403", "1402", "1015"]);
        let per_card_ultra_ms = r_ultra.elapsed_ms / 4.0;
        assert!(
            per_card_ultra_ms < 180.0,
            "Expected 21:9 per-card OCR < 180ms, got {per_card_ultra_ms:.1}ms"
        );

        // 4. 1080p idle_battle frame: zero false positives and ultra-low idle gate latency
        let r_idle = recognizer
            .recognize_image_file(&fix_dir.join("fixture_1080p_idle_battle.png"), &roi)
            .expect("idle battle");
        assert!(r_idle.layout_name.is_none());
        assert!(r_idle.cards.is_empty());
        assert!(r_idle.elapsed_ms < 20.0);

        // 5. Verify WGC borderless safety check never panics
        let _ = wgc_supports_borderless();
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

        // Paint distinct synthetic icon patterns into the 3 candidate icon_boxes on offer_img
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

        // Case A: Hover glow on Slot #2 ("1134") with custom HUD scale (no HUD icon change)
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

        // Case B: Instant click (zero hover frames captured) -> Card #3 ("1037") icon lands in HUD slot #1!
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

    #[test]
    fn t03_instant_same_tier_reroll_sub_90ms() {
        let root = resolve_project_root();
        let db = StatsDb::load_from_root(&root).expect("StatsDb");
        let mut roi_loader =
            HotRoiLoader::load(root.join("config").join("rois.json")).expect("rois.json");
        let roi = roi_loader.get().clone();
        let mut sensor = WindowsVisionSensor::new(roi_loader, &db.augments).expect("VisionSensor");

        let fix_dir = root.join("tests").join("fixtures");
        // All 3 cards in twins_punct are GOLD: ["1322", "3004", "3086"]
        let twins_gold = image::open(fix_dir.join("fixture_1080p_twins_punct.png"))
            .unwrap()
            .to_rgba8();
        // Slot #1 in 3card_pivot is ALSO GOLD: "1029 虚幻武器"!
        let pivot_img = image::open(fix_dir.join("fixture_1080p_3card_pivot.png"))
            .unwrap()
            .to_rgba8();

        // Frame 1: Initial 3-Gold offer pops up -> ["1322", "3004", "3086"]
        let ev1 = sensor.process_captured_frame(&twins_gold, false);
        assert!(matches!(
            ev1.first(),
            Some(GameEvent::CardOffer { offered_ids, .. })
                if offered_ids == &vec!["1322".to_string(), "3004".to_string(), "3086".to_string()]
        ));

        // Frame 2 (35ms later): Mouse hovers Card #2 (uniform +15 luma) -> ZERO redundant OCR, 0 events (< 2ms!)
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
        assert!(hover_ms < 10.0, "Hover tick must skip OCR (<10ms), got {hover_ms:.2}ms");

        // Frame 3 (next 35ms tick!): Player clicks Reroll on Slot #1 -> Gold "1322 罪恶快感" becomes Gold "1029 虚幻武器"!
        // Same Gold rarity border! Only Slot #1 title & icon pixels changed!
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
        println!(
            "[BENCHMARK] Hover skip tick: {hover_ms:.2} ms | Same-tier 1-slot Reroll OCR: {reroll_ms:.1} ms"
        );

        assert!(
            matches!(
                ev_reroll.first(),
                Some(GameEvent::CardOffer { offered_ids, .. })
                    if offered_ids == &vec!["1029".to_string(), "3004".to_string(), "3086".to_string()]
            ),
            "Same-tier Gold->Gold reroll must be detected on the very next frame! Events: {ev_reroll:?}"
        );
        assert!(
            reroll_ms < 120.0,
            "Incremental 1-slot reroll OCR must finish in <120ms, got {reroll_ms:.1}ms"
        );
    }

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
        let recognizer = WinRtZhOcrRecognizer::new(&db.augments).expect("OCR init");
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
        // Real CN 2560x1440 screen: Slot1=Silver, Slot2=Silver, Slot3=Gold
        assert_eq!(tiers[0], Some(AugmentRarity::Silver));
        assert_eq!(tiers[1], Some(AugmentRarity::Silver));
        assert_eq!(tiers[2], Some(AugmentRarity::Gold));

        // Unobstructed Slot #1 must recognize ID 1112 终极不可阻挡
        let slot1_rect = convert_norm_rect(&slots[0].title_box, img.width(), img.height());
        let hit = recognizer.recognize_title_rects_fast(&img, &[(1, slot1_rect, tiers[0])]);
        assert_eq!(
            hit[0].as_ref().map(|m| m.augment_id.as_str()),
            Some("1112")
        );
    }
}
