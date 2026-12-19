use crate::roi::{
    compute_cards_hud_physical_bounds, compute_tactics_window_physical_bounds_with_offset,
    PixelRect, RoiConfig,
};
use serde::{Deserialize, Serialize};
use std::sync::atomic::{AtomicBool, Ordering};
use tauri::{AppHandle, Manager, PhysicalPosition, PhysicalSize, WebviewWindow};

static CHAMP_SELECT_OVERLAY_ACTIVE: AtomicBool = AtomicBool::new(false);

pub fn set_champ_select_overlay_active(active: bool) {
    CHAMP_SELECT_OVERLAY_ACTIVE.store(active, Ordering::Relaxed);
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OverlayInteractionMode {
    ClickThrough,
    #[default]
    Interactive,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WindowPhysBounds {
    pub hwnd_val: isize,
    pub left: i32,
    pub top: i32,
    pub width: u32,
    pub height: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ForegroundTarget {
    GameOrTestBench(WindowPhysBounds),
    OwnOverlay,
    OtherExternal,
}

#[derive(Debug, Default)]
pub struct OverlayLayoutCache {
    last_hud_rect: Option<PixelRect>,
    last_drawer_rect: Option<PixelRect>,
    hud_visible: bool,
    drawer_visible: bool,
    interaction_mode: OverlayInteractionMode,
    capsule_hover_ticks: u8,
    actual_hud_interactive: Option<bool>,
    actual_drawer_interactive: Option<bool>,
    tick_counter: u32,
}

#[cfg(windows)]
fn is_cursor_inside_rect(rect: PixelRect, margin_px: i32) -> bool {
    use windows::Win32::Foundation::POINT;
    use windows::Win32::UI::WindowsAndMessaging::GetCursorPos;

    let mut pt = POINT::default();
    if unsafe { GetCursorPos(&mut pt) }.is_err() {
        return false;
    }
    let left = rect.x - margin_px;
    let top = rect.y - margin_px;
    let right = rect.x + rect.w as i32 + margin_px;
    let bottom = rect.y + rect.h as i32 + margin_px;
    pt.x >= left && pt.x <= right && pt.y >= top && pt.y <= bottom
}

#[cfg(not(windows))]
fn is_cursor_inside_rect(_rect: PixelRect, _margin_px: i32) -> bool {
    true
}

/// Apply default click-first interactive, non-activating, zero-shadow, capture-excluded Win32 styles:
/// - Sets `WS_EX_LAYERED | WS_EX_TOPMOST | WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW` and clears
///   `WS_EX_TRANSPARENT` by default (Click-First interactive mode with `WS_EX_NOACTIVATE` so clicks
///   never steal focus from League; click-through is toggled on demand via `Ctrl+Alt+C`).
/// - Strips `WS_CAPTION | WS_THICKFRAME | WS_BORDER` and disables Windows 11 DWM non-client
///   rendering, rounded corners, and border color to eliminate any faint shadow box.
/// - Calls `SetWindowDisplayAffinity(hwnd, WDA_EXCLUDEFROMCAPTURE)` (`0x00000011`).
#[cfg(windows)]
pub fn harden_overlay_window(win: &WebviewWindow) -> Result<isize, String> {
    use windows::Win32::Foundation::HWND;
    use windows::Win32::Graphics::Dwm::{
        DwmSetWindowAttribute, DWMNCRP_DISABLED, DWMWA_BORDER_COLOR, DWMWA_COLOR_NONE,
        DWMWA_NCRENDERING_POLICY, DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_DONOTROUND,
    };
    use windows::Win32::UI::WindowsAndMessaging::{
        GetWindowLongPtrW, SetWindowDisplayAffinity, SetWindowLongPtrW, SetWindowPos, GWL_EXSTYLE,
        GWL_STYLE, HWND_TOPMOST, SWP_FRAMECHANGED, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE,
        WDA_EXCLUDEFROMCAPTURE, WS_BORDER, WS_CAPTION, WS_DLGFRAME, WS_EX_LAYERED,
        WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_EX_TRANSPARENT, WS_THICKFRAME,
    };

    let raw_hwnd = win.hwnd().map_err(|e| format!("hwnd error: {e}"))?;
    let hwnd = HWND(raw_hwnd.0);

    unsafe {
        // 1. Strip any residual frame/border window style
        let cur_style = GetWindowLongPtrW(hwnd, GWL_STYLE) as u32;
        let clean_style =
            cur_style & !(WS_CAPTION.0 | WS_THICKFRAME.0 | WS_BORDER.0 | WS_DLGFRAME.0);
        let _ = SetWindowLongPtrW(hwnd, GWL_STYLE, clean_style as isize);

        // 2. Click-first interactive + non-activating topmost overlay (WS_EX_NOACTIVATE keeps LoL focused)
        let cur_ex = GetWindowLongPtrW(hwnd, GWL_EXSTYLE) as u32;
        let desired_ex = (cur_ex
            | WS_EX_LAYERED.0
            | WS_EX_TOPMOST.0
            | WS_EX_NOACTIVATE.0
            | WS_EX_TOOLWINDOW.0)
            & !WS_EX_TRANSPARENT.0;
        let _ = SetWindowLongPtrW(hwnd, GWL_EXSTYLE, desired_ex as isize);

        // 3. Kill Windows 11 DWM shadow frame, rounded corners, and 1px border outline
        let ncrp: u32 = DWMNCRP_DISABLED.0 as u32;
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_NCRENDERING_POLICY,
            (&ncrp as *const u32).cast(),
            std::mem::size_of::<u32>() as u32,
        );
        let corner: u32 = DWMWCP_DONOTROUND.0 as u32;
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_WINDOW_CORNER_PREFERENCE,
            (&corner as *const u32).cast(),
            std::mem::size_of::<u32>() as u32,
        );
        let no_border: u32 = DWMWA_COLOR_NONE;
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_BORDER_COLOR,
            (&no_border as *const u32).cast(),
            std::mem::size_of::<u32>() as u32,
        );

        // 4. Exclude from DWM screen capture + apply frame changes without activating
        let _ = SetWindowDisplayAffinity(hwnd, WDA_EXCLUDEFROMCAPTURE);
        let _ = SetWindowPos(
            hwnd,
            HWND_TOPMOST,
            0,
            0,
            0,
            0,
            SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_FRAMECHANGED,
        );
    }

    Ok(raw_hwnd.0 as isize)
}

