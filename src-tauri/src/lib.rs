pub mod byok;
pub mod domain;
pub mod engine;
pub mod lcu;
pub mod liveclient;
pub mod overlay;
pub mod roi;
pub mod sensor;
pub mod session;
pub mod stats_db;
pub mod vision;

use crate::byok::{fetch_byok_two_line_brief, ByokConfig};
use crate::liveclient::LiveClient2999Sensor;
#[cfg(windows)]
use crate::overlay::ForegroundTarget;
use crate::overlay::{
    harden_overlay_window, set_overlay_interactive, sync_overlay_windows_v2,
    OverlayInteractionMode, OverlayLayoutCache, OverlayPresenterParams,
};
use crate::roi::{resolve_project_root, HotRoiLoader};
use crate::sensor::{FixtureReplaySensor, GameEvent, ObservationSource};
use crate::session::{CatalogSnapshot, SessionCommand, SessionProjection, TacticalSession};
use crate::stats_db::StatsDb;
#[cfg(windows)]
use crate::vision::WindowsVisionSensor;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc, Arc, Mutex};
use std::time::Duration;
use tauri::menu::{Menu, MenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Emitter, Manager, State, WindowEvent};
use tauri_plugin_global_shortcut::{Code, GlobalShortcutExt, Modifiers, Shortcut, ShortcutState};

enum PresenterWake {
    Sensor(GameEvent),
    UiSync,
}

pub struct AppRuntime {
    pub session: Mutex<TacticalSession>,
    pub vision_rescan: Arc<AtomicBool>,
    pub live_rescan: Arc<AtomicBool>,
    pub shutdown: Arc<AtomicBool>,
    pub fixture_replay_mode: bool,
    presenter_wake: Mutex<Option<mpsc::Sender<PresenterWake>>>,
}

pub type SharedRuntime = Arc<AppRuntime>;

fn wake_presenter(runtime: &SharedRuntime) {
    if let Ok(guard) = runtime.presenter_wake.lock() {
        if let Some(ref tx) = *guard {
            let _ = tx.send(PresenterWake::UiSync);
        }
    }
}

fn apply_overlay_interactivity(app: &AppHandle, interactive: bool) {
    for label in ["cards-hud", "tactics-drawer"] {
        if let Some(win) = app.get_webview_window(label) {
            let _ = set_overlay_interactive(&win, interactive);
        }
    }
}

fn dispatch_and_broadcast(
    app: &AppHandle,
    runtime: &SharedRuntime,
    command: SessionCommand,
) -> Result<SessionProjection, String> {
    let is_rescan = matches!(command, SessionCommand::TriggerRescan);
    let is_interactive_change = matches!(command, SessionCommand::SetOverlayInteractive { .. });
    let should_restore_focus = matches!(
        command,
        SessionCommand::LockAugment { .. }
            | SessionCommand::SelectTrack { .. }
            | SessionCommand::ToggleThreatTag { .. }
            | SessionCommand::DismissOffer
            | SessionCommand::ToggleOwnedItem { .. }
    );

    let proj = {
        let mut session = runtime
            .session
            .lock()
            .map_err(|_| "session lock poisoned".to_string())?;
        session.apply_command(command)
    };

    if is_rescan {
        runtime.vision_rescan.store(true, Ordering::Relaxed);
        runtime.live_rescan.store(true, Ordering::Relaxed);
    }
    if is_interactive_change {
        apply_overlay_interactivity(app, proj.ui.overlay_interactive);
    }
    if should_restore_focus {
        crate::overlay::restore_game_focus();
    }

    let _ = app.emit("session:updated", &proj);
    wake_presenter(runtime);
    Ok(proj)
}

#[tauri::command]
fn cmd_get_session(runtime: State<'_, SharedRuntime>) -> Result<SessionProjection, String> {
    let session = runtime
        .session
        .lock()
        .map_err(|_| "session lock poisoned".to_string())?;
    Ok(session.projection())
}

#[tauri::command]
fn cmd_get_catalog(runtime: State<'_, SharedRuntime>) -> Result<CatalogSnapshot, String> {
    let session = runtime
        .session
        .lock()
        .map_err(|_| "session lock poisoned".to_string())?;
    Ok(session.catalog())
}

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
struct RoiDiagnosticResult {
    path: String,
    resolution: String,
    source: String,
}

