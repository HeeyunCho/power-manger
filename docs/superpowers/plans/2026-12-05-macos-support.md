# macOS (Intel & Apple Silicon) Support Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Add full native macOS support (Apple Silicon `aarch64-apple-darwin` and Intel `x86_64-apple-darwin`, packaged as a single Universal `.dmg`) to `power-manger` while keeping all existing Windows 11 functionality intact.

**Architecture:** Split `src-tauri/src/power/` into a shared facade (`power/mod.rs`), platform-neutral pure parsers (`powercfg_parse.rs`, `pmset_parse.rs`, `sudoers.rs`), the existing Windows backend (`power/windows.rs`, `power/lid.rs`), and a new macOS backend (`power/macos.rs`) using direct `IOKit` + `CoreFoundation` FFI for zero-prompt power/battery/lid/idle/keep-awake and a narrowly scoped one-time `/etc/sudoers.d/power-manger` helper for optional closed-lid override (`pmset -a disablesleep`). Cache closed-lid capability in `RuntimeState`, adapt tray/menu-bar positioning and Dock visibility for macOS, add platform-aware EN/KO copy + macOS Settings UI, and publish a Universal `.dmg` from GitHub Actions.

**Tech Stack:** Rust + Tauri v2 (`tauri 2.11`, `sysinfo 0.35`, `tokio 1`, `libc 0.2` on macOS, `windows-sys 0.59` on Windows), macOS `IOKit` & `CoreFoundation` frameworks, React 19 + TypeScript + Tailwind CSS v4, GitHub Actions (`tauri-apps/tauri-action@v0`).

**Spec:** `docs/superpowers/specs/2026-12-05-macos-support-design.md`

## Global Constraints

- **Target architectures**: Apple Silicon (`aarch64-apple-darwin`) and Intel (`x86_64-apple-darwin`), packaged as a single Universal `.dmg` (`--target universal-apple-darwin --bundles dmg`).
- **Minimum macOS version**: `"11.0"` (`bundle.macOS.minimumSystemVersion`).
- **Signing**: Ad-hoc signature (`bundle.macOS.signingIdentity: "-"`). No Apple Developer ID signing or notarization; no `SMAppService`/`SMJobBless` helper.
- **No Obj-C/Swift crates**: macOS power backend links `IOKit` and `CoreFoundation` directly via `#[link(name = "...", kind = "framework")]` and uses `libc` (already in `Cargo.lock`) for `getuid`/`getpwuid`.
- **Zero-overhead steady state**: Zero subprocess spawns on the 3-second tick on macOS (`is_closed_lid_authorized()` is cached in `RuntimeState`, never re-probed per tick).
- **Windows preservation**: Zero behavioral regressions on Windows 11; `powercfg` parser unit tests continue running on every OS.
- **Tauri macOS transparency**: Both `app.macOSPrivateApi: true` in `src-tauri/tauri.conf.json` AND `"macos-private-api"` feature on `tauri` in `src-tauri/Cargo.toml` must be enabled.
- **Sudoers file path & scope**: `/etc/sudoers.d/power-manger` (no `.` in filename), mode `0440`, owned by `root:wheel`, validated with `visudo -c` across the full sudoers config, permitting ONLY `/usr/bin/pmset -a disablesleep 0` and `/usr/bin/pmset -a disablesleep 1`.
- **Snapshot fidelity**: Snapshot the user's real `SleepDisabled` value via `pmset -g` before modifying it, using the shared encoding (`0` = stay awake on lid close, `1` = sleep) so restore never overwrites a user's pre-existing `disablesleep 1`.
- **Copy & i18n**: Bilingual English (`en`) and Korean (`ko`) via `getStrings(lang, platform)`; platform-accurate terms (`macOS` / `Menu Bar` / `Dock` / `Launch at Login` vs `Windows` / `System Tray` / `taskbar` / `Run at Windows Startup`); Closed-Lid Override tooltip must include the closed-lid heat warning.

## Review Focus

1. **Pre-existing `SleepDisabled 1` on macOS**: A user who already ran `sudo pmset -a disablesleep 1` before enabling Closed-Lid Override must have `original_ac = 0, original_dc = 0` snapshotted so switching to Default restores `disablesleep 1` instead of silently turning it off. *(Pinned by tests in Task 1 & Task 4)*
2. **Invalid / injection usernames for sudoers generation**: Empty strings, leading `-`, spaces, newlines, or shell/sudoers metacharacters (`;`, `=`, `,`, `'`) must be rejected by `validate_username` so malformed sudoers entries can never be generated. *(Pinned by tests in Task 1)*
3. **Sudoers file deleted mid-session while override is active**: If `apply_lid_actions` fails on restore (e.g., before battery-floor or grace-period sleep), `RuntimeState` must set `closed_lid_authorized = false`, keep `lid_override_source` set so restore retries, and emit `last_notice = "closed_lid_restore_failed"` (distinct from `"closed_lid_auth_required"` on a failed override). *(Pinned by tests in Task 4)*
4. **Legacy Windows `config.json` upgrade**: Existing `config.json` files lacking `macosClosedLidEnabled` must deserialize cleanly with `macos_closed_lid_enabled == false`. *(Pinned by tests in Task 4)*
5. **macOS Homebrew / hyphenated npm CLI agent paths**: Command lines like `node /opt/homebrew/lib/node_modules/@anthropic-ai/claude-code/cli.js` and `/usr/local/lib/node_modules/@google/gemini-cli/dist/index.js` must match targets `claude` and `gemini` without false-matching unrelated tokens like `claudette`. *(Pinned by tests in Task 3)*

---

## File Structure