#[cfg(not(windows))]
pub fn harden_overlay_window(_win: &WebviewWindow) -> Result<isize, String> {
    Ok(0)
}

/// Apply Windows 11 native DWM Acrylic frosted glass and rounded corners:
/// - `workbench`: dark mode (20) = 1, rounded corners (33) = 2, Acrylic backdrop (38) = 3.
/// - `tactics-drawer` & `cards-hud`: rounded corners (33) = 2.
#[cfg(target_os = "windows")]
pub fn apply_frosted_glass_window_style(app: &AppHandle) {
    use windows::Win32::Foundation::HWND;
    use windows::Win32::Graphics::Dwm::{DwmSetWindowAttribute, DWMWINDOWATTRIBUTE};

    const DWMWA_USE_IMMERSIVE_DARK_MODE_ATTR: DWMWINDOWATTRIBUTE = DWMWINDOWATTRIBUTE(20);
    const DWMWA_WINDOW_CORNER_PREFERENCE_ATTR: DWMWINDOWATTRIBUTE = DWMWINDOWATTRIBUTE(33);
    const DWMWA_SYSTEMBACKDROP_TYPE_ATTR: DWMWINDOWATTRIBUTE = DWMWINDOWATTRIBUTE(38);

    if let Some(wb) = app.get_webview_window("workbench") {
        if let Ok(raw_hwnd) = wb.hwnd() {
            let hwnd = HWND(raw_hwnd.0);
            let dark_mode: i32 = 1;
            let corner_round: i32 = 2;
            let acrylic_backdrop: i32 = 3;
            unsafe {
                let _ = DwmSetWindowAttribute(
                    hwnd,
                    DWMWA_USE_IMMERSIVE_DARK_MODE_ATTR,
                    (&dark_mode as *const i32).cast(),
                    std::mem::size_of::<i32>() as u32,
                );
                let _ = DwmSetWindowAttribute(
                    hwnd,
                    DWMWA_WINDOW_CORNER_PREFERENCE_ATTR,
                    (&corner_round as *const i32).cast(),
                    std::mem::size_of::<i32>() as u32,
                );
                let _ = DwmSetWindowAttribute(
                    hwnd,
                    DWMWA_SYSTEMBACKDROP_TYPE_ATTR,
                    (&acrylic_backdrop as *const i32).cast(),
                    std::mem::size_of::<i32>() as u32,
                );
            }
        }
    }

    for label in ["tactics-drawer", "cards-hud"] {
        if let Some(win) = app.get_webview_window(label) {
            if let Ok(raw_hwnd) = win.hwnd() {
                let hwnd = HWND(raw_hwnd.0);
                let corner_round: i32 = 2;
                unsafe {
                    let _ = DwmSetWindowAttribute(
                        hwnd,
                        DWMWA_WINDOW_CORNER_PREFERENCE_ATTR,
                        (&corner_round as *const i32).cast(),
                        std::mem::size_of::<i32>() as u32,
                    );
                }
            }
        }
    }
}

