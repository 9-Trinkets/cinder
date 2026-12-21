use super::SurvivorRewardDefinition;
use crate::content::types::Condition;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Debug, Serialize, Deserialize, Clone)]
#[serde(untagged)]
pub enum AdvanceSignal {
    Simple(String),
    Conditional {
        signal: String,
        #[serde(default)]
        conditions: Vec<Condition>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        next_stage_ids: Option<Vec<String>>,
    },
}

impl AdvanceSignal {
    pub fn signal(&self) -> &str {
        match self {
            Self::Simple(s) => s,
            Self::Conditional { signal, .. } => signal,
        }
    }

    pub fn conditions(&self) -> &[Condition] {
        match self {
            Self::Simple(_) => &[],
            Self::Conditional { conditions, .. } => conditions,
        }
    }

    pub fn next_stage_ids(&self) -> Option<&[String]> {
        match self {
            Self::Simple(_) => None,
            Self::Conditional { next_stage_ids, .. } => next_stage_ids.as_deref(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum AdvanceEffect {
    AdjustActorStat {
        actor_id: String,
        stat: String,
        delta: i32,
    },
    AdjustPairStat {
        participant_a_id: String,
        participant_b_id: String,
        stat: String,
        delta: i32,
    },
    SetStoryVar {
        key: String,
        value: String,
    },
    GrantItem {
        item_id: String,
        #[serde(default = "default_grant_count")]
        count: u32,
        #[serde(default)]
        message: String,
    },
    RemoveItem {
        item_id: String,
        #[serde(default = "default_grant_count")]
        count: u32,
        #[serde(default)]
        message: String,
    },
    /// Awards XP to an actor, triggering promotions/level-ups when thresholds are reached.
    AwardXp {
        #[serde(default)]
        actor_id: String,
        amount: u32,
    },
    /// Starts a scripted sequence from its first line. Its lines then play
    /// one per advancing turn, or all at once in this turn when `immediate` is
    /// set, for a message the player has just asked to see.
    QueueSequence {
        sequence_id: String,
        #[serde(default)]
        immediate: bool,
    },
    /// Puts a feature in a state. `feature` is a feature id in the player's room,
    /// or `room/feature`; empty means the feature that owns the interaction.
    SetFeatureState {
        #[serde(default)]
        feature: String,
        state: String,
    },
    /// Adjusts the structural integrity of a feature by delta (positive heals, negative damages).
    AdjustFeatureIntegrity {
        #[serde(default)]
        feature: String,
        delta: i32,
    },
    /// Restocks a feature: afterwards it holds exactly `items`, whatever it held
    /// before. `feature` is `room/feature`, or a feature id in the player's room.
    /// For a shelf that changes between acts.
    SetFeatureItems {
        feature: String,
        items: BTreeMap<String, u32>,
    },
    /// Uses up an item the player carries, saying so ("You use the key.").
    ConsumeItem {
        item_id: String,
    },
    /// Runs a world hook, for outcomes too involved to list as effects.
    RunHook {
        hook_id: String,
    },
    /// Sends a signal that stages can advance on.
    EmitSignal {
        signal: String,
    },
    /// Activates an objective stage by id.
    ActivateStage {
        stage_id: String,
    },
    /// Makes an actor walk with the player, or stay where they are.
    SetFollowsPlayer {
        actor_id: String,
        #[serde(default = "default_follows")]
        follows: bool,
    },
    /// Assigns an order to an actor (e.g. `deploy <room>`, `guard`, `patrol`).
    SetPartyOrder {
        actor_id: String,
        order: String,
    },
    ResolveSurvivorRewards {
        rewards: Vec<SurvivorRewardDefinition>,
        survivor_count_story_var: String,
        #[serde(default)]
        all_survived_story_var: String,
        #[serde(default)]
        all_survived_message: String,
    },
}

fn default_follows() -> bool {
    true
}

fn default_grant_count() -> u32 {
    1
}

/// Declarative specification for automatic story triggers and narrative epiphany scenes.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StoryTriggerDefinition {
    pub id: String,
    /// Story variable to check/set ensuring this trigger fires at most once.
    #[serde(default)]
    pub once_var: Option<String>,
    /// Optional item filter firing this trigger when the player observes a matching item.
    #[serde(default)]
    pub on_item_observed: Option<ItemEventFilter>,
    /// Optional item filter firing this trigger when the player acquires a matching item.
    #[serde(default)]
    pub on_item_acquired: Option<ItemEventFilter>,
    /// Global conditions required for the trigger to fire.
    #[serde(default)]
    pub when: Vec<Condition>,
    /// Actors required to be present in the player's room.
    #[serde(default)]
    pub actors_in_room: Vec<String>,
    /// Actor health percentage threshold requirement.
    #[serde(default)]
    pub actor_below_health_percent: Option<ActorHealthThreshold>,
    /// Actors required to be alive (> 0 HP).
    #[serde(default)]
    pub actors_alive: Vec<String>,
    /// Requires that no living hostiles are present in the room.
    #[serde(default)]
    pub no_hostiles_in_room: bool,
    /// Story variables set when the trigger fires.
    #[serde(default)]
    pub set_story_vars: BTreeMap<String, String>,
    /// Signals emitted to advance quest objectives.
    #[serde(default)]
    pub emit_signals: Vec<String>,
    /// Message keys played in order when the trigger fires.
    #[serde(default)]
    pub messages: Vec<String>,
}

/// Threshold requiring an actor's health percentage to fall below or equal a maximum.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ActorHealthThreshold {
    pub actor_id: String,
    pub max_percent: u32,
}

/// Filter matching an item by exact ID or declared tag on item events.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct ItemEventFilter {
    #[serde(default)]
    pub item_ids: Vec<String>,
    #[serde(default)]
    pub tags: Vec<String>,
}

impl ItemEventFilter {
    pub fn matches(&self, item_id: &str, item_tags: &[String]) -> bool {
        self.item_ids.iter().any(|id| id == item_id)
            || item_tags
                .iter()
                .any(|tag| self.tags.iter().any(|wanted| wanted == tag))
    }
}
