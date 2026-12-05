mod agent;
mod power;
mod state;
mod tray;

use agent::{spawn_hook_server, AgentDetector, HookRegistry};
use power::{
    apply_lid_actions, authorize_closed_lid, current_platform, is_closed_lid_authorized,
    lid::LidMonitor, read_system_power_info, revoke_closed_lid, set_system_keep_awake,
    snapshot_lid_action, trigger_system_sleep, PowerSource,
};
use serde::Deserialize;
use state::{AppConfig, EngineStatus, LidWriteOp, PowerMode, RuntimeState};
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
    pub macos_closed_lid_enabled: Option<bool>,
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
        platform: current_platform().to_string(),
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

fn apply_settings_patch(
    guard: &mut RuntimeState,
    patch: SettingsPatch,
    probed_authorized: Option<bool>,
) -> Option<bool> {
    let mut tray_changed: Option<bool> = None;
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
    if let Some(enabled) = patch.macos_closed_lid_enabled {
        let authorized = probed_authorized.unwrap_or(guard.closed_lid_authorized);
        if enabled && !authorized {
            guard.config.macos_closed_lid_enabled = false;
            guard.refresh_closed_lid_capability(false);
            guard.last_notice = Some("closed_lid_auth_required".to_string());
        } else {
            guard.config.macos_closed_lid_enabled = enabled;
            guard.refresh_closed_lid_capability(authorized);
            if !enabled || authorized {
                guard.last_notice = None;
            }
        }
    }
    tray_changed
}

#[tauri::command]
async fn update_settings(
    app: AppHandle,
    shared: tauri::State<'_, SharedApp>,
    patch: SettingsPatch,
) -> Result<EngineStatus, String> {
    let probed_authorized = if patch.macos_closed_lid_enabled == Some(true) {
        Some(
            tauri::async_runtime::spawn_blocking(is_closed_lid_authorized)
                .await
                .unwrap_or(false),
        )
    } else {
        None
    };

    let (tray_changed, cfg_to_save) = {
        let mut guard = lock_state(&shared);
        let tray_changed = apply_settings_patch(&mut guard, patch, probed_authorized);
        (tray_changed, guard.config.clone())
    };
    cfg_to_save.save()?;

    if let Some(visible) = tray_changed {
        tray::set_tray_visibility(&app, visible);
    }

    Ok(run_immediate_sync(&app))
}

#[tauri::command]
async fn authorize_macos_closed_lid(
    app: AppHandle,
    shared: tauri::State<'_, SharedApp>,
) -> Result<EngineStatus, String> {
    tauri::async_runtime::spawn_blocking(authorize_closed_lid)
        .await
        .map_err(|e| format!("Authorization task failed: {e}"))??;

    let authorized = tauri::async_runtime::spawn_blocking(is_closed_lid_authorized)
        .await
        .unwrap_or(false);
    if !authorized {
        return Err(
            "Sudoers rule installed, but non-interactive sudo verification failed".to_string(),
        );
    }

    let cfg_to_save = {
        let mut guard = lock_state(&shared);
        guard.config.macos_closed_lid_enabled = true;
        guard.refresh_closed_lid_capability(true);
        guard.last_notice = None;
        guard.config.clone()
    };
    cfg_to_save.save()?;
    Ok(run_immediate_sync(&app))
}

struct RevokeInProgressGuard(Arc<Mutex<RuntimeState>>);

impl RevokeInProgressGuard {
    fn acquire(state: &Arc<Mutex<RuntimeState>>) -> Self {
        let mut guard = state.lock().unwrap_or_else(|e| e.into_inner());
        guard.lid_revoke_in_progress = true;
        Self(Arc::clone(state))
    }
}

impl Drop for RevokeInProgressGuard {
    fn drop(&mut self) {
        let mut guard = self.0.lock().unwrap_or_else(|e| e.into_inner());
        guard.lid_revoke_in_progress = false;
    }
}