| Path | Action | Responsibility |
| --- | --- | --- |
| `src-tauri/src/power/powercfg_parse.rs` | Create | Platform-neutral Windows `powercfg` GUID & `LIDACTION` parsers + unit tests |
| `src-tauri/src/power/pmset_parse.rs` | Create | Platform-neutral `pmset -g` `SleepDisabled` parser & `(ac, dc) -> disablesleep` mapper + unit tests |
| `src-tauri/src/power/sudoers.rs` | Create | Username validator & `/etc/sudoers.d/power-manger` rule builder + unit tests |
| `src-tauri/src/power/windows.rs` | Create | Windows-only Win32 power, idle, keep-awake, sleep, and `powercfg` runner |
| `src-tauri/src/power/macos.rs` | Create | macOS-only `IOKit`/`CoreFoundation` FFI + `pmset`/scoped `sudoers.d` authorize & revoke |
| `src-tauri/src/power/mod.rs` | Modify | Shared types, `current_platform()`, and OS dispatch to `windows`, `macos`, or stub |
| `src-tauri/src/power/lid.rs` | Modify | `LidMonitor` delegating to Win32 watcher on Windows and IOKit `AppleClamshellState` on macOS |
| `src-tauri/src/agent/mod.rs` | Modify | macOS ignored idle children + hyphenated CLI package matching (`claude-code`, `gemini-cli`) + tests |
| `src-tauri/src/state.rs` | Modify | `macos_closed_lid_enabled`, `platform`, `closed_lid_authorized`, cached `closed_lid_capable`, failure-recording helpers + tests |
| `src-tauri/src/lib.rs` | Modify | Authorize/revoke commands, settings patch, lid failure handling, startup dock visibility & crash recovery |
| `src-tauri/src/tray.rs` | Modify | macOS top menu-bar popover positioning, `set_dock_visibility`, 300 ms focus-loss click debounce, platform menu text, failure tooltip |
| `src-tauri/Cargo.toml` | Modify | Enable `tauri` `macos-private-api` feature, add macOS `libc = "0.2"`, update description |
| `src-tauri/tauri.conf.json` | Modify | Enable `macOSPrivateApi`, add `.icns`/`128x128@2x.png`, set `targets: "all"`, configure `bundle.macOS` |
| `src-tauri/icons/icon.icns` & `128x128@2x.png` | Create | macOS app bundle icon assets |
| `src/types.ts` | Modify | `Platform`, `macosClosedLidEnabled`, `closedLidAuthorized`, `platform` types |
| `src/i18n.ts` | Modify | `macOverrides`, Closed-Lid & notice strings, `getStrings(lang, platform)` |
| `src/App.tsx` | Modify | Use `getStrings`, render notice alert banner, add macOS Settings Closed-Lid Override card |
| `.github/workflows/release.yml` | Modify | Add `build-macos` Universal `.dmg` job alongside `build-windows` |
| `README.md`, `CONTEXT.md`, `PRODUCT.md` | Modify | Document macOS Intel + Apple Silicon support, Universal `.dmg`, config path, Closed-Lid setup & unsigned launch note |

---

### Task 1: Platform-Neutral Parsers & Sudoers Rule Builder

**Files:**
- Create: `src-tauri/src/power/powercfg_parse.rs`
- Create: `src-tauri/src/power/pmset_parse.rs`
- Create: `src-tauri/src/power/sudoers.rs`
- Modify: `src-tauri/src/power/mod.rs`

**Interfaces:**
- Consumes: `crate::power::LID_ACTION_DO_NOTHING` (`0u32`).
- Produces:
  - `power::powercfg_parse::{parse_active_scheme_guid, parse_lid_action_values}` (re-exported from `power`)
  - `power::pmset_parse::{parse_sleep_disabled(output: &str) -> u32, sleep_disabled_to_lid_action(sleep_disabled: u32) -> u32, lid_pair_to_disablesleep(ac: u32, dc: u32) -> u32}`
  - `power::sudoers::{SUDOERS_PATH, validate_username(username: &str) -> bool, sudoers_rule(username: &str) -> Result<String, String>}`
  - `power::current_platform() -> &'static str`

- [ ] **Step 1: Create `src-tauri/src/power/powercfg_parse.rs` by moving the pure `powercfg` parsers and their tests**

Create `src-tauri/src/power/powercfg_parse.rs`:

```rust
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

/// Parse hex AC and DC power setting indices from `powercfg /qh SCHEME_CURRENT SUB_BUTTONS LIDACTION`.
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
```

- [ ] **Step 2: Create `src-tauri/src/power/pmset_parse.rs` with failing tests first (stubbed functions)**

Create `src-tauri/src/power/pmset_parse.rs`:

```rust
use super::LID_ACTION_DO_NOTHING;

/// Parse `SleepDisabled` from `pmset -g` output.
/// Returns `1` when `SleepDisabled` is explicitly `1`, otherwise `0` (macOS omits the line when `0`).
pub fn parse_sleep_disabled(_output: &str) -> u32 {
    unimplemented!()
}

/// Convert macOS `SleepDisabled` (`1` = stay awake, `0` = sleep) to the shared
/// lid-action encoding (`0` = stay awake, `1` = sleep).
pub fn sleep_disabled_to_lid_action(_sleep_disabled: u32) -> u32 {
    unimplemented!()
}

/// Convert an `(ac, dc)` lid-action pair in shared encoding (`0` = stay awake, `1` = sleep)
/// to the single system-wide macOS `pmset -a disablesleep` argument (`1` or `0`).
pub fn lid_pair_to_disablesleep(_ac: u32, _dc: u32) -> u32 {
    unimplemented!()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_sleep_disabled_when_present_or_absent() {
        let normal = "System-wide power settings:\nCurrently in use:\n lidwake              1\n sleep                1\n";
        assert_eq!(parse_sleep_disabled(normal), 0);

        let disabled = "System-wide power settings:\nCurrently in use:\n SleepDisabled        1\n lidwake              1\n";
        assert_eq!(parse_sleep_disabled(disabled), 1);

        let explicit_zero = "Currently in use:\n SleepDisabled        0\n";
        assert_eq!(parse_sleep_disabled(explicit_zero), 0);
    }

    #[test]
    fn maps_shared_lid_encoding_preserving_preexisting_disablesleep() {
        assert_eq!(sleep_disabled_to_lid_action(0), 1);
        assert_eq!(sleep_disabled_to_lid_action(1), 0);

        assert_eq!(lid_pair_to_disablesleep(LID_ACTION_DO_NOTHING, 1), 1);
        assert_eq!(lid_pair_to_disablesleep(1, LID_ACTION_DO_NOTHING), 1);
        assert_eq!(lid_pair_to_disablesleep(1, 1), 0);
        assert_eq!(lid_pair_to_disablesleep(0, 0), 1);
    }
}
```

- [ ] **Step 3: Create `src-tauri/src/power/sudoers.rs` with stubs + tests**

Create `src-tauri/src/power/sudoers.rs`:

