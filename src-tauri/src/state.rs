use crate::agent::DetectedAgent;
use crate::power::{
    apply_lid_actions, snapshot_lid_action, LidActionSnapshot, PowerSource, SystemPowerInfo,
    LID_ACTION_DO_NOTHING,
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
    pub lid_override_active: bool,
    pub had_busy_agent: bool,
    pub quiet_since: Option<Instant>,
    pub last_notice: Option<String>,
    pub last_status: Option<EngineStatus>,
}

impl RuntimeState {
    pub fn new() -> Self {
        let config = AppConfig::load();
        Self {
            config,
            lid_override_active: false,
            had_busy_agent: false,
            quiet_since: None,
            last_notice: None,
            last_status: None,
        }
    }

    /// Ensure we have captured the user's original Windows LIDACTION before overriding it.
    pub fn ensure_lid_snapshot(&mut self) {
        if self.config.lid_snapshot.is_none() {
            if let Ok(snap) = snapshot_lid_action() {
                self.config.lid_snapshot = Some(snap);
                let _ = self.config.save();
            }
        }
    }

    /// Apply or restore Windows LIDACTION based on whether override is requested.
    pub fn sync_lid_override(&mut self, should_override: bool, current_source: PowerSource) {
        if should_override && !self.lid_override_active {
            self.ensure_lid_snapshot();
            if let Some(snap) = &self.config.lid_snapshot {
                let (ac, dc) = match current_source {
                    PowerSource::Ac => (LID_ACTION_DO_NOTHING, snap.original_dc),
                    PowerSource::Dc => (snap.original_ac, LID_ACTION_DO_NOTHING),
                };
                if apply_lid_actions(ac, dc).is_ok() {
                    self.lid_override_active = true;
                }
            }
        } else if !should_override && self.lid_override_active {
            self.restore_lid_snapshot();
        } else if should_override && self.lid_override_active {
            // Re-sync in case power source flipped between AC and DC
            if let Some(snap) = &self.config.lid_snapshot {
                let (ac, dc) = match current_source {
                    PowerSource::Ac => (LID_ACTION_DO_NOTHING, snap.original_dc),
                    PowerSource::Dc => (snap.original_ac, LID_ACTION_DO_NOTHING),
                };
                let _ = apply_lid_actions(ac, dc);
            }
        }
    }

    pub fn restore_lid_snapshot(&mut self) {
        if let Some(snap) = &self.config.lid_snapshot {
            let _ = apply_lid_actions(snap.original_ac, snap.original_dc);
        }
        self.lid_override_active = false;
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
}
