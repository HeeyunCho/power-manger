mod agent;
mod power;
mod state;
mod tray;

use agent::{spawn_hook_server, AgentDetector, HookRegistry};
use power::{
    apply_lid_actions, lid::LidMonitor, read_system_power_info, set_system_keep_awake,
    snapshot_lid_action, trigger_system_sleep, PowerSource,
};
use serde::Deserialize;
use state::{EngineStatus, LidWriteOp, PowerMode, RuntimeState};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter, Manager, RunEvent, WindowEvent};

pub struct SharedApp {
    pub state: Arc<Mutex<RuntimeState>>,
    pub hooks: HookRegistry,
    pub lid_monitor: LidMonitor,
}

fn lock_state<'a>(shared: &'a SharedApp) -> MutexGuard<'a, RuntimeState> {
    shared.state.lock().unwrap_or_else(|e| e.into_inner())
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SettingsPatch {
    pub grace_period_secs: Option<u64>,
    pub battery_safety_floor: Option<u8>,
    pub agent_targets: Option<Vec<String>>,
    pub tray_visible: Option<bool>,
    pub language: Option<String>,
}

#[tauri::command]
fn get_status(shared: tauri::State<'_, SharedApp>) -> EngineStatus {
    let guard = lock_state(&shared);
    if let Some(status) = &guard.last_status {
        return status.clone();
    }
    let power = read_system_power_info();
    let active_mode = guard.config.mode_for(power.source);
    EngineStatus {
        power_source: power.source,
        battery_percent: power.battery_percent,
        is_charging: power.is_charging,
        has_battery: power.has_battery,
        lid_closed: shared.lid_monitor.is_lid_closed(),
        user_idle_secs: power.user_idle_secs,
        active_mode,
        is_keeping_awake: false,
        lid_override_active: guard.is_lid_override_active(),
        busy_agents: Vec::new(),
        idle_agents: Vec::new(),
        sleep_countdown_secs: None,
        last_notice: guard.last_notice.clone(),
        config: guard.config.clone(),
        platform: power::current_platform().to_string(),
        closed_lid_authorized: guard.closed_lid_authorized,
    }
}

#[tauri::command]
fn set_power_mode(
    app: AppHandle,
    shared: tauri::State<'_, SharedApp>,
    source: PowerSource,
    mode: PowerMode,
) -> Result<EngineStatus, String> {
    let cfg_to_save = {
        let mut guard = lock_state(&shared);
        match source {
            PowerSource::Ac => guard.config.ac_mode = mode,
            PowerSource::Dc => guard.config.dc_mode = mode,
        }
        guard.quiet_since = None;
        guard.last_notice = None;
        guard.config.clone()
    };
    cfg_to_save.save()?;
    Ok(run_immediate_sync(&app))
}

#[tauri::command]
fn update_settings(
    app: AppHandle,
    shared: tauri::State<'_, SharedApp>,
    patch: SettingsPatch,
) -> Result<EngineStatus, String> {
    let mut tray_changed: Option<bool> = None;
    let cfg_to_save = {
        let mut guard = lock_state(&shared);
        if let Some(grace) = patch.grace_period_secs {
            guard.config.grace_period_secs = grace.clamp(10, 1800);
        }
        if let Some(floor) = patch.battery_safety_floor {
            guard.config.battery_safety_floor = floor.clamp(5, 50);
        }
        if let Some(targets) = patch.agent_targets {
            guard.config.agent_targets = targets
                .into_iter()
                .map(|t| t.trim().to_lowercase())
                .filter(|t| !t.is_empty())
                .collect();
        }
        if let Some(visible) = patch.tray_visible {
            if guard.config.tray_visible != visible {
                guard.config.tray_visible = visible;
                tray_changed = Some(visible);
            }
        }
        if let Some(lang) = patch.language {
            if lang == "en" || lang == "ko" {
                guard.config.language = lang;
            }
        }
        guard.config.clone()
    };
    cfg_to_save.save()?;

    if let Some(visible) = tray_changed {
        tray::set_tray_visibility(&app, visible);
    }

    Ok(run_immediate_sync(&app))
}

#[tauri::command]
fn cancel_sleep_countdown(
    app: AppHandle,
    shared: tauri::State<'_, SharedApp>,
) -> EngineStatus {
    {
        let mut guard = lock_state(&shared);
        guard.had_busy_agent = false;
        guard.quiet_since = None;
        guard.last_notice = Some("sleep_cancelled".to_string());
    }
    run_immediate_sync(&app)
}

#[tauri::command]
fn hide_popover(app: AppHandle) {
    if let Some(win) = app.get_webview_window("main") {
        let _ = win.hide();
    }
}

#[tauri::command]
fn quit_app(app: AppHandle) {
    cleanup_and_exit(&app);
}

pub fn apply_mode_for_current_source(app: &AppHandle, mode: PowerMode) {
    let shared = app.state::<SharedApp>();
    let power = read_system_power_info();
    let cfg_to_save = {
        let mut guard = lock_state(&shared);
        match power.source {
            PowerSource::Ac => guard.config.ac_mode = mode,
            PowerSource::Dc => guard.config.dc_mode = mode,
        }
        guard.quiet_since = None;
        guard.last_notice = None;
        guard.config.clone()
    };
    let _ = cfg_to_save.save();
    let _ = run_immediate_sync(app);
}