```rust
pub const SUDOERS_PATH: &str = "/etc/sudoers.d/power-manger";

/// Validate a Unix username before embedding it in `/etc/sudoers.d/power-manger`.
/// Allows only `[A-Za-z0-9._-]+`, non-empty, and must not start with `-`.
pub fn validate_username(_username: &str) -> bool {
    unimplemented!()
}

/// Generate the strictly scoped sudoers rule permitting ONLY `pmset -a disablesleep 0` and `1`.
pub fn sudoers_rule(_username: &str) -> Result<String, String> {
    unimplemented!()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validates_safe_usernames_and_rejects_injection() {
        assert!(validate_username("heeyun.cho"));
        assert!(validate_username("alice_1"));
        assert!(validate_username("dev-user"));

        assert!(!validate_username(""));
        assert!(!validate_username("-root"));
        assert!(!validate_username("alice bob"));
        assert!(!validate_username("alice\nALL=(ALL) NOPASSWD: ALL"));
        assert!(!validate_username("alice;rm"));
        assert!(!validate_username("alice,bob"));
        assert!(!validate_username("alice'"));
        assert!(!validate_username("../etc"));
    }

    #[test]
    fn formats_strictly_scoped_sudoers_rule() {
        let rule = sudoers_rule("heeyun.cho").expect("valid username");
        assert!(rule.contains(
            "heeyun.cho ALL=(root) NOPASSWD: /usr/bin/pmset -a disablesleep 0, /usr/bin/pmset -a disablesleep 1\n"
        ));
        assert!(sudoers_rule("bad user").is_err());
    }
}
```

- [ ] **Step 4: Wire new modules into `src-tauri/src/power/mod.rs` and run tests to verify failure**

In `src-tauri/src/power/mod.rs`, add module declarations and re-exports:
```rust
pub mod lid;
pub mod pmset_parse;
pub mod powercfg_parse;
pub mod sudoers;

pub use powercfg_parse::{parse_active_scheme_guid, parse_lid_action_values};
```
Remove the moved `parse_active_scheme_guid`, `parse_lid_action_values`, and `mod tests` from `src-tauri/src/power/mod.rs`, and add `current_platform()`:
```rust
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
```

Run: `cargo test --manifest-path src-tauri/Cargo.toml power::`
Expected: `powercfg_parse` tests PASS; `pmset_parse` and `sudoers` tests FAIL with `not yet implemented`.

- [ ] **Step 5: Implement `pmset_parse.rs` and `sudoers.rs`**

Replace stub bodies in `src-tauri/src/power/pmset_parse.rs`:

```rust
use super::LID_ACTION_DO_NOTHING;

pub fn parse_sleep_disabled(output: &str) -> u32 {
    for line in output.lines() {
        let mut parts = line.split_whitespace();
        if let (Some(key), Some(val)) = (parts.next(), parts.next()) {
            if key.eq_ignore_ascii_case("SleepDisabled") {
                return if val == "1" { 1 } else { 0 };
            }
        }
    }
    0
}

pub fn sleep_disabled_to_lid_action(sleep_disabled: u32) -> u32 {
    if sleep_disabled == 1 {
        LID_ACTION_DO_NOTHING
    } else {
        1
    }
}

pub fn lid_pair_to_disablesleep(ac: u32, dc: u32) -> u32 {
    if ac == LID_ACTION_DO_NOTHING || dc == LID_ACTION_DO_NOTHING {
        1
    } else {
        0
    }
}
```

Replace stub bodies in `src-tauri/src/power/sudoers.rs`:

```rust
pub const SUDOERS_PATH: &str = "/etc/sudoers.d/power-manger";

pub fn validate_username(username: &str) -> bool {
    if username.is_empty() || username.starts_with('-') {
        return false;
    }
    username
        .bytes()
        .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'-'))
}

pub fn sudoers_rule(username: &str) -> Result<String, String> {
    if !validate_username(username) {
        return Err(format!("Invalid macOS username for sudoers rule: {username:?}"));
    }
    Ok(format!(
        "# Managed by Power Manager (power-manger). Remove via Settings > Revoke.\n\
         {username} ALL=(root) NOPASSWD: /usr/bin/pmset -a disablesleep 0, /usr/bin/pmset -a disablesleep 1\n"
    ))
}
```

- [ ] **Step 6: Run tests to verify all pass**

Run: `cargo test --manifest-path src-tauri/Cargo.toml`
Expected: PASS (12 tests passing).

- [ ] **Step 7: Commit**

```bash
git add src-tauri/src/power/mod.rs src-tauri/src/power/powercfg_parse.rs src-tauri/src/power/pmset_parse.rs src-tauri/src/power/sudoers.rs
git commit -m "feat(power): extract platform-neutral powercfg, pmset, and sudoers modules"
```

---

### Task 2: Split Windows Backend & Implement macOS IOKit + Scoped Sudoers Backend

**Files:**
- Modify: `src-tauri/Cargo.toml`
- Create: `src-tauri/src/power/windows.rs`
- Create: `src-tauri/src/power/macos.rs`
- Modify: `src-tauri/src/power/mod.rs`
- Modify: `src-tauri/src/power/lid.rs`

**Interfaces:**
- Consumes:
  - `power::powercfg_parse::{parse_active_scheme_guid, parse_lid_action_values}`
  - `power::pmset_parse::{parse_sleep_disabled, sleep_disabled_to_lid_action, lid_pair_to_disablesleep}`
  - `power::sudoers::{SUDOERS_PATH, sudoers_rule}`
- Produces:
  - `power::read_system_power_info() -> SystemPowerInfo`
  - `power::set_system_keep_awake(keep_awake: bool)`
  - `power::trigger_system_sleep() -> Result<(), String>`
  - `power::snapshot_lid_action() -> Result<LidActionSnapshot, String>`
  - `power::apply_lid_actions(ac_val: u32, dc_val: u32) -> Result<(), String>`
  - `power::is_closed_lid_authorized() -> bool`
  - `power::authorize_closed_lid() -> Result<(), String>`
  - `power::revoke_closed_lid() -> Result<(), String>`
  - `power::lid::LidMonitor::{start() -> Self, is_lid_closed(&self) -> bool}`

- [ ] **Step 1: Update `src-tauri/Cargo.toml`**

Update `src-tauri/Cargo.toml`:
- Change `description` to `"Desktop utility for agent-aware power & lid-close management on Windows and macOS"`.
- Add `"macos-private-api"` to `tauri` features:
  ```toml
  tauri = { version = "2", features = ["tray-icon", "image-png", "macos-private-api"] }
  ```
- Add macOS target dependency section:
  ```toml
  [target.'cfg(target_os = "macos")'.dependencies]
  libc = "0.2"
  ```

- [ ] **Step 2: Create `src-tauri/src/power/windows.rs`**

Create `src-tauri/src/power/windows.rs` containing the existing Windows-only power code (`read_system_power_info`, `set_system_keep_awake`, `trigger_system_sleep`, `run_powercfg`, `snapshot_lid_action`, `apply_lid_actions`) plus `is_closed_lid_authorized() -> true` and no-op `authorize_closed_lid()` / `revoke_closed_lid()`:

