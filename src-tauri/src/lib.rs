pub mod byok;
pub mod domain;
pub mod engine;
pub mod liveclient;
pub mod overlay;
pub mod roi;
pub mod sensor;
pub mod stats_db;
pub mod vision;

use crate::byok::{fetch_byok_two_line_brief, ByokConfig};
use crate::domain::MatchState;
use crate::engine::{auto_lock_augment, lock_augment, process_card_offer};
use crate::liveclient::{apply_board_patch_and_evaluate, LiveClient2999Sensor};
use crate::overlay::{
    harden_overlay_window, sync_overlay_windows, OverlayLayoutCache, OverlaySyncParams,
};
use crate::roi::{resolve_project_root, HotRoiLoader};
use crate::sensor::{BoardSnapshotPatch, FixtureReplaySensor, GameEvent, ObservationSource};
use crate::stats_db::StatsDb;
use crate::vision::WindowsVisionSensor;
use serde::Serialize;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc, Arc, Mutex};
use std::time::Duration;
use tauri::{AppHandle, Emitter, Manager, State};
use tauri_plugin_global_shortcut::{Code, GlobalShortcutExt, Modifiers, Shortcut, ShortcutState};

#[derive(Debug, Clone, Serialize)]
pub struct CardOfferEventPayload {
    #[serde(rename = "offeredIds")]
    pub offered_ids: Vec<String>,
    #[serde(rename = "timestampMs")]
    pub timestamp_ms: u64,
}