#[tauri::command]
async fn revoke_macos_closed_lid(
    app: AppHandle,
    shared: tauri::State<'_, SharedApp>,
) -> Result<EngineStatus, String> {
    let revoke_guard = RevokeInProgressGuard::acquire(&shared.state);
    let snap = {
        let guard = lock_state(&shared);
        guard.config.lid_snapshot.clone()
    };
    let restore_disablesleep = if let Some(snap) = snap {
        let ac = snap.original_ac;
        let dc = snap.original_dc;
        let apply_res = tauri::async_runtime::spawn_blocking(move || apply_lid_actions(ac, dc))
            .await
            .map_err(|e| format!("Restore task failed: {e}"))
            .and_then(|res| res);
        match apply_res {
            Ok(()) => {
                let mut guard = lock_state(&shared);
                guard.lid_override_source = None;
                None
            }
            Err(_) => Some(power::pmset_parse::lid_pair_to_disablesleep(ac, dc)),
        }
    } else {
        None
    };

    let revoke_res = tauri::async_runtime::spawn_blocking(move || {
        revoke_closed_lid(restore_disablesleep)
    })
    .await
    .map_err(|e| format!("Revoke task failed: {e}"))
    .and_then(|res| res);

    if let Err(e) = revoke_res {
        drop(revoke_guard);
        let _ = run_immediate_sync(&app);
        return Err(e);
    }

    let cfg_to_save = {
        let mut guard = lock_state(&shared);
        guard.lid_revoke_in_progress = false;
        guard.config.macos_closed_lid_enabled = false;
        guard.config.lid_snapshot = None;
        guard.lid_override_source = None;
        guard.refresh_closed_lid_capability(false);
        guard.last_notice = None;
        guard.config.clone()
    };
    drop(revoke_guard);
    cfg_to_save.save()?;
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
        let result = apply_lid_actions(ac, dc);
        let cfg_to_save = {
            let mut guard = lock_state(shared);
            if handle_lid_write_result(&mut guard, override_source, result, current_platform()) {
                Some(guard.config.clone())
            } else {
                None
            }
        };
        if let Some(cfg) = cfg_to_save {
            let _ = cfg.save();
        }
    }
}

fn handle_lid_write_result(
    guard: &mut RuntimeState,
    override_source: Option<PowerSource>,
    result: Result<(), String>,
    platform: &str,
) -> bool {
    match result {
        Ok(()) => {
            guard.lid_override_source = override_source;
            if override_source.is_none() {
                if guard.last_notice.as_deref() == Some("closed_lid_restore_failed") {
                    guard.last_notice = None;
                }
                if platform == "macos"
                    && !guard.config.macos_closed_lid_enabled
                    && guard.config.lid_snapshot.is_some()
                {
                    guard.config.lid_snapshot = None;
                    return true;
                }
            }
            false
        }
        Err(_) if platform == "macos" => {
            guard.record_lid_write_failure(override_source.is_some());
            false
        }
        Err(_) => false,
    }
}

fn should_restore_lid_on_startup(
    has_snapshot: bool,
    active_mode: PowerMode,
    closed_lid_capable: bool,
) -> bool {
    has_snapshot && (active_mode == PowerMode::Default || !closed_lid_capable)
}