#[cfg(not(target_os = "windows"))]
pub fn apply_frosted_glass_window_style(_app: &AppHandle) {}

/// Toggle overlay interactivity (`Ctrl+Alt+C`):
/// - `interactive = false` (`ClickThrough`): sets `WS_EX_TRANSPARENT` so clicks pass straight through to League.
/// - `interactive = true` (`Interactive`): clears `WS_EX_TRANSPARENT` while keeping `WS_EX_NOACTIVATE` set
///   so clicking the overlay NEVER steals focus or alt-tabs League!
#[cfg(windows)]
pub fn set_overlay_interactive(win: &WebviewWindow, interactive: bool) -> Result<(), String> {
    use windows::Win32::Foundation::HWND;
    use windows::Win32::UI::WindowsAndMessaging::{
        GetWindowLongPtrW, SetWindowLongPtrW, SetWindowPos, GWL_EXSTYLE, HWND_TOPMOST,
        SWP_FRAMECHANGED, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, WS_EX_LAYERED,
        WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_EX_TRANSPARENT,
    };

    let raw_hwnd = win.hwnd().map_err(|e| format!("hwnd error: {e}"))?;
    let hwnd = HWND(raw_hwnd.0);

    unsafe {
        let cur_ex = GetWindowLongPtrW(hwnd, GWL_EXSTYLE) as u32;
        let base_ex = cur_ex
            | WS_EX_LAYERED.0
            | WS_EX_TOPMOST.0
            | WS_EX_NOACTIVATE.0
            | WS_EX_TOOLWINDOW.0;
        let desired_ex = if interactive {
            base_ex & !WS_EX_TRANSPARENT.0
        } else {
            base_ex | WS_EX_TRANSPARENT.0
        };
        if desired_ex != cur_ex {
            let _ = SetWindowLongPtrW(hwnd, GWL_EXSTYLE, desired_ex as isize);
            let _ = SetWindowPos(
                hwnd,
                HWND_TOPMOST,
                0,
                0,
                0,
                0,
                SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_FRAMECHANGED,
            );
        }
    }
    Ok(())
}

#[cfg(not(windows))]
pub fn set_overlay_interactive(win: &WebviewWindow, interactive: bool) -> Result<(), String> {
    let _ = win.set_ignore_cursor_events(!interactive);
    Ok(())
}

/// Show an overlay window strictly without activating it (`SW_SHOWNOACTIVATE`),
/// preventing DX11 SwapChain focus disruption on League of Legends.
/// Initial Win32 hardening is applied once at startup; never re-hardens on show!
#[cfg(windows)]
fn show_window_no_activate(win: &WebviewWindow) {
    use windows::Win32::Foundation::HWND;
    use windows::Win32::UI::WindowsAndMessaging::{
        SetWindowPos, ShowWindow, HWND_TOPMOST, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE,
        SWP_SHOWWINDOW, SW_SHOWNOACTIVATE,
    };

    if let Ok(raw_hwnd) = win.hwnd() {
        let hwnd = HWND(raw_hwnd.0);
        unsafe {
            let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE);
            let _ = SetWindowPos(
                hwnd,
                HWND_TOPMOST,
                0,
                0,
                0,
                0,
                SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_SHOWWINDOW,
            );
        }
    }
}

#[cfg(not(windows))]
fn show_window_no_activate(win: &WebviewWindow) {
    let _ = win.show();
}

