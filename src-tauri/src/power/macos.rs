use super::pmset_parse::{
    lid_pair_to_disablesleep, parse_sleep_disabled, sleep_disabled_to_lid_action,
};
use super::sudoers::{sudoers_rule, SUDOERS_PATH};
use super::{LidActionSnapshot, PowerSource, SystemPowerInfo};
use std::ffi::{c_char, c_void, CStr, CString};
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::os::unix::fs::OpenOptionsExt;
use std::path::Path;
use std::process::Command;
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};

type CFTypeRef = *const c_void;
type CFAllocatorRef = *const c_void;
type CFStringRef = *const c_void;
type CFArrayRef = *const c_void;
type CFDictionaryRef = *const c_void;
type CFMutableDictionaryRef = *mut c_void;
type CFNumberRef = *const c_void;
type CFBooleanRef = *const c_void;
type CFIndex = isize;
type CFTypeID = usize;
type IOPMAssertionID = u32;
type IOReturn = i32;

const K_CF_STRING_ENCODING_UTF8: u32 = 0x0800_0100;
const K_CF_NUMBER_SINT64_TYPE: CFIndex = 4;
const K_IOPM_ASSERTION_LEVEL_ON: u32 = 255;
const K_IO_RETURN_SUCCESS: IOReturn = 0;

#[link(name = "CoreFoundation", kind = "framework")]
extern "C" {
    fn CFRelease(cf: CFTypeRef);
    fn CFGetTypeID(cf: CFTypeRef) -> CFTypeID;
    fn CFBooleanGetTypeID() -> CFTypeID;
    fn CFBooleanGetValue(boolean: CFBooleanRef) -> u8;
    fn CFNumberGetTypeID() -> CFTypeID;
    fn CFNumberGetValue(number: CFNumberRef, the_type: CFIndex, value_ptr: *mut c_void) -> u8;
    fn CFStringGetTypeID() -> CFTypeID;
    fn CFStringCreateWithCString(
        alloc: CFAllocatorRef,
        c_str: *const c_char,
        encoding: u32,
    ) -> CFStringRef;
    fn CFStringGetCString(
        the_string: CFStringRef,
        buffer: *mut c_char,
        buffer_size: CFIndex,
        encoding: u32,
    ) -> u8;
    fn CFArrayGetCount(the_array: CFArrayRef) -> CFIndex;
    fn CFArrayGetValueAtIndex(the_array: CFArrayRef, idx: CFIndex) -> *const c_void;
    fn CFDictionaryGetValue(the_dict: CFDictionaryRef, key: *const c_void) -> *const c_void;
}

#[link(name = "IOKit", kind = "framework")]
extern "C" {
    fn IOPSCopyPowerSourcesInfo() -> CFTypeRef;
    fn IOPSCopyPowerSourcesList(blob: CFTypeRef) -> CFArrayRef;
    fn IOPSGetPowerSourceDescription(blob: CFTypeRef, ps: CFTypeRef) -> CFDictionaryRef;
    fn IOServiceMatching(name: *const c_char) -> CFMutableDictionaryRef;
    fn IOServiceGetMatchingService(main_port: u32, matching: CFMutableDictionaryRef) -> u32;
    fn IORegistryEntryCreateCFProperty(
        entry: u32,
        key: CFStringRef,
        allocator: CFAllocatorRef,
        options: u32,
    ) -> CFTypeRef;
    fn IOObjectRelease(object: u32) -> IOReturn;
    fn IOPMAssertionCreateWithName(
        assertion_type: CFStringRef,
        assertion_level: u32,
        assertion_name: CFStringRef,
        assertion_id: *mut IOPMAssertionID,
    ) -> IOReturn;
    fn IOPMAssertionRelease(assertion_id: IOPMAssertionID) -> IOReturn;
}

/// RAII wrapper ensuring CoreFoundation objects owned via Create/Copy rules are `CFRelease`d.
struct OwnedCf(CFTypeRef);