/// Reconcile macOS startup crash recovery without holding the state mutex during OS commands.
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
fn reconcile_startup_macos_restore<FRead, FApply>(
    state: &Arc<Mutex<RuntimeState>>,
    source: PowerSource,
    read_current: FRead,
    apply_fn: FApply,
) -> Option<AppConfig>
where
    FRead: FnOnce() -> Result<power::LidActionSnapshot, String>,
    FApply: FnOnce(u32, u32) -> Result<(), String>,
{
    let snap = {
        let guard = state.lock().unwrap_or_else(|e| e.into_inner());
        let active_mode = guard.config.mode_for(source);
        if should_restore_lid_on_startup(
            guard.config.lid_snapshot.is_some(),
            active_mode,
            guard.closed_lid_capable,
        ) {
            guard.config.lid_snapshot.clone()
        } else {
            None
        }
    }?;

    let current = read_current();
    let already_matches = matches!(&current, Ok(curr) if curr.original_ac == snap.original_ac);
    let apply_result = if already_matches {
        Ok(())
    } else {
        apply_fn(snap.original_ac, snap.original_dc)
    };

    let mut guard = state.lock().unwrap_or_else(|e| e.into_inner());
    match apply_result {
        Ok(()) => {
            guard.lid_override_source = None;
            if !guard.config.macos_closed_lid_enabled && guard.config.lid_snapshot.is_some() {
                guard.config.lid_snapshot = None;
                Some(guard.config.clone())
            } else {
                None
            }
        }
        Err(_) => {
            guard.lid_override_source = Some(source);
            guard.record_lid_write_failure(false);
            None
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
            platform: current_platform().to_string(),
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
                    platform: current_platform().to_string(),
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
            authorize_macos_closed_lid,
            revoke_macos_closed_lid,
            cancel_sleep_countdown,
            hide_popover,
            quit_app,
        ])
        .setup(move |app| {
            let handle = app.handle().clone();

            #[cfg(target_os = "macos")]
            app.set_dock_visibility(!initial_tray_visible);

            // Crash recovery: if a previous run left a lid snapshot while in Default mode
            // or when closed-lid override is not enabled/authorized, restore it
            #[cfg(not(target_os = "macos"))]
            {
                let shared = app.state::<SharedApp>();
                let mut guard = lock_state(&shared);
                let power = read_system_power_info();
                let active_mode = guard.config.mode_for(power.source);
                if should_restore_lid_on_startup(
                    guard.config.lid_snapshot.is_some(),
                    active_mode,
                    guard.closed_lid_capable,
                ) {
                    guard.restore_lid_snapshot();
                }
            }
            #[cfg(target_os = "macos")]
            {
                let shared = app.state::<SharedApp>();
                let power = read_system_power_info();
                if let Some(cfg) = reconcile_startup_macos_restore(
                    &shared.state,
                    power.source,
                    snapshot_lid_action,
                    apply_lid_actions,
                ) {
                    let _ = cfg.save();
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
                                tray::record_focus_loss_hide();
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_patch_deserializes_macos_closed_lid_optionally() {
        let with_flag: SettingsPatch =
            serde_json::from_str(r#"{"macosClosedLidEnabled": true}"#).unwrap();
        assert_eq!(with_flag.macos_closed_lid_enabled, Some(true));

        let legacy_patch: SettingsPatch =
            serde_json::from_str(r#"{"gracePeriodSecs": 120}"#).unwrap();
        assert_eq!(legacy_patch.macos_closed_lid_enabled, None);
    }

    #[test]
    fn apply_settings_patch_updates_closed_lid_capability_and_clears_notice_when_disabled() {
        let mut st = RuntimeState::new();
        st.closed_lid_authorized = true;
        st.closed_lid_capable = true;
        st.config.macos_closed_lid_enabled = true;
        st.last_notice = Some("closed_lid_restore_failed".to_string());

        let disable_patch: SettingsPatch =
            serde_json::from_str(r#"{"macosClosedLidEnabled": false}"#).unwrap();
        let tray_changed = apply_settings_patch(&mut st, disable_patch, None);
        assert_eq!(tray_changed, None);
        assert!(!st.config.macos_closed_lid_enabled);
        assert!(!st.closed_lid_capable);
        assert!(st.closed_lid_authorized);
        assert_eq!(st.last_notice, None);

        let enable_patch: SettingsPatch =
            serde_json::from_str(r#"{"macosClosedLidEnabled": true}"#).unwrap();
        apply_settings_patch(&mut st, enable_patch, Some(true));
        assert!(st.config.macos_closed_lid_enabled);
        assert!(st.closed_lid_authorized);
        assert_eq!(
            st.closed_lid_capable,
            current_platform() == "macos" || current_platform() == "windows"
        );
    }

    #[test]
    fn apply_settings_patch_keeps_disabled_and_sets_notice_when_external_auth_lost() {
        let mut st = RuntimeState::new();
        st.closed_lid_authorized = true;
        st.closed_lid_capable = false;
        st.config.macos_closed_lid_enabled = false;
        st.last_notice = None;

        let enable_patch: SettingsPatch =
            serde_json::from_str(r#"{"macosClosedLidEnabled": true}"#).unwrap();
        apply_settings_patch(&mut st, enable_patch, Some(false));
        assert!(!st.config.macos_closed_lid_enabled);
        assert!(!st.closed_lid_authorized);
        assert!(!st.closed_lid_capable);
        assert_eq!(st.last_notice.as_deref(), Some("closed_lid_auth_required"));
    }

    #[test]
    fn crash_recovery_restores_in_default_mode_or_when_closed_lid_incapable() {
        assert!(!should_restore_lid_on_startup(
            false,
            PowerMode::Default,
            false
        ));
        assert!(should_restore_lid_on_startup(
            true,
            PowerMode::Default,
            true
        ));
        assert!(should_restore_lid_on_startup(
            true,
            PowerMode::AlwaysOn,
            false
        ));
        assert!(!should_restore_lid_on_startup(
            true,
            PowerMode::AlwaysOn,
            true
        ));
        assert!(!should_restore_lid_on_startup(
            true,
            PowerMode::AgentAware,
            true
        ));
    }

    #[test]
    fn handle_lid_write_result_handles_macos_failures_retries_and_windows_noops() {
        let mut st = RuntimeState::new();
        st.closed_lid_authorized = true;
        st.closed_lid_capable = true;

        // Failed macOS override sets closed_lid_auth_required and clears capability
        handle_lid_write_result(
            &mut st,
            Some(PowerSource::Ac),
            Err("sudo failed".into()),
            "macos",
        );
        assert!(!st.closed_lid_authorized);
        assert!(!st.closed_lid_capable);
        assert_eq!(st.lid_override_source, None);
        assert_eq!(st.last_notice.as_deref(), Some("closed_lid_auth_required"));

        // Failed macOS restore preserves lid_override_source for retry and sets restore_failed
        st.closed_lid_authorized = true;
        st.closed_lid_capable = true;
        st.lid_override_source = Some(PowerSource::Dc);
        handle_lid_write_result(&mut st, None, Err("sudo failed".into()), "macos");
        assert_eq!(st.lid_override_source, Some(PowerSource::Dc));
        assert_eq!(st.last_notice.as_deref(), Some("closed_lid_restore_failed"));

        // Subsequent restore retry success clears closed_lid_restore_failed and override source
        assert!(!handle_lid_write_result(&mut st, None, Ok(()), "macos"));
        assert_eq!(st.lid_override_source, None);
        assert_eq!(st.last_notice, None);

        // Successful restore preserves unrelated sleep notices such as battery_floor_sleep
        st.lid_override_source = Some(PowerSource::Dc);
        st.last_notice = Some("battery_floor_sleep".to_string());
        assert!(!handle_lid_write_result(&mut st, None, Ok(()), "macos"));
        assert_eq!(st.lid_override_source, None);
        assert_eq!(st.last_notice.as_deref(), Some("battery_floor_sleep"));

        // Windows failures remain silent and do not toggle closed-lid capability flags
        st.closed_lid_authorized = true;
        st.closed_lid_capable = true;
        st.last_notice = None;
        assert!(!handle_lid_write_result(
            &mut st,
            Some(PowerSource::Ac),
            Err("powercfg failed".into()),
            "windows",
        ));
        assert!(st.closed_lid_authorized);
        assert!(st.closed_lid_capable);
        assert_eq!(st.last_notice, None);
    }

    #[test]
    fn handle_lid_write_result_clears_snapshot_on_macos_restore_when_disabled() {
        let snap = power::LidActionSnapshot {
            scheme_guid: "macos-pmset".into(),
            original_ac: 1,
            original_dc: 1,
        };
        let mut st = RuntimeState::new();
        st.config.lid_snapshot = Some(snap.clone());
        st.config.macos_closed_lid_enabled = false;
        st.lid_override_source = Some(PowerSource::Ac);

        // Windows keeps snapshot
        assert!(!handle_lid_write_result(&mut st, None, Ok(()), "windows"));
        assert!(st.config.lid_snapshot.is_some());

        // macOS with setting still enabled keeps snapshot
        st.config.macos_closed_lid_enabled = true;
        st.lid_override_source = Some(PowerSource::Ac);
        assert!(!handle_lid_write_result(&mut st, None, Ok(()), "macos"));
        assert!(st.config.lid_snapshot.is_some());

        // macOS with setting disabled clears snapshot and signals save needed
        st.config.macos_closed_lid_enabled = false;
        st.lid_override_source = Some(PowerSource::Ac);
        assert!(handle_lid_write_result(&mut st, None, Ok(()), "macos"));
        assert_eq!(st.config.lid_snapshot, None);
        assert_eq!(st.lid_override_source, None);
    }

    #[test]
    fn reconcile_startup_macos_restore_skips_apply_when_pmset_matches_and_clears_snapshot() {
        let mut st = RuntimeState::new();
        st.config.ac_mode = PowerMode::AlwaysOn;
        st.config.macos_closed_lid_enabled = false;
        st.closed_lid_capable = false;
        st.lid_override_source = Some(PowerSource::Ac);
        st.last_notice = None;
        st.config.lid_snapshot = Some(power::LidActionSnapshot {
            scheme_guid: "macos-pmset".into(),
            original_ac: 1,
            original_dc: 1,
        });
        let state = Arc::new(Mutex::new(st));
        let mut apply_called = false;

        let to_save = reconcile_startup_macos_restore(
            &state,
            PowerSource::Ac,
            || {
                Ok(power::LidActionSnapshot {
                    scheme_guid: "macos-pmset".into(),
                    original_ac: 1,
                    original_dc: 1,
                })
            },
            |_, _| {
                apply_called = true;
                Ok(())
            },
        );

        assert!(!apply_called);
        let cfg = to_save.expect("snapshot cleared when macos_closed_lid_enabled == false");
        assert_eq!(cfg.lid_snapshot, None);
        let guard = state.lock().unwrap();
        assert_eq!(guard.lid_override_source, None);
        assert_eq!(guard.config.lid_snapshot, None);
        assert_eq!(guard.last_notice, None);
    }

    #[test]
    fn reconcile_startup_macos_restore_applies_on_pmset_error_and_preserves_snapshot_if_enabled() {
        let mut st = RuntimeState::new();
        st.config.ac_mode = PowerMode::Default;
        st.config.macos_closed_lid_enabled = true;
        st.closed_lid_authorized = true;
        st.closed_lid_capable = true;
        st.lid_override_source = Some(PowerSource::Ac);
        st.last_notice = None;
        st.config.lid_snapshot = Some(power::LidActionSnapshot {
            scheme_guid: "macos-pmset".into(),
            original_ac: 1,
            original_dc: 1,
        });
        let state = Arc::new(Mutex::new(st));
        let mut apply_called = false;

        let to_save = reconcile_startup_macos_restore(
            &state,
            PowerSource::Ac,
            || Err("pmset -g unavailable".into()),
            |ac, dc| {
                apply_called = true;
                assert_eq!((ac, dc), (1, 1));
                Ok(())
            },
        );

        assert!(apply_called);
        assert!(to_save.is_none());
        let guard = state.lock().unwrap();
        assert_eq!(guard.lid_override_source, None);
        assert!(guard.config.lid_snapshot.is_some());
        assert_eq!(guard.last_notice, None);
    }

    #[test]
    fn reconcile_startup_macos_restore_sets_retry_and_notice_when_apply_fails() {
        let mut st = RuntimeState::new();
        st.config.dc_mode = PowerMode::Default;
        st.config.macos_closed_lid_enabled = true;
        st.closed_lid_authorized = true;
        st.closed_lid_capable = true;
        st.config.lid_snapshot = Some(power::LidActionSnapshot {
            scheme_guid: "macos-pmset".into(),
            original_ac: 1,
            original_dc: 1,
        });
        let state = Arc::new(Mutex::new(st));
        let mut apply_called = false;

        let to_save = reconcile_startup_macos_restore(
            &state,
            PowerSource::Dc,
            || {
                Ok(power::LidActionSnapshot {
                    scheme_guid: "macos-pmset".into(),
                    original_ac: 0,
                    original_dc: 0,
                })
            },
            |ac, dc| {
                apply_called = true;
                assert_eq!((ac, dc), (1, 1));
                Err("sudo -n failed".into())
            },
        );

        assert!(apply_called);
        assert!(to_save.is_none());
        let guard = state.lock().unwrap();
        assert_eq!(guard.lid_override_source, Some(PowerSource::Dc));
        assert!(!guard.closed_lid_authorized);
        assert!(!guard.closed_lid_capable);
        assert_eq!(
            guard.last_notice.as_deref(),
            Some("closed_lid_restore_failed")
        );
        assert!(guard.config.lid_snapshot.is_some());
    }
}