```rust
use super::powercfg_parse::{parse_active_scheme_guid, parse_lid_action_values};
use super::{LidActionSnapshot, PowerSource, SystemPowerInfo};
use std::os::windows::process::CommandExt;
use std::process::Command;

const CREATE_NO_WINDOW: u32 = 0x08000000;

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

pub fn set_system_keep_awake(keep_awake: bool) {
    use std::sync::atomic::{AtomicI8, Ordering};
    use windows_sys::Win32::System::Power::{
        SetThreadExecutionState, ES_CONTINUOUS, ES_SYSTEM_REQUIRED,
    };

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

pub fn trigger_system_sleep() -> Result<(), String> {
    use windows_sys::Win32::System::Power::SetSuspendState;
    set_system_keep_awake(false);
    let ok = unsafe { SetSuspendState(0, 0, 0) };
    if ok != 0 {
        Ok(())
    } else {
        Err("SetSuspendState failed".to_string())
    }
}

fn run_powercfg(args: &[&str]) -> Result<String, String> {
    let mut cmd = Command::new("powercfg");
    cmd.args(args);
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

pub fn is_closed_lid_authorized() -> bool {
    true
}

pub fn authorize_closed_lid() -> Result<(), String> {
    Ok(())
}

pub fn revoke_closed_lid() -> Result<(), String> {
    Ok(())
}
```

- [ ] **Step 3: Create `src-tauri/src/power/macos.rs` with IOKit/CoreFoundation FFI, `pmset`, and scoped `sudoers.d` helpers**

Create `src-tauri/src/power/macos.rs`:

```rust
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
    let ptr = unsafe { CFStringCreateWithCString(std::ptr::null(), cstr.as_ptr(), K_CF_STRING_ENCODING_UTF8) };
    OwnedCf::new(ptr)
}

unsafe fn cf_to_string(val: CFTypeRef) -> Option<String> {
    if val.is_null() || CFGetTypeID(val) != CFStringGetTypeID() {
        return None;
    }
    let mut buf = [0 as c_char; 256];
    if CFStringGetCString(val, buf.as_mut_ptr(), buf.len() as CFIndex, K_CF_STRING_ENCODING_UTF8) != 0 {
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
    if CFNumberGetValue(val, K_CF_NUMBER_SINT64_TYPE, &mut out as *mut i64 as *mut c_void) != 0 {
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

fn read_user_idle_secs() -> u64 {
    let Ok(service_name) = CString::new("IOHIDSystem") else {
        return 0;
    };
    let Some(prop_key) = cf_string("HIDIdleTime") else {
        return 0;
    };

    unsafe {
        let matching = IOServiceMatching(service_name.as_ptr());
        if matching.is_null() {
            return 0;
        }
        let service = IOServiceGetMatchingService(0, matching);
        if service == 0 {
            return 0;
        }
        let prop = OwnedCf::new(IORegistryEntryCreateCFProperty(
            service,
            prop_key.as_ptr(),
            std::ptr::null(),
            0,
        ));
        let _ = IOObjectRelease(service);

        let Some(prop) = prop else {
            return 0;
        };
        match cf_to_i64(prop.as_ptr()) {
            Some(ns) if ns > 0 => (ns as u64) / 1_000_000_000,
            _ => 0,
        }
    }
}

pub fn is_lid_closed() -> bool {
    let Ok(service_name) = CString::new("IOPMrootDomain") else {
        return false;
    };
    let Some(prop_key) = cf_string("AppleClamshellState") else {
        return false;
    };

    unsafe {
        let matching = IOServiceMatching(service_name.as_ptr());
        if matching.is_null() {
            return false;
        }
        let service = IOServiceGetMatchingService(0, matching);
        if service == 0 {
            return false;
        }
        let prop = OwnedCf::new(IORegistryEntryCreateCFProperty(
            service,
            prop_key.as_ptr(),
            std::ptr::null(),
            0,
        ));
        let _ = IOObjectRelease(service);

        prop.and_then(|p| cf_to_bool(p.as_ptr())).unwrap_or(false)
    }
}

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
    Err(format!("Administrator authorization failed: {}", stderr.trim()))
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

/// Remove `/etc/sudoers.d/power-manger` via a single native macOS admin prompt.
pub fn revoke_closed_lid() -> Result<(), String> {
    let script = format!("/bin/rm -f '{SUDOERS_PATH}'");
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
}
```

- [ ] **Step 4: Update `src-tauri/src/power/mod.rs` to dispatch to `windows`, `macos`, or fallback stub**

Replace `src-tauri/src/power/mod.rs` with:

```rust
pub mod lid;
pub mod pmset_parse;
pub mod powercfg_parse;
pub mod sudoers;

#[cfg(windows)]
mod windows;

#[cfg(target_os = "macos")]
mod macos;

use serde::{Deserialize, Serialize};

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

pub fn set_system_keep_awake(keep_awake: bool) {
    #[cfg(windows)]
    windows::set_system_keep_awake(keep_awake);
    #[cfg(target_os = "macos")]
    macos::set_system_keep_awake(keep_awake);
    #[cfg(not(any(windows, target_os = "macos")))]
    let _ = keep_awake;
}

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

pub fn revoke_closed_lid() -> Result<(), String> {
    #[cfg(windows)]
    {
        windows::revoke_closed_lid()
    }
    #[cfg(target_os = "macos")]
    {
        macos::revoke_closed_lid()
    }
    #[cfg(not(any(windows, target_os = "macos")))]
    {
        Ok(())
    }
}
```

- [ ] **Step 5: Update `src-tauri/src/power/lid.rs` to query macOS IOKit clamshell state**

In `src-tauri/src/power/lid.rs`, update `is_lid_closed`:

```rust
    pub fn is_lid_closed(&self) -> bool {
        #[cfg(target_os = "macos")]
        {
            super::macos::is_lid_closed()
        }
        #[cfg(not(target_os = "macos"))]
        {
            self.lid_closed.load(Ordering::Relaxed)
        }
    }
```

- [ ] **Step 6: Run tests to verify macOS IOKit FFI compiles and smoke tests pass**

Run: `cargo test --manifest-path src-tauri/Cargo.toml`
Expected: PASS (all unit tests + `iokit_smoke_reads_power_lid_and_toggles_assertion` + `snapshot_reads_pmset_without_root` pass on macOS).

- [ ] **Step 7: Commit**

```bash
git add src-tauri/Cargo.toml src-tauri/src/power/mod.rs src-tauri/src/power/windows.rs src-tauri/src/power/macos.rs src-tauri/src/power/lid.rs
git commit -m "feat(power): split Windows backend and implement macOS IOKit + sudoers backend"
```

---

### Task 3: macOS Agent Detection & Hyphenated CLI Matching

