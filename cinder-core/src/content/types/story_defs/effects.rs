use super::SurvivorRewardDefinition;
use crate::content::types::Condition;
use crate::engine::state::ActorStance;
use serde::{Deserialize, Deserializer, Serialize};
use serde_json::Value;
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

/// Unified declarative world mutation shared across beats, interactions,
/// sequences, waves, feature destruction, and rule hooks.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum WorldEffect {
    AdjustActorStat {
        actor_id: String,
        stat: String,
        #[serde(deserialize_with = "deserialize_i32ish")]
        delta: i32,
    },
    /// Refills the party's combat resource pools, optionally for a single fee.
    RestorePlayerPartyResources {
        #[serde(default)]
        fee: u32,
        #[serde(default)]
        restored_message: String,
        #[serde(default)]
        already_full_message: String,
        #[serde(default)]
        insufficient_funds_message: String,
    },
    AdjustPairStat {
        participant_a_id: String,
        participant_b_id: String,
        stat: String,
        #[serde(deserialize_with = "deserialize_i32ish")]
        delta: i32,
    },
    /// Sets a story variable and optionally narrates pack-authored message keys.
    SetStoryVar {
        key: String,
        value: String,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        messages: Vec<String>,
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
    /// Uses up an item the player carries, saying so ("You use the key.").
    ConsumeItem { item_id: String },
    /// Transfers or grants an item into the player's inventory with acquisition
    /// narration and `item_acquired` signals.
    AcquireItem {
        item_id: String,
        #[serde(default)]
        from_actor_id: Option<String>,
    },
    /// Awards XP to an actor, triggering promotions/level-ups when thresholds are reached.
    AwardXp {
        #[serde(default)]
        actor_id: String,
        amount: u32,
    },
    /// Grants a declared skill to an actor. Omitted actor id targets the player.
    GrantSkill {
        skill_id: String,
        #[serde(default)]
        actor_id: Option<String>,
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
    /// Runs a world hook, for outcomes too involved to list as effects.
    RunHook { hook_id: String },
    /// Sends a signal that stages can advance on.
    EmitSignal { signal: String },
    /// Activates an objective stage by id.
    ActivateStage { stage_id: String },
    /// Makes an actor walk with the player, or stay where they are.
    SetFollowsPlayer {
        actor_id: String,
        #[serde(default = "default_follows")]
        follows: bool,
    },
    /// Turns an actor into an ally (and optionally a follower). `messages` are
    /// pack-authored message keys rendered with `{actor}` for narration.
    ConvertActorToAlly {
        actor_id: String,
        #[serde(default)]
        follows_player: bool,
        #[serde(default)]
        messages: Vec<String>,
    },
    /// Sets an actor's stance and follower state directly.
    SetActorStance {
        actor_id: String,
        stance: ActorStance,
        #[serde(default)]
        follows_player: bool,
        #[serde(default)]
        messages: Vec<String>,
    },
    /// Sets the stance of matching living actors carrying `tag`.
    SetStanceByTag(SetStanceByTagEffect),
    /// Assigns a standing order to an actor (e.g. `deploy <room>`, `guard`, `patrol`).
    SetPartyOrder { actor_id: String, order: String },
    /// Sets a standing order for every living actor carrying `tag`.
    SetPartyOrderByTag { tag: String, order: String },
    /// Moves one or more actors to a designated room.
    MoveActors {
        #[serde(default)]
        actor_id: Option<String>,
        #[serde(default)]
        tag: Option<String>,
        #[serde(default)]
        stance: Option<ActorStance>,
        /// Moves every living actor that follows the player, wherever they are.
        #[serde(default)]
        following_player: bool,
        room_id: String,
    },
    /// Defeats every living actor carrying `tag`.
    DefeatActorsByTag { tag: String },
    /// Wakes every allied, living, dormant actor in the player's room whose
    /// stage `stage_id` is triggered by a story variable, by setting that
    /// variable. `none_message` is narrated when there was no one to wake.
    AwakenAlliesInRoom {
        stage_id: String,
        #[serde(default)]
        none_message: String,
    },
    /// Instantiates a new runtime actor from an authored template.
    SpawnActor {
        template_id: String,
        #[serde(default)]
        room_id: Option<String>,
        #[serde(default)]
        stance: Option<ActorStance>,
        #[serde(default)]
        follows_player: bool,
        #[serde(default)]
        messages: Vec<String>,
        #[serde(default)]
        scale_with_actor_id: Option<String>,
        #[serde(default)]
        scale_stat: Option<String>,
        #[serde(default)]
        max_active_instances: Option<usize>,
        #[serde(default)]
        max_instances_messages: Vec<String>,
    },
    /// Plot beat rendered through the pack's message table.
    NarrateMessage {
        key: String,
        #[serde(default)]
        vars: Vec<(String, String)>,
        #[serde(default)]
        generate_commentary: bool,
    },
    /// In-room character speech rendered in dialogue style and tracked in conversation memory.
    ActorSpeech(ActorSpeechEffect),
    ResolveSurvivorRewards {
        rewards: Vec<SurvivorRewardDefinition>,
        survivor_count_story_var: String,
        #[serde(default)]
        all_survived_story_var: String,
        #[serde(default)]
        all_survived_message: String,
    },
    /// Moves the player into an already-generated dungeon floor or marks an
    /// uncharted floor as pending AI generation behind the transition window.
    DescendToFloor {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        floor_number: Option<u32>,
    },
    /// Respawns regular (non-boss) dungeon monsters and refreshes floor
    /// healing springs while preserving opened chests and defeated guardians.
    RespawnDungeonFloors,
    /// Revives a fallen recoverable delver whose corpse item is carried by the
    /// player, restoring them to life in the current room and recording their
    /// gratitude in personal memory.
    ReviveFallenDelver { corpse_item_id: String },
    /// Claims all pending Guild recovery bounties from a `BountyRegistrar`,
    /// paying out floor-scaled currency and XP rewards.
    ClaimRecoveryBounties,
    /// Displays one posted Guild commission (when `quest_id` is set) or checks
    /// the Commission Board when empty.
    ReadQuestBoard {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        quest_id: Option<String>,
    },
    /// Accepts a posted Guild commission directly from the board and prompts any
    /// `QuestRegistrar` present in the room to remark on it.
    AcceptQuest { quest_id: String },
    /// Turns in a completed Guild commission to a `QuestRegistrar` (or delivery
    /// recipient), consuming required items, paying rewards, and recording its lore fact.
    CompleteQuest { quest_id: String },
    /// Records an examined lore site for an `InvestigateSite` commission and
    /// narrates its clue and progress.
    StudyQuestSite { quest_id: String, site_id: String },
}

/// Payload for [`WorldEffect::SetStanceByTag`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SetStanceByTagEffect {
    pub tag: String,
    pub stance: ActorStance,
    #[serde(default)]
    pub from_stances: Vec<ActorStance>,
    #[serde(default)]
    pub follows_player: bool,
    #[serde(default)]
    pub messages: Vec<String>,
}

/// Payload for [`WorldEffect::ActorSpeech`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ActorSpeechEffect {
    pub actor_id: String,
    #[serde(default)]
    pub target_id: Option<String>,
    #[serde(default)]
    pub text: Option<String>,
    #[serde(default)]
    pub key: Option<String>,
    #[serde(default)]
    pub vars: Vec<(String, String)>,
}

fn default_follows() -> bool {
    true
}

fn default_grant_count() -> u32 {
    1
}

fn deserialize_i32ish<'de, D>(deserializer: D) -> Result<i32, D::Error>
where
    D: Deserializer<'de>,
{
    let value = Value::deserialize(deserializer)?;
    match value {
        Value::Number(number) => number
            .as_i64()
            .ok_or_else(|| serde::de::Error::custom("delta must be an integer"))
            .and_then(|value| {
                i32::try_from(value).map_err(|_| serde::de::Error::custom("delta out of range"))
            }),
        Value::String(text) => text
            .parse::<i32>()
            .map_err(|_| serde::de::Error::custom("delta string must parse as i32")),
        other => Err(serde::de::Error::custom(format!(
            "delta must be an integer or integer string, got {other}"
        ))),
    }
}
