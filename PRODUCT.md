# Product

<!-- impeccable:product-schema 1 -->

## Platform

web

## Users

Windows 11 and macOS (Apple Silicon & Intel, macOS 11.0+) laptop developers who run autonomous or long-running AI coding agents (such as Claude Code, Antigravity, Codex, OpenCode, and Gemini CLI) and need to fold their laptop lid or walk away without interrupting active agent tasks — while still expecting the laptop to sleep safely once those tasks finish.

## Product Purpose

Provide effortless, trustworthy, zero-friction control over laptop keep-awake and lid-close behavior on Windows 11 and macOS, split cleanly between **With Power Adapter (AC)** and **Without Power Adapter (Battery)** states. Success means a developer can step away or fold their laptop mid-agent-run with complete confidence that:
1. Active agent tasks will finish uninterrupted.
2. The laptop will automatically enter sleep once tasks complete (when the lid is closed or the user is idle).
3. OS power and lid-close settings are never left corrupted or stranded.

## Positioning

Unlike generic "keep-awake / caffeine" utilities (such as PowerToys Awake or Amphetamine) that stay awake blindly until manually turned off or until a fixed timer expires, `power-manger` combines **independent AC/Battery profiles**, **lid-close sleep override with automatic snapshot/restore**, and **hybrid agent-activity detection** (process-tree CPU/child-process monitoring plus an optional localhost HTTP hook server) so idle CLI prompts do not block sleep and completed tasks automatically return the laptop to sleep.

## Operating Context

- Lives in the Windows 11 system tray or macOS menu bar (or taskbar / Dock window when the tray icon is toggled off), opened on demand as a compact popover or controlled via right-click menu.
- Runs continuously in the background with minimal CPU and memory overhead alongside developer terminals, IDEs, and coding agents.
- Distributed as a free, open-source cross-platform desktop utility for **Windows 11** and **macOS (Apple Silicon & Intel, macOS 11.0+)** via GitHub Releases (Windows `.exe` NSIS & `.msi` installers, and macOS Universal `.dmg` built with `--target universal-apple-darwin --bundles dmg`; unsigned macOS builds launch via `Right-click -> Open` or `xattr -cr "/Applications/Power Manager.app"`), with local-only JSON configuration (`%APPDATA%\power-manger\config.json` on Windows, `~/Library/Application Support/power-manger/config.json` on macOS), zero accounts, and zero telemetry.
- Optional integration with agent lifecycle hooks via `http://127.0.0.1:47831/agent/start` and `/agent/end`.

## Capabilities and Constraints

- **Three modes per power source (AC and Battery)**:
  - **Agent-Aware**: Keep system awake (with lid-close override when enabled) while at least one watched agent is busy; after a configurable grace period (default `60s`) of quiet, sleep automatically if the lid is closed or the user is idle.
  - **Always-On**: Keep system awake (with lid-close override when enabled) regardless of agent activity.
  - **Default**: Restore original OS lid-action / `disablesleep` snapshot and release keep-awake lock.
- **macOS Hybrid Closed-Lid Override**:
  - **Zero-prompt default**: Keeps the Mac awake via IOKit `PreventUserIdleSystemSleep` (and native AC + external-display clamshell mode) with zero admin prompts.
  - **Optional Closed-Lid Override**: Users can opt in via Settings to install a strictly scoped `/etc/sudoers.d/power-manger` rule allowing non-interactive `pmset -a disablesleep 0/1`, with one-click **Revoke**, automatic snapshot/restore, and an explicit overheating warning against placing a folded MacBook in a bag.
- **Display behavior**: Always allow the display to turn off normally while keeping the system awake (`ES_SYSTEM_REQUIRED` on Windows, `PreventUserIdleSystemSleep` on macOS).
- **Safety guardrails**: Configurable battery safety floor (default `15%`) that forces sleep on battery; persisted original Windows `LIDACTION` / macOS `disablesleep` snapshot restored on Default mode, clean exit, and crash recovery.
- **Platform scope**: Targets **Windows 10/11** (`powrprof` / `powercfg /qh`, `SetThreadExecutionState`, `GUID_LIDSWITCH_STATE_CHANGE`, `SetSuspendState`) and **macOS 11.0+** on Apple Silicon & Intel (`IOKit`, `pmset -a disablesleep`, scoped `/etc/sudoers.d/power-manger`). Linux support is explicitly out of scope.
- **Tray icon visibility toggle**: Tray / menu bar icon visually reflects active/default state and can be toggled ON/OFF (falling back to a normal taskbar / Dock window when hidden so the running app is never stranded).
- **Versioning**: Single-command version bump (`pnpm bump`) synced across `package.json`, `src-tauri/tauri.conf.json`, and `src-tauri/Cargo.toml`, surfaced in the tray tooltip, right-click menu header, and Settings view.

## Brand Commitments

- **Product name**: Power Manager (`power-manger`).
- **Voice**: Direct, concise, technical-clear — controls name their exact action; tooltips explain behavior and safety guardrails without fluff.
- **No external dependencies or cloud accounts**: 100% local-first, privacy-preserving utility.

## Evidence on Hand

- Working Tauri v2 desktop application (`src-tauri/`, `src/`) supporting Windows 11 and macOS (Apple Silicon & Intel, macOS 11.0+), Rust unit test suite, and GitHub Releases publishing Windows NSIS `.exe` / `.msi` and macOS Universal `.dmg` installers.
- Domain glossary in `CONTEXT.md` and user documentation with UI preview screenshot in `README.md` (`docs/assets/popover-preview.png`).
- **Absences not to fabricate**: No third-party user testimonials, press quotes, download counters, or battery-life benchmark claims exist yet.

## Product Principles

1. **Never strand the laptop**: Original OS lid-close and sleep settings (`LIDACTION` on Windows, `pmset` `disablesleep` on macOS) must always be snapshotted and reliably restored on Default mode, exit, or crash recovery, and low battery must always win over keep-awake.
2. **Disappear into the task**: Near-zero idle CPU/memory footprint, instant single-click mode switching, and zero unnecessary prompts or popups.
3. **Distinguish working from waiting**: An open CLI prompt is not an active task; auto-sleep should trigger reliably once real agent work completes.
4. **Stay transparent**: Every mode, guardrail, and detected agent state should be immediately legible via live status and clear tooltips.

## Accessibility & Inclusion

- Bilingual **English (`en`)** and **Korean (`ko`)** interface with instant runtime switching.
- Full keyboard navigation (`Tab`, `Escape` to close/back, instant `:focus-visible` indicators) and proper ARIA roles (`radiogroup`, `radio`, `switch`, `alert`, `tooltip`).
- Automatic OS Light/Dark theme following system preference, WCAG AA contrast (`>= 4.5:1`), and `prefers-reduced-motion` support.