#[cfg(windows)]
fn reassert_topmost_no_activate(win: &WebviewWindow) {
    use windows::Win32::Foundation::HWND;
    use windows::Win32::UI::WindowsAndMessaging::{
        SetWindowPos, HWND_TOPMOST, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE,
    };

    if let Ok(raw_hwnd) = win.hwnd() {
        unsafe {
            let _ = SetWindowPos(
                HWND(raw_hwnd.0),
                HWND_TOPMOST,
                0,
                0,
                0,
                0,
                SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
            );
        }
    }
}

#[cfg(not(windows))]
fn reassert_topmost_no_activate(_win: &WebviewWindow) {}

#[cfg(windows)]
fn hide_window_quiet(win: &WebviewWindow) {
    use windows::Win32::Foundation::HWND;
    use windows::Win32::UI::WindowsAndMessaging::{ShowWindow, SW_HIDE};

    if let Ok(raw_hwnd) = win.hwnd() {
        unsafe {
            let _ = ShowWindow(HWND(raw_hwnd.0), SW_HIDE);
        }
    }
}

#[cfg(not(windows))]
fn hide_window_quiet(win: &WebviewWindow) {
    let _ = win.hide();
}

#[cfg(windows)]
fn query_window_phys_bounds(hwnd: windows::Win32::Foundation::HWND) -> Option<WindowPhysBounds> {
    use windows::Win32::Foundation::RECT;
    use windows::Win32::Graphics::Dwm::{DwmGetWindowAttribute, DWMWA_EXTENDED_FRAME_BOUNDS};
    use windows::Win32::UI::WindowsAndMessaging::{GetWindowRect, IsIconic, IsWindow};

    unsafe {
        if !IsWindow(hwnd).as_bool() || IsIconic(hwnd).as_bool() {
            return None;
        }
        let mut rect = RECT::default();
        let hr = DwmGetWindowAttribute(
            hwnd,
            DWMWA_EXTENDED_FRAME_BOUNDS,
            (&mut rect as *mut RECT).cast(),
            std::mem::size_of::<RECT>() as u32,
        );
        if hr.is_err() && GetWindowRect(hwnd, &mut rect).is_err() {
            return None;
        }
        let w = rect.right - rect.left;
        let h = rect.bottom - rect.top;
        if w <= 100 || h <= 100 {
            return None;
        }
        Some(WindowPhysBounds {
            hwnd_val: hwnd.0 as isize,
            left: rect.left,
            top: rect.top,
            width: w as u32,
            height: h as u32,
        })
    }
}

/// Find active target game window (`RiotWindowClass` / `League of Legends (TM) Client`)
/// or local simulation window (`HexTactics-CardTestBench`) using pure user-mode `FindWindowW`.
#[cfg(windows)]
pub fn find_target_game_window() -> Option<WindowPhysBounds> {
    use windows::core::{w, PCWSTR};
    use windows::Win32::UI::WindowsAndMessaging::FindWindowW;

    unsafe {
        let candidates = [
            FindWindowW(PCWSTR::null(), w!("HexTactics-CardTestBench")).ok(),
            FindWindowW(w!("RiotWindowClass"), PCWSTR::null()).ok(),
            FindWindowW(PCWSTR::null(), w!("League of Legends (TM) Client")).ok(),
        ];
        for cand in candidates.into_iter().flatten() {
            if !cand.0.is_null() {
                if let Some(bounds) = query_window_phys_bounds(cand) {
                    return Some(bounds);
                }
            }
        }
    }
    None
}

#[cfg(not(windows))]
pub fn find_target_game_window() -> Option<WindowPhysBounds> {
    None
}

/// Probe whether a live League 3D game window (`RiotWindowClass` / `League of Legends (TM) Client`)
/// or `HexTactics-CardTestBench` is currently open so vision scanning can start at 0:00 Stage 1
/// even before port 2999 finishes booting.
#[cfg(windows)]
pub fn has_live_game_window() -> bool {
    find_target_game_window().is_some()
}

#[cfg(not(windows))]
pub fn has_live_game_window() -> bool {
    false
}

/// Find the League of Legends LCU lobby window (`RCLIENT`) using pure user-mode `FindWindowW`
/// so Champ Select recommendations float on the League Client when no 3D game window is open.
#[cfg(windows)]
pub fn find_lcu_lobby_window() -> Option<WindowPhysBounds> {
    use windows::core::{w, PCWSTR};
    use windows::Win32::UI::WindowsAndMessaging::FindWindowW;

    unsafe {
        if let Ok(hwnd) = FindWindowW(w!("RCLIENT"), PCWSTR::null()) {
            if !hwnd.0.is_null() {
                return query_window_phys_bounds(hwnd);
            }
        }
    }
    None
}