fn build_synthetic_grid_frame(width: u32, height: u32) -> image::RgbaImage {
    let mut img = image::RgbaImage::from_pixel(width, height, image::Rgba([14, 18, 28, 255]));
    let grid_color = image::Rgba([28, 36, 54, 255]);
    for x in (0..width).step_by(64) {
        for y in 0..height {
            img.put_pixel(x, y, grid_color);
        }
    }
    for y in (0..height).step_by(64) {
        for x in 0..width {
            img.put_pixel(x, y, grid_color);
        }
    }
    img
}

#[tauri::command]
fn cmd_export_roi_diagnostic() -> Result<RoiDiagnosticResult, String> {
    let root = resolve_project_root();
    let mut loader = HotRoiLoader::load(root.join("config").join("rois.json"))?;
    let roi = loader.get().clone();

    #[cfg(windows)]
    let (frame, source) = {
        use crate::vision::FrameCaptureAdapter;
        let mut cap = crate::vision::Win32CaptureSession::new();
        match cap.capture_frame() {
            Ok(Some(img)) => (img, format!("live:{}", cap.last_backend())),
            _ => (build_synthetic_grid_frame(1920, 1080), "synthetic_grid".to_string()),
        }
    };

    #[cfg(not(windows))]
    let (frame, source) = (
        build_synthetic_grid_frame(1920, 1080),
        "synthetic_grid".to_string(),
    );

    let (w, h) = frame.dimensions();
    let out_path = root.join("hextactics-roi-diagnostic.png");
    let saved_path = crate::roi::render_annotated_roi_png(&frame, &roi, &out_path)?;

    Ok(RoiDiagnosticResult {
        path: saved_path,
        resolution: format!("{w}x{h}"),
        source,
    })
}

#[tauri::command]
async fn cmd_get_lcu_item_icons(
    item_ids: Vec<String>,
) -> Result<std::collections::HashMap<String, String>, String> {
    tauri::async_runtime::spawn_blocking(move || crate::lcu::fetch_lcu_item_icons(&item_ids))
        .await
        .map_err(|e| format!("LCU item icon task failed: {e}"))
}

#[tauri::command]
fn cmd_dispatch_session(
    app: AppHandle,
    runtime: State<'_, SharedRuntime>,
    command: SessionCommand,
) -> Result<SessionProjection, String> {
    dispatch_and_broadcast(&app, &runtime, command)
}

/// Single source of truth for zero-conflict `Ctrl+Alt` global hotkeys.
/// Never binds bare keys, single `Alt`/`Ctrl`/`Shift`, LoL spell keys (Q/W/E/R/D/F),
/// or LoL camera keys (F1..F5, F9, F12, Space, Y).
pub fn tactical_shortcuts() -> [(Modifiers, Code); 9] {
    let mods = Modifiers::CONTROL | Modifiers::ALT;
    [
        (mods, Code::Digit1), // Lock Card 1 (index 0)
        (mods, Code::Digit2), // Lock Card 2 (index 1)
        (mods, Code::Digit3), // Lock Card 3 (index 2)
        (mods, Code::Digit4), // Lock Card 4 (index 3)
        (mods, Code::KeyH),   // Show/Hide cards-hud
        (mods, Code::KeyT),   // Expand/Collapse tactics-drawer
        (mods, Code::KeyX),   // Cycle Build Track
        (mods, Code::KeyC),   // Toggle Overlay Click-Through
        (mods, Code::KeyO),   // Manual OCR Rescan
    ]
}

fn register_tactical_shortcuts(app: &AppHandle) {
    let gs = app.global_shortcut();
    for (mods, key) in tactical_shortcuts() {
        let _ = gs.register(Shortcut::new(Some(mods), key));
    }
}

