import type { Platform } from "./types";

export type Lang = "en" | "ko";

export const translations = {
  en: {
    appTitle: "Power Manager",
    pluggedIn: "With Power Adapter",
    onBattery: "Without Power Adapter",
    acShort: "Plugged In",
    dcShort: "Battery",
    activeBadge: "Active",
    standbyBadge: "Standby",
    savedLabel: "Saved",
    dismissLabel: "Dismiss",
    errorPrefix: "Could not apply change:",
    modeAgentAware: "Agent-Aware",
    modeAlwaysOn: "Always-On",
    modeDefault: "Default",
    tipAgentAware:
      "Keep laptop awake even when folded while an AI agent is actively running. Automatically sleeps after the grace period once tasks finish.",
    tipAlwaysOn:
      "Keep laptop awake at all times (even when folded), regardless of whether any agent is running.",
    tipDefault:
      "Restore Windows default power and lid-close behavior.",
    tipAcSection:
      "Mode applied automatically whenever the power adapter is connected.",
    tipDcSection:
      "Mode applied automatically whenever running on battery power.",
    tipTrayToggleOn:
      "Tray icon is ON. Click to hide the tray icon (window will appear on taskbar instead).",
    tipTrayToggleOff:
      "Tray icon is OFF. Click to show the status icon in the Windows system tray.",
    tipSettings: "Open settings (grace period, battery floor, agents, hooks)",
    tipBack: "Back to power controls",
    tipLanguage: "Switch language (EN / 한국어)",
    statusAwakeAgent: "Keeping Awake • Agent Running",
    statusAwakeAlways: "Keeping Awake • Always-On",
    statusArmed: "Agent-Aware Armed • Waiting for Agent",
    statusDefault: "Default Mode • Windows Power Active",
    statusCountdown: "Agents finished • Sleeping in",
    cancelSleep: "Cancel",
    lidProtected: "Lid-close sleep paused",
    screenNormal: "Screen turns off normally",
    agentsTitle: "Detected Agents",
    noAgents: "No watched agents running",
    busyLabel: "busy",
    idleLabel: "idle at prompt",
    settingsTitle: "Settings",
    trayIconLabel: "System Tray Icon",
    trayIconDesc: "Show ON/OFF icon in tray (hiding keeps app on taskbar)",
    autostartLabel: "Run at Windows Startup",
    autostartDesc: "Launch automatically when you sign in",
    graceLabel: "Auto-Sleep Grace Period",
    graceTip:
      "Wait this many seconds after agents finish before sleeping (only sleeps if lid is closed or you are idle).",
    batteryFloorLabel: "Battery Safety Floor",
    batteryFloorTip:
      "Force sleep on battery if charge drops to or below this level, even in Always-On or Agent-Aware mode.",
    targetsLabel: "Watched Agent Processes",
    targetsTip:
      "Comma-separated process or CLI names to monitor (e.g. claude, agy, codex, opencode, gemini).",
    saveTargets: "Save",
    hookLabel: "Local Hook Endpoint",
    hookTip:
      "Optional: POST to /agent/start and /agent/end for exact task start/completion signals.",
    copied: "Copied!",
    quitApp: "Quit & Restore Windows Defaults",
    seconds: "s",
    closedLidLabel: "Closed-Lid Override",
    closedLidDesc:
      "Keep MacBook awake when folded without an external display (uses pmset disablesleep).",
    closedLidHeatWarning:
      "Warning: A folded MacBook with sleep disabled can overheat inside a bag. The battery safety floor is the only automatic backstop. Without this enabled, idle keep-awake and AC + external display clamshell mode still work with zero prompts.",
    closedLidAuthorized: "Authorized",
    closedLidNeedsAuth: "Requires Admin Setup",
    closedLidAuthorize: "Authorize",
    closedLidRevoke: "Revoke",
    noticeAuthRequired:
      "Closed-Lid Override requires admin authorization in Settings. Idle keep-awake and AC + external display clamshell mode still work.",
    noticeRestoreFailed:
      "Failed to restore macOS sleep setting. Re-authorize Closed-Lid Override in Settings or run: sudo pmset -a disablesleep 0",
  },
  ko: {
    appTitle: "Power Manager",
    pluggedIn: "전원 어댑터 연결 시",
    onBattery: "배터리 사용 시",
    acShort: "어댑터 연결",
    dcShort: "배터리",
    activeBadge: "적용 중",
    standbyBadge: "대기",
    savedLabel: "저장됨",
    dismissLabel: "닫기",
    errorPrefix: "설정을 적용하지 못했습니다:",
    modeAgentAware: "에이전트 연동",
    modeAlwaysOn: "항상 켜짐",
    modeDefault: "기본 모드",
    tipAgentAware:
      "에이전트가 작업 중일 때는 노트북을 덮어도 켜진 상태를 유지하고, 작업이 끝나면 유예 시간 후 자동으로 절전 모드로 전환합니다.",
    tipAlwaysOn:
      "에이전트 실행 여부와 관계없이 노트북을 덮어도 항상 켜진 상태를 유지합니다.",
    tipDefault:
      "Windows 기본 전원 및 덮개 닫기 설정으로 복원합니다.",
    tipAcSection: "전원 어댑터가 연결되면 자동으로 적용되는 모드입니다.",
    tipDcSection: "어댑터 없이 배터리로 사용할 때 자동으로 적용되는 모드입니다.",
    tipTrayToggleOn:
      "트레이 아이콘 켜짐. 클릭하면 트레이 아이콘을 숨기고 작업 표시줄에 표시합니다.",
    tipTrayToggleOff:
      "트레이 아이콘 꺼짐. 클릭하면 Windows 시스템 트레이에 상태 아이콘을 표시합니다.",
    tipSettings: "설정 열기 (유예 시간, 배터리 안전선, 에이전트 목록, 훅)",
    tipBack: "전원 제어 화면으로 돌아가기",
    tipLanguage: "언어 전환 (EN / 한국어)",
    statusAwakeAgent: "켜짐 유지 중 • 에이전트 작업 감지",
    statusAwakeAlways: "켜짐 유지 중 • 항상 켜짐 모드",
    statusArmed: "에이전트 감지 대기 중",
    statusDefault: "기본 모드 • Windows 전원 설정 사용 중",
    statusCountdown: "작업 완료 • 자동 절전까지",
    cancelSleep: "취소",
    lidProtected: "덮개 절전 방지 중",
    screenNormal: "화면은 정상적으로 꺼짐",
    agentsTitle: "감지된 에이전트",
    noAgents: "실행 중인 감시 대상 에이전트 없음",
    busyLabel: "작업 중",
    idleLabel: "대기 중",
    settingsTitle: "설정",
    trayIconLabel: "시스템 트레이 아이콘",
    trayIconDesc: "트레이에 ON/OFF 아이콘 표시 (끄면 작업 표시줄에 유지)",
    autostartLabel: "Windows 시작 시 자동 실행",
    autostartDesc: "로그인할 때 자동으로 실행합니다",
    graceLabel: "작업 완료 후 절전 유예 시간",
    graceTip:
      "에이전트 작업 종료 후 절전까지 대기할 시간입니다. 덮개가 닫혀 있거나 유휴 상태일 때만 절전됩니다.",
    batteryFloorLabel: "배터리 안전 하한선",
    batteryFloorTip:
      "배터리 사용 중 잔량이 이 수치 이하로 떨어지면 항상 켜짐/에이전트 모드에서도 안전하게 절전합니다.",
    targetsLabel: "감시할 에이전트 프로세스",
    targetsTip:
      "쉼표로 구분된 프로세스/CLI 이름 목록 (예: claude, agy, codex, opencode, gemini)",
    saveTargets: "저장",
    hookLabel: "로컬 훅 엔드포인트",
    hookTip:
      "선택 사항: /agent/start 및 /agent/end로 POST 요청을 보내 정확한 작업 시작/종료를 알릴 수 있습니다.",
    copied: "복사됨!",
    quitApp: "종료 (Windows 기본 설정 복원)",
    seconds: "초",
    closedLidLabel: "덮개 닫힘 유지 (Closed-Lid)",
    closedLidDesc:
      "외부 모니터 없이 덮개를 닫아도 MacBook이 잠들지 않게 유지합니다 (pmset disablesleep 사용).",
    closedLidHeatWarning:
      "경고: 잠자기가 비활성화된 상태로 덮개를 닫고 가방에 넣으면 과열될 수 있습니다. 배터리 안전 하한선이 유일한 자동 안전장치입니다. 이 옵션을 켜지 않아도 유휴 켜짐 유지와 전원+외부 모니터 클램쉘 모드는 관리자 암호 없이 정상 작동합니다.",
    closedLidAuthorized: "승인됨",
    closedLidNeedsAuth: "관리자 설정 필요",
    closedLidAuthorize: "권한 승인",
    closedLidRevoke: "권한 해제",
    noticeAuthRequired:
      "덮개 닫힘 유지를 사용하려면 설정에서 관리자 승인이 필요합니다. 유휴 켜짐 유지와 전원+외부 모니터 클램쉘 모드는 계속 작동합니다.",
    noticeRestoreFailed:
      "macOS 잠자기 설정 복원에 실패했습니다. 설정에서 덮개 닫힘 유지를 다시 승인하거나 다음 명령을 실행하세요: sudo pmset -a disablesleep 0",
  },
} as const;