pub fn cleanup_and_exit(app: &AppHandle) {
    if let Some(shared) = app.try_state::<SharedApp>() {
        let snap = {
            let mut guard = lock_state(&shared);
            guard.lid_override_source = None;
            guard.config.lid_snapshot.clone()
        };
        if let Some(snap) = snap {
            let _ = apply_lid_actions(snap.original_ac, snap.original_dc);
        }
    }
    set_system_keep_awake(false);
    app.exit(0);
}

/// Apply any needed lid snapshot / `powercfg` write outside the `RuntimeState` mutex.
fn execute_lid_sync_unlocked(shared: &SharedApp, should_override: bool, source: PowerSource) {
    let needs_snap = {
        let guard = lock_state(shared);
        guard.needs_lid_snapshot(should_override)
    };

    if needs_snap {
        if let Ok(snap) = snapshot_lid_action() {
            let cfg_to_save = {
                let mut guard = lock_state(shared);
                guard.set_lid_snapshot(snap);
                guard.config.clone()
            };
            let _ = cfg_to_save.save();
        }
    }

    let op = {
        let guard = lock_state(shared);
        guard.plan_lid_sync(should_override, source)
    };

    if let LidWriteOp::Apply {
        ac,
        dc,
        override_source,
    } = op
    {
        if apply_lid_actions(ac, dc).is_ok() {
            let mut guard = lock_state(shared);
            guard.lid_override_source = override_source;
        }
    }
}

fn is_popover_visible(app: &AppHandle) -> bool {
    app.get_webview_window("main")
        .and_then(|w| w.is_visible().ok())
        .unwrap_or(false)
}

/// Immediately re-evaluate power policy (using last known agents) and emit update.
fn run_immediate_sync(app: &AppHandle) -> EngineStatus {
    let shared = app.state::<SharedApp>();
    let power = read_system_power_info();
    let lid_closed = shared.lid_monitor.is_lid_closed();

    let (decision, busy_agents, idle_agents) = {
        let mut guard = lock_state(&shared);
        let (busy, idle) = guard
            .last_status
            .as_ref()
            .map(|s| (s.busy_agents.clone(), s.idle_agents.clone()))
            .unwrap_or_default();
        let decision =
            guard.evaluate_tick(&power, lid_closed, !busy.is_empty(), Instant::now());
        if let Some(notice) = &decision.notice {
            guard.last_notice = Some(notice.clone());
        }
        (decision, busy, idle)
    };

    set_system_keep_awake(decision.keep_awake);
    execute_lid_sync_unlocked(&shared, decision.override_lid_do_nothing, power.source);

    let status = {
        let mut guard = lock_state(&shared);
        let status = EngineStatus {
            power_source: power.source,
            battery_percent: power.battery_percent,
            is_charging: power.is_charging,
            has_battery: power.has_battery,
            lid_closed,
            user_idle_secs: power.user_idle_secs,
            active_mode: guard.config.mode_for(power.source),
            is_keeping_awake: decision.keep_awake,
            lid_override_active: guard.is_lid_override_active(),
            busy_agents,
            idle_agents,
            sleep_countdown_secs: decision.sleep_countdown_secs,
            last_notice: guard.last_notice.clone(),
            config: guard.config.clone(),
            platform: power::current_platform().to_string(),
            closed_lid_authorized: guard.closed_lid_authorized,
        };
        guard.last_status = Some(status.clone());
        status
    };

    tray::update_tray_appearance(app, &status);
    if is_popover_visible(app) {
        let _ = app.emit("power-status-updated", &status);
    }
    status
}

