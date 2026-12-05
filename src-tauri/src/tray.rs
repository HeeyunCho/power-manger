use crate::state::{EngineStatus, PowerMode};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};
use tauri::{
    image::Image,
    menu::{Menu, MenuItem, PredefinedMenuItem},
    tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
    AppHandle, Emitter, Manager, PhysicalPosition, PhysicalSize,
};

pub const TRAY_ID: &str = "power-manger-tray";
const APP_VERSION: &str = env!("CARGO_PKG_VERSION");

#[cfg(any(target_os = "macos", test))]
const FOCUS_HIDE_DEBOUNCE: Duration = Duration::from_millis(300);

const ICON_ON: &[u8] = include_bytes!("../icons/tray-on.png");
const ICON_AGENT: &[u8] = include_bytes!("../icons/tray-agent.png");
const ICON_OFF: &[u8] = include_bytes!("../icons/tray-off.png");

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum TrayIconKind {
    On,
    Agent,
    Off,
}

static LAST_ICON: Mutex<Option<TrayIconKind>> = Mutex::new(None);
static LAST_TOOLTIP: OnceLock<Mutex<String>> = OnceLock::new();
static LAST_FOCUS_HIDE: OnceLock<Mutex<Option<Instant>>> = OnceLock::new();

pub fn record_focus_loss_hide() {
    let lock = LAST_FOCUS_HIDE.get_or_init(|| Mutex::new(None));
    let mut guard = lock.lock().unwrap_or_else(|e| e.into_inner());
    *guard = Some(Instant::now());
}

#[cfg(any(target_os = "macos", test))]
fn take_recent_focus_hide(slot: &mut Option<Instant>, now: Instant) -> bool {
    if let Some(when) = *slot {
        if now.saturating_duration_since(when) < FOCUS_HIDE_DEBOUNCE {
            *slot = None;
            return true;
        }
    }
    false
}

#[cfg(target_os = "macos")]
fn hidden_by_focus_loss_recently() -> bool {
    let lock = LAST_FOCUS_HIDE.get_or_init(|| Mutex::new(None));
    let mut guard = lock.lock().unwrap_or_else(|e| e.into_inner());
    take_recent_focus_hide(&mut guard, Instant::now())
}

fn cached_icon(kind: TrayIconKind) -> Option<Image<'static>> {
    static IMG_ON: OnceLock<Option<Image<'static>>> = OnceLock::new();
    static IMG_AGENT: OnceLock<Option<Image<'static>>> = OnceLock::new();
    static IMG_OFF: OnceLock<Option<Image<'static>>> = OnceLock::new();

    match kind {
        TrayIconKind::On => IMG_ON
            .get_or_init(|| Image::from_bytes(ICON_ON).ok().map(|i| i.to_owned()))
            .clone(),
        TrayIconKind::Agent => IMG_AGENT
            .get_or_init(|| Image::from_bytes(ICON_AGENT).ok().map(|i| i.to_owned()))
            .clone(),
        TrayIconKind::Off => IMG_OFF
            .get_or_init(|| Image::from_bytes(ICON_OFF).ok().map(|i| i.to_owned()))
            .clone(),
    }
}

pub fn setup_tray(app: &AppHandle, initially_visible: bool) -> tauri::Result<()> {
    let icon = Image::from_bytes(ICON_AGENT)?;

    let menu = build_tray_menu(app)?;

    let builder = TrayIconBuilder::with_id(TRAY_ID)
        .icon(icon)
        .tooltip(format!("Power Manager v{APP_VERSION}"))
        .menu(&menu)
        .show_menu_on_left_click(false);

    #[cfg(target_os = "macos")]
    #[allow(deprecated)]
    // Tauri 2.13 deprecated `icon_as_template` in favor of `icon()` (non-template default)
    let builder = builder.icon_as_template(false);

    let _tray = builder
        .on_menu_event(|app, event| {
            let id = event.id().as_ref();
            match id {
                "mode_agent_aware" => {
                    crate::apply_mode_for_current_source(app, PowerMode::AgentAware);
                }
                "mode_always_on" => {
                    crate::apply_mode_for_current_source(app, PowerMode::AlwaysOn);
                }
                "mode_default" => {
                    crate::apply_mode_for_current_source(app, PowerMode::Default);
                }
                "toggle_window" => {
                    toggle_popover(app, None);
                }
                "quit" => {
                    crate::cleanup_and_exit(app);
                }
                _ => {}
            }
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                position,
                ..
            } = event
            {
                toggle_popover(tray.app_handle(), Some(position));
            }
        })
        .build(app)?;

    // Note: Do NOT call tray.set_visible() synchronously inside setup(),
    // because Tauri's event loop has not started yet.
    if !initially_visible {
        let app_handle = app.clone();
        tauri::async_runtime::spawn(async move {
            tokio::time::sleep(Duration::from_millis(200)).await;
            set_tray_visibility(&app_handle, false);
        });
    }
    Ok(())
}