**Files:**
- Modify: `src-tauri/src/agent/mod.rs:16-26,247-255,427-463`

**Interfaces:**
- Consumes: existing `AgentDetector`, `cmd_contains_token`, `match_target`.
- Produces: unchanged public API, expanded `IGNORED_IDLE_CHILDREN` and hyphenated CLI token matching (`claude-code` -> `claude`, `gemini-cli` -> `gemini`).

- [ ] **Step 1: Write failing tests for macOS Homebrew/npm CLI command lines in `src-tauri/src/agent/mod.rs`**

Add to `mod tests` in `src-tauri/src/agent/mod.rs`:

```rust
    #[test]
    fn matches_macos_homebrew_and_bare_binary_agents() {
        let targets = vec![
            "claude".to_string(),
            "codex".to_string(),
            "gemini".to_string(),
        ];
        assert_eq!(
            match_target(
                "node",
                "node /opt/homebrew/lib/node_modules/@anthropic-ai/claude-code/cli.js",
                &targets
            ),
            Some("claude".to_string())
        );
        assert_eq!(
            match_target(
                "node",
                "node /usr/local/lib/node_modules/@google/gemini-cli/dist/index.js",
                &targets
            ),
            Some("gemini".to_string())
        );
        assert_eq!(
            match_target("codex", "/opt/homebrew/bin/codex", &targets),
            Some("codex".to_string())
        );
        assert_eq!(
            match_target("node", "node /usr/local/bin/claudette.js", &targets),
            None
        );
    }
```

- [ ] **Step 2: Run test to verify it fails**

Run: `cargo test --manifest-path src-tauri/Cargo.toml matches_macos_homebrew_and_bare_binary_agents`
Expected: FAIL (`claude-code` does not match `"claude"`).

- [ ] **Step 3: Update `IGNORED_IDLE_CHILDREN` and `cmd_contains_token` in `src-tauri/src/agent/mod.rs`**

Update `IGNORED_IDLE_CHILDREN` (lines 16–26):
```rust
const IGNORED_IDLE_CHILDREN: &[&str] = &[
    "conhost",
    "openconsole",
    "cmd",
    "powershell",
    "pwsh",
    "bash",
    "sh",
    "zsh",
    "fish",
    "login",
    "osascript",
    "caffeinate",
    "wslhost",
];
```

Update `cmd_contains_token` (lines 247–255):
```rust
fn cmd_contains_token(cmd: &str, target: &str) -> bool {
    cmd.split(|c: char| {
        c.is_whitespace() || c == '/' || c == '\\' || c == '"' || c == '\'' || c == '@'
    })
    .any(|part| {
        let cleaned = part
            .trim_end_matches(".js")
            .trim_end_matches(".mjs")
            .trim_end_matches(".cmd");
        cleaned == target
            || (cleaned.starts_with(target) && cleaned.as_bytes().get(target.len()) == Some(&b'-'))
    })
}
```

- [ ] **Step 4: Run tests to verify pass**

Run: `cargo test --manifest-path src-tauri/Cargo.toml agent::tests`
Expected: PASS (all 3 agent tests pass).

- [ ] **Step 5: Commit**

```bash
git add src-tauri/src/agent/mod.rs
git commit -m "feat(agent): support macOS idle child shells and hyphenated CLI package paths"
```

---

### Task 4: RuntimeState Closed-Lid Gating, Failure Recovery & Config Compatibility

**Files:**
- Modify: `src-tauri/src/state.rs`

**Interfaces:**
- Consumes: `crate::power::{is_closed_lid_authorized, current_platform, apply_lid_actions, LidActionSnapshot, PowerSource, SystemPowerInfo, LID_ACTION_DO_NOTHING}`.
- Produces:
  - `AppConfig.macos_closed_lid_enabled: bool` (serde camelCase `macosClosedLidEnabled`, `#[serde(default)]`)
  - `EngineStatus.platform: String`, `EngineStatus.closed_lid_authorized: bool`
  - `RuntimeState.closed_lid_authorized: bool`, `RuntimeState.closed_lid_capable: bool`
  - `RuntimeState::refresh_closed_lid_capability(&mut self, authorized: bool)`
  - `RuntimeState::record_lid_write_failure(&mut self, attempted_override: bool)`
  - Updated `RuntimeState::needs_lid_snapshot(&self, should_override: bool) -> bool` and `plan_lid_sync(&self, should_override: bool, current_source: PowerSource) -> LidWriteOp`

- [ ] **Step 1: Write failing tests in `src-tauri/src/state.rs` for legacy config, gating, and failed override/restore**

Add to `mod tests` in `src-tauri/src/state.rs`:

```rust
    #[test]
    fn legacy_config_without_macos_closed_lid_deserializes_with_false_default() {
        let legacy_json = r#"{
            "acMode": "agent_aware",
            "dcMode": "default",
            "gracePeriodSecs": 60,
            "batterySafetyFloor": 15,
            "agentTargets": ["claude"],
            "hookPort": 47831,
            "trayVisible": true,
            "language": "en",
            "lidSnapshot": null
        }"#;
        let cfg: AppConfig = serde_json::from_str(legacy_json).expect("legacy config should parse");
        assert!(!cfg.macos_closed_lid_enabled);
    }

    #[test]
    fn closed_lid_incapable_blocks_overrides_but_still_restores_active_override() {
        let mut st = RuntimeState::new();
        st.closed_lid_capable = false;
        st.config.lid_snapshot = None;

        assert!(!st.needs_lid_snapshot(true));
        assert_eq!(st.plan_lid_sync(true, PowerSource::Ac), LidWriteOp::None);

        st.config.lid_snapshot = Some(LidActionSnapshot {
            scheme_guid: "macos-pmset".into(),
            original_ac: 1,
            original_dc: 1,
        });
        st.lid_override_source = Some(PowerSource::Ac);
        assert_eq!(
            st.plan_lid_sync(true, PowerSource::Ac),
            LidWriteOp::Apply {
                ac: 1,
                dc: 1,
                override_source: None
            }
        );
    }

    #[test]
    fn record_lid_write_failure_distinguishes_override_and_restore_and_preserves_retry() {
        let mut st = RuntimeState::new();
        st.closed_lid_authorized = true;
        st.closed_lid_capable = true;

        st.record_lid_write_failure(true);
        assert!(!st.closed_lid_authorized);
        assert!(!st.closed_lid_capable);
        assert_eq!(st.lid_override_source, None);
        assert_eq!(st.last_notice.as_deref(), Some("closed_lid_auth_required"));

        st.closed_lid_authorized = true;
        st.closed_lid_capable = true;
        st.lid_override_source = Some(PowerSource::Dc);
        st.record_lid_write_failure(false);
        assert!(!st.closed_lid_authorized);
        assert!(!st.closed_lid_capable);
        assert_eq!(st.lid_override_source, Some(PowerSource::Dc));
        assert_eq!(
            st.last_notice.as_deref(),
            Some("closed_lid_restore_failed")
        );
    }

    #[test]
    fn restore_plan_preserves_preexisting_disablesleep_snapshot() {
        let mut st = RuntimeState::new();
        st.closed_lid_capable = true;
        st.config.lid_snapshot = Some(LidActionSnapshot {
            scheme_guid: "macos-pmset".into(),
            original_ac: 0,
            original_dc: 0,
        });
        st.lid_override_source = Some(PowerSource::Ac);

        let op = st.plan_lid_sync(false, PowerSource::Ac);
        assert_eq!(
            op,
            LidWriteOp::Apply {
                ac: 0,
                dc: 0,
                override_source: None
            }
        );
    }
```

