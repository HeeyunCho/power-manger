# Product

<!-- impeccable:product-schema 1 -->

## Platform

web

## Users

Windows 11 laptop developers who run autonomous or long-running AI coding agents (such as Claude Code, Antigravity, Codex, OpenCode, and Gemini CLI) and need to fold their laptop lid or walk away without interrupting active agent tasks — while still expecting the laptop to sleep safely once those tasks finish.

## Product Purpose

Provide effortless, trustworthy, zero-friction control over Windows laptop keep-awake and lid-close behavior, split cleanly between **With Power Adapter (AC)** and **Without Power Adapter (Battery)** states. Success means a developer can fold their laptop mid-agent-run with complete confidence that:
1. Active agent tasks will finish uninterrupted.
2. The laptop will automatically enter sleep once tasks complete (when the lid is closed or the user is idle).
3. Windows' original power and lid-close settings are never left corrupted or stranded.

## Positioning

Unlike generic "keep-awake / caffeine" utilities (such as PowerToys Awake) that stay awake blindly until manually turned off or until a fixed timer expires, `power-manger` combines **independent AC/Battery profiles**, **lid-close sleep override with automatic snapshot/restore**, and **hybrid agent-activity detection** (process-tree CPU/child-process monitoring plus an optional localhost HTTP hook server) so idle CLI prompts do not block sleep and completed tasks automatically return the laptop to sleep.

## Operating Context

- Lives in the Windows 11 system tray (or taskbar window when tray icon is toggled off), opened on demand as a compact popover or controlled via right-click tray menu.
- Runs continuously in the background with minimal CPU and memory overhead alongside developer terminals, IDEs, and coding agents.
- Distributed as a free, open-source Windows-only desktop utility via GitHub Releases (`.exe` NSIS and `.msi` installers), with local-only JSON configuration (`%APPDATA%\power-manger\config.json`), zero accounts, and zero telemetry.
- Optional integration with agent lifecycle hooks via `http://127.0.0.1:47831/agent/start` and `/agent/end`.

## Capabilities and Constraints

- **Three modes per power source (AC and Battery)**:
  - **Agent-Aware**: Keep system awake (lid closed = Do Nothing + `ES_SYSTEM_REQUIRED`) while at least one watched agent is busy; after a configurable grace period (default `60s`) of quiet, sleep automatically if the lid is closed or the user is idle.
  - **Always-On**: Keep system awake (lid closed = Do Nothing) regardless of agent activity.
  - **Default**: Restore original Windows `LIDACTION` snapshot and release keep-awake lock.
- **Display behavior**: Always allow the display to turn off normally while keeping the system awake.
- **Safety guardrails**: Configurable battery safety floor (default `15%`) that forces sleep on battery; persisted original `LIDACTION` snapshot restored on Default mode, clean exit, and crash recovery.
- **Windows-only scope**: Targets Windows 10/11 (`powrprof` / `powercfg /qh`, `SetThreadExecutionState`, `GUID_LIDSWITCH_STATE_CHANGE`, `SetSuspendState`). macOS/Linux support is explicitly out of scope.
- **Tray icon visibility toggle**: Tray icon visually reflects active/default state and can be toggled ON/OFF (falling back to a normal taskbar window when hidden so the running app is never stranded).
- **Versioning**: Single-command version bump (`pnpm bump`) synced across `package.json`, `src-tauri/tauri.conf.json`, and `src-tauri/Cargo.toml`, surfaced in the tray tooltip, right-click menu header, and Settings view.

## Brand Commitments

- **Product name**: Power Manager (`power-manger`).
- **Voice**: Direct, concise, technical-clear — controls name their exact action; tooltips explain behavior and safety guardrails without fluff.
- **No external dependencies or cloud accounts**: 100% local-first, privacy-preserving utility.

## Evidence on Hand

- Working Tauri v2 Windows application (`src-tauri/`, `src/`), 8 Rust unit tests, and published GitHub Release `v0.1.0` with NSIS `.exe` and `.msi` installers.
- Domain glossary in `CONTEXT.md` and user documentation with UI preview screenshot in `README.md` (`docs/assets/popover-preview.png`).
- **Absences not to fabricate**: No third-party user testimonials, press quotes, download counters, or battery-life benchmark claims exist yet.

## Product Principles

1. **Never strand the laptop**: Original Windows lid-close and sleep settings must always be snapshotted and reliably restored on Default mode, exit, or crash recovery, and low battery must always win over keep-awake.
2. **Disappear into the task**: Near-zero idle CPU/memory footprint, instant single-click mode switching, and zero unnecessary prompts or popups.
3. **Distinguish working from waiting**: An open CLI prompt is not an active task; auto-sleep should trigger reliably once real agent work completes.
4. **Stay transparent**: Every mode, guardrail, and detected agent state should be immediately legible via live status and clear tooltips.

## Accessibility & Inclusion

- Bilingual **English (`en`)** and **Korean (`ko`)** interface with instant runtime switching.
- Full keyboard navigation (`Tab`, `Escape` to close/back, instant `:focus-visible` indicators) and proper ARIA roles (`radiogroup`, `radio`, `switch`, `alert`, `tooltip`).
- Automatic Windows Light/Dark theme following OS preference, WCAG AA contrast (`>= 4.5:1`), and `prefers-reduced-motion` support.