fn default_menu_label() -> &'static str {
    if cfg!(target_os = "macos") {
        "Mode: Default (Restore macOS)"
    } else {
        "Mode: Default (Restore Windows)"
    }
}

fn build_tray_menu(app: &AppHandle) -> tauri::Result<Menu<tauri::Wry>> {
    let header = MenuItem::with_id(
        app,
        "version_header",
        format!("Power Manager v{APP_VERSION}"),
        false,
        None::<&str>,
    )?;
    let sep0 = PredefinedMenuItem::separator(app)?;
    let m_agent = MenuItem::with_id(
        app,
        "mode_agent_aware",
        "Mode: Agent-Aware (Current Power)",
        true,
        None::<&str>,
    )?;
    let m_always = MenuItem::with_id(
        app,
        "mode_always_on",
        "Mode: Always-On (Current Power)",
        true,
        None::<&str>,
    )?;
    let m_default = MenuItem::with_id(
        app,
        "mode_default",
        default_menu_label(),
        true,
        None::<&str>,
    )?;
    let sep1 = PredefinedMenuItem::separator(app)?;
    let m_toggle = MenuItem::with_id(
        app,
        "toggle_window",
        "Show / Hide Popover",
        true,
        None::<&str>,
    )?;
    let m_quit = MenuItem::with_id(app, "quit", "Quit Power Manager", true, None::<&str>)?;

    Menu::with_items(
        app,
        &[
            &header, &sep0, &m_agent, &m_always, &m_default, &sep1, &m_toggle, &m_quit,
        ],
    )
}

fn format_tray_tooltip(status: &EngineStatus) -> String {
    let source_label = match status.power_source {
        crate::power::PowerSource::Ac => "AC",
        crate::power::PowerSource::Dc => "Battery",
    };
    let mode_label = match status.active_mode {
        PowerMode::AgentAware => "Agent-Aware",
        PowerMode::AlwaysOn => "Always-On",
        PowerMode::Default => "Default",
    };
    let state_label = if status.last_notice.as_deref() == Some("closed_lid_restore_failed") {
        "Warning: Restore Failed".to_string()
    } else if let Some(secs) = status.sleep_countdown_secs {
        format!("Sleeping in {secs}s")
    } else if status.is_keeping_awake {
        format!("Awake ({} busy)", status.busy_agents.len())
    } else {
        "Normal".to_string()
    };

    format!("Power Manager v{APP_VERSION} • {source_label} • {mode_label} • {state_label}")
}

pub fn update_tray_appearance(app: &AppHandle, status: &EngineStatus) {
    let Some(tray) = app.tray_by_id(TRAY_ID) else {
        return;
    };

    let kind = if status.is_keeping_awake {
        match status.active_mode {
            PowerMode::AlwaysOn => TrayIconKind::On,
            PowerMode::AgentAware => TrayIconKind::Agent,
            PowerMode::Default => TrayIconKind::Off,
        }
    } else if status.active_mode == PowerMode::AgentAware {
        TrayIconKind::Agent
    } else {
        TrayIconKind::Off
    };

    // Only call Win32 Shell_NotifyIconW when icon actually changes
    {
        let mut last = LAST_ICON.lock().unwrap_or_else(|e| e.into_inner());
        if *last != Some(kind) {
            if let Some(img) = cached_icon(kind) {
                let _ = tray.set_icon(Some(img));
                *last = Some(kind);
            }
        }
    }

    let tooltip = format_tray_tooltip(status);
    let tip_lock = LAST_TOOLTIP.get_or_init(|| Mutex::new(String::new()));
    let mut last_tip = tip_lock.lock().unwrap_or_else(|e| e.into_inner());
    if *last_tip != tooltip {
        let _ = tray.set_tooltip(Some(&tooltip));
        *last_tip = tooltip;
    }
}

