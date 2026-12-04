---
name: Power Manager
description: Tactile hardware-inspired Windows 11 tray instrument for agent-aware laptop power control
colors:
  signal-sky: "#38bdf8"
  signal-sky-light: "#0284c7"
  live-emerald: "#34d399"
  live-emerald-light: "#059669"
  caution-amber: "#fbbf24"
  alert-rose: "#fb7185"
  obsidian-chassis: "#0c1017"
  recessed-slate: "#080b10"
  switch-track: "#0a0d13"
  keycap-top: "#1a2230"
  keycap-base: "#131924"
  ink-primary: "#f1f5f9"
  ink-secondary: "#cbd5e1"
  ink-muted: "#8a9ab0"
  porcelain-chassis: "#f4f6f9"
  porcelain-recessed: "#e8edf4"
  porcelain-track: "#e2e8f0"
  porcelain-ink: "#0f172a"
  porcelain-muted: "#4e5d73"
typography:
  title:
    fontFamily: "\"Segoe UI Variable\", \"Segoe UI\", system-ui, -apple-system, sans-serif"
    fontSize: "12px"
    fontWeight: 600
    lineHeight: 1.25
    letterSpacing: "-0.01em"
  body:
    fontFamily: "\"Segoe UI Variable\", \"Segoe UI\", system-ui, -apple-system, sans-serif"
    fontSize: "12px"
    fontWeight: 400
    lineHeight: 1.4
  label:
    fontFamily: "\"Segoe UI Variable\", \"Segoe UI\", system-ui, -apple-system, sans-serif"
    fontSize: "11px"
    fontWeight: 500
    lineHeight: 1.25
  data:
    fontFamily: "\"Cascadia Code\", \"JetBrains Mono\", ui-monospace, Consolas, monospace"
    fontSize: "11px"
    fontWeight: 600
    lineHeight: 1.25
    fontFeature: "tnum"
rounded:
  sm: "6px"
  md: "8px"
  lg: "12px"
  xl: "16px"
  full: "9999px"
spacing:
  xs: "4px"
  sm: "8px"
  md: "12px"
  lg: "16px"
components:
  tactile-switch-idle:
    backgroundColor: "transparent"
    textColor: "{colors.ink-secondary}"
    typography: "{typography.label}"
    rounded: "{rounded.md}"
    padding: "10px 8px"
  tactile-switch-active:
    backgroundColor: "{colors.keycap-base}"
    textColor: "{colors.ink-primary}"
    typography: "{typography.label}"
    rounded: "{rounded.md}"
    padding: "10px 8px"
  telemetry-bay:
    backgroundColor: "{colors.recessed-slate}"
    textColor: "{colors.ink-primary}"
    typography: "{typography.body}"
    rounded: "{rounded.lg}"
    padding: "12px 14px"
  agent-pill-busy:
    backgroundColor: "{colors.recessed-slate}"
    textColor: "{colors.ink-primary}"
    typography: "{typography.label}"
    rounded: "{rounded.sm}"
    padding: "4px 8px"
  text-input:
    backgroundColor: "{colors.recessed-slate}"
    textColor: "{colors.ink-primary}"
    typography: "{typography.data}"
    rounded: "{rounded.md}"
    height: "36px"
    padding: "0 10px"
  tooltip-surface:
    backgroundColor: "{colors.obsidian-chassis}"
    textColor: "{colors.ink-primary}"
    typography: "{typography.label}"
    rounded: "{rounded.md}"
    padding: "8px 12px"
    width: "224px"
---

# Design System: Power Manager

## Overview

**Creative North Star: "The Pocket Bench Instrument"**

Power Manager is designed as a compact, precision hardware utility — calm, machined, and immediately legible in a single glance from the Windows system tray. Rather than mimicking a web dashboard or floating card stack, the popover behaves like a single molded chassis with recessed telemetry bays, flush hairline dividers, and tactile keycap switches that respond with immediate physical feedback.

The interface stays quiet by default so it disappears into a developer's workflow. Color is treated like hardware indicator LEDs rather than paint: cool-tinted charcoal neutrals (or porcelain off-whites in Windows Light mode) carry 95%+ of the surface area, while restrained sky, emerald, amber, and rose signals punctuate only live state, active power source, countdown warnings, and destructive actions.

**Key Characteristics:**
- Molded dark/light outer chassis with subtle 1px top-edge bevels and zero nested cards
- Tactile recessed tracks paired with raised, beveled keycap mode switches
- Restrained LED signal palette (<5% viewport accent footprint)
- Crisp Windows-native sans-serif UI labels paired with tabular monospace strictly for measurements and endpoints
- Keyboard-first ergonomics (`Tab`, `Escape`, instant 0ms focus rings) and full `prefers-reduced-motion` compliance