Also update the existing `plan_lid_sync_deduplicates_steady_state_writes` test to set `st.closed_lid_capable = true;` explicitly.

- [ ] **Step 2: Run test to verify it fails to compile**

Run: `cargo test --manifest-path src-tauri/Cargo.toml state::tests`
Expected: FAIL with missing fields/methods.

- [ ] **Step 3: Implement the state changes in `src-tauri/src/state.rs`**

Update `AppConfig`, `EngineStatus`, and `RuntimeState` in `src-tauri/src/state.rs`:

1. Add `#[serde(default)] pub macos_closed_lid_enabled: bool` to `AppConfig` (default `false`).
2. Add `pub platform: String` and `pub closed_lid_authorized: bool` to `EngineStatus`.
3. Add `pub closed_lid_authorized: bool` and `pub closed_lid_capable: bool` to `RuntimeState`, initialized in `RuntimeState::new()` via `crate::power::is_closed_lid_authorized()` and `compute_closed_lid_capable(&config, authorized)`.
4. Add `refresh_closed_lid_capability(&mut self, authorized: bool)` and `record_lid_write_failure(&mut self, attempted_override: bool)`:
```rust
    pub fn refresh_closed_lid_capability(&mut self, authorized: bool) {
        self.closed_lid_authorized = authorized;
        self.closed_lid_capable = compute_closed_lid_capable(&self.config, authorized);
    }

    pub fn record_lid_write_failure(&mut self, attempted_override: bool) {
        self.closed_lid_authorized = false;
        self.closed_lid_capable = false;
        self.last_notice = Some(if attempted_override {
            "closed_lid_auth_required".to_string()
        } else {
            "closed_lid_restore_failed".to_string()
        });
    }
```
```rust
fn compute_closed_lid_capable(config: &AppConfig, authorized: bool) -> bool {
    match crate::power::current_platform() {
        "windows" => true,
        "macos" => config.macos_closed_lid_enabled && authorized,
        _ => false,
    }
}
```
5. Update `plan_lid_sync` and `needs_lid_snapshot`:
```rust
    pub fn plan_lid_sync(
        &self,
        should_override: bool,
        current_source: PowerSource,
    ) -> LidWriteOp {
        let effective_override = should_override && self.closed_lid_capable;
        let desired_source = if effective_override {
            Some(current_source)
        } else {
            None
        };

        if self.lid_override_source == desired_source {
            return LidWriteOp::None;
        }

        let Some(snap) = &self.config.lid_snapshot else {
            return LidWriteOp::None;
        };

        let (ac, dc) = match desired_source {
            Some(PowerSource::Ac) => (LID_ACTION_DO_NOTHING, snap.original_dc),
            Some(PowerSource::Dc) => (snap.original_ac, LID_ACTION_DO_NOTHING),
            None => (snap.original_ac, snap.original_dc),
        };

        LidWriteOp::Apply {
            ac,
            dc,
            override_source: desired_source,
        }
    }

    pub fn needs_lid_snapshot(&self, should_override: bool) -> bool {
        should_override && self.closed_lid_capable && self.config.lid_snapshot.is_none()
    }
```

- [ ] **Step 4: Populate `platform` and `closed_lid_authorized` in `src-tauri/src/lib.rs` so the crate compiles**

Add `platform: power::current_platform().to_string(),` and `closed_lid_authorized: guard.closed_lid_authorized,` to the three `EngineStatus` literals in `src-tauri/src/lib.rs`.

- [ ] **Step 5: Run tests to verify all pass**

Run: `cargo test --manifest-path src-tauri/Cargo.toml`
Expected: PASS.

- [ ] **Step 6: Commit**

```bash
git add src-tauri/src/state.rs src-tauri/src/lib.rs
git commit -m "feat(state): add cached macOS closed-lid capability gating and failure recovery"
```

---

### Task 5: Tauri Commands, Background Engine & macOS Menu Bar / Tray Behavior

**Files:**
- Modify: `src-tauri/src/tray.rs`
- Modify: `src-tauri/src/lib.rs`

**Interfaces:**
- Consumes:
  - `power::{authorize_closed_lid, revoke_closed_lid, is_closed_lid_authorized, current_platform, apply_lid_actions, snapshot_lid_action}`
  - `state::{RuntimeState::refresh_closed_lid_capability, RuntimeState::record_lid_write_failure}`
- Produces:
  - Tauri commands: `authorize_macos_closed_lid() -> Result<EngineStatus, String>`, `revoke_macos_closed_lid() -> Result<EngineStatus, String>`
  - `SettingsPatch.macos_closed_lid_enabled: Option<bool>`
  - `tray::record_focus_loss_hide()` (300 ms debounce for macOS menu-bar icon clicks)
  - macOS `position_popover` (below top menu bar), `set_dock_visibility`, platform menu text, restore-failure tooltip alert

- [ ] **Step 1: Update `src-tauri/src/tray.rs` for macOS positioning, Dock visibility, click debounce, menu text, and restore-failure tooltip**

