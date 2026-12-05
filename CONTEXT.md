# Power Manager (`power-manger`) — Domain Context

Lightweight Windows 11 and macOS (Apple Silicon & Intel, macOS 11.0+) laptop power-management utility built with Tauri v2 (Rust backend + React/TypeScript/Tailwind frontend). Designed for users running AI coding agents who want effortless control over lid-close and keep-awake behavior.

## Domain Glossary

| Term | Meaning |
| --- | --- |
| **Power Source** | Current electrical supply state of the laptop: `ac` (**Plugged In**) or `dc` (**On Battery**). Switching power source automatically activates that source's configured **Power Mode**. |
| **Power Mode** | Per-power-source behavior setting: `agent_aware`, `always_on`, or `default`. |
| **Agent-Aware Mode** | Keeps the system awake (including with the lid closed when closed-lid override is enabled) while at least one **Agent Session** is busy. Once all agents are quiet for the **Grace Period**, triggers system sleep if the lid is closed or the user is idle. |
| **Always-On Mode** | Keeps the system awake (including with the lid closed when closed-lid override is enabled) regardless of agent activity, subject only to the **Battery Safety Floor**. |
| **Default Mode** | Restores the user's **Original Lid Action** snapshot and releases execution-state / IOKit keep-awake locks. |
| **Original Lid Action** | The OS lid-sleep setting recorded before `power-manger` overrides it to `Do Nothing (0)`: Windows AC/DC `LIDACTION` (`powercfg /qh`), or macOS `pmset` `SleepDisabled` (`disablesleep`). Persisted to disk so clean exit or crash recovery never strands the laptop in "never sleep on lid close". |
| **Closed-Lid Override (macOS)** | Hybrid macOS opt-in in Settings. By default, macOS runs zero-prompt idle keep-awake (`IOPMAssertionCreateWithName` with `PreventUserIdleSystemSleep`; AC + external-display clamshell mode works natively). Enabling **Closed-Lid Override** installs a strictly scoped `/etc/sudoers.d/power-manger` rule permitting only non-interactive `/usr/bin/pmset -a disablesleep 0` and `1` (with one-click **Revoke** and a bag/overheating warning). |
| **Agent Session** | Either a detected busy process tree matching a configured **Agent Target** (CPU / child-process activity) or an explicit active session registered via the local **Hook Server**. |
| **Grace Period** | Configurable cooldown (default `60s`) after all agent sessions become quiet before auto-sleeping in Agent-Aware mode. |
| **Battery Safety Floor** | Configurable battery percentage (default `15%`) below which the app forces sleep on DC power even in Agent-Aware or Always-On mode. |
| **Tray Visibility** | Toggleable system tray / menu bar icon. When visible, the icon reflects ON (awake) vs OFF (default) and opens the compact popover; when hidden, the app stays accessible as a normal taskbar / Dock window. |

## Architecture Overview

- `src-tauri/src/power/`: Cross-platform power abstraction (`mod.rs`, `lid.rs`), Windows backend (`windows.rs` + `powercfg_parse.rs` for `powrprof.dll`, `powercfg`, `SetThreadExecutionState`, `GetSystemPowerStatus`, `GetLastInputInfo`, `SetSuspendState`), and macOS backend (`macos.rs` + `pmset_parse.rs` + `sudoers.rs` for IOKit `PreventUserIdleSystemSleep`, `IOService` / `IOPSCopyPowerSourcesInfo` / `HIDIdleTime`, `pmset -a disablesleep`, and `/etc/sudoers.d/power-manger` lifecycle).
- `src-tauri/src/agent/`: Hybrid agent detector (process-tree activity monitor using `sysinfo` + local HTTP hook server on `127.0.0.1:47831` for explicit start/stop signals).
- `src-tauri/src/state.rs`: Central state machine coordinating power source, active mode, cached macOS closed-lid capability gating, grace-period countdown, battery safety floor, and config persistence (`%APPDATA%\power-manger\config.json` on Windows, `~/Library/Application Support/power-manger/config.json` on macOS).
- `src-tauri/src/tray.rs`: System tray / menu bar icon (dynamic ON/OFF/Agent icons), right-click menu, macOS menu bar & Windows taskbar popover positioning, and Dock activation-policy toggling.
- `src/`: React + TypeScript + Tailwind v4 compact popover UI with platform-aware copy, macOS Closed-Lid Override settings, tooltips, EN/KO i18n, and OS theme support.