## Colors

Molded cool-tinted neutrals form the physical chassis, punctuated by restrained hardware-LED signal accents that always correspond to live electrical or agent state.

### Primary
- **Signal Sky** (`signal-sky` in dark mode, `signal-sky-light` in light mode): Indicates AC / Plugged-In power state, active Agent-Aware mode LEDs, focus-visible rings, tray-icon ON toggle, and primary save/copy actions.

### Secondary
- **Live Emerald** (`live-emerald` in dark mode, `live-emerald-light` in light mode): Indicates Battery (DC) icon identity, Always-On active mode LED, and healthy battery charge fill on DC power.

### Tertiary
- **Caution Amber** (`caution-amber`): Reserved exclusively for the active auto-sleep grace-period countdown and its Cancel action.
- **Alert Rose** (`alert-rose`): Reserved exclusively for low-battery floor warnings, inline error alerts, and the Quit & Restore action.

### Neutral
- **Obsidian Chassis / Porcelain Chassis** (`obsidian-chassis` / `porcelain-chassis`): Master popover shell surface. Never pure `#000000` or `#ffffff`.
- **Recessed Slate / Porcelain Recessed** (`recessed-slate` / `porcelain-recessed`): Inset telemetry bay, busy agent pills, code blocks, and text inputs.
- **Switch Track / Porcelain Track** (`switch-track` / `porcelain-track`): Recessed 3-way segmented track housing the tactile mode switches.
- **Keycap Top & Base** (`keycap-top`, `keycap-base`): Subtle vertical gradient fill for the active raised mode switch.
- **Ink Primary, Secondary & Muted** (`ink-primary`, `ink-secondary`, `ink-muted` / `porcelain-ink`, `porcelain-muted`): High-contrast text hierarchy calibrated so even muted captions exceed 6:1 contrast against their chassis.

### Named Rules
**The Hardware LED Rule.** Signal colors are reserved strictly for live state, active selection dots, progress bars, and focus rings — never large decorative backgrounds or inactive states.

**The No Pure Extremes Rule.** Never use pure `#000` or `#fff` on chassis or surface fills; keep every neutral cool-tinted toward slate so surfaces feel machined rather than harsh.

## Typography

**Body Font:** `"Segoe UI Variable"` (with `"Segoe UI"`, `system-ui`, `-apple-system`, `sans-serif` fallback)
**Label/Mono Font:** `"Cascadia Code"` (with `"JetBrains Mono"`, `ui-monospace`, `Consolas`, `monospace` fallback)

**Character:** Familiar Windows 11 system sans-serif carries every heading, button, tooltip, and status line with tight, calm readability; tabular monospace is reserved strictly for live numeric telemetry, version tags, and URLs.

### Hierarchy
- **Title** (600, 12px, 1.25 line-height, -0.01em tracking): Popover title, telemetry headline, power-source channel headings, and settings row titles.
- **Body** (400, 12px, 1.4 line-height): Inline alerts, descriptions, and standard UI copy.
- **Label** (500, 11px, 1.25 line-height): Mode switch captions, Active/Standby indicators, agent pills, tooltips, and muted helper text.
- **Data** (600, 11px, 1.25 line-height, `tabular-nums`): Battery percentages (`92%`), CPU readings (`14.2%`), countdown seconds (`60s`), version tags (`v0.1.0`), and the localhost hook endpoint.

### Named Rules
**The Data-Only Monospace Rule.** Monospace is never used as a stylistic costume for headings or status labels — only for numbers, measurements, version strings, and code/URLs.

## Layout

Power Manager occupies a fixed, compact **380×540px** frameless popover window (`16px` outer padding, `16px` vertical section rhythm, strict 4px spacing scale). The top chrome bar (`px-4 py-3`, separated by a 1px hairline) anchors identity, live power-source status, and global icon controls.

Below the chrome bar, the main view stacks four flush bands separated by 1px hairline dividers rather than nested boxes:
1. Recessed Telemetry Bay (full-width live status + battery bar)
2. With Power Adapter (AC) channel header + 3-column segmented switch track
3. Without Power Adapter (Battery) channel header + 3-column segmented switch track
4. Detected Agents rail (flex-wrap pills with live busy count)

## Elevation & Depth

Power Manager uses **carved structural depth** rather than floating card shadows. Surfaces communicate hierarchy through physical recess (inner shadows on telemetry bays, tracks, and inputs) versus physical lift (1px top-edge specular bevel + soft downward shadow on active switches and the outer window shell).

