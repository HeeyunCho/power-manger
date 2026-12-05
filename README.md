# Power Manager (`power-manger`)

A lightweight, tactile desktop utility for **Windows 11** and **macOS (Apple Silicon & Intel, macOS 11.0+)** for effortless power-plan, keep-awake, and lid-close management — built for laptop users running AI coding agents (`claude`, `agy`, `antigravity`, `codex`, `opencode`, `gemini`).

<p align="center">
  <img src="docs/assets/popover-preview.png" alt="Power Manager Popover UI" width="420" />
</p>

---

## Features

- **Independent AC & Battery Profiles**: Configure separate modes for **01 · With Power Adapter (AC)** and **02 · Without Power Adapter (Battery)** — automatically switches whenever you plug or unplug your charger.
- **Three Tactile Modes** (with hover tooltips on every control):
  - **Agent-Aware**: Keeps your laptop awake even with the lid closed (when closed-lid override is enabled) while an AI agent is actively running. Once all agents finish and stay quiet for the grace period (default `60s`), automatically puts the laptop to sleep (only if the lid is closed or you are idle).
  - **Always-On**: Keeps your laptop awake even with the lid closed (when closed-lid override is enabled), regardless of whether an agent is running.
  - **Default**: Restores your original OS lid-close and sleep behavior.
- **macOS Hybrid Closed-Lid Override**:
  - **Zero-prompt idle keep-awake out of the box**: Uses IOKit `PreventUserIdleSystemSleep` so your Mac stays awake with the lid open (and in native AC + external-display clamshell mode) without any admin password.
  - **Optional Closed-Lid Override (Settings)**: Enable **Closed-Lid Override** in **Settings** to install a strictly scoped `/etc/sudoers.d/power-manger` rule allowing non-interactive `/usr/bin/pmset -a disablesleep 0` and `1` (with a one-click **Revoke** button). Only enable if you need to keep the Mac awake while folded without an external display — **do not place a MacBook in a bag or enclosed sleeve while Closed-Lid Override is active**, as it can overheat.
- **Hybrid Agent Detection**:
  - **Activity-aware process monitor**: Detects direct executables and Node/Python/Bun/Deno-wrapped CLI agents (`claude`, `agy`, `antigravity`, `codex`, `opencode`, `gemini`, plus custom targets) and measures process-tree CPU & active child tasks so idle CLI prompts won't block sleep forever.
  - **Optional local HTTP hook server**: `POST http://127.0.0.1:47831/agent/start` and `/agent/end` for deterministic task start/completion signals.
- **Safety Guardrails**:
  - **Display sleeps normally**: Prevents system sleep (`ES_SYSTEM_REQUIRED` on Windows, `PreventUserIdleSystemSleep` on macOS) while still allowing your screen to turn off to save power and protect OLED panels.
  - **Battery safety floor**: Forces sleep on battery if charge drops to or below your configured floor (default `15%`).
  - **Original lid-action snapshot & restore**: Snapshots Windows AC/DC `LIDACTION` (`powercfg /qh`) or macOS `pmset` `disablesleep` before overriding it, and restores it cleanly on Default mode, app exit, or crash recovery.
- **System Tray / Menu Bar, Version Display & Localization**:
  - Dynamic tray / menu bar icon reflecting **Always-On** (green), **Agent-Aware** (sky-blue), and **Default** (muted gray), plus a one-click **Tray Icon ON/OFF** toggle (falls back to a taskbar / Dock window when hidden).
  - Current version (`vX.Y.Z`) displayed in the **tray hover tooltip** (`Power Manager v0.1.3 • AC • Agent-Aware • Awake`), at the top of the **right-click menu**, and in the **Settings** header.
  - Full keyboard ergonomics (`Tab`, `ArrowLeft` / `ArrowRight` inside mode tracks, `Escape` to go back or hide), ARIA live status announcements, instant **English / 한국어** toggle, automatic OS Light/Dark theme, optional **Run at Windows Startup / Launch at Login**, and single-instance guard.
- **Low-Overhead Architecture**:
  - Zero steady-state `powercfg.exe` or `pmset` spawns (only writes when lid override state or power source changes).
  - Pre-decoded tray icons with dirty-checked tooltip/icon updates and deduplicated keep-awake calls.
  - Fast-path process scanning (skips command-line allocations for non-script processes and pauses full OS scans when not in `Agent-Aware` and popover is hidden) + zero idle WebView wakeups while hidden.
  - Poison-safe locking with all OS/disk I/O executed outside mutexes, plus bounded hook server (2s timeouts, 16-connection semaphore, 64-session cap).

