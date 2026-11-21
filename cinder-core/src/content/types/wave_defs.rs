//! Wave and siege definitions for dynamic, clock-driven hostile waves.

use serde::{Deserialize, Serialize};

use super::{ActorDefinition, AdvanceEffect, Condition};

fn default_actor_spawn_batch_size() -> usize {
    1
}

/// Configuration for periodic or batched actor spawns during a wave or siege.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ActorSpawnScheduleDefinition {
    /// Optional schedule identifier (defaults to template_id if omitted).
    #[serde(default)]
    pub id: Option<String>,
    pub template_id: String,
    pub room_id: String,
    #[serde(default = "default_actor_spawn_batch_size")]
    pub batch_size: usize,
    #[serde(default, alias = "interval_minutes")]
    pub interval_seconds: u32,
    pub total_count: usize,
    #[serde(default)]
    pub stop_story_var: String,
    #[serde(default)]
    pub rout_on_stop: bool,
    #[serde(default)]
    pub rout_message: String,
    #[serde(default)]
    pub party_order: Option<String>,
}

/// A discrete wave in a wave controller.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WaveDefinition {
    pub id: String,
    /// Duration of this wave in real-time seconds before advancing to next wave.
    /// 0 means the wave lasts indefinitely (or until controller stops).
    #[serde(default, alias = "duration_minutes")]
    pub duration_seconds: u32,
    /// Optional override for cooldown seconds following this specific wave.
    #[serde(default, alias = "cooldown_minutes")]
    pub cooldown_seconds: Option<u32>,
    #[serde(default)]
    pub on_start_effects: Vec<AdvanceEffect>,
    #[serde(default)]
    pub narrative_lines: Vec<String>,
    #[serde(default)]
    pub start_message: Option<String>,
    #[serde(default)]
    pub spawns: Vec<ActorSpawnScheduleDefinition>,
    #[serde(default)]
    pub actors: Vec<ActorDefinition>,
}

impl PartialEq for WaveDefinition {
    fn eq(&self, other: &Self) -> bool {
        self.id == other.id
            && self.duration_seconds == other.duration_seconds
            && self.cooldown_seconds == other.cooldown_seconds
            && self.on_start_effects == other.on_start_effects
            && self.narrative_lines == other.narrative_lines
            && self.start_message == other.start_message
            && self.spawns == other.spawns
    }
}

impl Eq for WaveDefinition {}

/// A wave controller managing a sequence of waves (e.g. a siege or endless survival).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct WaveControllerDefinition {
    pub id: String,
    /// Conditions that must be met for this wave controller to start.
    /// If empty and start_signal is None, starts at game creation.
    #[serde(default)]
    pub start_conditions: Vec<Condition>,
    #[serde(default)]
    pub start_signal: Option<String>,
    /// Global stop conditions (e.g. "story_var:soma_awakened=true").
    #[serde(default)]
    pub stop_conditions: Vec<Condition>,
    #[serde(default)]
    pub stop_story_var: Option<String>,
    /// If true, despawns living non-allied instances spawned by this controller upon stopping.
    #[serde(default)]
    pub rout_on_stop: bool,
    #[serde(default)]
    pub rout_message: Option<String>,
    /// Seconds of delay before Wave 1 begins after controller starts.
    #[serde(default, alias = "initial_delay_minutes")]
    pub initial_delay_seconds: u32,
    /// Seconds of peace/cooldown between waves before the next wave begins.
    #[serde(default, alias = "wave_cooldown_minutes")]
    pub wave_cooldown_seconds: u32,
    /// Optional message emitted when a wave completes and cooldown begins.
    #[serde(default)]
    pub cooldown_message: Option<String>,
    /// Ordered list of waves.
    #[serde(default)]
    pub waves: Vec<WaveDefinition>,
    /// If true, loops back to wave 0 after completing the last wave.
    #[serde(default)]
    pub repeating: bool,
    /// Stat scaling multiplier added per loop cycle (e.g. 0.25).
    #[serde(default)]
    pub cycle_scale: Option<f32>,
    /// If true, dynamically generates new waves rather than terminating or statically looping.
    #[serde(default)]
    pub dynamic_expansion: bool,
}

/// Top-level definition loaded from `waves.json`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum WavesDefinition {
    #[default]
    Empty,
    List(Vec<WaveControllerDefinition>),
    Object {
        #[serde(default)]
        controllers: Vec<WaveControllerDefinition>,
    },
}

impl WavesDefinition {
    pub fn controllers(&self) -> &[WaveControllerDefinition] {
        match self {
            WavesDefinition::Empty => &[],
            WavesDefinition::List(list) => list.as_slice(),
            WavesDefinition::Object { controllers } => controllers.as_slice(),
        }
    }

    pub fn controller(&self, id: &str) -> Option<&WaveControllerDefinition> {
        self.controllers().iter().find(|c| c.id == id)
    }
}