### Shadow Vocabulary
- **Shell Elevation** (`box-shadow: inset 0 1px 0 var(--bevel-top), 0 20px 44px -12px rgba(2, 6, 23, 0.45)`): Grounds the frameless popover above the Windows desktop.
- **Recessed Bay** (`box-shadow: inset 0 2px 5px rgba(2, 6, 23, 0.16)`): Carves telemetry bays, inputs, and busy pills into the chassis.
- **Switch Track** (`box-shadow: inset 0 1px 3px rgba(2, 6, 23, 0.24)`): Houses the 3-way segmented mode switches.
- **Active Keycap** (`box-shadow: inset 0 1px 0 var(--bevel-top), 0 2px 6px var(--bevel-shadow)`): Lifts the selected power mode switch cleanly out of its track.

### Named Rules
**The Zero-Halo Rule.** Never apply zero-offset colored glow shadows around LED dots or buttons; shadows must carry directional offset and neutral falloff to express physical depth.

## Shapes

Every silhouette follows a concentric rounded-rectangle hierarchy tuned to Windows 11 geometry: `16px` outer shell, `12px` recessed bays and switch tracks, `8px` keycap switches, inputs, and tooltips, `6px` icon wells and agent pills, and `9999px` circular LED dots and toggle thumbs. Borders remain 1px hairline across all interactive states to guarantee zero layout shift.

## Components

Controls feel tactile, immediate, and physically seated inside the instrument chassis, with complete default, hover, active, focus-visible, and disabled states.

### Tactile Mode Switch (Signature Component)
- **Shape:** Gently curved keycap (`8px` radius) seated inside a `12px` recessed 3-column track (`p-1`, `gap-1`).
- **Idle / Hover:** Transparent fill with secondary ink; hover adds subtle slate wash (`rgba(148,163,184,0.11)`) and raises ink to primary.
- **Active (Selected):** Vertical gradient surface (`keycap-top` → `keycap-base`), 1px top specular bevel, soft downward shadow, and a 6px corner LED dot colored by mode (`signal-sky` for Agent-Aware, `live-emerald` for Always-On, muted slate for Default).
- **Pressed / Focus / Disabled:** `0.5px` downward press (`translateY(0.5px)`), instant `0ms` 2px `signal-sky` focus-visible outline, and `0.55` opacity when an invoke is in flight. Uses `role="radiogroup"` / `role="radio"`.

### Telemetry Bay
- **Shape:** Full-width recessed container (`12px` radius, `12px 14px` padding).
- **Content:** Solid 8px LED dot (gentle breathing opacity pulse only when actively keeping awake or counting down), primary status headline, concise subline, and right-aligned tabular battery percentage + 4px charge bar.
- **Countdown Variant:** Swaps right side for a compact `caution-amber` Cancel button during Agent-Aware auto-sleep countdown.

### Portal Tooltip
- **Shape:** Compact floating plate (`8px` radius, `224px` max width, `8px 12px` padding).
- **Behavior:** Rendered via `createPortal` into `document.body` with `position: fixed` and viewport-clamped coordinates so overlays never clip inside scrollable or overflow-hidden containers.

### Toggle Switch
- **Shape:** Pill track (`36×20px`, `9999px` radius) with `14px` circular thumb (`role="switch"`, `aria-checked`).
- **States:** `signal-sky` track when enabled, muted translucent slate when off; smooth `150ms` thumb translation.

### Inputs & Action Buttons
- **Text Input:** Recessed `36px`-tall monospaced field (`8px` radius, `0 10px` padding) paired with an equal-height (`36px`) inline Save button that confirms with a checkmark + "Saved" state.
- **Chrome Icon Buttons:** `6px` radius, `6px` padding, subtle hover wash, `0.5px` press feedback, and accessible `aria-label` + portal tooltip.

## Do's and Don'ts

### Do:
- **Do** keep accent color footprint under 5% of the popover area, using signal hues only for live LEDs, active markers, charge bars, and focus rings.
- **Do** render every floating overlay or tooltip via a viewport-clamped portal so it escapes `overflow` containers cleanly.
- **Do** preserve 1px border widths across default, hover, focus, and error states so controls never shift layout.
- **Do** use explicit CSS transition properties (`150–200ms`, `cubic-bezier(0.22, 1, 0.36, 1)`) with `0ms` focus rings and `prefers-reduced-motion` fallbacks.
- **Do** maintain ≥ 4.5:1 text contrast (and ≥ 6:1 on muted labels) in both Windows Light and Dark modes.

### Don't:
- **Don't** nest cards inside cards — separate sections with 1px hairlines inside the single master instrument shell.
- **Don't** use monospace fonts for headings, section labels, or status prose; keep monospace strictly for numbers, measurements, versions, and URLs.
- **Don't** add decorative sequence numbers (`01`/`02`), eyebrow kickers, or zero-offset colored glow halos around LEDs.
- **Don't** use `transition-all` or pure `#000`/`#fff` fills.