fn start_background_engine(app: AppHandle) {
    tauri::async_runtime::spawn(async move {
        let detector = Arc::new(Mutex::new(AgentDetector::new()));
        let mut interval = tokio::time::interval(Duration::from_secs(3));
        interval.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);

        loop {
            interval.tick().await;

            let shared = app.state::<SharedApp>();
            let power = read_system_power_info();
            let lid_closed = shared.lid_monitor.is_lid_closed();
            let popover_open = is_popover_visible(&app);

            let (active_mode, targets) = {
                let guard = lock_state(&shared);
                (
                    guard.config.mode_for(power.source),
                    guard.config.agent_targets.clone(),
                )
            };

            // Skip full OS process enumeration when not in Agent-Aware mode and popover is hidden
            let (busy_agents, idle_agents) = if active_mode == PowerMode::AgentAware || popover_open
            {
                let det = Arc::clone(&detector);
                let hooks = shared.hooks.clone();
                tokio::task::spawn_blocking(move || {
                    let mut guard = det.lock().unwrap_or_else(|e| e.into_inner());
                    guard.scan(&targets, &hooks)
                })
                .await
                .unwrap_or_default()
            } else {
                (shared.hooks.active_agents(), Vec::new())
            };

            let decision = {
                let mut guard = lock_state(&shared);
                let decision = guard.evaluate_tick(
                    &power,
                    lid_closed,
                    !busy_agents.is_empty(),
                    Instant::now(),
                );
                if let Some(notice) = &decision.notice {
                    guard.last_notice = Some(notice.clone());
                }
                decision
            };

            // Perform OS power/lid writes outside the Mutex on a blocking thread
            let should_sleep = decision.trigger_sleep;
            let keep_awake = decision.keep_awake;
            let override_lid = decision.override_lid_do_nothing;

            if should_sleep {
                set_system_keep_awake(false);
                execute_lid_sync_unlocked(&shared, false, power.source);
            } else {
                set_system_keep_awake(keep_awake);
                execute_lid_sync_unlocked(&shared, override_lid, power.source);
            }

            let status = {
                let mut guard = lock_state(&shared);
                let status = EngineStatus {
                    power_source: power.source,
                    battery_percent: power.battery_percent,
                    is_charging: power.is_charging,
                    has_battery: power.has_battery,
                    lid_closed,
                    user_idle_secs: power.user_idle_secs,
                    active_mode: guard.config.mode_for(power.source),
                    is_keeping_awake: keep_awake,
                    lid_override_active: guard.is_lid_override_active(),
                    busy_agents,
                    idle_agents,
                    sleep_countdown_secs: decision.sleep_countdown_secs,
                    last_notice: guard.last_notice.clone(),
                    config: guard.config.clone(),
                    platform: power::current_platform().to_string(),
                    closed_lid_authorized: guard.closed_lid_authorized,
                };
                guard.last_status = Some(status.clone());
                status
            };

            tray::update_tray_appearance(&app, &status);
            if popover_open {
                let _ = app.emit("power-status-updated", &status);
            }

            if should_sleep {
                let _ = trigger_system_sleep();
            }
        }
    });
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let runtime_state = RuntimeState::new();
    let initial_tray_visible = runtime_state.config.tray_visible;
    let hook_port = runtime_state.config.hook_port;

    let shared = SharedApp {
        state: Arc::new(Mutex::new(runtime_state)),
        hooks: HookRegistry::default(),
        lid_monitor: LidMonitor::start(),
    };

    let app = tauri::Builder::default()
        .plugin(tauri_plugin_autostart::init(
            tauri_plugin_autostart::MacosLauncher::LaunchAgent,
            None,
        ))
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            if let Some(win) = app.get_webview_window("main") {
                tray::position_popover(&win, None);
                let _ = win.show();
                let _ = win.set_focus();
            }
        }))
        .manage(shared)
        .invoke_handler(tauri::generate_handler![
            get_status,
            set_power_mode,
            update_settings,
            cancel_sleep_countdown,
            hide_popover,
            quit_app,
        ])
        .setup(move |app| {
            let handle = app.handle().clone();

            // Crash recovery: if a previous run left a lid snapshot while in Default mode, restore it
            {
                let shared = app.state::<SharedApp>();
                let mut guard = lock_state(&shared);
                let power = read_system_power_info();
                if guard.config.mode_for(power.source) == PowerMode::Default
                    && guard.config.lid_snapshot.is_some()
                {
                    guard.restore_lid_snapshot();
                }
            }

            if let Some(win) = app.get_webview_window("main") {
                tray::position_popover(&win, None);
                let win_handle = handle.clone();
                win.on_window_event(move |event| {
                    if let WindowEvent::Focused(false) = event {
                        // Auto-hide popover on focus loss only when tray icon is visible
                        let tray_visible = win_handle
                            .state::<SharedApp>()
                            .state
                            .lock()
                            .unwrap_or_else(|e| e.into_inner())
                            .config
                            .tray_visible;
                        if tray_visible {
                            if let Some(w) = win_handle.get_webview_window("main") {
                                let _ = w.hide();
                            }
                        }
                    }
                });
            }

            let hooks = app.state::<SharedApp>().hooks.clone();
            spawn_hook_server(hook_port, hooks);
            start_background_engine(handle);

            Ok(())
        })
        .build(tauri::generate_context!())
        .expect("error while building tauri application");

    let mut tray_initialized = false;
    app.run(move |app_handle, event| match event {
        RunEvent::Ready => {
            if !tray_initialized {
                tray_initialized = true;
                let handle = app_handle.clone();
                tauri::async_runtime::spawn(async move {
                    if let Err(e) = tray::setup_tray(&handle, initial_tray_visible) {
                        eprintln!("[power-manger] Failed to create tray icon: {e}");
                    }
                });
            }
        }
        RunEvent::Exit => {
            if let Some(shared) = app_handle.try_state::<SharedApp>() {
                let snap = {
                    let mut guard = lock_state(&shared);
                    guard.lid_override_source = None;
                    guard.config.lid_snapshot.clone()
                };
                if let Some(snap) = snap {
                    let _ = apply_lid_actions(snap.original_ac, snap.original_dc);
                }
            }
            set_system_keep_awake(false);
        }
        _ => {}
    });
}
