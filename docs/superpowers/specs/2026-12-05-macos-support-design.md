# macOS (Intel & Apple Silicon) Support — Design Specification

**Date**: 2026-12-05
**Status**: Approved for Spec Review
**Scope**: Add native macOS support for both Apple Silicon (`aarch64-apple-darwin`) and Intel (`x86_64-apple-darwin`) to `power-manger`, distributed as a Universal `.dmg`, while preserving all existing Windows 11 functionality.

---

## 1. Goals & Non-Goals

### Goals
- Bring full core functionality of `power-manger` to macOS (Intel and Apple Silicon):
  - Independent **With Power Adapter (AC)** and **Without Power Adapter (Battery)** profiles (`Agent-Aware`, `Always-On`, `Default`).
  - Hybrid agent detection (process-tree CPU/child-process scan via `sysinfo` + localhost HTTP hook server on `127.0.0.1:47831`).
  - Auto-sleep after configurable grace period when lid is closed or user is idle.
  - Battery safety floor that forces sleep on battery regardless of mode.
  - Zero-prompt idle keep-awake out of the box via native macOS IOKit assertions (display still turns off normally).
  - Optional admin-authorized **Closed-Lid Override** (`pmset -a disablesleep 1/0`) for keeping a folded MacBook awake without an external display, backed by a narrowly scoped `/etc/sudoers.d/power-manger` rule and guaranteed restore on Default mode, sleep, quit, or crash recovery.
  - Native macOS Menu Bar popover UI, Dock visibility toggle (`ActivationPolicy`), and platform-aware EN/KO copy.
  - Single Universal `.dmg` (`universal-apple-darwin`) built in GitHub Actions alongside Windows `.exe`/`.msi` installers.

### Non-Goals
- Apple Developer ID code signing and notarization (builds remain ad-hoc / unsigned for now).
- Linux support.
- `SMAppService` / `SMJobBless` XPC privileged daemon (incompatible with unsigned builds).

---

## 2. Architecture Overview

```mermaid
flowchart TD
    UI["React + TS Popover UI\n(Platform-aware EN/KO + macOS Closed-Lid Card)"]
    State["RuntimeState & Background Engine\n(src-tauri/src/state.rs, lib.rs)"]
    Tray["Tray / Menu Bar & Popover Positioning\n(src-tauri/src/tray.rs)"]
    Agent["Hybrid Agent Detector\n(sysinfo + HTTP Hook Server)"]
    PowerMod["Platform Power Facade\n(src-tauri/src/power/mod.rs)"]
    Win["Windows Backend\n(power/windows.rs + power/lid.rs)\nWin32 + powercfg"]
    Mac["macOS Backend\n(power/macos.rs)\nIOKit FFI + Optional sudoers pmset"]

    UI <--> State
    State <--> Tray
    State <--> Agent
    State --> PowerMod
    PowerMod -->|"cfg(windows)"| Win
    PowerMod -->|"cfg(target_os = macos)"| Mac
```

---

## 3. Platform Power Subsystem (`src-tauri/src/power/`)

Split `src-tauri/src/power/` into clean OS-specific modules behind a shared public facade in `power/mod.rs`:

### 3.1 Shared Facade (`src-tauri/src/power/mod.rs`)
Retains existing types and exports:
- `PowerSource` (`Ac`, `Dc`)
- `SystemPowerInfo { source, battery_percent, is_charging, has_battery, user_idle_secs }`
- `LidActionSnapshot { scheme_guid, original_ac, original_dc }`
- `current_platform() -> &'static str` (`"windows"`, `"macos"`, or `"other"`)
- `read_system_power_info() -> SystemPowerInfo`
- `set_system_keep_awake(keep_awake: bool)`
- `trigger_system_sleep() -> Result<(), String>`
- `snapshot_lid_action() -> Result<LidActionSnapshot, String>`
- `apply_lid_actions(ac_val: u32, dc_val: u32) -> Result<(), String>`
- `is_closed_lid_authorized() -> bool` (always `true` on Windows; checks scoped sudoers authorization on macOS)
- `authorize_closed_lid() -> Result<(), String>` (no-op `Ok(())` on Windows; runs one-time admin setup on macOS)
- `revoke_closed_lid() -> Result<(), String>` (no-op `Ok(())` on Windows; restores `disablesleep 0` and removes sudoers file on macOS)