Update `src-tauri/src/tray.rs`:
1. Add focus-loss hide timestamp tracker:
```rust
use std::time::{Duration, Instant};

static LAST_FOCUS_HIDE: OnceLock<Mutex<Option<Instant>>> = OnceLock::new();

pub fn record_focus_loss_hide() {
    let lock = LAST_FOCUS_HIDE.get_or_init(|| Mutex::new(None));
    let mut guard = lock.lock().unwrap_or_else(|e| e.into_inner());
    *guard = Some(Instant::now());
}

fn hidden_by_focus_loss_recently() -> bool {
    let lock = LAST_FOCUS_HIDE.get_or_init(|| Mutex::new(None));
    let mut guard = lock.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(when) = *guard {
        if when.elapsed() < Duration::from_millis(300) {
            *guard = None;
            return true;
        }
    }
    false
}
```
2. In `setup_tray`, configure `.icon_as_template(false)` on macOS:
```rust
    let builder = TrayIconBuilder::with_id(TRAY_ID)
        .icon(icon)
        .tooltip(&format!("Power Manager v{APP_VERSION}"))
        .menu(&menu)
        .show_menu_on_left_click(false);

    #[cfg(target_os = "macos")]
    let builder = builder.icon_as_template(false);
```
3. In `build_tray_menu`, use platform-accurate default label (`"Mode: Default (Restore macOS)"` on macOS, `"Mode: Default (Restore Windows)"` otherwise).
4. In `update_tray_appearance`, if `status.last_notice.as_deref() == Some("closed_lid_restore_failed")`, set `state_label = "Warning: Restore Failed".to_string()`.
5. In `set_tray_visibility`, call `let _ = app.set_dock_visibility(!visible);` under `#[cfg(target_os = "macos")]`.
6. In `toggle_popover`, after the `is_visible()` hide check, add:
```rust
    #[cfg(target_os = "macos")]
    if click_pos.is_some() && hidden_by_focus_loss_recently() {
        return;
    }
```
7. In `position_popover`, anchor below the macOS top menu bar using monitor scale factor (`menu_bar_pad = (38.0 * scale) as i32`, `margin = (12.0 * scale) as i32`, clamped within monitor bounds) while keeping Windows bottom-taskbar positioning unchanged.

- [ ] **Step 2: Update `src-tauri/src/lib.rs` with macOS commands, settings patch, lid failure recording, startup dock visibility, and crash recovery**

Update `src-tauri/src/lib.rs`:
1. Import `authorize_closed_lid`, `is_closed_lid_authorized`, `revoke_closed_lid`, `current_platform` from `power`.
2. Add `pub macos_closed_lid_enabled: Option<bool>` to `SettingsPatch` and handle it in `update_settings` (updating `config.macos_closed_lid_enabled`, refreshing `closed_lid_capable`, and clearing `last_notice` when disabled).
3. Add async Tauri commands `authorize_macos_closed_lid` and `revoke_macos_closed_lid` (running blocking `osascript`/`sudo` calls via `tauri::async_runtime::spawn_blocking`) and register them in `tauri::generate_handler![...]`:
```rust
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
        return Err("Sudoers rule installed, but non-interactive sudo verification failed".to_string());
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

#[tauri::command]
async fn revoke_macos_closed_lid(
    app: AppHandle,
    shared: tauri::State<'_, SharedApp>,
) -> Result<EngineStatus, String> {
    let snap = {
        let guard = lock_state(&shared);
        guard.config.lid_snapshot.clone()
    };
    if let Some(snap) = snap {
        let _ = tauri::async_runtime::spawn_blocking(move || {
            apply_lid_actions(snap.original_ac, snap.original_dc)
        })
        .await;
    }

    tauri::async_runtime::spawn_blocking(revoke_closed_lid)
        .await
        .map_err(|e| format!("Revoke task failed: {e}"))??;

    let cfg_to_save = {
        let mut guard = lock_state(&shared);
        guard.config.macos_closed_lid_enabled = false;
        guard.config.lid_snapshot = None;
        guard.lid_override_source = None;
        guard.refresh_closed_lid_capability(false);
        guard.last_notice = None;
        guard.config.clone()
    };
    cfg_to_save.save()?;
    Ok(run_immediate_sync(&app))
}
```
4. In `execute_lid_sync_unlocked`, handle `apply_lid_actions` error on macOS by calling `guard.record_lid_write_failure(override_source.is_some());`.
5. In `setup()`:
   - On macOS, call `let _ = app.set_dock_visibility(!initial_tray_visible);`.
   - Update crash recovery to restore when `guard.config.lid_snapshot.is_some() && (mode_is_default || !guard.closed_lid_capable)`.
   - In `WindowEvent::Focused(false)`, call `tray::record_focus_loss_hide();` before `let _ = w.hide();`.

- [ ] **Step 3: Run tests & check compile**

Run: `cargo test --manifest-path src-tauri/Cargo.toml`
Expected: PASS with zero warnings.

- [ ] **Step 4: Commit**

```bash
git add src-tauri/src/tray.rs src-tauri/src/lib.rs
git commit -m "feat(macos): wire closed-lid commands, menu bar positioning, dock visibility, and click debounce"
```

---

### Task 6: Frontend Types, Platform-Aware i18n, and macOS Closed-Lid Override UI

**Files:**
- Modify: `src/types.ts`
- Modify: `src/i18n.ts`
- Modify: `src/App.tsx`

**Interfaces:**
- Consumes: Tauri commands `get_status`, `update_settings`, `authorize_macos_closed_lid`, `revoke_macos_closed_lid`; `EngineStatus` & `AppConfig` camelCase JSON from Rust.
- Produces:
  - `Platform = "windows" | "macos" | "other"`
  - `getStrings(lang: Lang, platform: Platform): Strings`
  - macOS Closed-Lid Override card in Settings + persistent notice alert banner for `closed_lid_restore_failed` / `closed_lid_auth_required`

- [ ] **Step 1: Update `src/types.ts`**

Add `export type Platform = "windows" | "macos" | "other";`, `macosClosedLidEnabled: boolean` on `AppConfig`, and `platform: Platform` + `closedLidAuthorized: boolean` on `EngineStatus`.

- [ ] **Step 2: Update `src/i18n.ts` with Closed-Lid strings, `macOverrides`, and `getStrings(lang, platform)`**

Add the new English and Korean keys (`closedLidLabel`, `closedLidDesc`, `closedLidHeatWarning`, `closedLidAuthorized`, `closedLidNeedsAuth`, `closedLidAuthorize`, `closedLidRevoke`, `noticeAuthRequired`, `noticeRestoreFailed`), define `Strings` + `macOverrides` (`tipDefault`, `tipTrayToggleOn`, `tipTrayToggleOff`, `statusDefault`, `trayIconLabel`, `trayIconDesc`, `autostartLabel`, `quitApp`), and export `getStrings(lang: Lang, platform: Platform): Strings`.

- [ ] **Step 3: Update `src/App.tsx`**

1. Switch to `getStrings(lang, status?.platform ?? "windows")`.
2. Add `closedLidBusy` state and `handleAuthorizeClosedLid`, `handleRevokeClosedLid`, `handleToggleClosedLid` handlers (ignoring `auth_cancelled` silently without error banner).
3. Render the amber persistent alert banner below `errorMsg` when `status.lastNotice === "closed_lid_restore_failed"` or `"closed_lid_auth_required"`.
4. In Settings → Toggles card, render the macOS-only **Closed-Lid Override** row with toggle switch, Authorized / Requires Admin Setup badge, Authorize / Revoke button, and heat-warning tooltip (`t.closedLidHeatWarning`).