impl OwnedCf {
    fn new(ptr: CFTypeRef) -> Option<Self> {
        if ptr.is_null() {
            None
        } else {
            Some(Self(ptr))
        }
    }

    fn as_ptr(&self) -> CFTypeRef {
        self.0
    }
}

impl Drop for OwnedCf {
    fn drop(&mut self) {
        if !self.0.is_null() {
            unsafe { CFRelease(self.0) };
        }
    }
}

fn cf_string(s: &str) -> Option<OwnedCf> {
    let cstr = CString::new(s).ok()?;
    let ptr = unsafe {
        CFStringCreateWithCString(std::ptr::null(), cstr.as_ptr(), K_CF_STRING_ENCODING_UTF8)
    };
    OwnedCf::new(ptr)
}

unsafe fn cf_to_string(val: CFTypeRef) -> Option<String> {
    if val.is_null() || CFGetTypeID(val) != CFStringGetTypeID() {
        return None;
    }
    let mut buf = [0 as c_char; 256];
    if CFStringGetCString(
        val,
        buf.as_mut_ptr(),
        buf.len() as CFIndex,
        K_CF_STRING_ENCODING_UTF8,
    ) != 0
    {
        let cstr = CStr::from_ptr(buf.as_ptr());
        Some(cstr.to_string_lossy().into_owned())
    } else {
        None
    }
}

unsafe fn cf_to_i64(val: CFTypeRef) -> Option<i64> {
    if val.is_null() || CFGetTypeID(val) != CFNumberGetTypeID() {
        return None;
    }
    let mut out: i64 = 0;
    if CFNumberGetValue(
        val,
        K_CF_NUMBER_SINT64_TYPE,
        &mut out as *mut i64 as *mut c_void,
    ) != 0
    {
        Some(out)
    } else {
        None
    }
}

unsafe fn cf_to_bool(val: CFTypeRef) -> Option<bool> {
    if val.is_null() || CFGetTypeID(val) != CFBooleanGetTypeID() {
        return None;
    }
    Some(CFBooleanGetValue(val) != 0)
}

unsafe fn dict_get(dict: CFDictionaryRef, key: &str) -> CFTypeRef {
    let Some(cf_key) = cf_string(key) else {
        return std::ptr::null();
    };
    CFDictionaryGetValue(dict, cf_key.as_ptr())
}

fn read_ioregistry_property(service_name: &str, key: &str) -> Option<OwnedCf> {
    let service_cstr = CString::new(service_name).ok()?;
    let prop_key = cf_string(key)?;

    unsafe {
        let matching = IOServiceMatching(service_cstr.as_ptr());
        if matching.is_null() {
            return None;
        }
        // IOServiceGetMatchingService consumes one reference to `matching` even on failure.
        let service = IOServiceGetMatchingService(0, matching);
        if service == 0 {
            return None;
        }
        let prop = OwnedCf::new(IORegistryEntryCreateCFProperty(
            service,
            prop_key.as_ptr(),
            std::ptr::null(),
            0,
        ));
        let _ = IOObjectRelease(service);
        prop
    }
}

fn read_user_idle_secs() -> u64 {
    let Some(prop) = read_ioregistry_property("IOHIDSystem", "HIDIdleTime") else {
        return 0;
    };
    match unsafe { cf_to_i64(prop.as_ptr()) } {
        Some(ns) if ns > 0 => (ns as u64) / 1_000_000_000,
        _ => 0,
    }
}

/// Query IOKit `IOPMrootDomain` `AppleClamshellState`. Returns `false` on desktop Macs without a lid.
pub fn is_lid_closed() -> bool {
    let Some(prop) = read_ioregistry_property("IOPMrootDomain", "AppleClamshellState") else {
        return false;
    };
    unsafe { cf_to_bool(prop.as_ptr()) }.unwrap_or(false)
}

