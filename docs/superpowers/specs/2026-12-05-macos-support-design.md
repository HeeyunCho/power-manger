# macOS (Intel & Apple Silicon) Support — Design Specification

**Date**: 2026-12-05
**Status**: Revised after review (rev 2)
**Scope**: Add native macOS support for Apple Silicon (`aarch64-apple-darwin`) and Intel (`x86_64-apple-darwin`) to `power-manger`, distributed as a single Universal `.dmg`, while preserving all existing Windows 11 behavior.

---

## 1. Goals & Non-Goals

### Goals
- Bring the core feature set to macOS:
  - Independent **AC** and **Battery** profiles (`Agent-Aware`, `Always-On`, `Default`).
  - Hybrid agent detection (`sysinfo` process-tree scan + localhost hook server on `127.0.0.1:47831`).
  - Auto-sleep after the grace period when the lid is closed or the user is idle.
  - Battery safety floor that forces sleep on battery in any non-Default mode.
  - Zero-prompt idle keep-awake via a native IOKit assertion (display still sleeps normally).
  - Optional, admin-authorized **Closed-Lid Override** (`pmset -a disablesleep`) for keeping a folded MacBook awake without an external display, with the user's **original** value snapshotted and restored on Default mode, sleep, quit, and crash recovery.
  - Menu bar popover, Dock visibility toggle, platform-aware EN/KO copy.
  - One Universal `.dmg` (ad-hoc signed) built in GitHub Actions alongside the Windows `.exe`/`.msi`.

### Non-Goals
- Apple Developer ID signing and notarization.
- Linux support.
- `SMAppService` / `SMJobBless` privileged helper (requires a signed build).

---

## 2. Architecture Overview

```mermaid
flowchart TD
    UI["React popover UI\n(platform-aware EN/KO, macOS Closed-Lid card)"]
    State["RuntimeState + background engine\n(state.rs, lib.rs)"]
    Tray["Tray / menu bar + popover positioning\n(tray.rs)"]
    Agent["Agent detector\n(sysinfo + hook server)"]
    PowerMod["Power facade\n(power/mod.rs)"]
    Parse["Platform-neutral parsers\n(power/powercfg_parse.rs, power/pmset_parse.rs)"]
    Win["Windows backend\n(power/windows.rs, power/lid.rs)"]
    Mac["macOS backend\n(power/macos.rs)\nIOKit FFI + scoped sudo pmset"]

    UI <--> State
    State <--> Tray
    State <--> Agent
    State --> PowerMod
    PowerMod -->|"cfg(windows)"| Win
    PowerMod -->|"cfg(target_os = macos)"| Mac
    Win --> Parse
    Mac --> Parse
```

---

## 3. Platform Power Subsystem (`src-tauri/src/power/`)

### 3.1 Shared facade (`power/mod.rs`)
Keeps the existing public types and functions so callers in `lib.rs` / `state.rs` change minimally:

- Types: `PowerSource`, `SystemPowerInfo`, `LidActionSnapshot`.
- `LID_ACTION_DO_NOTHING: u32 = 0` (meaning "stay awake on lid close" on both platforms).
- `current_platform() -> &'static str` → `"windows" | "macos" | "other"`.
- `read_system_power_info()`, `set_system_keep_awake(bool)`, `trigger_system_sleep()`.
- `snapshot_lid_action()`, `apply_lid_actions(ac, dc)`.
- `is_closed_lid_authorized() -> bool` (Windows: always `true`; macOS: see §4.3; other: `false`).
- `authorize_closed_lid()`, `revoke_closed_lid()` (Windows/other: `Ok(())` no-ops).
- A fallback stub module for other OSes, as today.

### 3.2 Platform-neutral parsers
Pure string parsers stay compiled and tested on **every** platform so the macOS CI job still runs them:

- `power/powercfg_parse.rs`: existing `parse_active_scheme_guid` and `parse_lid_action_values` plus their tests, moved without changes.
- `power/pmset_parse.rs`:
  - `parse_sleep_disabled(pmset_g_output) -> u32`: returns `1` if a `SleepDisabled 1` line is present, otherwise `0`. `pmset -g` leaves the line out when the value is 0.
  - `lid_pair_to_disablesleep(ac, dc) -> u32`: see §3.4.6.