#[cfg(not(windows))]
pub fn find_lcu_lobby_window() -> Option<WindowPhysBounds> {
    None
}

/// Restore foreground focus to League of Legends immediately after an overlay click
/// so right-click kiting & QWER hotkeys work with 0ms delay.
#[cfg(windows)]
pub fn restore_game_focus() {
    use windows::core::{w, PCWSTR};
    use windows::Win32::UI::WindowsAndMessaging::{
        FindWindowW, IsWindowVisible, SetForegroundWindow,
    };

    unsafe {
        let candidates = [
            FindWindowW(w!("RiotWindowClass"), PCWSTR::null()).ok(),
            FindWindowW(PCWSTR::null(), w!("League of Legends (TM) Client")).ok(),
        ];
        for hwnd in candidates.into_iter().flatten() {
            if !hwnd.0.is_null() && IsWindowVisible(hwnd).as_bool() {
                let _ = SetForegroundWindow(hwnd);
                return;
            }
        }
    }
}

#[cfg(not(windows))]
pub fn restore_game_focus() {}

/// Pure read-only `GetForegroundWindow()` check for zero-hook `Alt+Tab` auto-hide.
#[cfg(windows)]
pub fn inspect_foreground_state(own_hwnds: &[isize]) -> (ForegroundTarget, Option<WindowPhysBounds>) {
    use windows::Win32::UI::WindowsAndMessaging::GetForegroundWindow;

    let target = find_target_game_window().or_else(|| {
        if CHAMP_SELECT_OVERLAY_ACTIVE.load(Ordering::Relaxed) {
            find_lcu_lobby_window()
        } else {
            None
        }
    });
    let fg = unsafe { GetForegroundWindow() };
    let fg_val = fg.0 as isize;

    if fg_val != 0 && own_hwnds.contains(&fg_val) {
        return (ForegroundTarget::OwnOverlay, target);
    }
    if let Some(tb) = target {
        if fg_val == tb.hwnd_val {
            return (ForegroundTarget::GameOrTestBench(tb), Some(tb));
        }
    }
    (ForegroundTarget::OtherExternal, target)
}

#[cfg(not(windows))]
pub fn inspect_foreground_state(_own_hwnds: &[isize]) -> (ForegroundTarget, Option<WindowPhysBounds>) {
    (ForegroundTarget::OwnOverlay, None)
}

#[derive(Debug, Clone, Copy)]
pub struct OverlayPresenterParams {
    pub has_active_offer: bool,
    pub offer_card_count: usize,
    pub has_reroll_banner: bool,
    pub user_show_hud: bool,
    pub user_show_drawer: bool,
    pub drawer_offset_x: i32,
    pub drawer_offset_y: i32,
    pub fixture_replay_mode: bool,
    pub interaction_mode: OverlayInteractionMode,
}

