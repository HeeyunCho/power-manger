# Power Manager (`power-manger`)

A lightweight Windows 11 desktop utility for effortless power-plan, keep-awake, and lid-close management — built for laptop users running AI coding agents (`claude`, `agy`, `antigravity`, `codex`, `opencode`, `gemini`).

<p align="center">
  <img src="docs/assets/popover-preview.png" alt="Power Manager Popover UI" width="380" />
</p>

---

## Features

- **Independent AC & Battery Profiles**: Configure separate modes for **1. With Power Adapter (AC)** and **2. Without Power Adapter (Battery)** — automatically switches when you plug or unplug your charger.
- **Three Simple Modes** (with hover tooltips on every control):
  - **Agent-Aware**: Keeps your laptop awake even with the lid closed while an AI agent is actively running. Once all agents finish and stay quiet for the grace period (default `60s`), automatically puts the laptop to sleep (only if the lid is closed or you are idle).
  - **Always-On**: Keeps your laptop awake even with the lid closed, regardless of whether an agent is running.
  - **Default**: Restores your original Windows lid-close and sleep behavior.
- **Hybrid Agent Detection**:
  - **Activity-aware process monitor**: Detects direct executables and Node/Python-wrapped CLI agents (`claude`, `agy`, `antigravity`, `codex`, `opencode`, `gemini`, plus custom targets) and measures process-tree CPU / active child tasks so idle CLI prompts won't block sleep forever.
  - **Optional local HTTP hook server**: `POST http://127.0.0.1:47831/agent/start` and `/agent/end` for deterministic task start/completion signals.
- **Safety Guardrails**:
  - **Display sleeps normally**: Prevents system sleep (`ES_SYSTEM_REQUIRED`) while still allowing your screen to turn off to save power and protect OLED panels.
  - **Battery safety floor**: Forces sleep on battery if charge drops to or below your configured floor (default `15%`).
  - **Original lid-action snapshot & restore**: Snapshots your Windows AC/DC `LIDACTION` before overriding it, and restores it cleanly on Default mode, app exit, or crash recovery.
- **System Tray & Localization**:
  - Dynamic tray icon reflecting **Always-On** (green), **Agent-Aware** (sky-blue), and **Default** (muted gray), plus a one-click **Tray Icon ON/OFF** toggle (falls back to a taskbar window when hidden).
  - Instant **English / 한국어** toggle and automatic Windows Light/Dark theme support.
  - Optional **Run at Windows Startup** toggle and single-instance guard.

---

## Quick Start

### Install (Windows Production Installer)

Build or download the Windows installer (`.exe` NSIS or `.msi`) from `src-tauri/target/release/bundle/`:

```powershell
pnpm install
pnpm tauri build
```

Generated installers:
- `src-tauri/target/release/bundle/nsis/Power Manager_0.1.0_x64-setup.exe`
- `src-tauri/target/release/bundle/msi/Power Manager_0.1.0_x64_en-US.msi`

### Run in Development

```powershell
pnpm install
pnpm tauri dev
```

*(On Windows 11, newly launched tray icons appear in the `^` Show hidden icons overflow on the taskbar — drag the Power Manager icon onto your taskbar to pin it.)*

---

## Optional Agent Hook Integration

For 100% deterministic start/stop signals from agent hooks (e.g., Claude Code `UserPromptSubmit` / `Stop` hooks or scripts):

```powershell
# Signal an agent task started
Invoke-RestMethod -Method Post -Uri "http://127.0.0.1:47831/agent/start?id=session1&name=claude"

# Signal the agent task finished
Invoke-RestMethod -Method Post -Uri "http://127.0.0.1:47831/agent/end?id=session1"

# Check active hook sessions
Invoke-RestMethod -Uri "http://127.0.0.1:47831/status"
```

---

## Tech Stack

- **Backend**: Rust + [Tauri v2](https://v2.tauri.app/) (`windows-sys`, `sysinfo`, `tokio`)
- **Frontend**: React 19 + TypeScript + Tailwind CSS v4 + Lucide Icons

## Testing & Releases

```powershell
pnpm build
cargo test --manifest-path src-tauri/Cargo.toml

# Bump version across package.json, tauri.conf.json, and Cargo.toml:
pnpm bump patch        # 0.1.0 -> 0.1.1
pnpm bump minor --tag  # bump, commit, and tag v0.2.0 (triggers GitHub Release workflow)
```
