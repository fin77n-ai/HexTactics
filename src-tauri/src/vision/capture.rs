use crate::overlay::{find_target_game_window, WindowPhysBounds};
use image::RgbaImage;
use std::path::PathBuf;

/// Deep module seam for frame acquisition:
/// Decouples Win32 BitBlt/WGC capture from cross-platform PNG fixture replay.
pub trait FrameCaptureAdapter: Send {
    fn capture_frame(&mut self) -> Result<Option<RgbaImage>, String>;
}

/// Cross-platform deterministic PNG sequence capture adapter for tests & offline replay.
pub struct PngSequenceCapture {
    paths: Vec<PathBuf>,
    cursor: usize,
}

impl PngSequenceCapture {
    pub fn new(paths: Vec<PathBuf>) -> Self {
        Self { paths, cursor: 0 }
    }

    pub fn remaining(&self) -> usize {
        self.paths.len().saturating_sub(self.cursor)
    }
}

impl FrameCaptureAdapter for PngSequenceCapture {
    fn capture_frame(&mut self) -> Result<Option<RgbaImage>, String> {
        let Some(path) = self.paths.get(self.cursor) else {
            return Ok(None);
        };
        self.cursor += 1;
        let dyn_img = image::open(path)
            .map_err(|e| format!("Failed to open PNG fixture {}: {e}", path.display()))?;
        Ok(Some(dyn_img.to_rgba8()))
    }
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

/// Persistent WGC session reusing `ID3D11Device` + `Direct3D11CaptureFramePool` + `GraphicsCaptureSession`
/// across fallback frames instead of recreating D3D11 every 35ms.
#[cfg(windows)]
struct PersistentWgcSession {
    hwnd_val: isize,
    width: u32,
    height: u32,
    d3d_device: windows::Win32::Graphics::Direct3D11::ID3D11Device,
    d3d_ctx: windows::Win32::Graphics::Direct3D11::ID3D11DeviceContext,
    pool: windows::Graphics::Capture::Direct3D11CaptureFramePool,
    session: windows::Graphics::Capture::GraphicsCaptureSession,
}

#[cfg(windows)]
impl PersistentWgcSession {
    fn open(hwnd_val: isize, width: u32, height: u32) -> Result<Self, String> {
        use windows::core::Interface;
        use windows::Graphics::Capture::{Direct3D11CaptureFramePool, GraphicsCaptureItem};
        use windows::Graphics::DirectX::Direct3D11::IDirect3DDevice;
        use windows::Graphics::DirectX::DirectXPixelFormat;
        use windows::Win32::Foundation::{HMODULE, HWND};
        use windows::Win32::Graphics::Direct3D::{
            D3D_DRIVER_TYPE_HARDWARE, D3D_FEATURE_LEVEL_11_0,
        };
        use windows::Win32::Graphics::Direct3D11::{
            D3D11CreateDevice, ID3D11Device, D3D11_CREATE_DEVICE_BGRA_SUPPORT, D3D11_SDK_VERSION,
        };
        use windows::Win32::Graphics::Dxgi::IDXGIDevice;
        use windows::Win32::System::WinRT::Direct3D11::CreateDirect3D11DeviceFromDXGIDevice;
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

            let interop =
                windows::core::factory::<GraphicsCaptureItem, IGraphicsCaptureItemInterop>()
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
                2,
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

            Ok(Self {
                hwnd_val,
                width,
                height,
                d3d_device,
                d3d_ctx,
                pool,
                session,
            })
        }
    }

    fn grab_frame(&self) -> Result<RgbaImage, String> {
        use std::time::{Duration, Instant};
        use windows::core::Interface;
        use windows::Win32::Graphics::Direct3D11::{
            ID3D11Texture2D, D3D11_CPU_ACCESS_READ, D3D11_MAPPED_SUBRESOURCE, D3D11_MAP_READ,
            D3D11_TEXTURE2D_DESC, D3D11_USAGE_STAGING,
        };
        use windows::Win32::System::WinRT::Direct3D11::IDirect3DDxgiInterfaceAccess;

        let deadline = Instant::now() + Duration::from_millis(45);
        let mut captured = None;
        while Instant::now() < deadline {
            if let Ok(frame) = self.pool.TryGetNextFrame() {
                captured = Some(frame);
                break;
            }
            std::thread::sleep(Duration::from_millis(3));
        }

        let frame = captured.ok_or_else(|| "WGC frame timeout".to_string())?;
        let surface = frame
            .Surface()
            .map_err(|e| format!("frame.Surface failed: {e}"))?;
        let access: IDirect3DDxgiInterfaceAccess = surface
            .cast()
            .map_err(|e| format!("DxgiInterfaceAccess cast failed: {e}"))?;

        unsafe {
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
            self.d3d_device
                .CreateTexture2D(&desc, None, Some(&mut staging))
                .map_err(|e| format!("CreateTexture2D staging failed: {e}"))?;
            let staging = staging.ok_or("Missing staging texture")?;
            self.d3d_ctx.CopyResource(&staging, &tex);

            let mut mapped = D3D11_MAPPED_SUBRESOURCE::default();
            self.d3d_ctx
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
            self.d3d_ctx.Unmap(&staging, 0);

            RgbaImage::from_raw(w, h, rgba)
                .ok_or_else(|| "Failed to build RgbaImage".to_string())
        }
    }
}