fn handle_global_shortcut(app: &AppHandle, runtime: &SharedRuntime, shortcut: &Shortcut) {
    if shortcut.mods != (Modifiers::CONTROL | Modifiers::ALT) {
        return;
    }
    match shortcut.key {
        Code::Digit1 | Code::Digit2 | Code::Digit3 | Code::Digit4 => {
            let idx = match shortcut.key {
                Code::Digit1 => 0usize,
                Code::Digit2 => 1usize,
                Code::Digit3 => 2usize,
                _ => 3usize,
            };
            let proj = runtime
                .session
                .lock()
                .ok()
                .and_then(|mut s| s.lock_offered_slot(idx));
            if let Some(proj) = proj {
                let _ = app.emit("session:updated", &proj);
                wake_presenter(runtime);
            }
        }
        Code::KeyH => {
            let _ = dispatch_and_broadcast(app, runtime, SessionCommand::ToggleHud);
        }
        Code::KeyT => {
            let _ = dispatch_and_broadcast(app, runtime, SessionCommand::ToggleDrawer);
        }
        Code::KeyX => {
            let _ = dispatch_and_broadcast(app, runtime, SessionCommand::CycleTrack);
        }
        Code::KeyC => {
            let _ = dispatch_and_broadcast(
                app,
                runtime,
                SessionCommand::SetOverlayInteractive { interactive: None },
            );
        }
        Code::KeyO => {
            let _ = dispatch_and_broadcast(app, runtime, SessionCommand::TriggerRescan);
        }
        _ => {}
    }
}