pub fn set_tray_visibility(app: &AppHandle, visible: bool) {
    if let Some(tray) = app.tray_by_id(TRAY_ID) {
        let _ = tray.set_visible(visible);
    }
    #[cfg(target_os = "macos")]
    let _ = app.set_dock_visibility(!visible);
    if let Some(win) = app.get_webview_window("main") {
        // When tray icon is hidden, keep the window accessible on the taskbar
        let _ = win.set_skip_taskbar(visible);
        if !visible {
            let _ = win.show();
            let _ = win.set_focus();
        }
    }
}

pub fn toggle_popover(app: &AppHandle, click_pos: Option<PhysicalPosition<f64>>) {
    let Some(win) = app.get_webview_window("main") else {
        return;
    };

    if win.is_visible().unwrap_or(false) {
        let _ = win.hide();
        return;
    }

    #[cfg(target_os = "macos")]
    if click_pos.is_some() && hidden_by_focus_loss_recently() {
        return;
    }

    position_popover(&win, click_pos);
    let _ = win.show();
    let _ = win.set_focus();

    // Immediately push latest cached status when popover opens
    if let Some(shared) = app.try_state::<crate::SharedApp>() {
        let guard = shared.state.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(status) = &guard.last_status {
            let _ = app.emit("power-status-updated", status);
        }
    }
}

fn compute_popover_position(
    mon_pos: PhysicalPosition<i32>,
    mon_size: PhysicalSize<u32>,
    win_size: PhysicalSize<u32>,
    scale_factor: f64,
    click_pos: Option<PhysicalPosition<f64>>,
    is_macos: bool,
) -> PhysicalPosition<i32> {
    if is_macos {
        let scale = if scale_factor.is_finite() && scale_factor > 0.0 {
            scale_factor
        } else {
            1.0
        };
        let margin = (12.0 * scale) as i32;
        let menu_bar_pad = (38.0 * scale) as i32;

        let min_x = mon_pos.x + margin;
        let max_x = (mon_pos.x + mon_size.width as i32 - win_size.width as i32 - margin).max(min_x);
        let target_x = if let Some(pos) = click_pos {
            let centered = pos.x as i32 - (win_size.width as i32 / 2);
            centered.clamp(min_x, max_x)
        } else {
            max_x
        };

        let min_y = mon_pos.y + margin;
        let max_y =
            (mon_pos.y + mon_size.height as i32 - win_size.height as i32 - margin).max(min_y);
        let target_y = (mon_pos.y + menu_bar_pad).clamp(min_y, max_y);

        PhysicalPosition::new(target_x, target_y)
    } else {
        let margin: i32 = 12;
        let taskbar_pad: i32 = 54;

        let target_x = if let Some(pos) = click_pos {
            let centered = pos.x as i32 - (win_size.width as i32 / 2);
            let min_x = mon_pos.x + margin;
            let max_x = mon_pos.x + mon_size.width as i32 - win_size.width as i32 - margin;
            centered.clamp(min_x, max_x.max(min_x))
        } else {
            mon_pos.x + mon_size.width as i32 - win_size.width as i32 - margin
        };

        let target_y = mon_pos.y + mon_size.height as i32 - win_size.height as i32 - taskbar_pad;

        PhysicalPosition::new(target_x, target_y.max(mon_pos.y + margin))
    }
}

