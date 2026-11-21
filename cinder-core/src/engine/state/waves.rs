//! State tracking for active wave controllers and scheduled spawns.

use serde::{Deserialize, Serialize};

use crate::content::types::ActorSpawnScheduleDefinition;

/// Operational status of a wave controller.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WaveControllerStatus {
    /// Start conditions met; initial delay timer is counting down before Wave 1.
    Delayed,
    /// Actively running waves and schedules.
    Active,
    /// Peaceful intermission / cooldown between waves for exploration and missions.
    Cooldown,
    /// Finished all waves (if non-repeating) or stopped by stop conditions.
    Completed,
}

/// Runtime state of an active actor spawn schedule.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ActiveScheduleState {
    pub id: String,
    pub schedule: ActorSpawnScheduleDefinition,
    #[serde(default, alias = "started_at_minute")]
    pub started_at_seconds: u32,
    pub dispatched_count: usize,
    pub stopped: bool,
}

/// Runtime state of a wave controller (e.g. siege or perimeter assault).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct WaveControllerState {
    pub id: String,
    pub status: WaveControllerStatus,
    /// Seconds when this controller was initiated.
    #[serde(default, alias = "started_at_minute")]
    pub started_at_seconds: u32,
    /// Index into `controller_def.waves`.
    pub current_wave_index: usize,
    /// Seconds when the current wave began.
    pub current_wave_started_at: u32,
    /// Number of times the entire wave list has looped (for repeating controllers).
    pub cycle_count: u32,
    /// Continuous or batched spawn schedules running under this controller.
    #[serde(default)]
    pub active_schedules: Vec<ActiveScheduleState>,
}