/// Read AC/DC power source, battery percentage, charging status, and HID idle seconds via IOKit.
pub fn read_system_power_info() -> SystemPowerInfo {
    let user_idle_secs = read_user_idle_secs();

    let (source, battery_percent, is_charging, has_battery) = unsafe {
        let Some(blob) = OwnedCf::new(IOPSCopyPowerSourcesInfo()) else {
            return SystemPowerInfo {
                source: PowerSource::Ac,
                battery_percent: None,
                is_charging: false,
                has_battery: false,
                user_idle_secs,
            };
        };
        let Some(list) = OwnedCf::new(IOPSCopyPowerSourcesList(blob.as_ptr())) else {
            return SystemPowerInfo {
                source: PowerSource::Ac,
                battery_percent: None,
                is_charging: false,
                has_battery: false,
                user_idle_secs,
            };
        };

        let count = CFArrayGetCount(list.as_ptr());
        let mut found = None;

        for idx in 0..count {
            let ps = CFArrayGetValueAtIndex(list.as_ptr(), idx);
            if ps.is_null() {
                continue;
            }
            let desc = IOPSGetPowerSourceDescription(blob.as_ptr(), ps);
            if desc.is_null() {
                continue;
            }

            let ps_type = cf_to_string(dict_get(desc, "Type")).unwrap_or_default();
            if ps_type != "InternalBattery" {
                continue;
            }

            let state_str = cf_to_string(dict_get(desc, "Power Source State")).unwrap_or_default();
            let source = if state_str == "Battery Power" {
                PowerSource::Dc
            } else {
                PowerSource::Ac
            };

            let current_cap = cf_to_i64(dict_get(desc, "Current Capacity"));
            let max_cap = cf_to_i64(dict_get(desc, "Max Capacity"));
            let battery_percent = match (current_cap, max_cap) {
                (Some(cur), Some(max)) if max > 0 => {
                    let pct = ((cur * 100) / max).clamp(0, 100) as u8;
                    Some(pct)
                }
                (Some(cur), None) if (0..=100).contains(&cur) => Some(cur as u8),
                _ => None,
            };

            let is_charging = cf_to_bool(dict_get(desc, "Is Charging")).unwrap_or(false);
            found = Some((source, battery_percent, is_charging, true));
            break;
        }

        found.unwrap_or((PowerSource::Ac, None, false, false))
    };

    SystemPowerInfo {
        source,
        battery_percent,
        is_charging,
        has_battery,
        user_idle_secs,
    }
}

static ASSERTION_ID: Mutex<Option<IOPMAssertionID>> = Mutex::new(None);

/// Hold or release a macOS `PreventUserIdleSystemSleep` IOKit assertion.
/// Keeps CPU/agents awake while allowing the display to turn off normally.
pub fn set_system_keep_awake(keep_awake: bool) {
    let mut guard = ASSERTION_ID.lock().unwrap_or_else(|e| e.into_inner());
    if keep_awake {
        if guard.is_some() {
            return;
        }
        let Some(assertion_type) = cf_string("PreventUserIdleSystemSleep") else {
            return;
        };
        let Some(assertion_name) = cf_string("Power Manager: keeping system awake") else {
            return;
        };
        let mut id: IOPMAssertionID = 0;
        let ret = unsafe {
            IOPMAssertionCreateWithName(
                assertion_type.as_ptr(),
                K_IOPM_ASSERTION_LEVEL_ON,
                assertion_name.as_ptr(),
                &mut id,
            )
        };
        if ret == K_IO_RETURN_SUCCESS {
            *guard = Some(id);
        }
    } else if let Some(id) = guard.take() {
        unsafe {
            let _ = IOPMAssertionRelease(id);
        }
    }
}

/// Put macOS to sleep via `/usr/bin/pmset sleepnow` (no root required).
pub fn trigger_system_sleep() -> Result<(), String> {
    set_system_keep_awake(false);
    let output = Command::new("/usr/bin/pmset")
        .arg("sleepnow")
        .output()
        .map_err(|e| format!("Failed to invoke pmset sleepnow: {e}"))?;
    if output.status.success() {
        Ok(())
    } else {
        let stderr = String::from_utf8_lossy(&output.stderr);
        Err(format!("pmset sleepnow failed: {}", stderr.trim()))
    }
}