- `power/sudoers.rs`: `validate_username(&str) -> bool` (`^[A-Za-z0-9._-]+$`, non-empty, no leading `-`) and `sudoers_rule(username) -> String`.

### 3.3 Windows backend (`power/windows.rs`, `power/lid.rs`)
- Move the existing Win32 calls (`GetSystemPowerStatus`, `GetLastInputInfo`, `SetThreadExecutionState`, `SetSuspendState`) and the `powercfg` runner into `power/windows.rs`. No behavior changes.
- `power/lid.rs` keeps the Win32 message-loop watcher behind `#[cfg(windows)]`. On macOS, `LidMonitor::is_lid_closed()` queries IOKit on demand (§3.4).

### 3.4 macOS backend (`power/macos.rs`)
Hand-written FFI against `IOKit` and `CoreFoundation` (`#[link(name = "...", kind = "framework")]`). No Obj-C crates, and it compiles the same for `x86_64` and `aarch64`.

1. **Power source and battery**: `IOPSCopyPowerSourcesInfo` → `IOPSCopyPowerSourcesList` → `IOPSGetPowerSourceDescription`. Read `Power Source State` (`"AC Power"` / `"Battery Power"`), `Current Capacity` / `Max Capacity` → percent clamped to `0..=100`, `Is Charging`, and `Type == "InternalBattery"`. Desktop Macs report `Ac`, `has_battery: false`, `battery_percent: None`.
2. **User idle time**: `IOServiceGetMatchingService("IOHIDSystem")` → `HIDIdleTime` (ns → s). No Accessibility or Input Monitoring permission needed.
3. **Keep-awake**: `IOPMAssertionCreateWithName("PreventUserIdleSystemSleep", kIOPMAssertionLevelOn, "Power Manager: agent running")`. The assertion ID is held in a `Mutex<Option<u32>>` and released with `IOPMAssertionRelease`. Repeat calls with the same desired state do nothing. macOS releases the assertion automatically if the process dies.
4. **Lid state**: `IORegistryEntryCreateCFProperty(IOPMrootDomain, "AppleClamshellState")` → `CFBoolean`. Returns `false` when the key is missing (desktop Macs). One registry lookup per 3s tick.
5. **Snapshot** (`snapshot_lid_action`): run `/usr/bin/pmset -g` (no root needed) → `parse_sleep_disabled`. The value is stored using the **shared lid-action encoding** (`0` = stay awake on lid close, `1` = sleep), so `state.rs` works the same on both platforms:
   - `SleepDisabled 1` (user already keeps the Mac awake) → `original_ac = original_dc = 0`
   - `SleepDisabled 0` / line absent (normal) → `original_ac = original_dc = 1`

   `scheme_guid = "macos-pmset"`. The snapshot is taken **before we change anything**.
6. **Apply** (`apply_lid_actions(ac, dc)`): `disablesleep` is one system-wide switch, so the pair maps to one value through `lid_pair_to_disablesleep(ac, dc) -> u32` in `pmset_parse.rs` (pure, unit-tested):
   - If `ac == LID_ACTION_DO_NOTHING || dc == LID_ACTION_DO_NOTHING` → `disablesleep 1`
   - otherwise → `disablesleep 0`

   Because the snapshot uses the same encoding, `apply_lid_actions(snap.original_ac, snap.original_dc)` restores the user's original value exactly: `(1,1)` → `0`, `(0,0)` → `1`. Runs `/usr/bin/sudo -n /usr/bin/pmset -a disablesleep {0|1}` and errors if sudo exits non-zero.
   This is safe because `plan_lid_sync` already re-plans on every power-source change, and it only emits a "stay awake" value for the source whose mode requires it.
7. **Trigger sleep**: release the assertion, then run `/usr/bin/pmset sleepnow` (no root). The caller must have restored `disablesleep` first (§4.4).

---

## 4. Hybrid Closed-Lid Override on macOS

