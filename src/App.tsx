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
import { getStrings, type Lang } from "./i18n";
import type { EngineStatus, PowerMode, PowerSource } from "./types";

export default function App() {
  const [status, setStatus] = useState<EngineStatus | null>(null);
  const [view, setView] = useState<"main" | "settings">("main");
  const [autostart, setAutostart] = useState(false);
  const [targetsInput, setTargetsInput] = useState("");
  const [copied, setCopied] = useState(false);
  const [savedTargets, setSavedTargets] = useState(false);
  const [appVersion, setAppVersion] = useState("0.1.0");
  const [busyAction, setBusyAction] = useState(false);
  const [closedLidBusy, setClosedLidBusy] = useState(false);
  const [errorMsg, setErrorMsg] = useState<string | null>(null);

  useEffect(() => {
    getVersion()
      .then(setAppVersion)
      .catch(() => {});

    invoke<EngineStatus>("get_status")
      .then((st) => {
        setStatus(st);
        setTargetsInput(st.config.agentTargets.join(", "));
      })
      .catch((err) => setErrorMsg(String(err)));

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

  // Keyboard ergonomics: Escape returns from Settings or hides popover
  useEffect(() => {
    const onKeyDown = (e: KeyboardEvent) => {
      if (e.key !== "Escape") return;
      if (view === "settings") {
        setView("main");
      } else if (status?.config.trayVisible) {
        invoke("hide_popover").catch(() => {});
      }
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, [view, status?.config.trayVisible]);

  const lang: Lang = status?.config.language === "ko" ? "ko" : "en";
  const t = getStrings(lang, status?.platform ?? "windows");

  const handleSelectMode = async (source: PowerSource, mode: PowerMode) => {
    setBusyAction(true);
    setErrorMsg(null);
    try {
      const updated = await invoke<EngineStatus>("set_power_mode", {
        source,
        mode,
      });
      setStatus(updated);
    } catch (err) {
      setErrorMsg(`${t.errorPrefix} ${String(err)}`);
    } finally {
      setBusyAction(false);
    }
  };

  const handlePatchSettings = async (patch: Record<string, unknown>) => {
    setErrorMsg(null);
    try {
      const updated = await invoke<EngineStatus>("update_settings", { patch });
      setStatus(updated);
      return updated;
    } catch (err) {
      setErrorMsg(`${t.errorPrefix} ${String(err)}`);
      return null;
    }
  };

  const runClosedLidCommand = async (
    command: "authorize_macos_closed_lid" | "revoke_macos_closed_lid"
  ) => {
    setClosedLidBusy(true);
    setErrorMsg(null);
    try {
      const updated = await invoke<EngineStatus>(command);
      setStatus(updated);
    } catch (err) {
      const msg = String(err);
      if (!msg.includes("auth_cancelled")) {
        setErrorMsg(`${t.errorPrefix} ${msg}`);
      }
    } finally {
      setClosedLidBusy(false);
    }
  };

  const handleAuthorizeClosedLid = async () => {
    if (closedLidBusy) return;
    await runClosedLidCommand("authorize_macos_closed_lid");
  };

  const handleRevokeClosedLid = async () => {
    if (closedLidBusy) return;
    await runClosedLidCommand("revoke_macos_closed_lid");
  };

  const handleToggleClosedLid = async () => {
    if (!status || closedLidBusy) return;
    const enabling = !status.config.macosClosedLidEnabled;
    if (enabling && !status.closedLidAuthorized) {
      await handleAuthorizeClosedLid();
      return;
    }
    setClosedLidBusy(true);
    let reauthNeeded = false;
    try {
      const updated = await handlePatchSettings({
        macosClosedLidEnabled: enabling,
      });
      reauthNeeded = Boolean(
        enabling && updated && !updated.closedLidAuthorized
      );
    } finally {
      setClosedLidBusy(false);
    }
    if (reauthNeeded) {
      await handleAuthorizeClosedLid();
    }
  };

  const handleToggleAutostart = async () => {
    setErrorMsg(null);
    try {
      if (autostart) {
        await disableAutostart();
        setAutostart(false);
      } else {
        await enableAutostart();
        setAutostart(true);
      }
    } catch (err) {
      setErrorMsg(`${t.errorPrefix} ${String(err)}`);
    }
  };

  const handleSaveTargets = async () => {
    const parsed = targetsInput
      .split(",")
      .map((s) => s.trim())
      .filter(Boolean);
    const ok = await handlePatchSettings({ agentTargets: parsed });
    if (ok) {
      setSavedTargets(true);
      setTimeout(() => setSavedTargets(false), 1500);
    }
  };

  const handleCopyHook = () => {
    const port = status?.config.hookPort ?? 47831;
    const cmd = `curl -X POST http://127.0.0.1:${port}/agent/start -d '{"id":"task1","name":"claude"}'`;
    navigator.clipboard?.writeText(cmd);
    setCopied(true);
    setTimeout(() => setCopied(false), 1500);
  };

  const handleCancelCountdown = async () => {
    try {
      const updated = await invoke<EngineStatus>("cancel_sleep_countdown");
      setStatus(updated);
    } catch (err) {
      setErrorMsg(`${t.errorPrefix} ${String(err)}`);
    }
  };

  // Skeleton loading state (no spinner in middle of content)
  if (!status) {
    return (
      <div className="instrument-shell flex h-screen w-screen flex-col gap-4 rounded-2xl p-4">
        <div className="h-7 w-40 rounded-md bg-slate-500/15" />
        <div className="recessed-bay h-14 rounded-xl" />
        <div className="switch-track h-16 rounded-xl" />
        <div className="switch-track h-16 rounded-xl" />
      </div>
    );
  }

  const isAc = status.powerSource === "ac";
  const trayVisible = status.config.trayVisible;

  const renderTelemetryBay = () => {
    if (status.sleepCountdownSecs !== null) {
      return (
        <div
          aria-live="polite"
          className="recessed-bay flex items-center justify-between rounded-xl px-3.5 py-3"
        >
          <div className="flex items-center gap-2.5">
            <span
              aria-hidden="true"
              className="led-pulse h-2 w-2 shrink-0 rounded-full bg-amber-400"
            />
            <div>
              <div className="flex items-center gap-1.5 text-xs font-semibold">
                <ShieldAlert
                  aria-hidden="true"
                  strokeWidth={1.75}
                  className="h-3.5 w-3.5 text-amber-400"
                />
                <span>
                  {t.statusCountdown}{" "}
                  <span className="font-data text-amber-400">
                    {status.sleepCountdownSecs}
                    {t.seconds}
                  </span>
                </span>
              </div>
              <div className="mt-0.5 text-[11px] text-[var(--text-muted)]">
                {status.lidOverrideActive ? t.lidProtected : t.screenNormal}
              </div>
            </div>
          </div>
          <button
            type="button"
            onClick={handleCancelCountdown}
            className="rounded-lg border border-amber-400/40 bg-amber-500/15 px-2.5 py-1 text-[11px] font-semibold text-amber-400 transition-colors hover:bg-amber-500/25 active:opacity-80"
          >
            {t.cancelSleep}
          </button>
        </div>
      );
    }

    const ledColor = status.isKeepingAwake
      ? status.activeMode === "always_on"
        ? "bg-emerald-400 led-pulse"
        : "bg-sky-400 led-pulse"
      : status.activeMode === "agent_aware"
        ? "bg-sky-400/70"
        : "bg-slate-400/70";

    const headline = status.isKeepingAwake
      ? status.activeMode === "always_on"
        ? t.statusAwakeAlways
        : t.statusAwakeAgent
      : status.activeMode === "agent_aware"
        ? t.statusArmed
        : t.statusDefault;

    const subline =
      status.isKeepingAwake && status.lidOverrideActive
        ? `${t.lidProtected} · ${t.screenNormal}`
        : t.screenNormal;

    return (
      <div
        aria-live="polite"
        className="recessed-bay flex items-center justify-between rounded-xl px-3.5 py-3"
      >
        <div className="flex min-w-0 items-center gap-2.5">
          <span
            aria-hidden="true"
            className={`h-2 w-2 shrink-0 rounded-full ${ledColor}`}
          />
          <div className="min-w-0">
            <div className="truncate text-xs font-semibold tracking-tight">
              {headline}
            </div>
            <div className="mt-0.5 truncate text-[11px] text-[var(--text-muted)]">
              {subline}
            </div>
          </div>
        </div>
        {status.batteryPercent !== null && (
          <div className="ml-3 flex shrink-0 flex-col items-end">
            <span className="font-data text-xs font-semibold">
              {status.batteryPercent}%
            </span>
            <div
              className="mt-1 h-1 w-10 overflow-hidden rounded-full bg-slate-500/20"
              aria-hidden="true"
            >
              <div
                className={`h-full rounded-full transition-[width] duration-200 ${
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
    }[] = [
      {
        id: "agent_aware",
        label: t.modeAgentAware,
        tip: t.tipAgentAware,
        icon: Bot,
        dotColor: "bg-sky-400",
      },
      {
        id: "always_on",
        label: t.modeAlwaysOn,
        tip: t.tipAlwaysOn,
        icon: Zap,
        dotColor: "bg-emerald-400",
      },
      {
        id: "default",
        label: t.modeDefault,
        tip: t.tipDefault,
        icon: Moon,
        dotColor: "bg-slate-400",
      },
    ];

    const handleRadioKeyDown = (
      e: React.KeyboardEvent<HTMLButtonElement>,
      idx: number
    ) => {
      if (e.key !== "ArrowRight" && e.key !== "ArrowLeft") return;
      e.preventDefault();
      const nextIdx =
        e.key === "ArrowRight"
          ? (idx + 1) % modes.length
          : (idx - 1 + modes.length) % modes.length;
      handleSelectMode(source, modes[nextIdx].id);
    };

    return (
      <section className="space-y-2">
        <div className="flex items-center justify-between px-0.5">
          <Tooltip text={sectionTip}>
            <div className="flex cursor-help items-center gap-2 leading-none">
              {source === "ac" ? (
                <Plug
                  aria-hidden="true"
                  strokeWidth={1.75}
                  className="h-3.5 w-3.5 shrink-0 text-sky-400"
                />
              ) : (
                <Battery
                  aria-hidden="true"
                  strokeWidth={1.75}
                  className="h-3.5 w-3.5 shrink-0 text-emerald-400"
                />
              )}
              <span className="text-xs font-semibold tracking-tight">
                {title}
              </span>
            </div>
          </Tooltip>

          {isCurrentSource ? (
            <span className="inline-flex items-center gap-1.5 text-[11px] font-medium text-[var(--accent-sky)]">
              <span
                aria-hidden="true"
                className="h-1.5 w-1.5 shrink-0 rounded-full bg-[var(--accent-sky)]"
              />
              {t.activeBadge}
            </span>
          ) : (
            <span className="text-[11px] text-[var(--text-muted)]">
              {t.standbyBadge}
            </span>
          )}
        </div>

        <div
          role="radiogroup"
          aria-label={title}
          className="switch-track grid grid-cols-3 gap-1 rounded-xl p-1"
        >
          {modes.map((m, idx) => {
            const Icon = m.icon;
            const active = selectedMode === m.id;
            return (
              <Tooltip key={m.id} text={m.tip}>
                <button
                  type="button"
                  role="radio"
                  aria-checked={active}
                  disabled={busyAction}
                  data-active={active}
                  onClick={() => handleSelectMode(source, m.id)}
                  onKeyDown={(e) => handleRadioKeyDown(e, idx)}
                  className="tactile-switch relative flex w-full flex-col items-center justify-center gap-1 rounded-lg px-2 py-2.5 text-[11px] font-medium leading-tight"
                >
                  <span
                    aria-hidden="true"
                    className={`absolute top-1.5 right-1.5 h-1.5 w-1.5 rounded-full transition-opacity duration-150 ${
                      active ? `${m.dotColor} opacity-100` : "opacity-0"
                    }`}
                  />
                  <Icon
                    aria-hidden="true"
                    strokeWidth={1.75}
                    className="h-3.5 w-3.5 shrink-0"
                  />
                  <span className="min-w-0 max-w-full whitespace-nowrap truncate">
                    {m.label}
                  </span>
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
            <Power
              aria-hidden="true"
              strokeWidth={1.75}
              className="h-3.5 w-3.5 text-[var(--accent-sky)]"
            />
          </div>
          <div className="flex items-center gap-2" data-tauri-drag-region>
            <span
              className="text-xs font-semibold tracking-tight"
              data-tauri-drag-region
            >
              {t.appTitle}
            </span>
            <span className="flex items-center gap-1 text-[11px] text-[var(--text-muted)]">
              {isAc ? (
                <BatteryCharging
                  aria-hidden="true"
                  strokeWidth={1.75}
                  className="h-3 w-3 shrink-0 text-[var(--accent-sky)]"
                />
              ) : (
                <Battery
                  aria-hidden="true"
                  strokeWidth={1.75}
                  className="h-3 w-3 shrink-0 text-[var(--accent-emerald)]"
                />
              )}
              {isAc ? t.acShort : t.dcShort}
            </span>
          </div>
        </div>

        <div className="flex items-center gap-1">
          <Tooltip
            text={trayVisible ? t.tipTrayToggleOn : t.tipTrayToggleOff}
            position="bottom"
          >
            <button
              type="button"
              aria-pressed={trayVisible}
              onClick={() => handlePatchSettings({ trayVisible: !trayVisible })}
              className={`rounded-md p-1.5 transition-colors duration-150 active:opacity-75 ${
                trayVisible
                  ? "text-[var(--accent-sky)] hover:bg-sky-400/10"
                  : "text-[var(--text-muted)] hover:bg-slate-500/15"
              }`}
              aria-label="Toggle tray icon"
            >
              {trayVisible ? (
                <Eye aria-hidden="true" strokeWidth={1.75} className="h-3.5 w-3.5" />
              ) : (
                <EyeOff aria-hidden="true" strokeWidth={1.75} className="h-3.5 w-3.5" />
              )}
            </button>
          </Tooltip>

          <Tooltip text={t.tipLanguage} position="bottom">
            <button
              type="button"
              onClick={() =>
                handlePatchSettings({ language: lang === "en" ? "ko" : "en" })
              }
              className="rounded-md p-1.5 text-[var(--text-secondary)] transition-colors duration-150 hover:bg-slate-500/15 hover:text-[var(--text-primary)] active:opacity-75"
              aria-label="Switch language"
            >
              <Languages aria-hidden="true" strokeWidth={1.75} className="h-3.5 w-3.5" />
            </button>
          </Tooltip>

          <Tooltip
            text={view === "main" ? t.tipSettings : t.tipBack}
            position="bottom"
          >
            <button
              type="button"
              aria-expanded={view === "settings"}
              onClick={() => setView(view === "main" ? "settings" : "main")}
              className="rounded-md p-1.5 text-[var(--text-secondary)] transition-colors duration-150 hover:bg-slate-500/15 hover:text-[var(--text-primary)] active:opacity-75"
              aria-label={view === "main" ? t.settingsTitle : t.tipBack}
            >
              {view === "main" ? (
                <Settings aria-hidden="true" strokeWidth={1.75} className="h-3.5 w-3.5" />
              ) : (
                <ArrowLeft aria-hidden="true" strokeWidth={1.75} className="h-3.5 w-3.5" />
              )}
            </button>
          </Tooltip>

          {trayVisible && (
            <button
              type="button"
              onClick={() => invoke("hide_popover")}
              className="rounded-md p-1.5 text-[var(--text-muted)] transition-colors duration-150 hover:bg-slate-500/15 hover:text-[var(--text-primary)] active:opacity-75"
              aria-label="Hide window"
            >
              <X aria-hidden="true" strokeWidth={1.75} className="h-3.5 w-3.5" />
            </button>
          )}
        </div>
      </header>

      {/* Inline error banner (only shown on real Tauri invoke failure) */}
      {errorMsg && (
        <div
          role="alert"
          className="mx-4 mt-3 flex items-center justify-between gap-2 rounded-lg border border-rose-500/35 bg-rose-500/12 px-3 py-2 text-[11px] text-rose-400"
        >
          <span className="truncate">{errorMsg}</span>
          <button
            type="button"
            onClick={() => setErrorMsg(null)}
            className="shrink-0 font-semibold hover:underline"
          >
            {t.dismissLabel}
          </button>
        </div>
      )}

      {/* Persistent amber notice banner for macOS closed-lid auth / restore failures */}
      {(status.lastNotice === "closed_lid_restore_failed" ||
        status.lastNotice === "closed_lid_auth_required") && (
        <div
          role="alert"
          className="mx-4 mt-3 flex items-start gap-2 rounded-lg border border-amber-500/35 bg-amber-500/12 px-3 py-2 text-[11px] leading-relaxed text-amber-800 dark:text-amber-300"
        >
          <ShieldAlert
            aria-hidden="true"
            strokeWidth={1.75}
            className="mt-0.5 h-3.5 w-3.5 shrink-0 text-amber-600 dark:text-amber-400"
          />
          <span className="min-w-0">
            {status.lastNotice === "closed_lid_restore_failed"
              ? t.noticeRestoreFailed
              : t.noticeAuthRequired}
          </span>
        </div>
      )}

      {/* Body */}
      <main className="flex-1 space-y-4 overflow-y-auto scroll-py-3 p-4">
        {view === "main" ? (
          <>
            {renderTelemetryBay()}

            {renderChannelRow(
              "ac",
              t.pluggedIn,
              t.tipAcSection,
              status.config.acMode,
              isAc
            )}

            <div className="border-t border-[var(--hairline)]" />

            {renderChannelRow(
              "dc",
              t.onBattery,
              t.tipDcSection,
              status.config.dcMode,
              !isAc
            )}

            <div className="border-t border-[var(--hairline)]" />

            {/* Agent Activity Strip */}
            <section className="space-y-2">
              <div className="flex items-center justify-between px-0.5 leading-none">
                <span className="text-[11px] font-semibold text-[var(--text-secondary)]">
                  {t.agentsTitle}
                </span>
                <span className="font-data text-[11px] text-[var(--text-muted)]">
                  {status.busyAgents.length} {t.busyLabel}
                </span>
              </div>

              {status.busyAgents.length === 0 &&
              status.idleAgents.length === 0 ? (
                <p className="px-0.5 text-[11px] text-[var(--text-muted)]">
                  {t.noAgents}
                </p>
              ) : (
                <div className="flex flex-wrap gap-2">
                  {status.busyAgents.map((a, idx) => (
                    <span
                      key={`b-${a.pid}-${idx}`}
                      className="recessed-bay inline-flex min-w-0 max-w-full items-center gap-1.5 rounded-md px-2 py-1 text-[11px] font-medium text-[var(--text-primary)]"
                    >
                      <span
                        aria-hidden="true"
                        className="h-1.5 w-1.5 shrink-0 rounded-full bg-[var(--accent-sky)]"
                      />
                      <span className="min-w-0 whitespace-nowrap truncate">
                        {a.name}
                      </span>
                      {a.source === "process" ? (
                        <span className="font-data shrink-0 text-[11px] text-[var(--text-muted)]">
                          {a.cpuPercent}%
                        </span>
                      ) : null}
                    </span>
                  ))}
                  {status.idleAgents.map((a, idx) => (
                    <span
                      key={`i-${a.pid}-${idx}`}
                      className="inline-flex min-w-0 max-w-full items-center gap-1.5 rounded-md border border-[var(--hairline)] px-2 py-1 text-[11px] text-[var(--text-muted)]"
                    >
                      <span
                        aria-hidden="true"
                        className="h-1.5 w-1.5 shrink-0 rounded-full bg-slate-500/60"
                      />
                      <span className="min-w-0 whitespace-nowrap truncate">
                        {a.name} · {t.idleLabel}
                      </span>
                    </span>
                  ))}
                </div>
              )}
            </section>
          </>
        ) : (
          <div className="space-y-4">
            <div className="flex items-center justify-between">
              <span className="text-xs font-semibold text-[var(--text-secondary)]">
                {t.settingsTitle}
              </span>
              <span className="font-data text-[11px] text-[var(--text-muted)]">
                v{appVersion}
              </span>
            </div>

            {/* Toggles */}
            <div className="divide-y divide-[var(--hairline)] rounded-xl border border-[var(--hairline)]">
              <div className="flex items-center justify-between px-3 py-2.5">
                <div className="pr-3">
                  <div className="text-xs font-semibold">{t.trayIconLabel}</div>
                  <div className="mt-0.5 text-[11px] text-[var(--text-muted)]">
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
                  <div className="mt-0.5 text-[11px] text-[var(--text-muted)]">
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

              {status.platform === "macos" && (
                <div className="space-y-2 px-3 py-2.5">
                  <div className="flex items-center justify-between">
                    <div className="min-w-0 pr-3">
                      <Tooltip text={t.closedLidHeatWarning} position="bottom">
                        <span
                          tabIndex={0}
                          className="inline-flex cursor-help items-center gap-1.5 rounded text-xs font-semibold focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-[var(--accent-sky)]"
                        >
                          <span>{t.closedLidLabel}</span>
                          <ShieldAlert
                            aria-hidden="true"
                            strokeWidth={1.75}
                            className="h-3.5 w-3.5 shrink-0 text-amber-600 dark:text-amber-400"
                          />
                        </span>
                      </Tooltip>
                      <div className="mt-0.5 text-[11px] text-[var(--text-muted)]">
                        {t.closedLidDesc}
                      </div>
                    </div>
                    <button
                      type="button"
                      role="switch"
                      aria-label={t.closedLidLabel}
                      aria-checked={status.config.macosClosedLidEnabled}
                      disabled={closedLidBusy}
                      onClick={handleToggleClosedLid}
                      className={`relative h-5 w-9 shrink-0 rounded-full border border-[var(--hairline)] transition-colors duration-150 disabled:opacity-50 ${
                        status.config.macosClosedLidEnabled
                          ? "bg-sky-500"
                          : "bg-slate-600/40"
                      }`}
                    >
                      <span
                        className={`absolute top-0.5 left-0.5 h-3.5 w-3.5 rounded-full bg-slate-100 shadow-sm transition-transform duration-150 ${
                          status.config.macosClosedLidEnabled
                            ? "translate-x-4"
                            : "translate-x-0"
                        }`}
                      />
                    </button>
                  </div>

                  <div className="flex items-center justify-between gap-2">
                    <span
                      className={`inline-flex items-center gap-1.5 rounded-md border px-2 py-0.5 text-[11px] font-medium ${
                        status.closedLidAuthorized
                          ? "border-emerald-500/30 bg-emerald-500/12 text-emerald-700 dark:text-emerald-300"
                          : "border-amber-500/30 bg-amber-500/12 text-amber-800 dark:text-amber-300"
                      }`}
                    >
                      <span
                        aria-hidden="true"
                        className={`h-1.5 w-1.5 shrink-0 rounded-full ${
                          status.closedLidAuthorized
                            ? "bg-emerald-500 dark:bg-emerald-400"
                            : "bg-amber-500 dark:bg-amber-400"
                        }`}
                      />
                      {status.closedLidAuthorized
                        ? t.closedLidAuthorized
                        : t.closedLidNeedsAuth}
                    </span>

                    {status.closedLidAuthorized ? (
                      <button
                        type="button"
                        disabled={closedLidBusy}
                        onClick={handleRevokeClosedLid}
                        className="rounded-md border border-rose-500/35 bg-rose-500/10 px-2.5 py-1 text-[11px] font-semibold text-rose-600 transition-colors hover:bg-rose-500/20 active:opacity-80 disabled:opacity-50 dark:text-rose-400"
                      >
                        {t.closedLidRevoke}
                      </button>
                    ) : (
                      <button
                        type="button"
                        disabled={closedLidBusy}
                        onClick={handleAuthorizeClosedLid}
                        className="rounded-md border border-sky-400/40 bg-sky-500/15 px-2.5 py-1 text-[11px] font-semibold text-[var(--accent-sky)] transition-colors hover:bg-sky-500/25 active:opacity-80 disabled:opacity-50"
                      >
                        {t.closedLidAuthorize}
                      </button>
                    )}
                  </div>
                </div>
              )}
            </div>

            {/* Sliders */}
            <div className="recessed-bay space-y-3 rounded-xl p-3">
              <div>
                <div className="mb-1.5 flex items-center justify-between leading-none">
                  <Tooltip text={t.graceTip}>
                    <span className="cursor-help text-xs font-semibold">
                      {t.graceLabel}
                    </span>
                  </Tooltip>
                  <span className="font-data text-xs font-semibold text-[var(--accent-sky)]">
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
                  <Tooltip text={t.batteryFloorTip}>
                    <span className="cursor-help text-xs font-semibold">
                      {t.batteryFloorLabel}
                    </span>
                  </Tooltip>
                  <span className="font-data text-xs font-semibold text-[var(--accent-emerald)]">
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
              <Tooltip text={t.targetsTip}>
                <label
                  htmlFor="agent-targets-input"
                  className="block cursor-help text-xs font-semibold"
                >
                  {t.targetsLabel}
                </label>
              </Tooltip>
              <div className="flex gap-2">
                <input
                  id="agent-targets-input"
                  type="text"
                  value={targetsInput}
                  onChange={(e) => setTargetsInput(e.target.value)}
                  className="recessed-bay font-data h-9 flex-1 rounded-lg px-2.5 text-xs outline-none"
                />
                <button
                  type="button"
                  onClick={handleSaveTargets}
                  className="inline-flex h-9 items-center gap-1 rounded-lg border border-sky-400/40 bg-sky-500/15 px-3 text-xs font-semibold text-[var(--accent-sky)] transition-colors duration-150 hover:bg-sky-500/25 active:opacity-80"
                >
                  {savedTargets ? (
                    <>
                      <Check aria-hidden="true" strokeWidth={1.75} className="h-3.5 w-3.5 shrink-0" /> {t.savedLabel}
                    </>
                  ) : (
                    t.saveTargets
                  )}
                </button>
              </div>
            </div>

            {/* Hook Endpoint */}
            <div className="space-y-1.5">
              <div className="flex items-center justify-between leading-none">
                <Tooltip text={t.hookTip}>
                  <span className="cursor-help text-xs font-semibold">
                    {t.hookLabel}
                  </span>
                </Tooltip>
                <button
                  type="button"
                  onClick={handleCopyHook}
                  className="font-data inline-flex items-center gap-1 text-[11px] font-medium text-[var(--accent-sky)] hover:underline"
                >
                  {copied ? (
                    <>
                      <Check aria-hidden="true" strokeWidth={1.75} className="h-3 w-3 shrink-0" /> {t.copied}
                    </>
                  ) : (
                    <>
                      <Copy aria-hidden="true" strokeWidth={1.75} className="h-3 w-3 shrink-0" /> curl
                    </>
                  )}
                </button>
              </div>
              <code className="recessed-bay font-data block rounded-lg px-2.5 py-2 text-[11px] text-[var(--text-secondary)]">
                http://127.0.0.1:{status.config.hookPort}/agent/start|end
              </code>
            </div>

            {/* Quit */}
            <button
              type="button"
              onClick={() => invoke("quit_app")}
              className="w-full rounded-xl border border-rose-500/35 bg-rose-500/10 py-2.5 text-xs font-semibold text-rose-400 transition-colors duration-150 hover:bg-rose-500/20 active:opacity-80"
            >
              {t.quitApp}
            </button>
          </div>
        )}
      </main>
    </div>
  );
}