fn dispatch_sensor_event(
    ev: GameEvent,
    handle: &AppHandle,
    runtime: &SharedRuntime,
    byok_cfg: &ByokConfig,
) {
    let mut byok_trigger: Option<(&'static str, crate::domain::TacticalPlan)> = None;

    let proj = {
        let Ok(mut session) = runtime.session.lock() else {
            return;
        };
        let was_dead = session.is_dead();
        let is_board = matches!(&ev, GameEvent::BoardUpdated { .. });
        let proj = session.apply_sensor_event(ev);

        if is_board && byok_cfg.enabled {
            if !session.announced_opening() && proj.state.board.game_time_seconds < 120.0 {
                session.mark_opening_announced();
                byok_trigger = Some(("开局起手定调", session.evaluate_raw_plan()));
            } else if !was_dead && proj.state.board.is_dead {
                byok_trigger = Some(("阵亡灰屏回泉水补装", session.evaluate_raw_plan()));
            }
        }
        proj
    };

    let _ = handle.emit("session:updated", &proj);

    if let Some((trigger_label, plan_snap)) = byok_trigger {
        let cfg_clone = byok_cfg.clone();
        let app_clone = handle.clone();
        let rt_clone = Arc::clone(runtime);
        std::thread::spawn(move || {
            if let Some(text) = fetch_byok_two_line_brief(&cfg_clone, trigger_label, &plan_snap) {
                if let Ok(mut session) = rt_clone.session.lock() {
                    let updated = session.set_coach_tip(Some(text));
                    let _ = app_clone.emit("session:updated", &updated);
                }
            }
        });
    }
}

fn report_sensor_health(
    handle: &AppHandle,
    runtime: &SharedRuntime,
    source: &str,
    status: &str,
    detail: impl Into<String>,
) {
    if let Ok(mut session) = runtime.session.lock() {
        let proj = session.set_sensor_health(source, status, detail);
        let _ = handle.emit("session:updated", &proj);
    }
}

fn show_workbench(app: &AppHandle) {
    if let Some(wb) = app.get_webview_window("workbench") {
        let _ = wb.unminimize();
        let _ = wb.show();
        let _ = wb.set_focus();
    }
}

fn setup_tray(app: &AppHandle, runtime: SharedRuntime) -> tauri::Result<()> {
    let show_console =
        MenuItem::with_id(app, "show_console", "打开海斗参谋主控台", true, None::<&str>)?;
    let toggle_drawer = MenuItem::with_id(
        app,
        "toggle_drawer",
        "展开/收起右侧战术抽屉 (Ctrl+Alt+T)",
        true,
        None::<&str>,
    )?;
    let reset_overlay = MenuItem::with_id(
        app,
        "reset_overlay",
        "重置浮窗位置并恢复可点击",
        true,
        None::<&str>,
    )?;
    let toggle_click = MenuItem::with_id(
        app,
        "toggle_click",
        "解锁/锁定浮窗点击 (Ctrl+Alt+C)",
        true,
        None::<&str>,
    )?;
    let toggle_hud = MenuItem::with_id(
        app,
        "toggle_hud",
        "显隐局内浮窗 (Ctrl+Alt+H)",
        true,
        None::<&str>,
    )?;
    let quit = MenuItem::with_id(app, "quit", "退出 HexTactics", true, None::<&str>)?;
    let menu = Menu::with_items(
        app,
        &[
            &show_console,
            &toggle_drawer,
            &reset_overlay,
            &toggle_click,
            &toggle_hud,
            &quit,
        ],
    )?;

    let rt_menu = Arc::clone(&runtime);
    let mut builder = TrayIconBuilder::new()
        .menu(&menu)
        .tooltip("HexTactics · 海斗参谋")
        .on_menu_event(move |app, event| match event.id.as_ref() {
            "show_console" => show_workbench(app),
            "toggle_drawer" => {
                let _ = dispatch_and_broadcast(app, &rt_menu, SessionCommand::ToggleDrawer);
            }
            "reset_overlay" => {
                let _ = dispatch_and_broadcast(
                    app,
                    &rt_menu,
                    SessionCommand::NudgeDrawerOffset {
                        dx: 0,
                        dy: 0,
                        reset: true,
                    },
                );
                let _ = dispatch_and_broadcast(
                    app,
                    &rt_menu,
                    SessionCommand::SetOverlayInteractive {
                        interactive: Some(true),
                    },
                );
            }
            "toggle_click" => {
                let _ = dispatch_and_broadcast(
                    app,
                    &rt_menu,
                    SessionCommand::SetOverlayInteractive { interactive: None },
                );
            }
            "toggle_hud" => {
                let _ = dispatch_and_broadcast(app, &rt_menu, SessionCommand::ToggleHud);
            }
            "quit" => {
                rt_menu.shutdown.store(true, Ordering::Relaxed);
                app.exit(0);
            }
            _ => {}
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                show_workbench(tray.app_handle());
            }
        });

    if let Some(icon) = app.default_window_icon().cloned() {
        builder = builder.icon(icon);
    }

    let _ = builder.build(app)?;
    Ok(())
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    // Install crash panic hook so unexpected errors are logged to hextactics-crash.log instead of silent exit
    let log_root = resolve_project_root();
    std::panic::set_hook(Box::new(move |info| {
        let msg = format!("[HexTactics Panic] {info}\n");
        let _ = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(log_root.join("hextactics-crash.log"))
            .and_then(|mut f| std::io::Write::write_all(&mut f, msg.as_bytes()));
    }));

    let root = resolve_project_root();
    let stats_db = Arc::new(
        StatsDb::load_from_root(&root).expect("failed to load HexTactics StatsDb from data/"),
    );

    let sensor_mode = std::env::var("HEXTACTICS_SENSOR_MODE").unwrap_or_default();
    let fixture_scenario = std::env::var("HEXTACTICS_FIXTURE_SCENARIO")
        .unwrap_or_else(|_| "kogmaw_prismatic_open".to_string());
    let is_replay = sensor_mode.eq_ignore_ascii_case("fixture_replay");
    let mode_label = if is_replay { "fixture_replay" } else { "live" };

    let vision_rescan = Arc::new(AtomicBool::new(false));
    let live_rescan = Arc::new(AtomicBool::new(false));
    let shutdown = Arc::new(AtomicBool::new(false));

    let runtime: SharedRuntime = Arc::new(AppRuntime {
        session: Mutex::new(TacticalSession::new(Arc::clone(&stats_db), mode_label)),
        vision_rescan: Arc::clone(&vision_rescan),
        live_rescan: Arc::clone(&live_rescan),
        shutdown: Arc::clone(&shutdown),
        fixture_replay_mode: is_replay,
        presenter_wake: Mutex::new(None),
    });

    let rt_hotkey = Arc::clone(&runtime);
    let rt_setup = Arc::clone(&runtime);
    let rt_window = Arc::clone(&runtime);

    tauri::Builder::default()
        .manage(runtime)
        .on_window_event(move |win, event| {
            if win.label() == "workbench" {
                if let WindowEvent::CloseRequested { api, .. } = event {
                    if !rt_window.shutdown.load(Ordering::Relaxed) {
                        api.prevent_close();
                        let _ = win.hide();
                    }
                }
            }
        })
        .plugin(
            tauri_plugin_global_shortcut::Builder::new()
                .with_handler(move |app_handle, sc, ev| {
                    if ev.state == ShortcutState::Pressed {
                        handle_global_shortcut(app_handle, &rt_hotkey, sc);
                    }
                })
                .build(),
        )
        .invoke_handler(tauri::generate_handler![
            cmd_get_session,
            cmd_get_catalog,
            cmd_get_lcu_item_icons,
            cmd_dispatch_session,
            cmd_export_roi_diagnostic
        ])
        .setup(move |app| {
            let handle = app.handle().clone();

            // On non-Windows targets, register Ctrl+Alt global hotkeys once at startup.
            // On Windows, Thread C dynamically registers/unregisters them based on foreground window
            // so HexTactics holds zero global hotkeys when the user switches to external desktop apps.
            #[cfg(not(windows))]
            register_tactical_shortcuts(&handle);

            let _ = setup_tray(&handle, Arc::clone(&rt_setup));
            crate::overlay::apply_frosted_glass_window_style(&handle);

            // Harden both compact overlay windows (WS_EX_NOACTIVATE + WDA_EXCLUDEFROMCAPTURE + click-through)
            let mut own_hwnds = Vec::new();
            for label in ["cards-hud", "tactics-drawer"] {
                if let Some(w) = handle.get_webview_window(label) {
                    if let Ok(h) = harden_overlay_window(&w) {
                        if h != 0 {
                            own_hwnds.push(h);
                        }
                    }
                }
            }
            #[cfg(windows)]
            if let Some(wb) = handle.get_webview_window("workbench") {
                if let Ok(raw) = wb.hwnd() {
                    own_hwnds.push(raw.0 as isize);
                }
            }

            let roi_path = root.join("config").join("rois.json");
            let byok_cfg = ByokConfig::load_from_env_file(&root);
            if let Ok(mut session) = rt_setup.session.lock() {
                session.set_byok_configured(byok_cfg.enabled && !byok_cfg.api_key.trim().is_empty());
            }

            // Lock-free mpsc channel for instant wakeup between Vision, 2999 LiveClient, UI commands, and Presenter
            let (event_tx, event_rx) = mpsc::channel::<PresenterWake>();
            if let Ok(mut wake_slot) = rt_setup.presenter_wake.lock() {
                *wake_slot = Some(event_tx.clone());
            }

            if is_replay {
                let tx_replay = event_tx.clone();
                let rescan_replay = Arc::clone(&vision_rescan);
                let stop_replay = Arc::clone(&shutdown);
                let rt_replay = Arc::clone(&rt_setup);
                let handle_replay = handle.clone();
                std::thread::Builder::new()
                    .name("hextactics-replay".to_string())
                    .spawn(move || {
                        std::thread::sleep(Duration::from_millis(500));
                        let mut replay = FixtureReplaySensor::new(fixture_scenario);
                        let health = replay.health();
                        report_sensor_health(
                            &handle_replay,
                            &rt_replay,
                            "vision",
                            health.status,
                            health.detail.clone(),
                        );
                        report_sensor_health(
                            &handle_replay,
                            &rt_replay,
                            "live_client",
                            health.status,
                            health.detail,
                        );
                        while !stop_replay.load(Ordering::Relaxed) {
                            if rescan_replay.swap(false, Ordering::Relaxed) {
                                replay.trigger_rescan();
                            }
                            for ev in replay.try_poll() {
                                let _ = tx_replay.send(PresenterWake::Sensor(ev));
                            }
                            std::thread::sleep(Duration::from_millis(120));
                        }
                    })
                    .ok();
            } else {
                // Thread A: Dedicated High-Frequency Vision Thread
                let tx_vision = event_tx.clone();
                let roi_path_vision = roi_path.clone();
                let db_vision = Arc::clone(&stats_db);
                let rescan_v = Arc::clone(&vision_rescan);
                let stop_v = Arc::clone(&shutdown);
                let rt_v = Arc::clone(&rt_setup);
                let handle_v = handle.clone();
                std::thread::Builder::new()
                    .name("hextactics-vision".to_string())
                    .spawn(move || {
                        std::thread::sleep(Duration::from_millis(350));
                        #[cfg(not(windows))]
                        {
                            let _ = (&tx_vision, &roi_path_vision, &db_vision, &rescan_v, &stop_v);
                            report_sensor_health(
                                &handle_v,
                                &rt_v,
                                "vision",
                                "unsupported_os",
                                "当前平台非 Windows，已自动降级为手动/推演模式",
                            );
                        }
                        #[cfg(windows)]
                        {
                            let rl = match HotRoiLoader::load(&roi_path_vision) {
                                Ok(rl) => rl,
                                Err(e) => {
                                    report_sensor_health(
                                        &handle_v,
                                        &rt_v,
                                        "vision",
                                        "error",
                                        format!("ROI 配置加载失败: {e}"),
                                    );
                                    return;
                                }
                            };
                            let mut vision = match WindowsVisionSensor::new(rl, &db_vision.augments)
                            {
                                Ok(v) => v,
                                Err(e) => {
                                    report_sensor_health(
                                        &handle_v,
                                        &rt_v,
                                        "vision",
                                        "error",
                                        format!("视觉/OCR 初始化失败: {e}"),
                                    );
                                    return;
                                }
                            };
                            let mut last_health = (
                                "ok".to_string(),
                                "WGC/OCR 视觉哨兵就绪".to_string(),
                            );
                            report_sensor_health(
                                &handle_v,
                                &rt_v,
                                "vision",
                                &last_health.0,
                                last_health.1.clone(),
                            );
                            while !stop_v.load(Ordering::Relaxed) {
                                if rescan_v.swap(false, Ordering::Relaxed) {
                                    vision.trigger_rescan();
                                }
                                for ev in vision.try_poll() {
                                    let _ = tx_vision.send(PresenterWake::Sensor(ev));
                                }
                                let health = vision.health();
                                let next_health = (health.status.to_string(), health.detail);
                                if next_health != last_health {
                                    report_sensor_health(
                                        &handle_v,
                                        &rt_v,
                                        "vision",
                                        &next_health.0,
                                        next_health.1.clone(),
                                    );
                                    last_health = next_health;
                                }
                                let poll_interval = if crate::overlay::has_live_game_window() {
                                    vision
                                        .recommended_poll_interval()
                                        .min(Duration::from_millis(300))
                                } else {
                                    vision.recommended_poll_interval()
                                };
                                std::thread::sleep(poll_interval);
                            }
                        }
                    })
                    .ok();

                // Thread B: Dedicated Isolated 2999 LiveClient HTTP Thread
                let tx_live = event_tx.clone();
                let db_live = Arc::clone(&stats_db);
                let rescan_l = Arc::clone(&live_rescan);
                let stop_l = Arc::clone(&shutdown);
                let rt_l = Arc::clone(&rt_setup);
                let handle_l = handle.clone();
                std::thread::Builder::new()
                    .name("hextactics-live2999".to_string())
                    .spawn(move || {
                        std::thread::sleep(Duration::from_millis(450));
                        let mut live = match LiveClient2999Sensor::new(db_live, None) {
                            Ok(l) => l,
                            Err(e) => {
                                report_sensor_health(
                                    &handle_l,
                                    &rt_l,
                                    "live_client",
                                    "error",
                                    format!("2999 客户端初始化失败: {e}"),
                                );
                                return;
                            }
                        };
                        let mut last_health = (
                            "idle".to_string(),
                            "等待英雄联盟对局 (127.0.0.1:2999)".to_string(),
                        );
                        report_sensor_health(
                            &handle_l,
                            &rt_l,
                            "live_client",
                            &last_health.0,
                            last_health.1.clone(),
                        );
                        while !stop_l.load(Ordering::Relaxed) {
                            if rescan_l.swap(false, Ordering::Relaxed) {
                                live.trigger_rescan();
                            }
                            for ev in live.try_poll() {
                                let _ = tx_live.send(PresenterWake::Sensor(ev));
                            }
                            let health = live.health();
                            let next_health = (health.status.to_string(), health.detail);
                            if next_health != last_health {
                                report_sensor_health(
                                    &handle_l,
                                    &rt_l,
                                    "live_client",
                                    &next_health.0,
                                    next_health.1.clone(),
                                );
                                last_health = next_health;
                            }
                            std::thread::sleep(Duration::from_millis(850));
                        }
                    })
                    .ok();

                // Thread D: LCU Champ Select 60s Bench Win-Rate Radar Thread
                let tx_lcu = event_tx.clone();
                let stop_lcu = Arc::clone(&shutdown);
                let rt_lcu = Arc::clone(&rt_setup);
                let handle_lcu = handle.clone();
                std::thread::Builder::new()
                    .name("hextactics-lcu".to_string())
                    .spawn(move || {
                        std::thread::sleep(Duration::from_millis(600));
                        let Ok(mut poller) = crate::lcu::LcuPoller::new() else {
                            return;
                        };
                        let mut last_snap: Option<crate::lcu::ChampSelectRawSnapshot> = None;
                        let mut last_lcu_health = (String::new(), String::new());
                        while !stop_lcu.load(Ordering::Relaxed) {
                            let in_live_match = rt_lcu
                                .session
                                .lock()
                                .map(|s| s.has_live_match())
                                .unwrap_or(false);
                            if !in_live_match {
                                let next_lcu_health = match poller.poll_state() {
                                    crate::lcu::LcuPollState::Offline => {
                                        crate::overlay::set_champ_select_overlay_active(false);
                                        if last_snap.is_some() {
                                            let _ = tx_lcu.send(PresenterWake::Sensor(
                                                GameEvent::ChampSelectEnded,
                                            ));
                                            last_snap = None;
                                        }
                                        ("waiting".to_string(), "等待英雄联盟客户端".to_string())
                                    }
                                    crate::lcu::LcuPollState::LobbyIdle => {
                                        crate::overlay::set_champ_select_overlay_active(false);
                                        if last_snap.is_some() {
                                            let _ = tx_lcu.send(PresenterWake::Sensor(
                                                GameEvent::ChampSelectEnded,
                                            ));
                                            last_snap = None;
                                        }
                                        (
                                            "ok".to_string(),
                                            "大厅已连接 · 选人自动激活".to_string(),
                                        )
                                    }
                                    crate::lcu::LcuPollState::InChampSelect(snap) => {
                                        crate::overlay::set_champ_select_overlay_active(true);
                                        if last_snap.as_ref() != Some(&snap) {
                                            let _ = tx_lcu.send(PresenterWake::Sensor(
                                                GameEvent::ChampSelectUpdated(snap.clone()),
                                            ));
                                            last_snap = Some(snap);
                                        }
                                        ("ok".to_string(), "选人备战席雷达运行中".to_string())
                                    }
                                };
                                if next_lcu_health != last_lcu_health {
                                    report_sensor_health(
                                        &handle_lcu,
                                        &rt_lcu,
                                        "lcu",
                                        &next_lcu_health.0,
                                        next_lcu_health.1.clone(),
                                    );
                                    last_lcu_health = next_lcu_health;
                                }
                            } else {
                                crate::overlay::set_champ_select_overlay_active(false);
                                if last_snap.is_some() {
                                    last_snap = None;
                                }
                            }
                            std::thread::sleep(Duration::from_millis(1300));
                        }
                    })
                    .ok();
            }
            drop(event_tx);

            // Thread C: Instant Event Dispatcher & 180ms Foreground Auto-Hide Presenter
            let stop_p = Arc::clone(&shutdown);
            let rt_p = Arc::clone(&rt_setup);
            std::thread::Builder::new()
                .name("hextactics-presenter".to_string())
                .spawn(move || {
                    let mut roi_loader = match HotRoiLoader::load(&roi_path) {
                        Ok(l) => l,
                        Err(e) => {
                            report_sensor_health(
                                &handle,
                                &rt_p,
                                "vision",
                                "error",
                                format!("Presenter ROI 加载失败: {e}"),
                            );
                            return;
                        }
                    };
                    let mut overlay_cache = OverlayLayoutCache::default();
                    #[cfg(windows)]
                    let mut shortcuts_active = false;

                    while !stop_p.load(Ordering::Relaxed) {
                        if let Ok(first_wake) = event_rx.recv_timeout(Duration::from_millis(180)) {
                            if let PresenterWake::Sensor(ev) = first_wake {
                                dispatch_sensor_event(ev, &handle, &rt_p, &byok_cfg);
                            }
                            while let Ok(more_wake) = event_rx.try_recv() {
                                if let PresenterWake::Sensor(ev) = more_wake {
                                    dispatch_sensor_event(ev, &handle, &rt_p, &byok_cfg);
                                }
                            }
                        }

                        let presenter_params = rt_p
                            .session
                            .lock()
                            .map(|s| {
                                let proj = s.projection();
                                OverlayPresenterParams {
                                    has_active_offer: !proj.state.offered_augments.is_empty(),
                                    offer_card_count: proj.state.offered_augments.len().max(3),
                                    has_reroll_banner: proj.plan.should_reroll,
                                    user_show_hud: proj.ui.show_hud,
                                    user_show_drawer: proj.ui.show_drawer,
                                    drawer_offset_x: proj.ui.drawer_offset_x,
                                    drawer_offset_y: proj.ui.drawer_offset_y,
                                    fixture_replay_mode: rt_p.fixture_replay_mode,
                                    interaction_mode: if proj.ui.overlay_interactive {
                                        OverlayInteractionMode::Interactive
                                    } else {
                                        OverlayInteractionMode::ClickThrough
                                    },
                                }
                            })
                            .unwrap_or(OverlayPresenterParams {
                                has_active_offer: false,
                                offer_card_count: 3,
                                has_reroll_banner: false,
                                user_show_hud: true,
                                user_show_drawer: false,
                                drawer_offset_x: 0,
                                drawer_offset_y: 0,
                                fixture_replay_mode: rt_p.fixture_replay_mode,
                                interaction_mode: OverlayInteractionMode::Interactive,
                            });

                        let roi = roi_loader.get();
                        let fg_state = sync_overlay_windows_v2(
                            &handle,
                            roi,
                            &own_hwnds,
                            presenter_params,
                            &mut overlay_cache,
                        );

                        #[cfg(windows)]
                        {
                            let should_hold_shortcuts = matches!(
                                fg_state,
                                ForegroundTarget::GameOrTestBench(_) | ForegroundTarget::OwnOverlay
                            );
                            if should_hold_shortcuts && !shortcuts_active {
                                register_tactical_shortcuts(&handle);
                                shortcuts_active = true;
                            } else if !should_hold_shortcuts && shortcuts_active {
                                let _ = handle.global_shortcut().unregister_all();
                                shortcuts_active = false;
                            }
                        }
                        #[cfg(not(windows))]
                        let _ = fg_state;
                    }
                })
                .ok();

            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("error while running HexTactics Tauri application");
}

#[cfg(test)]
mod tests {
    use super::tactical_shortcuts;
    use std::collections::HashSet;
    use tauri_plugin_global_shortcut::{Code, Modifiers};

    #[test]
    fn tactical_shortcuts_require_ctrl_plus_alt_and_never_single_modifiers() {
        let shortcuts = tactical_shortcuts();
        assert_eq!(shortcuts.len(), 9);
        let expected_mods = Modifiers::CONTROL | Modifiers::ALT;
        let mut seen_keys = HashSet::new();

        for (mods, key) in shortcuts {
            assert_eq!(
                mods, expected_mods,
                "shortcut {:?} must require exact Ctrl+Alt modifiers",
                key
            );
            assert!(mods.contains(Modifiers::CONTROL));
            assert!(mods.contains(Modifiers::ALT));
            assert!(!mods.contains(Modifiers::SHIFT));
            assert_ne!(mods, Modifiers::ALT);
            assert_ne!(mods, Modifiers::CONTROL);
            assert!(seen_keys.insert(key), "duplicate shortcut key {:?}", key);
        }
    }

    #[test]
    fn tactical_shortcuts_never_conflict_with_lol_spell_or_camera_keys() {
        let forbidden = [
            Code::KeyQ,
            Code::KeyW,
            Code::KeyE,
            Code::KeyR,
            Code::KeyD,
            Code::KeyF,
            Code::F1,
            Code::F2,
            Code::F3,
            Code::F4,
            Code::F5,
            Code::F9,
            Code::F12,
            Code::Space,
            Code::KeyY,
        ];

        for (_, key) in tactical_shortcuts() {
            assert!(
                !forbidden.contains(&key),
                "shortcut key {:?} conflicts with LoL spell/summoner/camera key",
                key
            );
        }
    }
}
