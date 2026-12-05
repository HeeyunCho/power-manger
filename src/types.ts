export type PowerSource = "ac" | "dc";
export type PowerMode = "agent_aware" | "always_on" | "default";
export type Platform = "windows" | "macos" | "other";

export interface DetectedAgent {
  name: string;
  pid: number;
  source: "process" | "hook";
  busy: boolean;
  cpuPercent: number;
  activeChildren: number;
}

export interface LidActionSnapshot {
  schemeGuid: string;
  originalAc: number;
  originalDc: number;
}

export interface AppConfig {
  acMode: PowerMode;
  dcMode: PowerMode;
  gracePeriodSecs: number;
  batterySafetyFloor: number;
  agentTargets: string[];
  hookPort: number;
  trayVisible: boolean;
  language: "en" | "ko";
  lidSnapshot: LidActionSnapshot | null;
  macosClosedLidEnabled: boolean;
}

export interface EngineStatus {
  powerSource: PowerSource;
  batteryPercent: number | null;
  isCharging: boolean;
  hasBattery: boolean;
  lidClosed: boolean;
  userIdleSecs: number;
  activeMode: PowerMode;
  isKeepingAwake: boolean;
  lidOverrideActive: boolean;
  busyAgents: DetectedAgent[];
  idleAgents: DetectedAgent[];
  sleepCountdownSecs: number | null;
  lastNotice: string | null;
  config: AppConfig;
  platform: Platform;
  closedLidAuthorized: boolean;
}