### 4.1 Rationale
`PreventUserIdleSystemSleep` prevents idle sleep and works with Apple's clamshell mode (AC power + external display). A standalone MacBook still sleeps when folded unless `pmset -a disablesleep 1` is set, and that needs root.

> **Risk**: `disablesleep` (`SleepDisabled`) is an undocumented `pmset` key. Re-verify it on each major macOS release. It must be confirmed on macOS 26.x during the local smoke test (§8.3) before release.

### 4.2 Config and state machine (`state.rs`)
- `AppConfig`: add `#[serde(default)] macos_closed_lid_enabled: bool` (default `false`). Existing configs deserialize unchanged.
- `RuntimeState`: add `closed_lid_capable: bool`, **cached**:
  - Windows: always `true`.
  - macOS: `config.macos_closed_lid_enabled && is_closed_lid_authorized()`. Refreshed at startup, after authorize/revoke, and after any `apply_lid_actions` failure. **Never re-probed on the 3s tick**, so no extra processes.
- `plan_lid_sync(should_override, source)` treats `should_override && !self.closed_lid_capable` as `should_override = false`. When the closed-lid override isn't available, the engine still restores any active override, and `needs_lid_snapshot` returns `false`, so no `pmset` calls happen at all.
- `EngineStatus`: add `platform: String` and `closed_lid_authorized: bool`. `lid_override_active` keeps its current meaning.
- On an `apply_lid_actions` failure on macOS: mark `closed_lid_authorized = false` (so `closed_lid_capable` becomes `false`) and keep the IOKit assertion. Leave `lid_override_source` **unchanged**: a failed override never set it, and after a failed restore it stays set so the restore is retried on the next tick. Set `last_notice` to `"closed_lid_auth_required"` (the override failed) or `"closed_lid_restore_failed"` (the restore failed). On Windows, failures stay silent and change nothing, as today.

All of this gating logic lives in `RuntimeState` so it can be unit-tested without touching the OS.

### 4.3 One-time scoped `sudoers.d` authorization
- **Path**: `/etc/sudoers.d/power-manger` (no `.` in the filename, because `#includedir` skips such files).
- **Rule** (generated by `sudoers_rule`, after `validate_username` passes):
  ```sudoers
  # Managed by Power Manager (power-manger). Remove via Settings > Revoke.
  <username> ALL=(root) NOPASSWD: /usr/bin/pmset -a disablesleep 0, /usr/bin/pmset -a disablesleep 1
  ```
- **Username source**: `libc::getuid()` → `getpwuid` (not the `USER` env var), then validated.
- **Authorize** (`authorize_macos_closed_lid` command):
  1. The app writes the rule to a fresh `mktemp` file (mode `0600`).
  2. One native admin prompt runs, via `osascript -e 'do shell script "<script>" with administrator privileges'`, a script built only from fixed strings plus the validated temp path:
     `install -m 0440 -o root -g wheel <tmp> /etc/sudoers.d/power-manger && visudo -c || { rm -f /etc/sudoers.d/power-manger; exit 1; }`
     It validates the **whole** sudoers config (`visudo -c`), not just the new file. That covers the `#includedir` assumption and stops a bad file from breaking `sudo` system-wide.
  3. Delete the temp file. On success, set `macos_closed_lid_enabled = true`, refresh `closed_lid_capable`, save, and run `run_immediate_sync`.
  4. If the user cancels the dialog (osascript error `-128`), return the error key `auth_cancelled` (not a failure notice).
- **Authorization check** (`is_closed_lid_authorized`): `/etc/sudoers.d/power-manger` exists **and** `sudo -n -l /usr/bin/pmset -a disablesleep 0` exits `0`. Never prompts.
- **Revoke** (`revoke_macos_closed_lid` command):
  1. If a snapshot exists, restore it via `apply_lid_actions(snap.original_ac, snap.original_dc)` (best effort).
  2. One admin prompt runs `rm -f /etc/sudoers.d/power-manger`.
  3. Set `macos_closed_lid_enabled = false`, clear `lid_snapshot` and `lid_override_source`, refresh `closed_lid_capable`, save, and sync.