#[cfg(windows)]
impl Drop for PersistentWgcSession {
    fn drop(&mut self) {
        let _ = self.session.Close();
        let _ = self.pool.Close();
    }
}

/// Windows capture session: fast GDI BitBlt primary path (~1.8ms) with persistent WGC fallback
/// that reuses a single D3D11Device + FramePool + CaptureSession across frames.
#[cfg(windows)]
pub struct Win32CaptureSession {
    wgc: Option<PersistentWgcSession>,
    last_backend: &'static str,
}

#[cfg(windows)]
impl Default for Win32CaptureSession {
    fn default() -> Self {
        Self {
            wgc: None,
            last_backend: "BitBlt",
        }
    }
}

#[cfg(windows)]
impl Win32CaptureSession {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn last_backend(&self) -> &'static str {
        self.last_backend
    }

    pub fn capture_bounds(&mut self, bounds: WindowPhysBounds) -> Result<RgbaImage, String> {
        // Primary fast path (~1.8ms): zero-border GDI BitBlt (DWM excludes our overlays via WDA_EXCLUDEFROMCAPTURE)
        if let Ok(img) = capture_window_bitblt(bounds) {
            if is_frame_non_black(&img) {
                self.last_backend = "BitBlt";
                return Ok(img);
            }
        }

        // Persistent WGC fallback: reuse session if HWND & resolution match, otherwise recreate cleanly
        let need_open = self
            .wgc
            .as_ref()
            .map(|s| {
                s.hwnd_val != bounds.hwnd_val
                    || s.width != bounds.width
                    || s.height != bounds.height
            })
            .unwrap_or(true);
        if need_open {
            self.wgc = None;
            self.wgc = Some(PersistentWgcSession::open(
                bounds.hwnd_val,
                bounds.width,
                bounds.height,
            )?);
        }

        match self.wgc.as_ref().unwrap().grab_frame() {
            Ok(img) => {
                self.last_backend = "WGC";
                Ok(img)
            }
            Err(err) => {
                // Drop stale session so next tick can re-open cleanly if window recreated
                self.wgc = None;
                Err(err)
            }
        }
    }
}

#[cfg(windows)]
impl FrameCaptureAdapter for Win32CaptureSession {
    fn capture_frame(&mut self) -> Result<Option<RgbaImage>, String> {
        let Some(bounds) = find_target_game_window() else {
            self.wgc = None;
            return Ok(None);
        };
        self.capture_bounds(bounds).map(Some)
    }
}

#[cfg(windows)]
fn is_frame_non_black(img: &RgbaImage) -> bool {
    let w = img.width();
    let h = img.height();
    for step in 1..=16 {
        let sx = ((w as u64 * step) / 17) as u32;
        let sy = ((h as u64 * step) / 17) as u32;
        let px = img.get_pixel(sx.min(w - 1), sy.min(h - 1));
        if px[0] > 3 || px[1] > 3 || px[2] > 3 {
            return true;
        }
    }
    false
}

/// One-shot WGC capture helper (preserved for direct callers).
#[cfg(windows)]
pub fn try_capture_window_wgc(hwnd_val: isize) -> Result<RgbaImage, String> {
    let session = PersistentWgcSession::open(hwnd_val, 0, 0)?;
    session.grab_frame()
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
    #[cfg(windows)]
    {
        let mut session = Win32CaptureSession::new();
        session.capture_bounds(bounds)
    }
    #[cfg(not(windows))]
    {
        let _ = bounds;
        let _ = find_target_game_window();
        Err("Window capture only available on Windows".to_string())
    }
}
