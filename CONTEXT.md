# Power Manager (`power-manger`) — Domain Context

Lightweight Windows laptop power-management utility built with Tauri v2 (Rust backend + React/TypeScript/Tailwind frontend). Designed for users running AI coding agents who want effortless control over lid-close and keep-awake behavior.

## Domain Glossary

| Term | Meaning |
| --- | --- |
| **Power Source** | Current electrical supply state of the laptop: `ac` (**Plugged In**) or `dc` (**On Battery**). Switching power source automatically activates that source's configured **Power Mode**. |
| **Power Mode** | Per-power-source behavior setting: `agent_aware`, `always_on`, or `default`. |
| **Agent-Aware Mode** | Keeps the system awake (including with the lid closed) while at least one **Agent Session** is busy. Once all agents are quiet for the **Grace Period**, triggers system sleep if the lid is closed or the user is idle. |
| **Always-On Mode** | Keeps the system awake (including with the lid closed) regardless of agent activity, subject only to the **Battery Safety Floor**. |
| **Default Mode** | Restores the user's **Original Lid Action** snapshot and releases execution-state keep-awake locks. |
| **Original Lid Action** | The Windows `LIDACTION` value (AC and DC) recorded before `power-manger` overrides it to `Do Nothing (0)`. Persisted to disk so clean exit or crash recovery never strands the laptop in "never sleep on lid close". |
| **Agent Session** | Either a detected busy process tree matching a configured **Agent Target** (CPU / child-process activity) or an explicit active session registered via the local **Hook Server**. |
| **Grace Period** | Configurable cooldown (default `60s`) after all agent sessions become quiet before auto-sleeping in Agent-Aware mode. |
| **Battery Safety Floor** | Configurable battery percentage (default `15%`) below which the app forces sleep on DC power even in Agent-Aware or Always-On mode. |
| **Tray Visibility** | Toggleable system tray icon. When visible, the icon reflects ON (awake) vs OFF (default) and opens the compact popover; when hidden, the app stays accessible as a normal taskbar window. |

## Architecture Overview

- `src-tauri/src/power/`: Windows power integration (`powrprof.dll` / `powercfg`, `SetThreadExecutionState`, `GetSystemPowerStatus`, `GetLastInputInfo`, `SetSuspendState`, lid-state & AC/DC notifications, snapshot/restore).
- `src-tauri/src/agent/`: Hybrid agent detector (process-tree activity monitor using `sysinfo` + local HTTP hook server on `127.0.0.1` for explicit start/stop signals).
- `src-tauri/src/state.rs`: Central state machine coordinating power source, active mode, grace-period countdown, battery safety floor, and config persistence (`%APPDATA%\power-manger\config.json`).
- `src-tauri/src/tray.rs`: System tray icon (dynamic ON/OFF icons), right-click menu, and popover positioning.
- `src/`: React + TypeScript + Tailwind v4 compact Windows 11-style popover UI with tooltips, EN/KO i18n, and OS theme support.