### 4.4 Never-strand safety
- **Snapshot before the first override**: the existing `needs_lid_snapshot` → `snapshot_lid_action` → persist flow runs **before** `disablesleep 1` is ever applied, so the user's real original value is on disk.
- **Restore on**: Default mode, Agent-Aware quiet-without-sleep, grace-period sleep, battery-floor sleep, `quit_app`, `RunEvent::Exit`, and startup crash recovery. Crash recovery runs when a snapshot exists and either the active mode is `Default` or `macos_closed_lid_enabled == false`.
- **Sleep ordering**: the engine already calls `execute_lid_sync_unlocked(false)` before `trigger_system_sleep()`. On macOS, if that restore **fails** while `disablesleep 1` is active, `pmset sleepnow` would be blocked. In that case the engine:
  1. still calls `trigger_system_sleep()` (it works if `disablesleep` was reset some other way),
  2. sets `last_notice = "closed_lid_restore_failed"`, which the UI shows as a persistent alert asking the user to re-authorize or run `sudo pmset -a disablesleep 0`,
  3. surfaces the notice in the tray tooltip.
- **Heat warning**: the Closed-Lid Override tooltip warns that a folded Mac with sleep disabled can overheat in a bag, and that the battery safety floor is the only automatic backstop.

---

## 5. Agent Detection (`agent/mod.rs`)
- `sysinfo` already supports macOS (process list, parent PIDs, CPU, command line).
- Add `"login"`, `"fish"`, `"osascript"`, `"caffeinate"` to `IGNORED_IDLE_CHILDREN`.
- Keep `.exe` stripping, which is harmless on macOS. Add tests for macOS command lines, e.g. `node /opt/homebrew/lib/node_modules/@anthropic-ai/claude-code/cli.js` → `claude`, and a bare `codex` binary.
- The hook server and `scripts/install-claude-hooks.mjs` are unchanged.

---

## 6. Menu Bar, Windowing, UI & i18n

### 6.1 Tray and window (`tray.rs`, `lib.rs`)
- **Popover positioning** (`position_popover`):
  - macOS: place the popover **below** the menu bar: `target_y = mon_pos.y + (menu_bar_logical_px × scale_factor)`, with `menu_bar_logical_px = 38`. Center horizontally on `click_pos.x` (top-right when `None`), clamped to the monitor.
  - Windows: unchanged.
- **Dock visibility**: use `AppHandle::set_dock_visibility(bool)` (available in Tauri 2.11).
  - At startup and in `set_tray_visibility`: `tray_visible == true` → `set_dock_visibility(false)`; `false` → `set_dock_visibility(true)`, then show and focus the window.
  - `set_skip_taskbar` stays for Windows (it does nothing on macOS).
- **Tray click flicker**: clicking the menu-bar icon while the popover is open fires `Focused(false)` (hide) before the click handler (toggle → show). Fix: record the time of the last focus-loss hide, and have `toggle_popover` ignore a "show" that arrives within 300 ms of it.
- **Tray menu**: "Mode: Default (Restore Windows)" / "(Restore macOS)" chosen by `#[cfg]`.
- **Tray icon**: reuse the existing colored PNGs (`icon_as_template(false)`) so state colors stay visible in light and dark menu bars.
- **Autostart**: already set up with `MacosLauncher::LaunchAgent`. No change needed.

