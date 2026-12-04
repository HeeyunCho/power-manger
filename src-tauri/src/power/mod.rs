pub mod lid;

use serde::{Deserialize, Serialize};
use std::process::Command;

#[cfg(windows)]
use std::os::windows::process::CommandExt;

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x08000000;

/// Windows LIDACTION values:
/// 0 = Do nothing, 1 = Sleep, 2 = Hibernate, 3 = Shut down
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

/// Read AC/DC power source, battery percentage, charging status, and user idle seconds.
#[cfg(windows)]
pub fn read_system_power_info() -> SystemPowerInfo {
    use windows_sys::Win32::System::Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS};
    use windows_sys::Win32::System::SystemInformation::GetTickCount64;
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::{GetLastInputInfo, LASTINPUTINFO};

    let mut status: SYSTEM_POWER_STATUS = unsafe { std::mem::zeroed() };
    let ok = unsafe { GetSystemPowerStatus(&mut status) };

    let (source, battery_percent, is_charging, has_battery) = if ok != 0 {
        let source = if status.ACLineStatus == 0 {
            PowerSource::Dc
        } else {
            PowerSource::Ac
        };
        let has_battery = (status.BatteryFlag & 128) == 0 && status.BatteryFlag != 255;
        let battery_percent = if has_battery && status.BatteryLifePercent <= 100 {
            Some(status.BatteryLifePercent)
        } else {
            None
        };
        let is_charging = (status.BatteryFlag & 8) != 0;
        (source, battery_percent, is_charging, has_battery)
    } else {
        (PowerSource::Ac, None, false, false)
    };

    let mut last_input = LASTINPUTINFO {
        cbSize: std::mem::size_of::<LASTINPUTINFO>() as u32,
        dwTime: 0,
    };
    let user_idle_secs = unsafe {
        if GetLastInputInfo(&mut last_input) != 0 {
            let now = GetTickCount64();
            let last = last_input.dwTime as u64;
            // Handle 32-bit dwTime wrap relative to GetTickCount64
            let now_low32 = (now & 0xFFFF_FFFF) as u32;
            let elapsed_ms = now_low32.wrapping_sub(last as u32) as u64;
            elapsed_ms / 1000
        } else {
            0
        }
    };

    SystemPowerInfo {
        source,
        battery_percent,
        is_charging,
        has_battery,
        user_idle_secs,
    }
}

#[cfg(not(windows))]
pub fn read_system_power_info() -> SystemPowerInfo {
    SystemPowerInfo {
        source: PowerSource::Ac,
        battery_percent: Some(100),
        is_charging: false,
        has_battery: true,
        user_idle_secs: 0,
    }
}

/// Keep the system awake (without preventing display sleep) or release the lock.
/// Deduplicates redundant Win32 calls via an atomic state tracker.
#[cfg(windows)]
pub fn set_system_keep_awake(keep_awake: bool) {
    use std::sync::atomic::{AtomicI8, Ordering};
    use windows_sys::Win32::System::Power::{
        SetThreadExecutionState, ES_CONTINUOUS, ES_SYSTEM_REQUIRED,
    };

    // -1 = unknown, 0 = normal, 1 = awake
    static LAST_STATE: AtomicI8 = AtomicI8::new(-1);
    let desired: i8 = if keep_awake { 1 } else { 0 };
    if LAST_STATE.swap(desired, Ordering::AcqRel) == desired {
        return;
    }

    unsafe {
        if keep_awake {
            SetThreadExecutionState(ES_CONTINUOUS | ES_SYSTEM_REQUIRED);
        } else {
            SetThreadExecutionState(ES_CONTINUOUS);
        }
    }
}

#[cfg(not(windows))]
pub fn set_system_keep_awake(_keep_awake: bool) {}

/// Put Windows into normal Sleep (S3 / Modern Standby).
#[cfg(windows)]
pub fn trigger_system_sleep() -> Result<(), String> {
    use windows_sys::Win32::System::Power::SetSuspendState;
    // Release keep-awake lock first so sleep isn't blocked
    set_system_keep_awake(false);
    let ok = unsafe { SetSuspendState(0, 0, 0) };
    if ok != 0 {
        Ok(())
    } else {
        Err("SetSuspendState failed".to_string())
    }
}

#[cfg(not(windows))]
pub fn trigger_system_sleep() -> Result<(), String> {
    Ok(())
}

fn run_powercfg(args: &[&str]) -> Result<String, String> {
    let mut cmd = Command::new("powercfg");
    cmd.args(args);
    #[cfg(windows)]
    cmd.creation_flags(CREATE_NO_WINDOW);

    let output = cmd
        .output()
        .map_err(|e| format!("Failed to invoke powercfg: {e}"))?;

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        return Err(format!("powercfg {:?} failed: {}", args, stderr.trim()));
    }

    Ok(String::from_utf8_lossy(&output.stdout).to_string())
}

