use crate::state::{EngineStatus, PowerMode};
use std::sync::{Mutex, OnceLock};
use tauri::{
    image::Image,
    menu::{Menu, MenuItem, PredefinedMenuItem},
    tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
    AppHandle, Emitter, Manager, PhysicalPosition,
};

pub const TRAY_ID: &str = "power-manger-tray";
const APP_VERSION: &str = env!("CARGO_PKG_VERSION");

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

    let _tray = TrayIconBuilder::with_id(TRAY_ID)
        .icon(icon)
        .tooltip(&format!("Power Manager v{APP_VERSION}"))
        .menu(&menu)
        .show_menu_on_left_click(false)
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
            tokio::time::sleep(std::time::Duration::from_millis(200)).await;
            set_tray_visibility(&app_handle, false);
        });
    }
    Ok(())
}

fn build_tray_menu(app: &AppHandle) -> tauri::Result<Menu<tauri::Wry>> {
    let header = MenuItem::with_id(
        app,
        "version_header",
        &format!("Power Manager v{APP_VERSION}"),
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
        "Mode: Default (Restore Windows)",
        true,
        None::<&str>,
    )?;
    let sep1 = PredefinedMenuItem::separator(app)?;
    let m_toggle = MenuItem::with_id(app, "toggle_window", "Show / Hide Popover", true, None::<&str>)?;
    let m_quit = MenuItem::with_id(app, "quit", "Quit Power Manager", true, None::<&str>)?;

    Menu::with_items(
        app,
        &[&header, &sep0, &m_agent, &m_always, &m_default, &sep1, &m_toggle, &m_quit],
    )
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

    let source_label = match status.power_source {
        crate::power::PowerSource::Ac => "AC",
        crate::power::PowerSource::Dc => "Battery",
    };
    let mode_label = match status.active_mode {
        PowerMode::AgentAware => "Agent-Aware",
        PowerMode::AlwaysOn => "Always-On",
        PowerMode::Default => "Default",
    };
    let state_label = if let Some(secs) = status.sleep_countdown_secs {
        format!("Sleeping in {secs}s")
    } else if status.is_keeping_awake {
        format!("Awake ({} busy)", status.busy_agents.len())
    } else {
        "Normal".to_string()
    };

    let tooltip = format!("Power Manager v{APP_VERSION} • {source_label} • {mode_label} • {state_label}");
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

pub fn position_popover(
    win: &tauri::WebviewWindow,
    click_pos: Option<PhysicalPosition<f64>>,
) {
    let Ok(win_size) = win.outer_size() else {
        return;
    };

    if let Ok(Some(monitor)) = win.current_monitor() {
        let mon_pos = monitor.position();
        let mon_size = monitor.size();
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

        let target_y =
            mon_pos.y + mon_size.height as i32 - win_size.height as i32 - taskbar_pad;

        let _ = win.set_position(PhysicalPosition::new(target_x, target_y.max(mon_pos.y + margin)));
    }
}