### 3.2 Windows Backend (`src-tauri/src/power/windows.rs`, `src-tauri/src/power/lid.rs`)
- Moves existing Windows code (`GetSystemPowerStatus`, `GetLastInputInfo`, `SetThreadExecutionState`, `SetSuspendState`, `powercfg` snapshot/apply/parsers) into `power/windows.rs` with zero behavioral changes.
- Existing `power/lid.rs` Win32 message-loop watcher remains `#[cfg(windows)]`.

### 3.3 macOS Backend (`src-tauri/src/power/macos.rs`)
Links macOS system frameworks directly via `#[link(name = "IOKit", kind = "framework")]` and `#[link(name = "CoreFoundation", kind = "framework")]` (no heavy Obj-C/Swift crates; compiles identically on `aarch64-apple-darwin` and `x86_64-apple-darwin`):

1. **Power Source & Battery (`read_system_power_info`)**:
   - Uses `IOPSCopyPowerSourcesInfo`, `IOPSCopyPowerSourcesList`, and `IOPSGetPowerSourceDescription`.
   - Reads `Power Source State` (`"AC Power"` vs `"Battery Power"`), `Current Capacity` / `Max Capacity` (normalized to `0..=100`), `Is Charging`, and `Type` (`"InternalBattery"`).
   - Desktop Macs (Mac Mini, Mac Studio, iMac) with no internal battery report `PowerSource::Ac`, `has_battery: false`, `battery_percent: None`, `is_charging: false`.
2. **User Idle Time (`read_user_idle_secs`)**:
   - Queries `IOServiceGetMatchingService("IOHIDSystem")` → `IORegistryEntryCreateCFProperty("HIDIdleTime")` (CFNumber `i64` nanoseconds → seconds).
   - Requires **zero** Accessibility or Input Monitoring permissions.
3. **Keep-Awake Assertion (`set_system_keep_awake`)**:
   - Uses `IOPMAssertionCreateWithName` with type `PreventUserIdleSystemSleep` (`kIOPMAssertionTypePreventUserIdleSystemSleep`) and level `kIOPMAssertionLevelOn` (255).
   - Allows the display to sleep normally while keeping CPU, network, and coding agents active.
   - Tracks the active `IOPMAssertionID` in an `AtomicU32` (plus an `AtomicBool` active flag) to deduplicate redundant calls and release via `IOPMAssertionRelease` when disabled.
   - macOS automatically releases the assertion if the process exits unexpectedly.
4. **Lid / Clamshell State (`LidMonitor` on macOS)**:
   - Queries `IOPMrootDomain` via `IORegistryEntryCreateCFProperty("AppleClamshellState")` (`CFBoolean`).
   - Returns `false` on desktop Macs where `AppleClamshellState` is absent.
   - Queried on demand in `LidMonitor::is_lid_closed()` (fast single IORegistry lookup; no background thread or hidden window needed).
5. **Trigger Sleep (`trigger_system_sleep`)**:
   - Releases the keep-awake assertion first (`set_system_keep_awake(false)`).
   - Executes `/usr/bin/pmset sleepnow` (requires no root privileges).

---

## 4. Hybrid Closed-Lid Override & Safety on macOS