### 6.2 Tauri config (`tauri.conf.json`, `Cargo.toml`)
- `app.macOSPrivateApi: true` **and** `tauri = { features = [..., "macos-private-api"] }` in `Cargo.toml` (both required for `transparent: true` on macOS).
- `bundle.icon`: add `icons/128x128@2x.png` and `icons/icon.icns`.
- `bundle.targets: "all"`. CI picks bundles explicitly.
- `bundle.macOS.signingIdentity: "-"` (ad-hoc signature, so Apple Silicon doesn't report the app as "damaged").
- `bundle.macOS.minimumSystemVersion: "11.0"`.

### 6.3 UI & i18n (`src/types.ts`, `src/i18n.ts`, `src/App.tsx`)
- `types.ts`: add `platform: "windows" | "macos" | "other"`, `closedLidAuthorized: boolean` on `EngineStatus`, and `macosClosedLidEnabled: boolean` on `AppConfig`.
- `i18n.ts`: keep `translations` as the Windows/base strings. Add `macOverrides: { en: Partial<...>, ko: Partial<...> }`, and export `getStrings(lang, platform)` that merges `macOverrides[lang]` over the base when `platform === "macos"`.
  - Overridden keys: `tipDefault`, `statusDefault`, `quitApp` ("Windows" → "macOS"), `trayIconLabel`, `trayIconDesc`, `tipTrayToggleOn`, `tipTrayToggleOff` ("System Tray" / "taskbar" → "Menu Bar" / "Dock"), `autostartLabel` ("Launch at Login").
  - New keys in both languages: `closedLidLabel`, `closedLidDesc`, `closedLidHeatWarning`, `closedLidAuthorized`, `closedLidNeedsAuth`, `closedLidAuthorize`, `closedLidRevoke`, plus notices `closed_lid_auth_required`, `closed_lid_restore_failed`, `auth_cancelled`.
- `App.tsx`: use `getStrings(lang, status.platform)`. When `platform === "macos"`, Settings shows a **Closed-Lid Override** card: a toggle (turning it on while unauthorized calls `authorize_macos_closed_lid`), an authorization badge, a Revoke button, and a tooltip with the heat warning.

---

## 7. Universal Build & Release CI
- **Icons**: generate `icon.icns` and `128x128@2x.png` from the existing artwork (`sips` + `iconutil`) and commit them.
- **`.github/workflows/release.yml`** → rename to "Release Desktop Installers":
  - `build-windows` (`windows-latest`): unchanged (NSIS + MSI).
  - `build-macos` (`macos-latest`): `dtolnay/rust-toolchain@stable` with `targets: aarch64-apple-darwin,x86_64-apple-darwin`, then `pnpm build`, `cargo test`, and `tauri-apps/tauri-action@v0` with `args: --target universal-apple-darwin --bundles dmg`.
  - Both jobs upload to the same release tag.
- **Docs**: update `README.md`, `CONTEXT.md`, `PRODUCT.md`:
  - Windows 11 + macOS (Intel & Apple Silicon); Universal `.dmg`.
  - macOS config path `~/Library/Application Support/power-manger/config.json`.
  - Closed-Lid Override setup, revoke, and heat warning.
  - First launch of an unsigned build: right-click → Open, or `xattr -cr "/Applications/Power Manager.app"`.
  - Replace the "macOS out of scope" statement in `PRODUCT.md`.

---

## 8. Verification Plan
1. **Unit tests (`cargo test`, run on both CI OSes)**:
   - Existing `powercfg` parser, state, and agent tests still pass on macOS (the parsers are platform-neutral).
   - New tests: `parse_sleep_disabled` (line present / absent), `lid_pair_to_disablesleep` (override pairs → 1; snapshot `(1,1)` → 0 and `(0,0)` → 1), `validate_username` (accepts and rejects injection attempts), `sudoers_rule` format, `plan_lid_sync` with `closed_lid_capable = false` (no write, and restore still emitted when an override is active), macOS agent command-line matching.
2. **Frontend**: `pnpm typecheck` and `pnpm build` are clean.
3. **Local Mac (Intel, macOS 26.7.3)**:
   - `cargo check` / `cargo test` for `x86_64-apple-darwin`.
   - `rustup target add aarch64-apple-darwin`, then `cargo check --target aarch64-apple-darwin` (compile only).
   - Live smoke test (`cargo run` / `pnpm tauri dev`): real battery, AC/DC, lid, and idle values appear in the popover. The assertion shows in `pmset -g assertions` when Always-On is selected and disappears in Default.
   - Manual Closed-Lid flow: authorize → `pmset -g` shows `SleepDisabled 1` while Always-On → switch to Default restores the original → revoke removes `/etc/sudoers.d/power-manger`.
   - Tray click flicker test and Dock visibility toggle.
4. **Apple Silicon runtime**: can't run on this Intel Mac. Covered by the `macos-latest` (arm64) CI job's `cargo test`, plus a manual smoke test of the Universal `.dmg` on an Apple Silicon Mac before announcing the release.