pub fn position_popover(win: &tauri::WebviewWindow, click_pos: Option<PhysicalPosition<f64>>) {
    let Ok(win_size) = win.outer_size() else {
        return;
    };

    let monitor = click_pos
        .and_then(|pos| {
            win.available_monitors().ok().and_then(|mons| {
                mons.into_iter().find(|m| {
                    let mp = m.position();
                    let ms = m.size();
                    pos.x >= mp.x as f64
                        && pos.x < (mp.x + ms.width as i32) as f64
                        && pos.y >= mp.y as f64
                        && pos.y < (mp.y + ms.height as i32) as f64
                })
            })
        })
        .or_else(|| win.current_monitor().ok().flatten())
        .or_else(|| win.primary_monitor().ok().flatten());

    if let Some(monitor) = monitor {
        let pos = compute_popover_position(
            *monitor.position(),
            *monitor.size(),
            win_size,
            monitor.scale_factor(),
            click_pos,
            cfg!(target_os = "macos"),
        );
        let _ = win.set_position(pos);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::state::{AppConfig, EngineStatus};

    fn test_status(last_notice: Option<&str>) -> EngineStatus {
        EngineStatus {
            power_source: crate::power::PowerSource::Ac,
            battery_percent: Some(90),
            is_charging: true,
            has_battery: true,
            lid_closed: false,
            user_idle_secs: 0,
            active_mode: PowerMode::AlwaysOn,
            is_keeping_awake: true,
            lid_override_active: true,
            busy_agents: Vec::new(),
            idle_agents: Vec::new(),
            sleep_countdown_secs: Some(30),
            last_notice: last_notice.map(str::to_string),
            config: AppConfig::default(),
            platform: "macos".to_string(),
            closed_lid_authorized: true,
        }
    }

    #[test]
    fn focus_loss_debounce_triggers_once_within_300ms_and_expires_after() {
        let t0 = Instant::now();
        let mut slot = Some(t0);

        assert!(take_recent_focus_hide(
            &mut slot,
            t0 + Duration::from_millis(120)
        ));
        assert!(slot.is_none());
        assert!(!take_recent_focus_hide(
            &mut slot,
            t0 + Duration::from_millis(150)
        ));

        let mut expired = Some(t0);
        assert!(!take_recent_focus_hide(
            &mut expired,
            t0 + Duration::from_millis(300)
        ));
    }

    #[test]
    fn format_tray_tooltip_shows_warning_on_closed_lid_restore_failed() {
        let failed = test_status(Some("closed_lid_restore_failed"));
        let tip = format_tray_tooltip(&failed);
        assert!(tip.ends_with("• Warning: Restore Failed"), "got {tip}");

        let normal = test_status(None);
        let normal_tip = format_tray_tooltip(&normal);
        assert!(
            normal_tip.ends_with("• Sleeping in 30s"),
            "got {normal_tip}"
        );
    }

    #[test]
    fn default_menu_label_matches_host_platform() {
        if cfg!(target_os = "macos") {
            assert_eq!(default_menu_label(), "Mode: Default (Restore macOS)");
        } else {
            assert_eq!(default_menu_label(), "Mode: Default (Restore Windows)");
        }
    }

    #[test]
    fn compute_popover_position_macos_anchors_below_menu_bar_with_scale_and_clamps() {
        let mon_pos = PhysicalPosition::new(0, 0);
        let mon_size = tauri::PhysicalSize::new(3024, 1964);
        let win_size = tauri::PhysicalSize::new(760, 1080);

        // Centered around click on Retina (scale = 2.0): margin=24, menu_bar_pad=76
        let p_mid = compute_popover_position(
            mon_pos,
            mon_size,
            win_size,
            2.0,
            Some(PhysicalPosition::new(2000.0, 20.0)),
            true,
        );
        assert_eq!(p_mid, PhysicalPosition::new(1620, 76));

        // Near right edge -> clamped to mon_size.width - win_size.width - margin = 3024 - 760 - 24 = 2240
        let p_right = compute_popover_position(
            mon_pos,
            mon_size,
            win_size,
            2.0,
            Some(PhysicalPosition::new(3000.0, 20.0)),
            true,
        );
        assert_eq!(p_right, PhysicalPosition::new(2240, 76));

        // Near left edge -> clamped to margin = 24
        let p_left = compute_popover_position(
            mon_pos,
            mon_size,
            win_size,
            2.0,
            Some(PhysicalPosition::new(10.0, 20.0)),
            true,
        );
        assert_eq!(p_left, PhysicalPosition::new(24, 76));

        // None -> top-right below menu bar
        let p_none = compute_popover_position(mon_pos, mon_size, win_size, 1.0, None, true);
        assert_eq!(p_none, PhysicalPosition::new(3024 - 760 - 12, 38));
    }

    #[test]
    fn compute_popover_position_windows_anchors_above_bottom_taskbar() {
        let mon_pos = PhysicalPosition::new(0, 0);
        let mon_size = tauri::PhysicalSize::new(1920, 1080);
        let win_size = tauri::PhysicalSize::new(380, 540);

        let p = compute_popover_position(mon_pos, mon_size, win_size, 1.0, None, false);
        assert_eq!(p, PhysicalPosition::new(1920 - 380 - 12, 1080 - 540 - 54));
    }
}