### 4.1 Why Hybrid?
On macOS, `PreventUserIdleSystemSleep` prevents idle sleep (and supports Apple's native Clamshell mode when AC power + an external display are connected), but folding a standalone MacBook triggers clamshell sleep unless `pmset -a disablesleep 1` is active (which requires root).

### 4.2 Config & State Machine Changes (`src-tauri/src/state.rs`, `src-tauri/src/lib.rs`)
- **`AppConfig`**:
  - Add `#[serde(default)] pub macos_closed_lid_enabled: bool` (default `false`). Existing Windows `config.json` files deserialize cleanly without migration.
- **`EngineStatus`**:
  - Add `pub platform: String` (`"windows" | "macos" | "other"`).
  - Add `pub closed_lid_authorized: bool`.
- **Policy Evaluation & Sync**:
  - `RuntimeState::evaluate_tick` continues to emit `override_lid_do_nothing: bool` identically on all platforms.
  - In `execute_lid_sync_unlocked`:
    - On **Windows**: behavior is unchanged (`powercfg` snapshot + apply).
    - On **macOS**: only override lid sleep when `should_override && config.macos_closed_lid_enabled && is_closed_lid_authorized()`. When restoring (`!should_override` or toggle turned off), if `lid_override_source.is_some()` or a macOS `lid_snapshot` exists, run `apply_lid_actions(1, 1)` (which executes `sudo -n /usr/bin/pmset -a disablesleep 0`).
  - If `apply_lid_actions` fails on macOS (for example, the sudoers file was manually deleted), clear `lid_override_source`, keep the IOKit assertion active, and set `last_notice = Some("closed_lid_auth_required".to_string())`.

### 4.3 Scoped One-Time `sudoers.d` Authorization
- **File path**: `/etc/sudoers.d/power-manger`
- **Content** (strictly limited to the current username and two exact commands):
  ```sudoers
  # Managed by Power Manager (power-manger)
  <username> ALL=(root) NOPASSWD: /usr/bin/pmset -a disablesleep 0, /usr/bin/pmset -a disablesleep 1
  ```
- **Username validation**: Current username is read via `whoami` / `USER` and strictly validated against `^[a-zA-Z0-9._-]+$` before constructing the sudoers line to prevent shell/sudoers injection.
- **Authorization flow (`authorize_macos_closed_lid` Tauri command)**:
  1. Writes the generated rule to a temporary file, validates syntax with `visudo -cf <tmp>`, copies to `/etc/sudoers.d/power-manger` with `chown root:wheel` and `chmod 0440`, and re-validates with `visudo -cf /etc/sudoers.d/power-manger` — all inside a single native macOS admin dialog (`osascript -e 'do shell script "..." with administrator privileges'`).
  2. If validation fails, the temporary/target file is removed before returning an error.
  3. On success, sets `config.macos_closed_lid_enabled = true`, saves config, and triggers `run_immediate_sync`.
- **Authorization check (`is_closed_lid_authorized`)**:
  - Non-interactive check: verifies `/etc/sudoers.d/power-manger` exists and `sudo -n -l /usr/bin/pmset -a disablesleep 0` exits with status `0` (cached for a few seconds or refreshed on command/startup so it adds zero overhead to the 3s loop).
- **Revoke flow (`revoke_macos_closed_lid` Tauri command)**:
  1. Restores `pmset -a disablesleep 0` via `sudo -n` (best-effort) or inside the admin script.
  2. Removes `/etc/sudoers.d/power-manger` via a single native admin prompt.
  3. Sets `config.macos_closed_lid_enabled = false`, clears `lid_snapshot` and `lid_override_source`, saves config, and syncs.

### 4.4 Crash Recovery & Exit Safety
- Before setting `disablesleep 1`, persist `LidActionSnapshot { scheme_guid: "macos-pmset", original_ac: 1, original_dc: 1 }` in `config.json`.
- On `Default` mode, grace-period sleep, battery-floor sleep, `quit_app`, and `RunEvent::Exit`: always restore `disablesleep 0` and release the IOKit assertion.
- On startup crash recovery: if `config.lid_snapshot` is present and active mode is `Default` (or `macos_closed_lid_enabled` is `false`), restore `disablesleep 0` immediately.

---

## 5. Agent Detection on macOS (`src-tauri/src/agent/mod.rs`)

- `sysinfo` already supports macOS process enumeration, parent PIDs, CPU usage, and command-line arguments.
- Add macOS shell/helper process names to `IGNORED_IDLE_CHILDREN`: `"login"`, `"fish"`, `"osascript"`, `"caffeinate"`.
- Ensure process-name normalization handles both Windows `.exe` suffixes and macOS binary names cleanly (e.g., `claude`, `codex`, `gemini`, `agy`, `antigravity`, `opencode`, plus `node`/`bun`/`deno`/`python3` wrappers).
- Localhost HTTP hook server (`127.0.0.1:47831`) and `scripts/install-claude-hooks.mjs` work identically on macOS.

---

## 6. macOS Menu Bar, Windowing & UI/i18n

### 6.1 Menu Bar & Dock (`src-tauri/src/tray.rs`, `src-tauri/src/lib.rs`, `src-tauri/tauri.conf.json`)
- **Popover Positioning (`position_popover`)**:
  - On **macOS** (`#[cfg(target_os = "macos")]`): position the popover directly **below** the top menu bar, horizontally centered on `click_pos.x` (or top-right if `click_pos` is `None`), clamped within the active monitor's bounds (`target_y = mon_pos.y + menu_bar_pad`, where `menu_bar_pad` accounts for scale factor / menu bar height ~32–38 logical px).
  - On **Windows**: retain existing bottom-taskbar positioning unchanged.
- **Activation Policy / Dock Visibility**:
  - On macOS startup and whenever `set_tray_visibility(app, visible)` is called:
    - `visible == true`: `app.set_activation_policy(tauri::ActivationPolicy::Accessory)` (menu-bar-only, hidden from Dock).
    - `visible == false`: `app.set_activation_policy(tauri::ActivationPolicy::Regular)` + show & focus main window (appears in Dock so the app is never stranded).
- **Tray Menu**:
  - Use platform-neutral `"Mode: Default (Restore System)"` (or `"Restore macOS"` / `"Restore Windows"` via `#[cfg]`) instead of hardcoded `"Restore Windows"`.
- **Tauri Config (`src-tauri/tauri.conf.json`)**:
  - Add `"macOSPrivateApi": true` under `"app"` so transparent rounded popovers render properly on macOS.
  - Add `"icons/icon.icns"` and `"icons/128x128@2x.png"` to `bundle.icon`.
  - Keep `bundle.targets` compatible with both Windows (`nsis`, `msi`) and macOS (`dmg`, `app`) via `"all"` (or explicit CI `--bundles` flags).

### 6.2 Platform-Aware UI & Copy (`src/i18n.ts`, `src/types.ts`, `src/App.tsx`)
- Update `EngineStatus` and `AppConfig` TypeScript types in `src/types.ts` with `platform`, `closedLidAuthorized`, and `macosClosedLidEnabled`.
- In `src/i18n.ts`, replace hardcoded Windows references with platform-aware strings (selecting macOS vs Windows phrasing via `status.platform === "macos"`), covering both `en` and `ko`:
  - `tipDefault`, `statusDefault`, `quitApp` ("Windows" → "macOS" on macOS)
  - `trayIconLabel`, `trayIconDesc`, `tipTrayToggleOn`, `tipTrayToggleOff` ("System Tray" / "taskbar" → "Menu Bar" / "Dock" on macOS)
  - `autostartLabel` ("Run at Windows Startup" → "Launch at Login" on macOS)
  - New macOS Closed-Lid Override strings: title, description, authorized/not-authorized badges, Authorize/Revoke buttons, and `closed_lid_auth_required` notice.
- In `src/App.tsx` Settings view, render the **Closed-Lid Override** control only when `status.platform === "macos"`:
  - Toggle switch (if not yet authorized, toggling on prompts authorization via `invoke("authorize_macos_closed_lid")`).
  - When authorized, show an "Authorized" status indicator and a "Revoke" action (`invoke("revoke_macos_closed_lid")`).

---

## 7. Universal Build & Release CI (Intel + Apple Silicon)

- **Icons**: Generate `src-tauri/icons/icon.icns` (and `128x128@2x.png`) from the existing icon assets using `iconutil` / `sips` (or PNG resize script).
- **GitHub Actions (`.github/workflows/release.yml`)**:
  - Rename workflow to `Release Desktop Installers`.
  - Keep `build-windows` (`windows-latest`, builds NSIS `.exe` + `.msi`).
  - Add `build-macos` (`macos-latest`):
    - Installs both `aarch64-apple-darwin` and `x86_64-apple-darwin` Rust targets (`rustup target add aarch64-apple-darwin x86_64-apple-darwin`).
    - Runs `pnpm build` and `cargo test --manifest-path src-tauri/Cargo.toml`.
    - Builds a single Universal `.dmg` via `tauri-apps/tauri-action@v0` with `args: --target universal-apple-darwin --bundles dmg`.
  - Both jobs attach artifacts to the same GitHub Release tag (`v*.*.*`).
- **Documentation**: Update `README.md`, `CONTEXT.md`, and `PRODUCT.md` to reflect Windows 11 + macOS (Intel & Apple Silicon) support, the Universal `.dmg`, and the optional closed-lid setup.

---

## 8. Verification Plan

1. **Unit tests (`cargo test`)**:
   - Existing Windows parser & state-machine tests continue passing.
   - New unit tests for macOS sudoers rule generation & username validation, macOS closed-lid gating in `RuntimeState`, and macOS process matching in `agent/mod.rs`.
2. **TypeScript & frontend checks**:
   - `pnpm typecheck` and `pnpm build` pass cleanly with zero warnings/errors.
3. **macOS native compilation & smoke test (local Mac)**:
   - `cargo check --target aarch64-apple-darwin` and `cargo check --target x86_64-apple-darwin` (verifying both Apple Silicon and Intel compilation).
   - Live smoke test of `read_system_power_info()`, `LidMonitor::is_lid_closed()`, and `set_system_keep_awake(true/false)` on this Mac (verifying real IOKit calls and zero panics/leaks).
   - Optional Universal `.dmg` build test (`pnpm tauri build --target universal-apple-darwin --bundles dmg`) if both Rust targets are available locally.
