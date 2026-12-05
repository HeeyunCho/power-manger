use crate::agent::DetectedAgent;
use crate::power::{
    apply_lid_actions, LidActionSnapshot, PowerSource, SystemPowerInfo, LID_ACTION_DO_NOTHING,
};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;
use std::time::Instant;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PowerMode {
    AgentAware,
    AlwaysOn,
    Default,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AppConfig {
    pub ac_mode: PowerMode,
    pub dc_mode: PowerMode,
    pub grace_period_secs: u64,
    pub battery_safety_floor: u8,
    pub agent_targets: Vec<String>,
    pub hook_port: u16,
    pub tray_visible: bool,
    pub language: String,
    pub lid_snapshot: Option<LidActionSnapshot>,
    #[serde(default)]
    pub macos_closed_lid_enabled: bool,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            ac_mode: PowerMode::AgentAware,
            dc_mode: PowerMode::Default,
            grace_period_secs: 60,
            battery_safety_floor: 15,
            agent_targets: vec![
                "claude".to_string(),
                "agy".to_string(),
                "antigravity".to_string(),
                "codex".to_string(),
                "opencode".to_string(),
                "gemini".to_string(),
            ],
            hook_port: 47831,
            tray_visible: true,
            language: "en".to_string(),
            lid_snapshot: None,
            macos_closed_lid_enabled: false,
        }
    }
}

impl AppConfig {
    pub fn config_path() -> PathBuf {
        let base = dirs::config_dir().unwrap_or_else(|| PathBuf::from("."));
        base.join("power-manger").join("config.json")
    }

    pub fn load() -> Self {
        let path = Self::config_path();
        if let Ok(raw) = fs::read_to_string(&path) {
            if let Ok(cfg) = serde_json::from_str::<AppConfig>(&raw) {
                return cfg;
            }
        }
        Self::default()
    }