/// Snapshot current macOS `SleepDisabled` value via `pmset -g` (no root required).
pub fn snapshot_lid_action() -> Result<LidActionSnapshot, String> {
    let output = Command::new("/usr/bin/pmset")
        .arg("-g")
        .output()
        .map_err(|e| format!("Failed to invoke pmset -g: {e}"))?;
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        return Err(format!("pmset -g failed: {}", stderr.trim()));
    }
    let stdout = String::from_utf8_lossy(&output.stdout);
    let sleep_disabled = parse_sleep_disabled(&stdout);
    let shared_val = sleep_disabled_to_lid_action(sleep_disabled);
    Ok(LidActionSnapshot {
        scheme_guid: "macos-pmset".to_string(),
        original_ac: shared_val,
        original_dc: shared_val,
    })
}

/// Apply macOS `pmset -a disablesleep <0|1>` via non-interactive `sudo -n`.
pub fn apply_lid_actions(ac_val: u32, dc_val: u32) -> Result<(), String> {
    let target = lid_pair_to_disablesleep(ac_val, dc_val);
    let target_str = if target == 1 { "1" } else { "0" };
    let output = Command::new("/usr/bin/sudo")
        .args(["-n", "/usr/bin/pmset", "-a", "disablesleep", target_str])
        .output()
        .map_err(|e| format!("Failed to invoke sudo pmset: {e}"))?;

    if output.status.success() {
        Ok(())
    } else {
        let stderr = String::from_utf8_lossy(&output.stderr);
        Err(format!(
            "sudo -n pmset -a disablesleep {target_str} failed: {}",
            stderr.trim()
        ))
    }
}

/// Non-interactive check: verifies `/etc/sudoers.d/power-manger` exists AND
/// `sudo -n -l /usr/bin/pmset -a disablesleep 0` succeeds without prompting.
pub fn is_closed_lid_authorized() -> bool {
    if !Path::new(SUDOERS_PATH).exists() {
        return false;
    }
    Command::new("/usr/bin/sudo")
        .args(["-n", "-l", "/usr/bin/pmset", "-a", "disablesleep", "0"])
        .output()
        .map(|o| o.status.success())
        .unwrap_or(false)
}

fn current_username() -> Result<String, String> {
    unsafe {
        let uid = libc::getuid();
        let pw = libc::getpwuid(uid);
        if pw.is_null() || (*pw).pw_name.is_null() {
            return Err("Could not resolve current macOS username from getpwuid".to_string());
        }
        Ok(CStr::from_ptr((*pw).pw_name).to_string_lossy().into_owned())
    }
}

fn run_admin_shell_script(script: &str) -> Result<(), String> {
    let output = Command::new("/usr/bin/osascript")
        .args([
            "-e",
            "on run argv",
            "-e",
            "do shell script (item 1 of argv) with administrator privileges",
            "-e",
            "end run",
            "--",
            script,
        ])
        .output()
        .map_err(|e| format!("Failed to launch macOS admin prompt: {e}"))?;

    if output.status.success() {
        return Ok(());
    }

    let stderr = String::from_utf8_lossy(&output.stderr);
    if stderr.contains("(-128)") || stderr.to_lowercase().contains("user canceled") {
        return Err("auth_cancelled".to_string());
    }
    Err(format!(
        "Administrator authorization failed: {}",
        stderr.trim()
    ))
}