- [ ] **Step 4: Run TypeScript typecheck and Vite production build**

Run: `pnpm typecheck && pnpm build`
Expected: PASS with zero errors.

- [ ] **Step 5: Commit**

```bash
git add src/types.ts src/i18n.ts src/App.tsx
git commit -m "feat(ui): add platform-aware EN/KO copy and macOS Closed-Lid Override settings UI"
```

---

### Task 7: macOS Icons, Tauri Bundle Config, Universal CI & Documentation

**Files:**
- Create: `src-tauri/icons/icon.icns`
- Create: `src-tauri/icons/128x128@2x.png`
- Modify: `src-tauri/tauri.conf.json`
- Modify: `.github/workflows/release.yml`
- Modify: `README.md`, `CONTEXT.md`, `PRODUCT.md`

**Interfaces:**
- Consumes: `src-tauri/icons/128x128.png` and `src-tauri/icons/32x32.png`.
- Produces: macOS `.icns` + retina PNG icons, cross-platform `tauri.conf.json`, dual-OS GitHub Actions release workflow publishing Windows `.exe`/`.msi` and macOS Universal `.dmg`, updated docs.

- [ ] **Step 1: Generate `src-tauri/icons/128x128@2x.png` and `src-tauri/icons/icon.icns` using `sips` + `iconutil`**

```bash
ICONSET=$(mktemp -d)/PowerManager.iconset
mkdir -p "$ICONSET"
sips -z 16 16     src-tauri/icons/128x128.png --out "$ICONSET/icon_16x16.png"
sips -z 32 32     src-tauri/icons/128x128.png --out "$ICONSET/icon_16x16@2x.png"
sips -z 32 32     src-tauri/icons/128x128.png --out "$ICONSET/icon_32x32.png"
sips -z 64 64     src-tauri/icons/128x128.png --out "$ICONSET/icon_32x32@2x.png"
sips -z 128 128   src-tauri/icons/128x128.png --out "$ICONSET/icon_128x128.png"
sips -z 256 256   src-tauri/icons/128x128.png --out "$ICONSET/icon_128x128@2x.png"
sips -z 256 256   src-tauri/icons/128x128.png --out "$ICONSET/icon_256x256.png"
sips -z 512 512   src-tauri/icons/128x128.png --out "$ICONSET/icon_256x256@2x.png"
sips -z 512 512   src-tauri/icons/128x128.png --out "$ICONSET/icon_512x512.png"
sips -z 1024 1024 src-tauri/icons/128x128.png --out "$ICONSET/icon_512x512@2x.png"
cp "$ICONSET/icon_128x128@2x.png" src-tauri/icons/128x128@2x.png
iconutil -c icns "$ICONSET" -o src-tauri/icons/icon.icns
rm -rf "$(dirname "$ICONSET")"
```

- [ ] **Step 2: Update `src-tauri/tauri.conf.json`**

Add `"macOSPrivateApi": true` under `"app"`, set `"targets": "all"`, add `"icons/128x128@2x.png"` and `"icons/icon.icns"` to `"bundle"."icon"`, and add `"macOS": { "minimumSystemVersion": "11.0", "signingIdentity": "-" }` under `"bundle"`.

- [ ] **Step 3: Update `.github/workflows/release.yml`**

Rename to `Release Desktop Installers`, keep `build-windows` (`--bundles nsis,msi`), and add `build-macos` (`runs-on: macos-latest`, `targets: aarch64-apple-darwin,x86_64-apple-darwin`, `args: --target universal-apple-darwin --bundles dmg`) uploading to the same release tag.

- [ ] **Step 4: Update `README.md`, `CONTEXT.md`, and `PRODUCT.md`**

Document Windows 11 + macOS (Apple Silicon & Intel, macOS 11.0+), Universal `.dmg`, macOS config path (`~/Library/Application Support/power-manger/config.json`), hybrid Closed-Lid Override setup/revoke/heat warning, unsigned first-launch note (`Right-click -> Open` or `xattr -cr "/Applications/Power Manager.app"`), and replace the outdated "macOS out of scope" sentence in `PRODUCT.md`.

- [ ] **Step 5: Commit**

```bash
git add src-tauri/icons/icon.icns src-tauri/icons/128x128@2x.png src-tauri/tauri.conf.json .github/workflows/release.yml README.md CONTEXT.md PRODUCT.md
git commit -m "chore(macos): add app icons, Universal DMG bundle config, CI job, and docs"
```

---

### Task 8: Cross-Architecture Verification (`x86_64` + `aarch64`) & Local macOS Smoke Verification

**Files:**
- None modified (verification gate).

**Interfaces:**
- Consumes: Complete codebase from Tasks 1–7.
- Produces: Verified test, typecheck, dual-arch compile, and Universal `.dmg` build results.

- [ ] **Step 1: Run full frontend and Rust test suites**

```bash
pnpm typecheck
pnpm build
cargo test --manifest-path src-tauri/Cargo.toml
```
Expected: All TypeScript checks, Vite build, and Rust tests PASS.

- [ ] **Step 2: Verify both Intel (`x86_64-apple-darwin`) and Apple Silicon (`aarch64-apple-darwin`) compile cleanly**

```bash
rustup target add aarch64-apple-darwin
cargo check --manifest-path src-tauri/Cargo.toml --target x86_64-apple-darwin
cargo check --manifest-path src-tauri/Cargo.toml --target aarch64-apple-darwin
```
Expected: Both targets compile with zero errors.

- [ ] **Step 3: Build Universal macOS `.dmg` locally**

```bash
pnpm tauri build --target universal-apple-darwin --bundles dmg
file "src-tauri/target/universal-apple-darwin/release/bundle/macos/Power Manager.app/Contents/MacOS/power-manger"
```
Expected: `file` reports a Mach-O universal binary with both `x86_64` and `arm64`, and a `.dmg` is produced under `src-tauri/target/universal-apple-darwin/release/bundle/dmg/`.

- [ ] **Step 4: Report live interactive smoke-test checklist**

Provide the interactive smoke checklist for verifying menu bar popover placement, tray click flicker debounce, `pmset -g assertions` Always-On/Default toggle, Dock visibility toggle, Closed-Lid Override Authorize/Restore/Revoke flow (and confirming `disablesleep` behavior on macOS 26.x), and Apple Silicon runtime testing before release.