    pub fn save(&self) -> Result<(), String> {
        let path = Self::config_path();
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).map_err(|e| format!("Failed to create config dir: {e}"))?;
        }
        let json = serde_json::to_string_pretty(self)
            .map_err(|e| format!("Failed to serialize config: {e}"))?;
        fs::write(&path, json).map_err(|e| format!("Failed to write config: {e}"))
    }

    pub fn mode_for(&self, source: PowerSource) -> PowerMode {
        match source {
            PowerSource::Ac => self.ac_mode,
            PowerSource::Dc => self.dc_mode,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EngineStatus {
    pub power_source: PowerSource,
    pub battery_percent: Option<u8>,
    pub is_charging: bool,
    pub has_battery: bool,
    pub lid_closed: bool,
    pub user_idle_secs: u64,
    pub active_mode: PowerMode,
    pub is_keeping_awake: bool,
    pub lid_override_active: bool,
    pub busy_agents: Vec<DetectedAgent>,
    pub idle_agents: Vec<DetectedAgent>,
    pub sleep_countdown_secs: Option<u64>,
    pub last_notice: Option<String>,
    pub config: AppConfig,
    pub platform: String,
    pub closed_lid_authorized: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PowerDecision {
    pub keep_awake: bool,
    pub override_lid_do_nothing: bool,
    pub trigger_sleep: bool,
    pub sleep_countdown_secs: Option<u64>,
    pub notice: Option<String>,
}

pub struct RuntimeState {
    pub config: AppConfig,
    /// Which power source currently has `LIDACTION = Do Nothing (0)` applied, if any.
    /// Prevents redundant `powercfg` subprocess spawns on every tick.
    pub lid_override_source: Option<PowerSource>,
    pub had_busy_agent: bool,
    pub quiet_since: Option<Instant>,
    pub last_notice: Option<String>,
    pub last_status: Option<EngineStatus>,
    pub closed_lid_authorized: bool,
    pub closed_lid_capable: bool,
    pub lid_revoke_in_progress: bool,
}

fn compute_closed_lid_capable(config: &AppConfig, authorized: bool) -> bool {
    match crate::power::current_platform() {
        "windows" => true,
        "macos" => config.macos_closed_lid_enabled && authorized,
        _ => false,
    }
}

/// Planned lid-action write to execute outside the state mutex.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LidWriteOp {
    None,
    Apply { ac: u32, dc: u32, override_source: Option<PowerSource> },
}

impl RuntimeState {
    pub fn new() -> Self {
        let config = AppConfig::load();
        let closed_lid_authorized = crate::power::is_closed_lid_authorized();
        let closed_lid_capable = compute_closed_lid_capable(&config, closed_lid_authorized);
        Self {
            config,
            lid_override_source: None,
            had_busy_agent: false,
            quiet_since: None,
            last_notice: None,
            last_status: None,
            closed_lid_authorized,
            closed_lid_capable,
            lid_revoke_in_progress: false,
        }
    }

    pub fn refresh_closed_lid_capability(&mut self, authorized: bool) {
        self.closed_lid_authorized = authorized;
        self.closed_lid_capable = compute_closed_lid_capable(&self.config, authorized);
    }

    pub fn record_lid_write_failure(&mut self, attempted_override: bool) {
        self.closed_lid_authorized = false;
        self.closed_lid_capable = false;
        self.last_notice = Some(if attempted_override {
            "closed_lid_auth_required".to_string()
        } else {
            "closed_lid_restore_failed".to_string()
        });
    }

    pub fn is_lid_override_active(&self) -> bool {
        self.lid_override_source.is_some()
    }

    /// Compute whether a `powercfg` write is actually needed.
    /// Returns `LidWriteOp::None` when already in the desired state (0 subprocesses!).
    pub fn plan_lid_sync(
        &self,
        should_override: bool,
        current_source: PowerSource,
    ) -> LidWriteOp {
        if self.lid_revoke_in_progress {
            return LidWriteOp::None;
        }
        let effective_override = should_override && self.closed_lid_capable;
        let desired_source = if effective_override {
            Some(current_source)
        } else {
            None
        };

        if self.lid_override_source == desired_source {
            return LidWriteOp::None;
        }

        let Some(snap) = &self.config.lid_snapshot else {
            return LidWriteOp::None;
        };

        let (ac, dc) = match desired_source {
            Some(PowerSource::Ac) => (LID_ACTION_DO_NOTHING, snap.original_dc),
            Some(PowerSource::Dc) => (snap.original_ac, LID_ACTION_DO_NOTHING),
            None => (snap.original_ac, snap.original_dc),
        };

        LidWriteOp::Apply {
            ac,
            dc,
            override_source: desired_source,
        }
    }

    #[cfg_attr(target_os = "macos", allow(dead_code))]
    pub fn restore_lid_snapshot(&mut self) {
        if let Some(snap) = &self.config.lid_snapshot {
            let _ = apply_lid_actions(snap.original_ac, snap.original_dc);
        }
        self.lid_override_source = None;
    }

    pub fn needs_lid_snapshot(&self, should_override: bool) -> bool {
        !self.lid_revoke_in_progress
            && should_override
            && self.closed_lid_capable
            && self.config.lid_snapshot.is_none()
    }

    pub fn set_lid_snapshot(&mut self, snap: LidActionSnapshot) {
        self.config.lid_snapshot = Some(snap);
    }

    pub fn evaluate_tick(
        &mut self,
        power: &SystemPowerInfo,
        lid_closed: bool,
        has_busy_agent: bool,
        now: Instant,
    ) -> PowerDecision {
        let active_mode = self.config.mode_for(power.source);
        let grace = self.config.grace_period_secs;

        // 1. Battery safety floor check (on battery, not charging, non-Default mode)
        if active_mode != PowerMode::Default
            && power.source == PowerSource::Dc
            && !power.is_charging
            && power
                .battery_percent
                .map(|pct| pct <= self.config.battery_safety_floor)
                .unwrap_or(false)
        {
            self.had_busy_agent = false;
            self.quiet_since = None;
            return PowerDecision {
                keep_awake: false,
                override_lid_do_nothing: false,
                trigger_sleep: true,
                sleep_countdown_secs: None,
                notice: Some("battery_floor_sleep".to_string()),
            };
        }

        match active_mode {
            PowerMode::Default => {
                self.had_busy_agent = false;
                self.quiet_since = None;
                PowerDecision {
                    keep_awake: false,
                    override_lid_do_nothing: false,
                    trigger_sleep: false,
                    sleep_countdown_secs: None,
                    notice: None,
                }
            }
            PowerMode::AlwaysOn => {
                self.had_busy_agent = false;
                self.quiet_since = None;
                PowerDecision {
                    keep_awake: true,
                    override_lid_do_nothing: true,
                    trigger_sleep: false,
                    sleep_countdown_secs: None,
                    notice: None,
                }
            }
            PowerMode::AgentAware => {
                if has_busy_agent {
                    self.had_busy_agent = true;
                    self.quiet_since = None;
                    PowerDecision {
                        keep_awake: true,
                        override_lid_do_nothing: true,
                        trigger_sleep: false,
                        sleep_countdown_secs: None,
                        notice: None,
                    }
                } else if self.had_busy_agent {
                    let quiet_start = *self.quiet_since.get_or_insert(now);
                    let elapsed = now.saturating_duration_since(quiet_start).as_secs();

                    if elapsed < grace {
                        let remaining = grace - elapsed;
                        PowerDecision {
                            keep_awake: true,
                            override_lid_do_nothing: true,
                            trigger_sleep: false,
                            sleep_countdown_secs: Some(remaining),
                            notice: None,
                        }
                    } else {
                        // Grace period expired!
                        self.had_busy_agent = false;
                        self.quiet_since = None;
                        if lid_closed || power.user_idle_secs >= grace {
                            PowerDecision {
                                keep_awake: false,
                                override_lid_do_nothing: false,
                                trigger_sleep: true,
                                sleep_countdown_secs: None,
                                notice: Some("agent_completed_sleep".to_string()),
                            }
                        } else {
                            // User is actively using the laptop with lid open; release lock without sleeping
                            PowerDecision {
                                keep_awake: false,
                                override_lid_do_nothing: false,
                                trigger_sleep: false,
                                sleep_countdown_secs: None,
                                notice: Some("agent_completed_user_active".to_string()),
                            }
                        }
                    }
                } else {
                    // AgentAware is armed, waiting for an agent to become busy
                    PowerDecision {
                        keep_awake: false,
                        override_lid_do_nothing: false,
                        trigger_sleep: false,
                        sleep_countdown_secs: None,
                        notice: None,
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    fn mock_power(source: PowerSource, battery: Option<u8>, idle: u64) -> SystemPowerInfo {
        SystemPowerInfo {
            source,
            battery_percent: battery,
            is_charging: source == PowerSource::Ac,
            has_battery: true,
            user_idle_secs: idle,
        }
    }

    #[test]
    fn agent_aware_stays_awake_then_sleeps_when_lid_closed_after_grace() {
        let mut st = RuntimeState::new();
        st.config.ac_mode = PowerMode::AgentAware;
        st.config.grace_period_secs = 60;

        let t0 = Instant::now();
        let p = mock_power(PowerSource::Ac, Some(80), 0);

        // Agent busy -> awake
        let d1 = st.evaluate_tick(&p, true, true, t0);
        assert!(d1.keep_awake);
        assert!(d1.override_lid_do_nothing);
        assert!(!d1.trigger_sleep);

        // Agent becomes quiet -> countdown starts
        let d2 = st.evaluate_tick(&p, true, false, t0 + Duration::from_secs(10));
        assert!(d2.keep_awake);
        assert_eq!(d2.sleep_countdown_secs, Some(60));

        // 30s later -> 30s remaining
        let d3 = st.evaluate_tick(&p, true, false, t0 + Duration::from_secs(40));
        assert!(d3.keep_awake);
        assert_eq!(d3.sleep_countdown_secs, Some(30));

        // 60s later with lid closed -> trigger sleep!
        let d4 = st.evaluate_tick(&p, true, false, t0 + Duration::from_secs(70));
        assert!(!d4.keep_awake);
        assert!(d4.trigger_sleep);
    }

    #[test]
    fn agent_aware_does_not_sleep_when_user_is_actively_typing_with_lid_open() {
        let mut st = RuntimeState::new();
        st.config.ac_mode = PowerMode::AgentAware;
        st.config.grace_period_secs = 60;

        let t0 = Instant::now();
        let p_active = mock_power(PowerSource::Ac, Some(80), 5);

        st.evaluate_tick(&p_active, false, true, t0);
        st.evaluate_tick(&p_active, false, false, t0 + Duration::from_secs(1));
        let d_end = st.evaluate_tick(&p_active, false, false, t0 + Duration::from_secs(65));
        assert!(!d_end.keep_awake);
        assert!(!d_end.trigger_sleep);
        assert_eq!(d_end.notice.as_deref(), Some("agent_completed_user_active"));
    }

    #[test]
    fn battery_safety_floor_forces_sleep_on_dc() {
        let mut st = RuntimeState::new();
        st.config.dc_mode = PowerMode::AlwaysOn;
        st.config.battery_safety_floor = 15;

        let p_low = mock_power(PowerSource::Dc, Some(14), 0);
        let d = st.evaluate_tick(&p_low, true, true, Instant::now());
        assert!(d.trigger_sleep);
        assert_eq!(d.notice.as_deref(), Some("battery_floor_sleep"));
    }

    #[test]
    fn plan_lid_sync_deduplicates_steady_state_writes() {
        let mut st = RuntimeState::new();
        st.closed_lid_capable = true;
        st.config.lid_snapshot = Some(LidActionSnapshot {
            scheme_guid: "test-guid".into(),
            original_ac: 1,
            original_dc: 1,
        });

        // First override on AC -> Apply(0, 1)
        let op1 = st.plan_lid_sync(true, PowerSource::Ac);
        assert_eq!(
            op1,
            LidWriteOp::Apply {
                ac: 0,
                dc: 1,
                override_source: Some(PowerSource::Ac)
            }
        );
        st.lid_override_source = Some(PowerSource::Ac);

        // Steady state on AC -> None (zero powercfg spawns!)
        assert_eq!(st.plan_lid_sync(true, PowerSource::Ac), LidWriteOp::None);

        // Switching to DC while still overriding -> Apply(1, 0)
        let op2 = st.plan_lid_sync(true, PowerSource::Dc);
        assert_eq!(
            op2,
            LidWriteOp::Apply {
                ac: 1,
                dc: 0,
                override_source: Some(PowerSource::Dc)
            }
        );
    }

    #[test]
    fn legacy_config_without_macos_closed_lid_deserializes_with_false_default() {
        let legacy_json = r#"{
            "acMode": "agent_aware",
            "dcMode": "default",
            "gracePeriodSecs": 60,
            "batterySafetyFloor": 15,
            "agentTargets": ["claude"],
            "hookPort": 47831,
            "trayVisible": true,
            "language": "en",
            "lidSnapshot": null
        }"#;
        let cfg: AppConfig = serde_json::from_str(legacy_json).expect("legacy config should parse");
        assert!(!cfg.macos_closed_lid_enabled);
    }

    #[test]
    fn closed_lid_incapable_blocks_overrides_but_still_restores_active_override() {
        let mut st = RuntimeState::new();
        st.closed_lid_capable = false;
        st.config.lid_snapshot = None;

        assert!(!st.needs_lid_snapshot(true));
        assert_eq!(st.plan_lid_sync(true, PowerSource::Ac), LidWriteOp::None);

        st.config.lid_snapshot = Some(LidActionSnapshot {
            scheme_guid: "macos-pmset".into(),
            original_ac: 1,
            original_dc: 1,
        });
        st.lid_override_source = Some(PowerSource::Ac);
        assert_eq!(
            st.plan_lid_sync(true, PowerSource::Ac),
            LidWriteOp::Apply {
                ac: 1,
                dc: 1,
                override_source: None
            }
        );
    }

    #[test]
    fn record_lid_write_failure_distinguishes_override_and_restore_and_preserves_retry() {
        let mut st = RuntimeState::new();
        st.closed_lid_authorized = true;
        st.closed_lid_capable = true;

        st.record_lid_write_failure(true);
        assert!(!st.closed_lid_authorized);
        assert!(!st.closed_lid_capable);
        assert_eq!(st.lid_override_source, None);
        assert_eq!(st.last_notice.as_deref(), Some("closed_lid_auth_required"));

        st.closed_lid_authorized = true;
        st.closed_lid_capable = true;
        st.lid_override_source = Some(PowerSource::Dc);
        st.record_lid_write_failure(false);
        assert!(!st.closed_lid_authorized);
        assert!(!st.closed_lid_capable);
        assert_eq!(st.lid_override_source, Some(PowerSource::Dc));
        assert_eq!(
            st.last_notice.as_deref(),
            Some("closed_lid_restore_failed")
        );
    }

    #[test]
    fn restore_plan_preserves_preexisting_disablesleep_snapshot() {
        let mut st = RuntimeState::new();
        st.closed_lid_capable = true;
        st.config.lid_snapshot = Some(LidActionSnapshot {
            scheme_guid: "macos-pmset".into(),
            original_ac: 0,
            original_dc: 0,
        });
        st.lid_override_source = Some(PowerSource::Ac);

        let op = st.plan_lid_sync(false, PowerSource::Ac);
        assert_eq!(
            op,
            LidWriteOp::Apply {
                ac: 0,
                dc: 0,
                override_source: None
            }
        );
    }

    #[test]
    fn lid_revoke_in_progress_suppresses_snapshot_and_lid_sync() {
        let mut st = RuntimeState::new();
        st.closed_lid_capable = true;
        st.lid_revoke_in_progress = true;
        assert!(!st.needs_lid_snapshot(true));

        st.config.lid_snapshot = Some(LidActionSnapshot {
            scheme_guid: "macos-pmset".into(),
            original_ac: 1,
            original_dc: 1,
        });
        assert_eq!(st.plan_lid_sync(true, PowerSource::Ac), LidWriteOp::None);
    }
}