---

## Quick Start

### Install (Windows Production Installer)

Download the latest `.msi` (recommended for smooth in-place upgrades on all Windows usernames, including non-ASCII paths) or `.exe` (NSIS) installer from [GitHub Releases](https://github.com/HeeyunCho/power-manger/releases), or build locally:

```powershell
pnpm install
pnpm tauri build --bundles nsis,msi
```

Generated installers:
- `src-tauri/target/release/bundle/nsis/Power Manager_<version>_x64-setup.exe`
- `src-tauri/target/release/bundle/msi/Power Manager_<version>_x64_en-US.msi`

### Install (macOS Universal DMG — Apple Silicon & Intel, macOS 11.0+)

Download the Universal `.dmg` from [GitHub Releases](https://github.com/HeeyunCho/power-manger/releases), drag **Power Manager.app** to **Applications**, or build locally:

```bash
rustup target add aarch64-apple-darwin x86_64-apple-darwin
pnpm install
pnpm tauri build --target universal-apple-darwin --bundles dmg
```

Generated installer:
- `src-tauri/target/universal-apple-darwin/release/bundle/dmg/Power Manager_<version>_universal.dmg`

**First-launch note (unsigned app):** Release builds are ad-hoc signed rather than notarized with an Apple Developer ID. On first launch, either **Right-click → Open** on `Power Manager.app` in Finder, or clear the quarantine attribute in Terminal:

```bash
xattr -cr "/Applications/Power Manager.app"
```

### Configuration File Locations

Local JSON config is stored at:
- **Windows**: `%APPDATA%\power-manger\config.json`
- **macOS**: `~/Library/Application Support/power-manger/config.json`

### Run in Development

```bash
pnpm install
pnpm tauri dev
```

*(On Windows 11, newly launched tray icons appear in the `^` Show hidden icons overflow on the taskbar — drag the Power Manager icon onto your taskbar to pin it. On macOS, the icon appears in the top menu bar.)*

---

## Optional Agent Hook Integration

For 100% deterministic start/stop signals (even when an agent is waiting on a slow LLM API call at ~0% local CPU):

### Automatic Claude Code Setup (1 Command)

```bash
# Safely adds UserPromptSubmit (start) and Stop / StopFailure / SessionEnd (end)
# to ~/.claude/settings.json without touching existing hooks:
pnpm hooks:claude

# Remove later if needed:
pnpm hooks:claude --uninstall
```

### Manual / Custom Script Hooks

**macOS / Bash:**
```bash
# Signal an agent task started
curl -s -X POST "http://127.0.0.1:47831/agent/start?id=session1&name=claude"

# Signal the agent task finished
curl -s -X POST "http://127.0.0.1:47831/agent/end?id=session1"

# Check active hook sessions
curl -s "http://127.0.0.1:47831/status"
```

**Windows (PowerShell):**
```powershell
# Signal an agent task started
Invoke-RestMethod -Method Post -Uri "http://127.0.0.1:47831/agent/start?id=session1&name=claude"

# Signal the agent task finished
Invoke-RestMethod -Method Post -Uri "http://127.0.0.1:47831/agent/end?id=session1"

# Check active hook sessions
Invoke-RestMethod -Uri "http://127.0.0.1:47831/status"
```

---

## Versioning & Releases

Use the built-in version bump script to keep `package.json`, `src-tauri/tauri.conf.json`, and `src-tauri/Cargo.toml` in sync:

```bash
pnpm bump patch        # e.g. 0.1.3 -> 0.1.4
pnpm bump minor        # e.g. 0.1.3 -> 0.2.0
pnpm bump 1.0.0        # explicit version
pnpm bump patch --tag  # bump, commit, and create annotated git tag vX.Y.Z
```

Pushing a version tag (`git push --follow-tags`) triggers `.github/workflows/release.yml`, which runs `pnpm build` + `cargo test`, builds both the Windows NSIS & MSI installers (`windows-latest`) and the macOS Universal `.dmg` (`macos-latest`, `--target universal-apple-darwin --bundles dmg`), and publishes a GitHub Release automatically.

---

## Tech Stack & Testing

- **Backend**: Rust + [Tauri v2](https://v2.tauri.app/) (`windows-sys` on Windows, IOKit + `pmset` on macOS, `sysinfo`, `tokio`)
- **Frontend**: React 19 + TypeScript + Tailwind CSS v4 + Lucide Icons

```bash
pnpm build
cargo test --manifest-path src-tauri/Cargo.toml
```