export type Strings = Record<keyof typeof translations.en, string>;

const macOverrides: Record<Lang, Partial<Strings>> = {
  en: {
    tipAgentAware:
      "Keep Mac awake while an AI agent is actively running (and when folded if Closed-Lid Override is enabled in Settings, or on AC + external display). Automatically sleeps after the grace period once tasks finish.",
    tipAlwaysOn:
      "Keep Mac awake at all times regardless of agent activity (and when folded if Closed-Lid Override is enabled in Settings, or on AC + external display).",
    tipDefault: "Restore macOS default power and sleep behavior.",
    tipTrayToggleOn:
      "Menu bar icon is ON. Click to hide it (window will appear in Dock instead).",
    tipTrayToggleOff:
      "Menu bar icon is OFF. Click to show the status icon in the macOS menu bar.",
    statusDefault: "Default Mode • macOS Power Active",
    trayIconLabel: "Menu Bar Icon",
    trayIconDesc: "Show ON/OFF icon in menu bar (hiding keeps app in Dock)",
    autostartLabel: "Launch at Login",
    quitApp: "Quit & Restore macOS Defaults",
  },
  ko: {
    tipAgentAware:
      "에이전트가 작업 중일 때 켜진 상태를 유지하고, 작업이 끝나면 유예 시간 후 자동으로 절전합니다. (외부 모니터 없이 덮은 상태 유지는 설정에서 덮개 닫힘 절전 방지를 켜야 합니다.)",
    tipAlwaysOn:
      "에이전트 실행 여부와 관계없이 항상 켜진 상태를 유지합니다. (외부 모니터 없이 덮은 상태 유지는 설정에서 덮개 닫힘 절전 방지를 켜야 합니다.)",
    tipDefault: "macOS 기본 전원 및 잠자기 설정으로 복원합니다.",
    tipTrayToggleOn:
      "메뉴 막대 아이콘 켜짐. 클릭하면 숨기고 Dock에 표시합니다.",
    tipTrayToggleOff:
      "메뉴 막대 아이콘 꺼짐. 클릭하면 macOS 메뉴 막대에 상태 아이콘을 표시합니다.",
    statusDefault: "기본 모드 • macOS 전원 설정 사용 중",
    trayIconLabel: "메뉴 막대 아이콘",
    trayIconDesc: "메뉴 막대에 ON/OFF 아이콘 표시 (끄면 Dock에 유지)",
    autostartLabel: "로그인 시 자동 실행",
    quitApp: "종료 (macOS 기본 설정 복원)",
  },
};

export function getStrings(lang: Lang, platform: Platform): Strings {
  const base: Strings = translations[lang];
  if (platform === "macos") {
    return { ...base, ...macOverrides[lang] };
  }
  return base;
}
