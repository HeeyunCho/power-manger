import { useEffect, useState } from "react";
import { getVersion } from "@tauri-apps/api/app";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import {
  enable as enableAutostart,
  disable as disableAutostart,
  isEnabled as isAutostartEnabled,
} from "@tauri-apps/plugin-autostart";
import {
  ArrowLeft,
  Battery,
  BatteryCharging,
  Bot,
  Check,
  Copy,
  Eye,
  EyeOff,
  Languages,
  Moon,
  Plug,
  Power,
  Settings,
  ShieldAlert,
  X,
  Zap,
} from "lucide-react";
import { Tooltip } from "./components/Tooltip";
import { translations, type Lang } from "./i18n";
import type { EngineStatus, PowerMode, PowerSource } from "./types";

export default function App() {
  const [status, setStatus] = useState<EngineStatus | null>(null);
  const [view, setView] = useState<"main" | "settings">("main");
  const [autostart, setAutostart] = useState(false);
  const [targetsInput, setTargetsInput] = useState("");
  const [copied, setCopied] = useState(false);
  const [appVersion, setAppVersion] = useState("0.1.0");

  useEffect(() => {
    getVersion()
      .then(setAppVersion)
      .catch(() => {});
    invoke<EngineStatus>("get_status")
      .then((st) => {
        setStatus(st);
        setTargetsInput(st.config.agentTargets.join(", "));
      })
      .catch(console.error);

    isAutostartEnabled()
      .then(setAutostart)
      .catch(() => {});

    const unlistenPromise = listen<EngineStatus>(
      "power-status-updated",
      (event) => {
        setStatus(event.payload);
      }
    );

    return () => {
      unlistenPromise.then((fn) => fn());
    };
  }, []);

  const lang: Lang = status?.config.language === "ko" ? "ko" : "en";
  const t = translations[lang];

  const handleSelectMode = async (source: PowerSource, mode: PowerMode) => {
    try {
      const updated = await invoke<EngineStatus>("set_power_mode", {
        source,
        mode,
      });
      setStatus(updated);
    } catch (err) {
      console.error("Failed to set power mode:", err);
    }
  };

  const handlePatchSettings = async (patch: Record<string, unknown>) => {
    try {
      const updated = await invoke<EngineStatus>("update_settings", { patch });
      setStatus(updated);
    } catch (err) {
      console.error("Failed to update settings:", err);
    }
  };

  const handleToggleAutostart = async () => {
    try {
      if (autostart) {
        await disableAutostart();
        setAutostart(false);
      } else {
        await enableAutostart();
        setAutostart(true);
      }
    } catch (err) {
      console.error("Failed to toggle autostart:", err);
    }
  };

  const handleSaveTargets = () => {
    const parsed = targetsInput
      .split(",")
      .map((s) => s.trim())
      .filter(Boolean);
    handlePatchSettings({ agentTargets: parsed });
  };

  const handleCopyHook = () => {
    const port = status?.config.hookPort ?? 47831;
    const cmd = `curl -X POST http://127.0.0.1:${port}/agent/start -d '{"id":"task1","name":"claude"}'`;
    navigator.clipboard?.writeText(cmd);
    setCopied(true);
    setTimeout(() => setCopied(false), 1500);
  };

  const handleCancelCountdown = async () => {
    const updated = await invoke<EngineStatus>("cancel_sleep_countdown");
    setStatus(updated);
  };

  if (!status) {
    return (
      <div className="instrument-shell flex h-screen w-screen items-center justify-center rounded-2xl text-xs font-mono-tech text-slate-400">
        INITIALIZING POWER ENGINE...
      </div>
    );
  }

  const isAc = status.powerSource === "ac";
  const trayVisible = status.config.trayVisible;

  const renderTelemetryBay = () => {
    if (status.sleepCountdownSecs !== null) {
      return (
        <div className="recessed-bay flex items-center justify-between rounded-xl px-3.5 py-3">
          <div className="flex items-center gap-2.5">
            <span className="led-pulse h-2 w-2 shrink-0 rounded-full bg-amber-400 shadow-[0_0_8px_rgba(251,191,36,0.75)]" />
            <div>
              <div className="flex items-center gap-1.5 text-xs font-semibold">
                <ShieldAlert className="h-3.5 w-3.5 text-amber-400" />
                <span>
                  {t.statusCountdown}{" "}
                  <span className="font-mono-tech text-amber-400">
                    {status.sleepCountdownSecs}
                    {t.seconds}
                  </span>
                </span>
              </div>
              <div className="mt-0.5 font-mono-tech text-[10px] text-[var(--text-muted)]">
                AUTO-SLEEP ARMED · LID / IDLE GATE
              </div>
            </div>
          </div>
          <button
            type="button"
            onClick={handleCancelCountdown}
            className="rounded-lg border border-amber-400/40 bg-amber-500/15 px-2.5 py-1 text-[11px] font-semibold text-amber-400 transition-colors hover:bg-amber-500/25"
          >
            {t.cancelSleep}
          </button>
        </div>
      );
    }

    const ledColor = status.isKeepingAwake
      ? status.activeMode === "always_on"
        ? "bg-emerald-400 shadow-[0_0_8px_rgba(52,211,153,0.75)] led-pulse"
        : "bg-sky-400 shadow-[0_0_8px_rgba(56,189,248,0.75)] led-pulse"
      : status.activeMode === "agent_aware"
        ? "bg-sky-400/60"
        : "bg-slate-500/70";

    const headline = status.isKeepingAwake
      ? status.activeMode === "always_on"
        ? t.statusAwakeAlways
        : t.statusAwakeAgent
      : status.activeMode === "agent_aware"
        ? t.statusArmed
        : t.statusDefault;

    const subline = status.isKeepingAwake
      ? `${status.lidOverrideActive ? t.lidProtected : t.screenNormal} · ${t.screenNormal}`
      : t.screenNormal;

    return (
      <div className="recessed-bay flex items-center justify-between rounded-xl px-3.5 py-3">
        <div className="flex items-center gap-2.5 min-w-0">
          <span className={`h-2 w-2 shrink-0 rounded-full ${ledColor}`} />
          <div className="min-w-0">
            <div className="truncate text-xs font-semibold tracking-tight">
              {headline}
            </div>
            <div className="mt-0.5 truncate font-mono-tech text-[10px] text-[var(--text-muted)]">
              {subline}
            </div>
          </div>
        </div>
        {status.batteryPercent !== null && (
          <div className="ml-2 flex shrink-0 flex-col items-end">
            <span className="font-mono-tech text-xs font-semibold">
              {status.batteryPercent}%
            </span>
            <div className="mt-1 h-1 w-10 overflow-hidden rounded-full bg-slate-500/20">
              <div
                className={`h-full rounded-full ${
                  status.batteryPercent <= status.config.batterySafetyFloor
                    ? "bg-rose-400"
                    : isAc
                      ? "bg-sky-400"
                      : "bg-emerald-400"
                }`}
                style={{ width: `${status.batteryPercent}%` }}
              />
            </div>
          </div>
        )}
      </div>
    );
  };

  const renderChannelRow = (
    indexLabel: string,
    source: PowerSource,
    title: string,
    sectionTip: string,
    selectedMode: PowerMode,
    isCurrentSource: boolean
  ) => {
    const modes: {
      id: PowerMode;
      label: string;
      tip: string;
      icon: typeof Bot;
      dotColor: string;
      align: "left" | "center" | "right";
    }[] = [
      {
        id: "agent_aware",
        label: t.modeAgentAware,
        tip: t.tipAgentAware,
        icon: Bot,
        dotColor: "bg-sky-400",
        align: "left",
      },
      {
        id: "always_on",
        label: t.modeAlwaysOn,
        tip: t.tipAlwaysOn,
        icon: Zap,
        dotColor: "bg-emerald-400",
        align: "center",
      },
      {
        id: "default",
        label: t.modeDefault,
        tip: t.tipDefault,
        icon: Moon,
        dotColor: "bg-slate-400",
        align: "right",
      },
    ];

    return (
      <section className="space-y-2">
        <div className="flex items-center justify-between px-0.5">
          <Tooltip text={sectionTip} align="left">
            <div className="flex cursor-help items-center gap-2 leading-none">
              <span className="font-mono-tech text-[10px] font-medium text-[var(--text-muted)]">
                {indexLabel}
              </span>
              {source === "ac" ? (
                <Plug className="h-3.5 w-3.5 text-sky-400" />
              ) : (
                <Battery className="h-3.5 w-3.5 text-emerald-400" />
              )}
              <span className="text-xs font-semibold tracking-tight">
                {title}
              </span>
            </div>
          </Tooltip>

          {isCurrentSource ? (
            <span className="inline-flex items-center gap-1.5 font-mono-tech text-[10px] font-semibold tracking-wider text-sky-400">
              <span className="h-1.5 w-1.5 rounded-full bg-sky-400" />
              {t.activeBadge}
            </span>
          ) : (
            <span className="font-mono-tech text-[10px] text-[var(--text-muted)]">
              STANDBY
            </span>
          )}
        </div>

        <div className="switch-track grid grid-cols-3 gap-1 rounded-xl p-1">
          {modes.map((m) => {
            const Icon = m.icon;
            const active = selectedMode === m.id;
            return (
              <Tooltip key={m.id} text={m.tip} align={m.align}>
                <button
                  type="button"
                  data-active={active}
                  onClick={() => handleSelectMode(source, m.id)}
                  className="tactile-switch relative flex w-full flex-col items-center justify-center gap-1 rounded-lg px-2 py-2.5 text-[11px] font-medium leading-tight"
                >
                  <span
                    className={`absolute top-1.5 right-1.5 h-1.5 w-1.5 rounded-full transition-opacity duration-150 ${
                      active ? `${m.dotColor} opacity-100` : "opacity-0"
                    }`}
                  />
                  <Icon className="h-3.5 w-3.5" />
                  <span className="truncate">{m.label}</span>
                </button>
              </Tooltip>
            );
          })}
        </div>
      </section>
    );
  };

  return (
    <div className="instrument-shell flex h-screen w-screen flex-col overflow-hidden rounded-2xl">
      {/* Top Chrome Bar */}
      <header
        data-tauri-drag-region
        className="flex items-center justify-between border-b border-[var(--hairline)] px-4 py-3"
      >
        <div
          className="flex items-center gap-2.5 leading-none"
          data-tauri-drag-region
        >
          <div className="recessed-bay flex h-6 w-6 items-center justify-center rounded-md">
            <Power className="h-3.5 w-3.5 text-sky-400" />
          </div>
          <div className="flex items-center gap-2" data-tauri-drag-region>
            <span
              className="text-xs font-semibold tracking-tight"
              data-tauri-drag-region
            >
              {t.appTitle}
            </span>
            <span className="font-mono-tech flex items-center gap-1 text-[10px] text-[var(--text-muted)]">
              {isAc ? (
                <BatteryCharging className="h-3 w-3 text-sky-400" />
              ) : (
                <Battery className="h-3 w-3 text-emerald-400" />
              )}
              {isAc ? t.acShort : t.dcShort}
            </span>
          </div>
        </div>

        <div className="flex items-center gap-1">
          <Tooltip
            text={trayVisible ? t.tipTrayToggleOn : t.tipTrayToggleOff}
            align="right"
            position="bottom"
          >
            <button
              type="button"
              onClick={() => handlePatchSettings({ trayVisible: !trayVisible })}
              className={`rounded-md p-1.5 transition-colors duration-150 ${
                trayVisible
                  ? "text-sky-400 hover:bg-sky-400/10"
                  : "text-[var(--text-muted)] hover:bg-slate-500/15"
              }`}
              aria-label="Toggle tray icon"
            >
              {trayVisible ? (
                <Eye className="h-3.5 w-3.5" />
              ) : (
                <EyeOff className="h-3.5 w-3.5" />
              )}
            </button>
          </Tooltip>

          <Tooltip text={t.tipLanguage} align="right" position="bottom">
            <button
              type="button"
              onClick={() =>
                handlePatchSettings({ language: lang === "en" ? "ko" : "en" })
              }
              className="rounded-md p-1.5 text-[var(--text-secondary)] transition-colors duration-150 hover:bg-slate-500/15 hover:text-[var(--text-primary)]"
              aria-label="Switch language"
            >
              <Languages className="h-3.5 w-3.5" />
            </button>
          </Tooltip>

          <Tooltip
            text={view === "main" ? t.tipSettings : t.tipBack}
            align="right"
            position="bottom"
          >
            <button
              type="button"
              onClick={() => setView(view === "main" ? "settings" : "main")}
              className="rounded-md p-1.5 text-[var(--text-secondary)] transition-colors duration-150 hover:bg-slate-500/15 hover:text-[var(--text-primary)]"
              aria-label="Settings"
            >
              {view === "main" ? (
                <Settings className="h-3.5 w-3.5" />
              ) : (
                <ArrowLeft className="h-3.5 w-3.5" />
              )}
            </button>
          </Tooltip>

          {trayVisible && (
            <button
              type="button"
              onClick={() => invoke("hide_popover")}
              className="rounded-md p-1.5 text-[var(--text-muted)] transition-colors duration-150 hover:bg-slate-500/15 hover:text-[var(--text-primary)]"
              aria-label="Hide"
            >
              <X className="h-3.5 w-3.5" />
            </button>
          )}
        </div>
      </header>

      {/* Body */}
      <main className="flex-1 space-y-4 overflow-y-auto p-4">
        {view === "main" ? (
          <>
            {renderTelemetryBay()}

            {renderChannelRow(
              "01",
              "ac",
              t.pluggedIn,
              t.tipAcSection,
              status.config.acMode,
              isAc
            )}

            <div className="border-t border-[var(--hairline)]" />

            {renderChannelRow(
              "02",
              "dc",
              t.onBattery,
              t.tipDcSection,
              status.config.dcMode,
              !isAc
            )}

            <div className="border-t border-[var(--hairline)]" />

            {/* Quiet Monospaced Agent Rail */}
            <section className="space-y-2">
              <div className="flex items-center justify-between px-0.5 leading-none">
                <span className="font-mono-tech text-[10px] font-semibold uppercase tracking-wider text-[var(--text-muted)]">
                  {t.agentsTitle}
                </span>
                <span className="font-mono-tech text-[10px] text-[var(--text-muted)]">
                  {status.busyAgents.length} {t.busyLabel}
                </span>
              </div>

              {status.busyAgents.length === 0 &&
              status.idleAgents.length === 0 ? (
                <p className="px-0.5 font-mono-tech text-[11px] text-[var(--text-muted)]">
                  {t.noAgents}
                </p>
              ) : (
                <div className="flex flex-wrap gap-1.5">
                  {status.busyAgents.map((a, idx) => (
                    <span
                      key={`b-${a.pid}-${idx}`}
                      className="recessed-bay font-mono-tech inline-flex items-center gap-1.5 rounded-md px-2 py-1 text-[10px] font-medium text-[var(--text-primary)]"
                    >
                      <span className="h-1.5 w-1.5 rounded-full bg-sky-400" />
                      {a.name}
                      {a.source === "process" ? (
                        <span className="text-[var(--text-muted)]">
                          {a.cpuPercent}%
                        </span>
                      ) : null}
                    </span>
                  ))}
                  {status.idleAgents.map((a, idx) => (
                    <span
                      key={`i-${a.pid}-${idx}`}
                      className="font-mono-tech inline-flex items-center gap-1.5 rounded-md border border-[var(--hairline)] px-2 py-1 text-[10px] text-[var(--text-muted)]"
                    >
                      <span className="h-1.5 w-1.5 rounded-full bg-slate-500/60" />
                      {a.name} · {t.idleLabel}
                    </span>
                  ))}
                </div>
              )}
            </section>
          </>
        ) : (
          <div className="space-y-4">
            <div className="flex items-center justify-between">
              <span className="font-mono-tech text-[10px] font-semibold uppercase tracking-wider text-[var(--text-muted)]">
                {t.settingsTitle}
              </span>
              <span className="font-mono-tech text-[10px] text-[var(--text-muted)]">
                v{appVersion}
              </span>
            </div>

            {/* Toggles */}
            <div className="divide-y divide-[var(--hairline)] rounded-xl border border-[var(--hairline)]">
              <div className="flex items-center justify-between px-3 py-2.5">
                <div className="pr-3">
                  <div className="text-xs font-semibold">{t.trayIconLabel}</div>
                  <div className="mt-0.5 text-[10px] text-[var(--text-muted)]">
                    {t.trayIconDesc}
                  </div>
                </div>
                <button
                  type="button"
                  role="switch"
                  aria-checked={trayVisible}
                  onClick={() =>
                    handlePatchSettings({ trayVisible: !trayVisible })
                  }
                  className={`relative h-5 w-9 shrink-0 rounded-full border border-[var(--hairline)] transition-colors duration-150 ${
                    trayVisible ? "bg-sky-500" : "bg-slate-600/40"
                  }`}
                >
                  <span
                    className={`absolute top-0.5 left-0.5 h-3.5 w-3.5 rounded-full bg-slate-100 shadow-sm transition-transform duration-150 ${
                      trayVisible ? "translate-x-4" : "translate-x-0"
                    }`}
                  />
                </button>
              </div>

              <div className="flex items-center justify-between px-3 py-2.5">
                <div className="pr-3">
                  <div className="text-xs font-semibold">
                    {t.autostartLabel}
                  </div>
                  <div className="mt-0.5 text-[10px] text-[var(--text-muted)]">
                    {t.autostartDesc}
                  </div>
                </div>
                <button
                  type="button"
                  role="switch"
                  aria-checked={autostart}
                  onClick={handleToggleAutostart}
                  className={`relative h-5 w-9 shrink-0 rounded-full border border-[var(--hairline)] transition-colors duration-150 ${
                    autostart ? "bg-sky-500" : "bg-slate-600/40"
                  }`}
                >
                  <span
                    className={`absolute top-0.5 left-0.5 h-3.5 w-3.5 rounded-full bg-slate-100 shadow-sm transition-transform duration-150 ${
                      autostart ? "translate-x-4" : "translate-x-0"
                    }`}
                  />
                </button>
              </div>
            </div>

            {/* Sliders */}
            <div className="recessed-bay space-y-3 rounded-xl p-3">
              <div>
                <div className="mb-1.5 flex items-center justify-between leading-none">
                  <Tooltip text={t.graceTip} align="left">
                    <span className="cursor-help text-xs font-semibold">
                      {t.graceLabel}
                    </span>
                  </Tooltip>
                  <span className="font-mono-tech text-xs font-semibold text-sky-400">
                    {status.config.gracePeriodSecs}
                    {t.seconds}
                  </span>
                </div>
                <input
                  type="range"
                  min={15}
                  max={300}
                  step={15}
                  value={status.config.gracePeriodSecs}
                  onChange={(e) =>
                    handlePatchSettings({
                      gracePeriodSecs: Number(e.target.value),
                    })
                  }
                  className="w-full accent-sky-400"
                />
              </div>

              <div className="border-t border-[var(--hairline)] pt-3">
                <div className="mb-1.5 flex items-center justify-between leading-none">
                  <Tooltip text={t.batteryFloorTip} align="left">
                    <span className="cursor-help text-xs font-semibold">
                      {t.batteryFloorLabel}
                    </span>
                  </Tooltip>
                  <span className="font-mono-tech text-xs font-semibold text-emerald-400">
                    {status.config.batterySafetyFloor}%
                  </span>
                </div>
                <input
                  type="range"
                  min={5}
                  max={40}
                  step={5}
                  value={status.config.batterySafetyFloor}
                  onChange={(e) =>
                    handlePatchSettings({
                      batterySafetyFloor: Number(e.target.value),
                    })
                  }
                  className="w-full accent-emerald-400"
                />
              </div>
            </div>

            {/* Watched Agent Processes */}
            <div className="space-y-1.5">
              <Tooltip text={t.targetsTip} align="left">
                <label className="block cursor-help text-xs font-semibold">
                  {t.targetsLabel}
                </label>
              </Tooltip>
              <div className="flex gap-2">
                <input
                  type="text"
                  value={targetsInput}
                  onChange={(e) => setTargetsInput(e.target.value)}
                  className="recessed-bay font-mono-tech h-9 flex-1 rounded-lg px-2.5 text-xs outline-none"
                />
                <button
                  type="button"
                  onClick={handleSaveTargets}
                  className="h-9 rounded-lg border border-sky-400/40 bg-sky-500/15 px-3 text-xs font-semibold text-sky-400 transition-colors duration-150 hover:bg-sky-500/25"
                >
                  {t.saveTargets}
                </button>
              </div>
            </div>

            {/* Hook Endpoint */}
            <div className="space-y-1.5">
              <div className="flex items-center justify-between leading-none">
                <Tooltip text={t.hookTip} align="left">
                  <span className="cursor-help text-xs font-semibold">
                    {t.hookLabel}
                  </span>
                </Tooltip>
                <button
                  type="button"
                  onClick={handleCopyHook}
                  className="font-mono-tech inline-flex items-center gap-1 text-[10px] font-medium text-sky-400 hover:underline"
                >
                  {copied ? (
                    <>
                      <Check className="h-3 w-3" /> {t.copied}
                    </>
                  ) : (
                    <>
                      <Copy className="h-3 w-3" /> curl
                    </>
                  )}
                </button>
              </div>
              <code className="recessed-bay font-mono-tech block rounded-lg px-2.5 py-2 text-[10px] text-[var(--text-secondary)]">
                http://127.0.0.1:{status.config.hookPort}/agent/start|end
              </code>
            </div>

            {/* Quit */}
            <button
              type="button"
              onClick={() => invoke("quit_app")}
              className="w-full rounded-xl border border-rose-500/30 bg-rose-500/10 py-2.5 text-xs font-semibold text-rose-400 transition-colors duration-150 hover:bg-rose-500/20"
            >
              {t.quitApp}
            </button>
          </div>
        )}
      </main>
    </div>
  );
}