/// Prompt once via native macOS admin dialog to install `/etc/sudoers.d/power-manger`.
pub fn authorize_closed_lid() -> Result<(), String> {
    let username = current_username()?;
    let rule = sudoers_rule(&username)?;

    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let tmp_path = std::env::temp_dir().join(format!(
        "power-manger-sudoers-{}-{}.tmp",
        std::process::id(),
        stamp
    ));
    let tmp_str = tmp_path
        .to_str()
        .ok_or_else(|| "Temporary path is not valid UTF-8".to_string())?
        .to_string();

    if !tmp_str
        .bytes()
        .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'/' | b'.' | b'_' | b'-'))
    {
        return Err("Temporary path contains unsafe characters".to_string());
    }

    {
        let mut file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(&tmp_path)
            .map_err(|e| format!("Failed to create temporary sudoers file: {e}"))?;
        file.write_all(rule.as_bytes())
            .map_err(|e| format!("Failed to write temporary sudoers file: {e}"))?;
    }

    let script = format!(
        "/usr/bin/install -m 0440 -o root -g wheel '{tmp_str}' '{SUDOERS_PATH}' && /usr/sbin/visudo -c || {{ /bin/rm -f '{SUDOERS_PATH}'; exit 1; }}"
    );
    let result = run_admin_shell_script(&script);
    let _ = fs::remove_file(&tmp_path);
    result
}

fn revoke_admin_script(restore_disablesleep: Option<u32>) -> String {
    match restore_disablesleep {
        Some(val) => {
            let target = if val == 1 { 1 } else { 0 };
            format!("/usr/bin/pmset -a disablesleep {target} && /bin/rm -f '{SUDOERS_PATH}'")
        }
        None => format!("/bin/rm -f '{SUDOERS_PATH}'"),
    }
}

/// Remove `/etc/sudoers.d/power-manger` via a single native macOS admin prompt,
/// optionally restoring `pmset -a disablesleep` right before removing the sudoers rule.
pub fn revoke_closed_lid(restore_disablesleep: Option<u32>) -> Result<(), String> {
    let script = revoke_admin_script(restore_disablesleep);
    run_admin_shell_script(&script)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn iokit_smoke_reads_power_lid_and_toggles_assertion() {
        let info = read_system_power_info();
        if let Some(pct) = info.battery_percent {
            assert!(pct <= 100);
        }
        let _ = is_lid_closed();

        set_system_keep_awake(true);
        set_system_keep_awake(true);
        set_system_keep_awake(false);
        set_system_keep_awake(false);
    }

    #[test]
    fn snapshot_reads_pmset_without_root() {
        let snap = snapshot_lid_action().expect("pmset -g should succeed without root");
        assert_eq!(snap.scheme_guid, "macos-pmset");
        assert!(snap.original_ac == 0 || snap.original_ac == 1);
        assert_eq!(snap.original_ac, snap.original_dc);
    }

    #[test]
    fn cf_helpers_reject_null_and_mismatched_types() {
        unsafe {
            assert_eq!(cf_to_string(std::ptr::null()), None);
            assert_eq!(cf_to_i64(std::ptr::null()), None);
            assert_eq!(cf_to_bool(std::ptr::null()), None);

            let s = cf_string("hello").expect("cf_string allocates");
            assert_eq!(cf_to_string(s.as_ptr()).as_deref(), Some("hello"));
            assert_eq!(cf_to_i64(s.as_ptr()), None);
            assert_eq!(cf_to_bool(s.as_ptr()), None);
        }
        assert!(read_ioregistry_property("NonExistentIOService_PowerManger", "Key").is_none());
    }

    #[test]
    fn current_username_resolves_valid_sudoers_user() {
        let user = current_username().expect("getpwuid should resolve current user");
        assert!(!user.is_empty());
        assert!(sudoers_rule(&user).is_ok());
    }

    #[test]
    fn is_closed_lid_authorized_is_non_interactive() {
        let _ = is_closed_lid_authorized();
    }

    #[test]
    fn revoke_admin_script_restores_pmset_only_when_requested() {
        assert_eq!(
            revoke_admin_script(None),
            "/bin/rm -f '/etc/sudoers.d/power-manger'"
        );
        assert_eq!(
            revoke_admin_script(Some(0)),
            "/usr/bin/pmset -a disablesleep 0 && /bin/rm -f '/etc/sudoers.d/power-manger'"
        );
        assert_eq!(
            revoke_admin_script(Some(1)),
            "/usr/bin/pmset -a disablesleep 1 && /bin/rm -f '/etc/sudoers.d/power-manger'"
        );
    }
}