/// Read the active Windows power scheme GUID and its AC & DC LIDACTION values.
pub fn snapshot_lid_action() -> Result<LidActionSnapshot, String> {
    let scheme_out = run_powercfg(&["/getactivescheme"])?;
    let scheme_guid = parse_active_scheme_guid(&scheme_out)
        .ok_or_else(|| "Could not parse active power scheme GUID".to_string())?;

    let lid_out = run_powercfg(&["/qh", "SCHEME_CURRENT", "SUB_BUTTONS", "LIDACTION"])?;
    let (original_ac, original_dc) = parse_lid_action_values(&lid_out)
        .ok_or_else(|| "Could not parse AC/DC LIDACTION values from powercfg".to_string())?;

    Ok(LidActionSnapshot {
        scheme_guid,
        original_ac,
        original_dc,
    })
}

/// Apply AC and DC LIDACTION values to the active Windows power scheme.
pub fn apply_lid_actions(ac_val: u32, dc_val: u32) -> Result<(), String> {
    let ac_str = ac_val.to_string();
    let dc_str = dc_val.to_string();

    run_powercfg(&[
        "/setacvalueindex",
        "SCHEME_CURRENT",
        "SUB_BUTTONS",
        "LIDACTION",
        &ac_str,
    ])?;
    run_powercfg(&[
        "/setdcvalueindex",
        "SCHEME_CURRENT",
        "SUB_BUTTONS",
        "LIDACTION",
        &dc_str,
    ])?;
    run_powercfg(&["/setactive", "SCHEME_CURRENT"])?;
    Ok(())
}

/// Parse a GUID like `381b4222-f694-41f0-9685-ff5bb260df2e` from `powercfg /getactivescheme`.
pub fn parse_active_scheme_guid(output: &str) -> Option<String> {
    for token in output.split_whitespace() {
        let cleaned = token.trim_matches(|c| c == '(' || c == ')' || c == ':');
        if cleaned.len() == 36 && cleaned.chars().filter(|&c| c == '-').count() == 4 {
            return Some(cleaned.to_string());
        }
    }
    None
}

/// Parse hex AC and DC power setting indices from `powercfg /q SCHEME_CURRENT SUB_BUTTONS LIDACTION`.
/// Works across English, Korean, and other Windows locales by matching the last two `0x........` values.
pub fn parse_lid_action_values(output: &str) -> Option<(u32, u32)> {
    let mut hex_values: Vec<u32> = Vec::new();
    for line in output.lines() {
        let trimmed = line.trim();
        if let Some(idx) = trimmed.rfind("0x") {
            let hex_part = trimmed[idx + 2..]
                .split_whitespace()
                .next()
                .unwrap_or("");
            if hex_part.len() == 8 {
                if let Ok(val) = u32::from_str_radix(hex_part, 16) {
                    hex_values.push(val);
                }
            }
        }
    }
    if hex_values.len() >= 2 {
        let len = hex_values.len();
        Some((hex_values[len - 2], hex_values[len - 1]))
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_scheme_guid_english_and_korean() {
        let en = "Power Scheme GUID: 381b4222-f694-41f0-9685-ff5bb260df2e  (Balanced)";
        let ko = "전원 구성표 GUID: 381b4222-f694-41f0-9685-ff5bb260df2e  (균형 조정)";
        assert_eq!(
            parse_active_scheme_guid(en).as_deref(),
            Some("381b4222-f694-41f0-9685-ff5bb260df2e")
        );
        assert_eq!(
            parse_active_scheme_guid(ko).as_deref(),
            Some("381b4222-f694-41f0-9685-ff5bb260df2e")
        );
    }

    #[test]
    fn parses_lid_action_values_locale_agnostically() {
        let sample = r#"
Power Scheme GUID: 381b4222-f694-41f0-9685-ff5bb260df2e  (Balanced)
  Subgroup GUID: 4f971e89-eebd-4455-a8de-9e59040e7347  (Power buttons and lid)
    Power Setting GUID: 5ca83367-6e45-459f-a27b-476b1d01c936  (Lid close action)
      Possible Setting Index: 000
      Possible Setting Friendly Name: Do nothing
      Possible Setting Index: 001
      Possible Setting Friendly Name: Sleep
      Current AC Power Setting Index: 0x00000001
      Current DC Power Setting Index: 0x00000002
"#;
        assert_eq!(parse_lid_action_values(sample), Some((1, 2)));
    }
}
