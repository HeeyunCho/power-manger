import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { enable as enableAutostart, disable as disableAutostart, isEnabled as isAutostartEnabled } from "@tauri-apps/plugin-autostart";
import {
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
  ArrowLeft,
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

  useEffect(() => {
    invoke<EngineStatus>("get_status")
      .then((st) => {
        setStatus(st);
        setTargetsInput(st.config.agentTargets.join(", "));
      })
      .catch(console.error);

    isAutostartEnabled()
      .then(setAutostart)
      .catch(() => {});

    const unlistenPromise = listen<EngineStatus>("power-status-updated", (event) => {
      setStatus(event.payload);
    });

    return () => {
      unlistenPromise.then((fn) => fn());
    };
  }, []);

  const lang: Lang = status?.config.language === "ko" ? "ko" : "en";
  const t = translations[lang];

  const handleSelectMode = async (source: PowerSource, mode: PowerMode) => {
    try {
      const updated = await invoke<EngineStatus>("set_power_mode", { source, mode });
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
      <div className="flex h-screen w-screen items-center justify-center rounded-2xl border border-slate-200/80 bg-white/95 text-xs text-slate-500 dark:border-slate-700/80 dark:bg-slate-900/95 dark:text-slate-400">
        Loading Power Manager...
      </div>
    );
  }

  const isAc = status.powerSource === "ac";
  const trayVisible = status.config.trayVisible;

  const renderStatusBanner = () => {
    if (status.sleepCountdownSecs !== null) {
      return (
        <div className="flex items-center justify-between rounded-xl border border-amber-400/50 bg-amber-50/90 px-3 py-2 text-amber-950 dark:border-amber-500/40 dark:bg-amber-950/50 dark:text-amber-200">
          <div className="flex items-center gap-2 text-xs font-medium">
            <ShieldAlert className="h-4 w-4 shrink-0 text-amber-500" />
            <span>
              {t.statusCountdown}{" "}
              <strong className="tabular-nums">
                {status.sleepCountdownSecs}
                {t.seconds}
              </strong>
            </span>
          </div>
          <button
            onClick={handleCancelCountdown}
            className="rounded-md bg-amber-500/20 px-2 py-0.5 text-[11px] font-semibold text-amber-900 hover:bg-amber-500/30 dark:text-amber-100"
          >
            {t.cancelSleep}
          </button>
        </div>
      );
    }

    if (status.isKeepingAwake) {
      const isAlways = status.activeMode === "always_on";
      return (
        <div
          className={`flex items-center justify-between rounded-xl border px-3 py-2 ${
            isAlways
              ? "border-emerald-400/50 bg-emerald-50/80 text-emerald-950 dark:border-emerald-500/40 dark:bg-emerald-950/40 dark:text-emerald-200"
              : "border-sky-400/50 bg-sky-50/80 text-sky-950 dark:border-sky-500/40 dark:bg-sky-950/40 dark:text-sky-200"
          }`}
        >
          <div className="flex items-center gap-2">
            <span className="relative flex h-2.5 w-2.5">
              <span
                className={`absolute inline-flex h-full w-full animate-ping rounded-full opacity-75 ${
                  isAlways ? "bg-emerald-400" : "bg-sky-400"
                }`}
              />
              <span
                className={`relative inline-flex h-2.5 w-2.5 rounded-full ${
                  isAlways ? "bg-emerald-500" : "bg-sky-500"
                }`}
              />
            </span>
            <div>
              <div className="text-xs font-semibold">
                {isAlways ? t.statusAwakeAlways : t.statusAwakeAgent}
              </div>
              <div className="text-[10px] opacity-75">
                {status.lidOverrideActive ? t.lidProtected : t.screenNormal} · {t.screenNormal}
              </div>
            </div>
          </div>
        </div>
      );
    }

    const isArmed = status.activeMode === "agent_aware";
    return (
      <div className="flex items-center gap-2 rounded-xl border border-slate-200/80 bg-slate-100/70 px-3 py-2 text-slate-700 dark:border-slate-800 dark:bg-slate-800/60 dark:text-slate-300">
        <span
          className={`h-2 w-2 rounded-full ${
            isArmed ? "bg-sky-400" : "bg-slate-400 dark:bg-slate-500"
          }`}
        />
        <span className="text-xs font-medium">
          {isArmed ? t.statusArmed : t.statusDefault}
        </span>
      </div>
    );
  };

  const renderProfileCard = (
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
      activeClass: string;
      align: "left" | "center" | "right";
    }[] = [
      {
        id: "agent_aware",
        label: t.modeAgentAware,
        tip: t.tipAgentAware,
        icon: Bot,
        activeClass:
          "border-sky-500 bg-sky-500 text-white shadow-sm shadow-sky-500/25",
        align: "left",
      },
      {
        id: "always_on",
        label: t.modeAlwaysOn,
        tip: t.tipAlwaysOn,
        icon: Zap,
        activeClass:
          "border-emerald-500 bg-emerald-500 text-white shadow-sm shadow-emerald-500/25",
        align: "center",
      },
      {
        id: "default",
        label: t.modeDefault,
        tip: t.tipDefault,
        icon: Moon,
        activeClass:
          "border-slate-700 bg-slate-800 text-white dark:border-slate-200 dark:bg-slate-100 dark:text-slate-900",
        align: "right",
      },
    ];

    return (
      <section
        className={`rounded-xl border p-3 transition-colors ${
          isCurrentSource
            ? "border-sky-300/80 bg-white shadow-sm dark:border-sky-500/40 dark:bg-slate-900/90"
            : "border-slate-200/80 bg-slate-50/70 dark:border-slate-800 dark:bg-slate-900/50"
        }`}
      >
        <div className="mb-2.5 flex items-center justify-between">
          <Tooltip text={sectionTip} align="left">
            <div className="flex cursor-help items-center gap-1.5">
              {source === "ac" ? (
                <Plug className="h-3.5 w-3.5 text-sky-500" />
              ) : (
                <Battery className="h-3.5 w-3.5 text-emerald-500" />
              )}
              <span className="text-xs font-semibold text-slate-800 dark:text-slate-100">
                {title}
              </span>
            </div>
          </Tooltip>
          {isCurrentSource && (
            <span className="rounded-full bg-sky-500/15 px-2 py-0.5 text-[10px] font-bold tracking-wide text-sky-600 dark:text-sky-400">
              {t.activeBadge}
            </span>
          )}
        </div>

        <div className="grid grid-cols-3 gap-1.5">
          {modes.map((m) => {
            const Icon = m.icon;
            const active = selectedMode === m.id;
            return (
              <Tooltip key={m.id} text={m.tip} align={m.align}>
                <button
                  type="button"
                  onClick={() => handleSelectMode(source, m.id)}
                  className={`flex w-full flex-col items-center justify-center gap-1 rounded-lg border px-1.5 py-2 text-[11px] font-medium transition-all ${
                    active
                      ? m.activeClass
                      : "border-slate-200/80 bg-white/80 text-slate-600 hover:border-slate-300 hover:bg-slate-100/80 dark:border-slate-700/80 dark:bg-slate-800/70 dark:text-slate-300 dark:hover:border-slate-600 dark:hover:bg-slate-800"
                  }`}
                >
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
    <div className="flex h-screen w-screen flex-col overflow-hidden rounded-2xl border border-slate-200/90 bg-slate-50/95 text-slate-900 shadow-2xl backdrop-blur-xl dark:border-slate-700/80 dark:bg-slate-950/95 dark:text-slate-100">
      {/* Header */}
      <header
        data-tauri-drag-region
        className="flex items-center justify-between border-b border-slate-200/80 bg-white/80 px-3.5 py-2.5 dark:border-slate-800 dark:bg-slate-900/80"
      >
        <div className="flex items-center gap-2" data-tauri-drag-region>
          <div className="flex h-6 w-6 items-center justify-center rounded-lg bg-slate-900 text-sky-400 dark:bg-sky-500/20">
            <Power className="h-3.5 w-3.5" />
          </div>
          <span className="text-xs font-bold tracking-tight" data-tauri-drag-region>
            {t.appTitle}
          </span>
          <span className="flex items-center gap-1 rounded-full bg-slate-100 px-2 py-0.5 text-[10px] font-medium text-slate-600 dark:bg-slate-800 dark:text-slate-300">
            {isAc ? (
              <BatteryCharging className="h-3 w-3 text-sky-500" />
            ) : (
              <Battery className="h-3 w-3 text-emerald-500" />
            )}
            {isAc ? t.acShort : t.dcShort}
            {status.batteryPercent !== null ? ` · ${status.batteryPercent}%` : ""}
          </span>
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
              className={`rounded-lg p-1.5 transition-colors ${
                trayVisible
                  ? "text-sky-600 hover:bg-sky-100/80 dark:text-sky-400 dark:hover:bg-sky-900/40"
                  : "text-slate-400 hover:bg-slate-200/70 dark:text-slate-500 dark:hover:bg-slate-800"
              }`}
              aria-label="Toggle tray icon"
            >
              {trayVisible ? <Eye className="h-3.5 w-3.5" /> : <EyeOff className="h-3.5 w-3.5" />}
            </button>
          </Tooltip>

          <Tooltip text={t.tipLanguage} align="right" position="bottom">
            <button
              type="button"
              onClick={() =>
                handlePatchSettings({ language: lang === "en" ? "ko" : "en" })
              }
              className="rounded-lg p-1.5 text-slate-500 transition-colors hover:bg-slate-200/70 hover:text-slate-800 dark:text-slate-400 dark:hover:bg-slate-800 dark:hover:text-slate-100"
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
              className="rounded-lg p-1.5 text-slate-500 transition-colors hover:bg-slate-200/70 hover:text-slate-800 dark:text-slate-400 dark:hover:bg-slate-800 dark:hover:text-slate-100"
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
              className="rounded-lg p-1.5 text-slate-400 transition-colors hover:bg-slate-200/70 hover:text-slate-700 dark:hover:bg-slate-800 dark:hover:text-slate-200"
              aria-label="Hide"
            >
              <X className="h-3.5 w-3.5" />
            </button>
          )}
        </div>
      </header>

      {/* Body */}
      <main className="flex-1 space-y-3 overflow-y-auto p-3.5">
        {view === "main" ? (
          <>
            {renderStatusBanner()}

            {renderProfileCard(
              "ac",
              `1. ${t.pluggedIn}`,
              t.tipAcSection,
              status.config.acMode,
              isAc
            )}

            {renderProfileCard(
              "dc",
              `2. ${t.onBattery}`,
              t.tipDcSection,
              status.config.dcMode,
              !isAc
            )}

            {/* Detected Agents Strip */}
            <section className="rounded-xl border border-slate-200/80 bg-white/80 p-3 dark:border-slate-800 dark:bg-slate-900/70">
              <div className="mb-2 flex items-center justify-between">
                <span className="text-[11px] font-semibold text-slate-600 dark:text-slate-300">
                  {t.agentsTitle}
                </span>
                <span className="text-[10px] text-slate-400">
                  {status.busyAgents.length} {t.busyLabel}
                </span>
              </div>

              {status.busyAgents.length === 0 && status.idleAgents.length === 0 ? (
                <p className="text-[11px] text-slate-400 dark:text-slate-500">
                  {t.noAgents}
                </p>
              ) : (
                <div className="flex flex-wrap gap-1.5">
                  {status.busyAgents.map((a, idx) => (
                    <span
                      key={`b-${a.pid}-${idx}`}
                      className="inline-flex items-center gap-1 rounded-full border border-sky-400/40 bg-sky-500/10 px-2 py-0.5 text-[10px] font-medium text-sky-700 dark:text-sky-300"
                    >
                      <span className="h-1.5 w-1.5 rounded-full bg-sky-500" />
                      {a.name}
                      {a.source === "process" ? ` (${a.cpuPercent}%)` : ""}
                    </span>
                  ))}
                  {status.idleAgents.map((a, idx) => (
                    <span
                      key={`i-${a.pid}-${idx}`}
                      className="inline-flex items-center gap-1 rounded-full border border-slate-300/70 bg-slate-100 px-2 py-0.5 text-[10px] text-slate-500 dark:border-slate-700 dark:bg-slate-800 dark:text-slate-400"
                    >
                      {a.name} · {t.idleLabel}
                    </span>
                  ))}
                </div>
              )}
            </section>
          </>
        ) : (
          <div className="space-y-3">
            <h2 className="text-xs font-bold text-slate-700 dark:text-slate-200">
              {t.settingsTitle}
            </h2>

            {/* Tray Icon Toggle */}
            <div className="flex items-center justify-between rounded-xl border border-slate-200/80 bg-white/80 p-3 dark:border-slate-800 dark:bg-slate-900/70">
              <div>
                <div className="text-xs font-semibold">{t.trayIconLabel}</div>
                <div className="text-[10px] text-slate-500 dark:text-slate-400">
                  {t.trayIconDesc}
                </div>
              </div>
              <button
                type="button"
                onClick={() =>
                  handlePatchSettings({ trayVisible: !trayVisible })
                }
                className={`relative h-5 w-9 rounded-full transition-colors ${
                  trayVisible ? "bg-sky-500" : "bg-slate-300 dark:bg-slate-700"
                }`}
              >
                <span
                  className={`absolute top-0.5 left-0.5 h-4 w-4 rounded-full bg-white transition-transform ${
                    trayVisible ? "translate-x-4" : "translate-x-0"
                  }`}
                />
              </button>
            </div>

            {/* Autostart Toggle */}
            <div className="flex items-center justify-between rounded-xl border border-slate-200/80 bg-white/80 p-3 dark:border-slate-800 dark:bg-slate-900/70">
              <div>
                <div className="text-xs font-semibold">{t.autostartLabel}</div>
                <div className="text-[10px] text-slate-500 dark:text-slate-400">
                  {t.autostartDesc}
                </div>
              </div>
              <button
                type="button"
                onClick={handleToggleAutostart}
                className={`relative h-5 w-9 rounded-full transition-colors ${
                  autostart ? "bg-sky-500" : "bg-slate-300 dark:bg-slate-700"
                }`}
              >
                <span
                  className={`absolute top-0.5 left-0.5 h-4 w-4 rounded-full bg-white transition-transform ${
                    autostart ? "translate-x-4" : "translate-x-0"
                  }`}
                />
              </button>
            </div>

            {/* Grace Period & Battery Floor */}
            <div className="space-y-3 rounded-xl border border-slate-200/80 bg-white/80 p-3 dark:border-slate-800 dark:bg-slate-900/70">
              <div>
                <div className="mb-1 flex items-center justify-between">
                  <Tooltip text={t.graceTip} align="left">
                    <span className="cursor-help text-xs font-semibold">
                      {t.graceLabel}
                    </span>
                  </Tooltip>
                  <span className="text-xs font-bold tabular-nums text-sky-600 dark:text-sky-400">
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
                  className="w-full accent-sky-500"
                />
              </div>

              <div>
                <div className="mb-1 flex items-center justify-between">
                  <Tooltip text={t.batteryFloorTip} align="left">
                    <span className="cursor-help text-xs font-semibold">
                      {t.batteryFloorLabel}
                    </span>
                  </Tooltip>
                  <span className="text-xs font-bold tabular-nums text-emerald-600 dark:text-emerald-400">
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
                  className="w-full accent-emerald-500"
                />
              </div>
            </div>

            {/* Agent Targets */}
            <div className="rounded-xl border border-slate-200/80 bg-white/80 p-3 dark:border-slate-800 dark:bg-slate-900/70">
              <Tooltip text={t.targetsTip} align="left">
                <label className="mb-1.5 block cursor-help text-xs font-semibold">
                  {t.targetsLabel}
                </label>
              </Tooltip>
              <div className="flex gap-1.5">
                <input
                  type="text"
                  value={targetsInput}
                  onChange={(e) => setTargetsInput(e.target.value)}
                  className="flex-1 rounded-lg border border-slate-300/80 bg-slate-50 px-2 py-1 text-xs outline-none focus:border-sky-500 dark:border-slate-700 dark:bg-slate-800"
                />
                <button
                  type="button"
                  onClick={handleSaveTargets}
                  className="rounded-lg bg-sky-500 px-2.5 py-1 text-xs font-semibold text-white hover:bg-sky-600"
                >
                  {t.saveTargets}
                </button>
              </div>
            </div>

            {/* Hook Endpoint */}
            <div className="rounded-xl border border-slate-200/80 bg-white/80 p-3 dark:border-slate-800 dark:bg-slate-900/70">
              <div className="mb-1 flex items-center justify-between">
                <Tooltip text={t.hookTip} align="left">
                  <span className="cursor-help text-xs font-semibold">
                    {t.hookLabel}
                  </span>
                </Tooltip>
                <button
                  type="button"
                  onClick={handleCopyHook}
                  className="inline-flex items-center gap-1 text-[10px] font-medium text-sky-600 hover:underline dark:text-sky-400"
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
              <code className="block rounded-md bg-slate-100 px-2 py-1 text-[10px] text-slate-600 dark:bg-slate-800 dark:text-slate-300">
                http://127.0.0.1:{status.config.hookPort}/agent/start|end
              </code>
            </div>

            {/* Quit Button */}
            <button
              type="button"
              onClick={() => invoke("quit_app")}
              className="w-full rounded-xl border border-rose-300/60 bg-rose-50/70 py-2 text-xs font-semibold text-rose-700 transition-colors hover:bg-rose-100 dark:border-rose-500/30 dark:bg-rose-950/40 dark:text-rose-300 dark:hover:bg-rose-950/70"
            >
              {t.quitApp}
            </button>
          </div>
        )}
      </main>
    </div>
  );
}
