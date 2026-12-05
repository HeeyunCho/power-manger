pub mod lid;
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
pub mod pmset_parse;
#[cfg_attr(not(windows), allow(dead_code))]
pub mod powercfg_parse;
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
pub mod sudoers;

#[cfg(windows)]
mod windows;

#[cfg(target_os = "macos")]
mod macos;

use serde::{Deserialize, Serialize};

#[allow(unused_imports)]
pub use powercfg_parse::{parse_active_scheme_guid, parse_lid_action_values};

/// Shared lid-action encoding:
/// 0 = Do nothing (stay awake on lid close), 1 = Sleep
pub const LID_ACTION_DO_NOTHING: u32 = 0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PowerSource {
    Ac,
    Dc,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SystemPowerInfo {
    pub source: PowerSource,
    pub battery_percent: Option<u8>,
    pub is_charging: bool,
    pub has_battery: bool,
    pub user_idle_secs: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct LidActionSnapshot {
    pub scheme_guid: String,
    pub original_ac: u32,
    pub original_dc: u32,
}

pub fn current_platform() -> &'static str {
    #[cfg(windows)]
    {
        "windows"
    }
    #[cfg(target_os = "macos")]
    {
        "macos"
    }
    #[cfg(not(any(windows, target_os = "macos")))]
    {
        "other"
    }
}

/// Read AC/DC power source, battery percentage, charging status, and user idle seconds.
pub fn read_system_power_info() -> SystemPowerInfo {
    #[cfg(windows)]
    {
        windows::read_system_power_info()
    }
    #[cfg(target_os = "macos")]
    {
        macos::read_system_power_info()
    }
    #[cfg(not(any(windows, target_os = "macos")))]
    {
        SystemPowerInfo {
            source: PowerSource::Ac,
            battery_percent: Some(100),
            is_charging: false,
            has_battery: true,
            user_idle_secs: 0,
        }
    }
}

/// Keep the system awake (without preventing display sleep) or release the lock.
pub fn set_system_keep_awake(keep_awake: bool) {
    #[cfg(windows)]
    windows::set_system_keep_awake(keep_awake);
    #[cfg(target_os = "macos")]
    macos::set_system_keep_awake(keep_awake);
    #[cfg(not(any(windows, target_os = "macos")))]
    let _ = keep_awake;
}

/// Put the system into sleep immediately.
pub fn trigger_system_sleep() -> Result<(), String> {
    #[cfg(windows)]
    {
        windows::trigger_system_sleep()
    }
    #[cfg(target_os = "macos")]
    {
        macos::trigger_system_sleep()
    }
    #[cfg(not(any(windows, target_os = "macos")))]
    {
        Ok(())
    }
}

/// Snapshot the current OS lid-close power configuration so it can be restored on exit.
pub fn snapshot_lid_action() -> Result<LidActionSnapshot, String> {
    #[cfg(windows)]
    {
        windows::snapshot_lid_action()
    }
    #[cfg(target_os = "macos")]
    {
        macos::snapshot_lid_action()
    }
    #[cfg(not(any(windows, target_os = "macos")))]
    {
        Err("Lid snapshot unsupported on this platform".to_string())
    }
}

/// Apply AC and DC lid-close action values to the active OS power policy.
pub fn apply_lid_actions(ac_val: u32, dc_val: u32) -> Result<(), String> {
    #[cfg(windows)]
    {
        windows::apply_lid_actions(ac_val, dc_val)
    }
    #[cfg(target_os = "macos")]
    {
        macos::apply_lid_actions(ac_val, dc_val)
    }
    #[cfg(not(any(windows, target_os = "macos")))]
    {
        let _ = (ac_val, dc_val);
        Ok(())
    }
}

/// Check non-interactively whether closed-lid override is authorized on this OS.
pub fn is_closed_lid_authorized() -> bool {
    #[cfg(windows)]
    {
        windows::is_closed_lid_authorized()
    }
    #[cfg(target_os = "macos")]
    {
        macos::is_closed_lid_authorized()
    }
    #[cfg(not(any(windows, target_os = "macos")))]
    {
        false
    }
}

/// Request authorization for non-interactive closed-lid override (macOS scoped sudoers install).
pub fn authorize_closed_lid() -> Result<(), String> {
    #[cfg(windows)]
    {
        windows::authorize_closed_lid()
    }
    #[cfg(target_os = "macos")]
    {
        macos::authorize_closed_lid()
    }
    #[cfg(not(any(windows, target_os = "macos")))]
    {
        Ok(())
    }
}

/// Revoke closed-lid authorization (removes `/etc/sudoers.d/power-manger` on macOS,
/// optionally restoring `pmset -a disablesleep <0|1>` inside the same admin script).
pub fn revoke_closed_lid(restore_disablesleep: Option<u32>) -> Result<(), String> {
    #[cfg(windows)]
    {
        windows::revoke_closed_lid(restore_disablesleep)
    }
    #[cfg(target_os = "macos")]
    {
        macos::revoke_closed_lid(restore_disablesleep)
    }
    #[cfg(not(any(windows, target_os = "macos")))]
    {
        let _ = restore_disablesleep;
        Ok(())
    }
}