#[derive(Debug, Clone, Serialize)]
pub struct LockAugmentPayload {
    #[serde(rename = "augmentId")]
    pub augment_id: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct ResetMatchPayload {
    #[serde(rename = "heroId", skip_serializing_if = "Option::is_none")]
    pub hero_id: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct ByokAdvicePayload {
    pub text: String,
}

pub struct AppRuntimeState {
    pub match_state: MatchState,
    pub active_offer: Vec<String>,
    pub last_board: Option<BoardSnapshotPatch>,
    pub show_hud: bool,
    pub show_drawer: bool,
    pub fixture_replay_mode: bool,
    pub announced_opening: bool,
    pub vision_rescan: Arc<AtomicBool>,
    pub live_rescan: Arc<AtomicBool>,
}

impl Default for AppRuntimeState {
    fn default() -> Self {
        Self {
            match_state: MatchState::default(),
            active_offer: Vec::new(),
            last_board: None,
            show_hud: true,
            show_drawer: true,
            fixture_replay_mode: false,
            announced_opening: false,
            vision_rescan: Arc::new(AtomicBool::new(false)),
            live_rescan: Arc::new(AtomicBool::new(false)),
        }
    }
}

pub type SharedRuntime = Arc<Mutex<AppRuntimeState>>;

#[tauri::command]
fn cmd_lock_augment(
    app: AppHandle,
    runtime: State<'_, SharedRuntime>,
    augment_id: String,
) -> Result<(), String> {
    if let Ok(mut st) = runtime.lock() {
        st.match_state = lock_augment(&st.match_state, &augment_id);
        st.active_offer.clear();
    }
    let _ = app.emit("session:lock_augment", LockAugmentPayload { augment_id });
    if let Some(hud) = app.get_webview_window("cards-hud") {
        let _ = hud.hide();
    }
    Ok(())
}

#[tauri::command]
fn cmd_select_hero(
    app: AppHandle,
    runtime: State<'_, SharedRuntime>,
    hero_id: String,
) -> Result<(), String> {
    let patch = if let Ok(mut st) = runtime.lock() {
        st.match_state.hero_id = hero_id.clone();
        st.match_state.board.hero_id = hero_id.clone();
        BoardSnapshotPatch {
            hero_id: Some(hero_id),
            is_dead: st.match_state.board.is_dead,
            current_gold: st.match_state.board.current_gold,
            game_time_seconds: st.match_state.board.game_time_seconds,
            owned_item_ids: st.match_state.board.owned_item_ids.clone(),
            ally_has_anti_heal: st.match_state.board.ally_has_anti_heal,
            enemies: Vec::new(),
        }
    } else {
        return Ok(());
    };
    let _ = app.emit("live:game_snapshot", patch);
    Ok(())
}

#[tauri::command]
fn cmd_trigger_rescan(runtime: State<'_, SharedRuntime>) -> Result<(), String> {
    if let Ok(st) = runtime.lock() {
        st.vision_rescan.store(true, Ordering::Relaxed);
        st.live_rescan.store(true, Ordering::Relaxed);
    }
    Ok(())
}

fn handle_global_shortcut(app: &AppHandle, shared: &SharedRuntime, shortcut: &Shortcut) {
    if shortcut.mods != Modifiers::ALT {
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
            let picked = shared
                .lock()
                .ok()
                .and_then(|st| st.active_offer.get(idx).cloned());
            if let Some(aug_id) = picked {
                if let Ok(mut st) = shared.lock() {
                    st.match_state = lock_augment(&st.match_state, &aug_id);
                    st.active_offer.clear();
                }
                let _ = app.emit(
                    "session:lock_augment",
                    LockAugmentPayload { augment_id: aug_id },
                );
                if let Some(hud) = app.get_webview_window("cards-hud") {
                    let _ = hud.hide();
                }
            } else {
                let _ = app.emit("hotkey:lock_card", serde_json::json!({ "slotIndex": idx }));
            }
        }
        Code::KeyH => {
            if let Ok(mut st) = shared.lock() {
                let next = !(st.show_hud || st.show_drawer);
                st.show_hud = next;
                st.show_drawer = next;
            }
            let _ = app.emit("hotkey:toggle_hud", ());
            let _ = app.emit("hotkey:toggle_drawer", ());
        }
        Code::KeyE => {
            if let Ok(mut st) = shared.lock() {
                st.show_drawer = !st.show_drawer;
            }
            let _ = app.emit("hotkey:toggle_drawer", ());
        }
        Code::KeyX => {
            let _ = app.emit("hotkey:cycle_track", ());
        }
        Code::KeyR => {
            if let Ok(st) = shared.lock() {
                st.vision_rescan.store(true, Ordering::Relaxed);
                st.live_rescan.store(true, Ordering::Relaxed);
            }
        }
        _ => {}
    }
}

fn dispatch_game_event(
    ev: GameEvent,
    handle: &AppHandle,
    loop_shared: &SharedRuntime,
    stats_db: &Option<Arc<StatsDb>>,
    byok_cfg: &ByokConfig,
) {
    match ev {
        GameEvent::CardOffer {
            offered_ids,
            timestamp_ms,
        } => {
            if let Ok(mut st) = loop_shared.lock() {
                st.active_offer = offered_ids.clone();
                st.match_state =
                    process_card_offer(&st.match_state, offered_ids.clone(), timestamp_ms);
            }
            let _ = handle.emit(
                "vision:card_offer",
                CardOfferEventPayload {
                    offered_ids,
                    timestamp_ms,
                },
            );
        }
        GameEvent::OfferDismissed => {
            if let Ok(mut st) = loop_shared.lock() {
                st.active_offer.clear();
                st.match_state.offered_augments.clear();
            }
            let _ = handle.emit("vision:offer_dismissed", ());
        }
        GameEvent::CardAutoPicked { augment_id } => {
            if let Ok(mut st) = loop_shared.lock() {
                st.match_state = auto_lock_augment(&st.match_state, &augment_id);
                st.active_offer.clear();
            }
            let _ = handle.emit(
                "vision:card_auto_picked",
                LockAugmentPayload { augment_id },
            );
        }
        GameEvent::BoardUpdated {
            snapshot,
            is_new_match,
        } => {
            let mut byok_trigger: Option<(&'static str, crate::domain::TacticalPlan)> = None;

            if let Ok(mut st) = loop_shared.lock() {
                let was_dead = st.match_state.board.is_dead;
                if is_new_match {
                    st.active_offer.clear();
                    st.announced_opening = false;
                }
                if let Some(ref db) = stats_db {
                    let plan = apply_board_patch_and_evaluate(
                        &mut st.match_state,
                        &snapshot,
                        is_new_match,
                        db,
                    );
                    if byok_cfg.enabled {
                        if !st.announced_opening && snapshot.game_time_seconds < 120.0 {
                            st.announced_opening = true;
                            byok_trigger = Some(("开局起手定调", plan));
                        } else if !was_dead && snapshot.is_dead {
                            byok_trigger = Some(("阵亡灰屏回泉水补装", plan));
                        }
                    }
                }
                st.last_board = Some(snapshot.clone());
            }

            if is_new_match {
                let _ = handle.emit(
                    "session:reset_match",
                    ResetMatchPayload {
                        hero_id: snapshot.hero_id.clone(),
                    },
                );
            }
            let _ = handle.emit("live:game_snapshot", snapshot);

            if let Some((trigger_label, plan_snap)) = byok_trigger {
                let cfg_clone = byok_cfg.clone();
                let app_clone = handle.clone();
                std::thread::spawn(move || {
                    if let Some(text) =
                        fetch_byok_two_line_brief(&cfg_clone, trigger_label, &plan_snap)
                    {
                        let _ = app_clone.emit("byok:advice", ByokAdvicePayload { text });
                    }
                });
            }
        }
    }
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

    let sensor_mode = std::env::var("HEXTACTICS_SENSOR_MODE").unwrap_or_default();
    let fixture_scenario = std::env::var("HEXTACTICS_FIXTURE_SCENARIO")
        .unwrap_or_else(|_| "kogmaw_prismatic_open".to_string());
    let is_replay = sensor_mode.eq_ignore_ascii_case("fixture_replay");

    let vision_rescan = Arc::new(AtomicBool::new(false));
    let live_rescan = Arc::new(AtomicBool::new(false));

    let shared: SharedRuntime = Arc::new(Mutex::new(AppRuntimeState {
        fixture_replay_mode: is_replay,
        vision_rescan: Arc::clone(&vision_rescan),
        live_rescan: Arc::clone(&live_rescan),
        ..AppRuntimeState::default()
    }));

    let shared_for_hotkey = Arc::clone(&shared);
    let shared_for_setup = Arc::clone(&shared);

    tauri::Builder::default()
        .manage(shared)
        .plugin(
            tauri_plugin_global_shortcut::Builder::new()
                .with_handler(move |app_handle, sc, ev| {
                    if ev.state == ShortcutState::Pressed {
                        handle_global_shortcut(app_handle, &shared_for_hotkey, sc);
                    }
                })
                .build(),
        )
        .invoke_handler(tauri::generate_handler![
            cmd_lock_augment,
            cmd_select_hero,
            cmd_trigger_rescan
        ])
        .setup(move |app| {
            let handle = app.handle().clone();

            // Register optional manual hotkeys Alt+1..4 / Alt+H / Alt+E / Alt+R
            let gs = handle.global_shortcut();
            for key in [
                Code::Digit1,
                Code::Digit2,
                Code::Digit3,
                Code::Digit4,
                Code::KeyH,
                Code::KeyE,
                Code::KeyX,
                Code::KeyR,
            ] {
                let _ = gs.register(Shortcut::new(Some(Modifiers::ALT), key));
            }

            // Harden both compact overlay windows (WS_EX_NOACTIVATE + WDA_EXCLUDEFROMCAPTURE)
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
            if let Some(wb) = handle.get_webview_window("workbench") {
                if let Ok(raw) = wb.hwnd() {
                    own_hwnds.push(raw.0 as isize);
                }
            }

            let root = resolve_project_root();
            let roi_path = root.join("config").join("rois.json");
            let byok_cfg = ByokConfig::load_from_env_file(&root);
            let stats_db = StatsDb::load_from_root(&root).ok().map(Arc::new);
            let loop_shared = Arc::clone(&shared_for_setup);

            // Lock-free mpsc channel for 0.00ms wakeup between 35ms Vision thread, 2999 thread, and Presenter!
            let (event_tx, event_rx) = mpsc::channel::<GameEvent>();

            if is_replay {
                let tx_replay = event_tx.clone();
                let rescan_replay = Arc::clone(&vision_rescan);
                std::thread::Builder::new()
                    .name("hextactics-replay".to_string())
                    .spawn(move || {
                        std::thread::sleep(Duration::from_millis(500));
                        let mut replay = FixtureReplaySensor::new(fixture_scenario);
                        loop {
                            if rescan_replay.swap(false, Ordering::Relaxed) {
                                replay.trigger_rescan();
                            }
                            for ev in replay.try_poll() {
                                let _ = tx_replay.send(ev);
                            }
                            std::thread::sleep(Duration::from_millis(120));
                        }
                    })
                    .ok();
            } else {
                // Thread A: Dedicated High-Frequency Vision Thread (35ms active / 120ms idle, zero network stalls!)
                let tx_vision = event_tx.clone();
                let roi_path_vision = roi_path.clone();
                let db_vision = stats_db.clone();
                let rescan_v = Arc::clone(&vision_rescan);
                std::thread::Builder::new()
                    .name("hextactics-vision".to_string())
                    .spawn(move || {
                        std::thread::sleep(Duration::from_millis(350));
                        let Some(db) = db_vision else { return };
                        let Ok(rl) = HotRoiLoader::load(&roi_path_vision) else {
                            return;
                        };
                        let Ok(mut vision) = WindowsVisionSensor::new(rl, &db.augments) else {
                            return;
                        };
                        loop {
                            if rescan_v.swap(false, Ordering::Relaxed) {
                                vision.trigger_rescan();
                            }
                            for ev in vision.try_poll() {
                                let _ = tx_vision.send(ev);
                            }
                            std::thread::sleep(vision.recommended_poll_interval());
                        }
                    })
                    .ok();

                // Thread B: Dedicated Isolated 2999 LiveClient HTTP Thread (never blocks Vision!)
                let tx_live = event_tx.clone();
                let db_live = stats_db.clone();
                let rescan_l = Arc::clone(&live_rescan);
                std::thread::Builder::new()
                    .name("hextactics-live2999".to_string())
                    .spawn(move || {
                        std::thread::sleep(Duration::from_millis(450));
                        let Some(db) = db_live else { return };
                        let Ok(mut live) = LiveClient2999Sensor::new(db, None) else {
                            return;
                        };
                        loop {
                            if rescan_l.swap(false, Ordering::Relaxed) {
                                live.trigger_rescan();
                            }
                            for ev in live.try_poll() {
                                let _ = tx_live.send(ev);
                            }
                            std::thread::sleep(Duration::from_millis(850));
                        }
                    })
                    .ok();
            }
            drop(event_tx);

            // Thread C: Instant Event Dispatcher & 180ms Foreground Auto-Hide Presenter
            std::thread::Builder::new()
                .name("hextactics-presenter".to_string())
                .spawn(move || {
                    let mut roi_loader = match HotRoiLoader::load(&roi_path) {
                        Ok(l) => l,
                        Err(_) => return,
                    };
                    let mut overlay_cache = OverlayLayoutCache::default();

                    loop {
                        // Blocks up to 180ms, OR wakes in 0.01ms the instant Vision pushes a Reroll/CardOffer!
                        if let Ok(first_ev) = event_rx.recv_timeout(Duration::from_millis(180)) {
                            dispatch_game_event(
                                first_ev,
                                &handle,
                                &loop_shared,
                                &stats_db,
                                &byok_cfg,
                            );
                            while let Ok(more_ev) = event_rx.try_recv() {
                                dispatch_game_event(
                                    more_ev,
                                    &handle,
                                    &loop_shared,
                                    &stats_db,
                                    &byok_cfg,
                                );
                            }
                        }

                        let (has_offer, offer_len, show_hud, show_drawer, replay_mode) = loop_shared
                            .lock()
                            .map(|s| {
                                (
                                    !s.active_offer.is_empty(),
                                    s.active_offer.len().max(3),
                                    s.show_hud,
                                    s.show_drawer,
                                    s.fixture_replay_mode,
                                )
                            })
                            .unwrap_or((false, 3, true, true, false));

                        let roi = roi_loader.get();
                        sync_overlay_windows(
                            &handle,
                            roi,
                            &own_hwnds,
                            OverlaySyncParams {
                                has_active_offer: has_offer,
                                offer_card_count: offer_len,
                                user_show_hud: show_hud,
                                user_show_drawer: show_drawer,
                                fixture_replay_mode: replay_mode,
                            },
                            &mut overlay_cache,
                        );
                    }
                })
                .ok();

            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("error while running HexTactics Tauri application");
}