pub fn sync_overlay_windows_v2(
    app: &AppHandle,
    roi: &RoiConfig,
    own_hwnds: &[isize],
    params: OverlayPresenterParams,
    cache: &mut OverlayLayoutCache,
) -> ForegroundTarget {
    let OverlayPresenterParams {
        has_active_offer,
        offer_card_count,
        has_reroll_banner,
        user_show_hud,
        user_show_drawer,
        drawer_offset_x,
        drawer_offset_y,
        fixture_replay_mode,
        interaction_mode,
    } = params;

    cache.tick_counter = cache.tick_counter.wrapping_add(1);
    let should_reassert_topmost = cache.tick_counter % 6 == 0;
    let interactive = interaction_mode == OverlayInteractionMode::Interactive;

    let (fg_state, target_bounds) = inspect_foreground_state(own_hwnds);

    let should_display_overlays = match fg_state {
        ForegroundTarget::GameOrTestBench(_) => true,
        ForegroundTarget::OwnOverlay => target_bounds.is_some() || fixture_replay_mode,
        ForegroundTarget::OtherExternal => false,
    };

    let mode_changed = cache.interaction_mode != interaction_mode;
    if mode_changed {
        cache.interaction_mode = interaction_mode;
    }

    if let Some(hud_win) = app.get_webview_window("cards-hud") {
        let want_hud = should_display_overlays && user_show_hud && has_active_offer;
        if want_hud {
            let sf = hud_win.scale_factor().unwrap_or(1.0);
            let bounds = target_bounds.unwrap_or(WindowPhysBounds {
                hwnd_val: 0,
                left: 0,
                top: 0,
                width: 1920,
                height: 1080,
            });
            let hud_rect = compute_cards_hud_physical_bounds(
                roi,
                offer_card_count,
                bounds.left,
                bounds.top,
                bounds.width,
                bounds.height,
                sf,
                has_reroll_banner,
            );
            if let Some(rect) = hud_rect {
                if cache.last_hud_rect != Some(rect) {
                    let _ = hud_win.set_position(PhysicalPosition::new(rect.x, rect.y));
                    let _ = hud_win.set_size(PhysicalSize::new(rect.w, rect.h));
                    cache.last_hud_rect = Some(rect);
                }
            }
            // cards-hud is a zero-occlusion card-top strip and stays 100% click-through (WS_EX_TRANSPARENT)
            let want_hud_interactive = false;
            if !cache.hud_visible {
                let _ = set_overlay_interactive(&hud_win, want_hud_interactive);
                show_window_no_activate(&hud_win);
                cache.hud_visible = true;
                cache.actual_hud_interactive = Some(want_hud_interactive);
            } else {
                if mode_changed || cache.actual_hud_interactive != Some(want_hud_interactive) {
                    let _ = set_overlay_interactive(&hud_win, want_hud_interactive);
                    cache.actual_hud_interactive = Some(want_hud_interactive);
                }
                if should_reassert_topmost {
                    reassert_topmost_no_activate(&hud_win);
                }
            }
        } else if cache.hud_visible {
            hide_window_quiet(&hud_win);
            cache.hud_visible = false;
            cache.actual_hud_interactive = None;
        }
    }

    if let Some(drawer_win) = app.get_webview_window("tactics-drawer") {
        let want_drawer = should_display_overlays;
        if want_drawer {
            let sf = drawer_win.scale_factor().unwrap_or(1.0);
            let bounds = target_bounds.unwrap_or(WindowPhysBounds {
                hwnd_val: 0,
                left: 0,
                top: 0,
                width: 1920,
                height: 1080,
            });
            let rect = compute_tactics_window_physical_bounds_with_offset(
                roi,
                bounds.left,
                bounds.top,
                bounds.width,
                bounds.height,
                sf,
                user_show_drawer,
                drawer_offset_x,
                drawer_offset_y,
            );
            if cache.last_drawer_rect != Some(rect) {
                let _ = drawer_win.set_position(PhysicalPosition::new(rect.x, rect.y));
                let _ = drawer_win.set_size(PhysicalSize::new(rect.w, rect.h));
                cache.last_drawer_rect = Some(rect);
            }
            let want_drawer_interactive = if !interactive {
                cache.capsule_hover_ticks = 0;
                false
            } else if user_show_drawer {
                cache.capsule_hover_ticks = 0;
                true
            } else if is_cursor_inside_rect(rect, 8) {
                cache.capsule_hover_ticks = cache.capsule_hover_ticks.saturating_add(1);
                cache.capsule_hover_ticks >= 1
            } else {
                cache.capsule_hover_ticks = 0;
                false
            };
            if !cache.drawer_visible {
                let _ = set_overlay_interactive(&drawer_win, want_drawer_interactive);
                show_window_no_activate(&drawer_win);
                cache.drawer_visible = true;
                cache.actual_drawer_interactive = Some(want_drawer_interactive);
            } else {
                if mode_changed || cache.actual_drawer_interactive != Some(want_drawer_interactive)
                {
                    let _ = set_overlay_interactive(&drawer_win, want_drawer_interactive);
                    cache.actual_drawer_interactive = Some(want_drawer_interactive);
                }
                if should_reassert_topmost {
                    reassert_topmost_no_activate(&drawer_win);
                }
            }
        } else if cache.drawer_visible {
            hide_window_quiet(&drawer_win);
            cache.drawer_visible = false;
            cache.capsule_hover_ticks = 0;
            cache.actual_drawer_interactive = None;
        }
    }

    fg_state
}
