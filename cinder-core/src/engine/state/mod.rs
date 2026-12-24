use rand::Rng;

use crate::content::types::{
    ActorDefinition, ContentPack, ItemDefinition, OpeningMenuOptionDefinition, RoomDefinition,
    WaveDefinition,
};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet, HashMap};

pub mod variable_store;
pub use variable_store::{
    VariableDeclaration, VariableError, VariableScope, VariableStore, VariableType,
};

mod actor_display;
mod anchors;
mod clock;
mod conversation;
mod features;
mod inventory;
mod party;
mod relationships;
mod seeding;
mod sequences;
mod skills;
mod snapshot;
mod spawn;
mod stats;
mod tracking;
mod waves;

#[cfg(test)]
mod state_tests;

use party::seeded_parties;
use seeding::{
    initial_stage_menu_id, seeded_actor_equipment, seeded_actor_inventories, seeded_actor_levels,
    seeded_actor_skill_levels, seeded_actor_skill_sp, seeded_actor_skills, seeded_actor_stats,
    seeded_feature_item_stock, seeded_pair_stats, seeded_room_item_stock,
};

pub use actor_display::{
    display_actor_name, render_dynamic_story_text, resolved_actor_prompt_context,
};
pub use clock::Clock;
pub use conversation::{
    ConversationMemoryKind, ConversationMemoryLine, ConversationSummaryState, PendingReplyState,
};
pub use inventory::{Inventory, room_item_key};
pub use party::{PLAYER_PARTY_ID, Party};
pub use relationships::{ActorRelationship, ActorStance, RelationshipGraph};
pub use seeding::resolve_inventory_specs;
pub use sequences::ScriptedSequencePlayhead;
pub use snapshot::{TurnOutcome, WorldSnapshot};
pub use spawn::{SpawnActorConfig, SpawnActorOutcome, SpawnedActorInfo};
pub use stats::CombatState;
pub use tracking::ActorRegistry;
pub use waves::{ActiveScheduleState, WaveControllerState, WaveControllerStatus};

/// Current persisted `WorldState` format version. Version 1 predates the
/// version field and used floor-conquest milestone naming (`floor_summaries`,
/// `FloorDescentSummary`, `party_at_descent`); version 2 renamed those to
/// area transitions (`transition_summaries`, `TransitionSummary`,
/// `party_at_transition`).
pub const WORLD_STATE_VERSION: u32 = 2;

fn default_state_version() -> u32 {
    WORLD_STATE_VERSION
}

/// Legacy player id used by saves written before the id was recorded in
/// state. All historical packs used the `"player"` actor id.
fn default_player_actor_id() -> String {
    "player".to_string()
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum GamePhase {
    #[default]
    Active,
    ActEnded,
    GameEnded,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WorldState {
    /// Format version of this persisted state.
    #[serde(default = "default_state_version")]
    pub state_version: u32,
    pub current_room_id: String,
    /// The id of the player-controlled actor, resolved from
    /// `settings.combat.player_actor_id` at construction. Runtime code must
    /// compare identities against this rather than a literal `"player"` so a
    /// pack (e.g. a test fixture using `"blair"`) may name its player anything.
    #[serde(default = "default_player_actor_id")]
    pub player_actor_id: String,
    #[serde(flatten)]
    pub clock: Clock,
    #[serde(default)]
    pub phase: GamePhase,
    pub conversation_event_sequence: u64,
    pub conversation_memory: BTreeMap<String, Vec<ConversationMemoryLine>>,
    pub conversation_summaries: BTreeMap<String, ConversationSummaryState>,
    #[serde(flatten)]
    pub combat: CombatState,
    pub pending_replies: BTreeMap<String, PendingReplyState>,
    pub active_objective_stage_ids: Vec<String>,
    #[serde(flatten)]
    pub actors: ActorRegistry,
    #[serde(default)]
    pub stages_completed: usize,
    #[serde(default)]
    pub completed_stage_ids: BTreeSet<String>,
    /// States of room features that have them, keyed `room::feature`.
    #[serde(default)]
    pub feature_states: BTreeMap<String, String>,
    /// Structural integrity / health of room features, keyed `room::feature`.
    #[serde(default)]
    pub feature_integrity: BTreeMap<String, i32>,
    /// Items held by room features, keyed `room::feature::item`.
    #[serde(default, alias = "feature_consumable_stock")]
    pub feature_item_stock: BTreeMap<String, u32>,
    #[serde(flatten)]
    pub relations: RelationshipGraph,
    /// Faction-agnostic command groups keyed by party id. The player party
    /// gathers allies dynamically; AI parties carry authored members.
    #[serde(default)]
    pub parties: BTreeMap<String, Party>,
    pub active_menu_id: Option<String>,
    #[serde(default)]
    pub pending_menu_selections: Vec<String>,
    #[serde(default)]
    pub generated_menu_options: HashMap<String, Vec<OpeningMenuOptionDefinition>>,
    pub pending_projector_sequence_id: Option<String>,
    pub pending_projector_narrative_lines: Vec<String>,
    #[serde(default)]
    pub pending_paced_reveal: bool,
    pub story_vars: VariableStore,
    #[serde(default)]
    pub stage_started_minutes: BTreeMap<String, u32>,
    #[serde(default)]
    pub player_recent_room_ids: Vec<String>,
    #[serde(default, skip_serializing)]
    pub transcript: Vec<String>,
    #[serde(default)]
    pub last_transcript_line: Option<String>,
    #[serde(flatten)]
    pub inventory: Inventory,
    /// Playheads of content-declared scripted conversation sequences, keyed by
    /// sequence id. Every pack sequence is present at session creation; the
    /// opening sequence starts running.
    #[serde(default)]
    pub scripted_sequences: BTreeMap<String, ScriptedSequencePlayhead>,
    /// Summaries of completed areas / acts upon transition between areas,
    /// keyed by area / act id.
    #[serde(default)]
    pub transition_summaries: BTreeMap<String, TransitionSummary>,
    /// Counter for dynamically spawned actors to ensure unique instance IDs.
    #[serde(default)]
    pub spawn_counter: u32,
    /// Active temporary chalk anchors placed by tracing teleport-sigil (up to 3).
    /// Ordered from oldest to newest.
    #[serde(default)]
    pub chalk_anchors: Vec<String>,
    /// Runtime state for content-authored room protection rules, keyed by stage id.
    #[serde(default)]
    pub protection_rule_states: BTreeMap<String, ProtectionRuleState>,
    /// Runtime tracking for autonomous remote comms dispatches during offscreen party combat.
    #[serde(default)]
    pub offscreen_combat_states: BTreeMap<String, OffscreenCombatState>,
    /// Tracks periodic effect ambient cues emitted in the current turn to prevent
    /// duplicate audio/visual lines when multiple actors trigger in the same room.
    /// Key: `{room_id}::{effect_id}` or `{room_id}::{effect_id}::boss`, Value: turn_number.
    #[serde(default)]
    pub periodic_effects_reported: BTreeMap<String, u32>,
    /// Active wave controllers managing wave-based sieges or attacks. Keyed by controller ID.
    #[serde(default)]
    pub wave_controllers: BTreeMap<String, WaveControllerState>,
    /// Dynamically generated items that exist in this play session.
    #[serde(default)]
    pub dynamic_items: BTreeMap<String, ItemDefinition>,
    /// Dynamically generated actor definitions that exist in this play session.
    #[serde(default)]
    pub dynamic_actors: BTreeMap<String, ActorDefinition>,
    /// Dynamically generated wave definitions that exist in this play session.
    #[serde(default)]
    pub dynamic_waves: BTreeMap<String, WaveDefinition>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct OffscreenCombatState {
    pub engaged_at_turn: u32,
    pub last_dispatch_turn: u32,
    pub contact_dispatched: bool,
    pub low_health_dispatched: bool,
    #[serde(default)]
    pub reported_fallen_allies: BTreeSet<String>,
    #[serde(default)]
    pub newly_fallen_allies: Vec<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct ProtectionRuleState {
    pub next_actor_index: usize,
    pub at_risk_actor_id: Option<String>,
    pub breach_started_minutes: Option<u32>,
}

/// Summary milestone recorded upon transitioning from one area / act to the
/// next.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct TransitionSummary {
    pub area_id: String,
    pub area_name: String,
    pub completed_turn: u32,
    pub summary_text: String,
    #[serde(default)]
    pub party_at_transition: Vec<String>,
    #[serde(default)]
    pub transcript_line_count: usize,
}

impl WorldState {
    /// Deserializes a persisted state JSON blob.
    pub fn from_saved_json(raw: &str) -> Result<Self, String> {
        serde_json::from_str(raw).map_err(|e| format!("failed to deserialize state: {e}"))
    }

    pub fn new(content: &ContentPack) -> Self {
        let start_room_id = if content.opening.start_room_ids.is_empty() {
            content.opening.start_room_id.clone()
        } else {
            let ids = &content.opening.start_room_ids;
            let index = rand::thread_rng().gen_range(0..ids.len());
            ids[index].clone()
        };
        let mut actor_known_room_ids = content
            .onstage_actors()
            .map(|actor| (actor.id.clone(), BTreeSet::from([actor.room_id.clone()])))
            .collect::<BTreeMap<_, _>>();
        actor_known_room_ids.insert(
            content.settings.combat.player_actor_id.clone(),
            BTreeSet::from([start_room_id.clone()]),
        );
        let mut scripted_sequences = content
            .sequences
            .sequences
            .iter()
            .map(|sequence| (sequence.id.clone(), ScriptedSequencePlayhead::default()))
            .collect::<BTreeMap<_, _>>();
        if let Some(opening_sequence_id) = content.opening.opening_sequence_id.as_deref()
            && let Some(playhead) = scripted_sequences.get_mut(opening_sequence_id)
        {
            *playhead = ScriptedSequencePlayhead::queued();
        }
        let mut state = Self {
            state_version: WORLD_STATE_VERSION,
            current_room_id: start_room_id.clone(),
            player_actor_id: content.settings.combat.player_actor_id.clone(),
            clock: Clock {
                turn_number: 0,
                current_time_minutes: content.opening.start_time_minutes,
                current_time_seconds: 0,
            },
            phase: GamePhase::Active,
            conversation_event_sequence: 0,
            conversation_memory: BTreeMap::new(),
            conversation_summaries: BTreeMap::new(),
            combat: CombatState {
                actor_stat_defs: content.stats.actor.clone(),
                pair_stat_defs: content.stats.pair.clone(),
                pair_stats: seeded_pair_stats(content, &content.stats.pair),
                actor_stats: seeded_actor_stats(content, &content.stats.actor),
                initial_actor_stats: seeded_actor_stats(content, &content.stats.actor),
                initial_pair_stats: seeded_pair_stats(content, &content.stats.pair),
                actor_xp: BTreeMap::new(),
                actor_level: seeded_actor_levels(content),
                actor_skills: seeded_actor_skills(content),
                actor_skill_levels: seeded_actor_skill_levels(content),
                actor_skill_sp: seeded_actor_skill_sp(content, &seeded_actor_skill_levels(content)),
                next_hostile_strike_at: BTreeMap::new(),
                invisible_until_minute: None,
                action_cooldowns: BTreeMap::new(),
            },
            pending_replies: BTreeMap::new(),
            active_objective_stage_ids: content.beats.initial_stage_ids.clone(),
            actors: ActorRegistry {
                actor_room_overrides: content
                    .actors
                    .iter()
                    .filter(|actor| actor.starts_away)
                    .map(|actor| (actor.id.clone(), String::new()))
                    .collect(),
                actor_known_room_ids,
                actor_observed_room_ids: BTreeMap::new(),
                actor_known_feature_ids: BTreeMap::new(),
                actor_known_actor_ids: BTreeMap::new(),
                actor_recent_observation_notes: BTreeMap::new(),
                spawned_actors: BTreeMap::new(),
                actor_name_overrides: BTreeMap::new(),
                transformed_stages: BTreeMap::new(),
            },
            stages_completed: 0,
            completed_stage_ids: BTreeSet::new(),
            feature_states: BTreeMap::new(),
            feature_integrity: BTreeMap::new(),
            feature_item_stock: seeded_feature_item_stock(content),
            relations: RelationshipGraph {
                relationships: content
                    .actors
                    .iter()
                    .filter_map(|actor| {
                        actor
                            .initial_relationship
                            .map(|relationship| (actor.id.clone(), relationship))
                    })
                    .chain(
                        content
                            .actors
                            .iter()
                            .filter(|actor| {
                                actor.initial_hostile && actor.initial_relationship.is_none()
                            })
                            .map(|actor| {
                                (
                                    actor.id.clone(),
                                    ActorRelationship {
                                        stance: ActorStance::Hostile,
                                        follows_player: false,
                                    },
                                )
                            }),
                    )
                    .collect(),
                party_orders: BTreeMap::new(),
                followed_actors: BTreeMap::new(),
                followed_actor_id: None,
                party_reaction_ready_at: BTreeMap::new(),
            },
            parties: seeded_parties(content),
            active_menu_id: initial_stage_menu_id(content),
            pending_menu_selections: Vec::new(),
            generated_menu_options: HashMap::new(),
            pending_projector_sequence_id: None,
            pending_projector_narrative_lines: Vec::new(),
            pending_paced_reveal: false,
            story_vars: VariableStore::new(content.variables.clone()),
            stage_started_minutes: content
                .beats
                .initial_stage_ids
                .iter()
                .map(|stage_id| (stage_id.clone(), content.opening.start_time_minutes))
                .collect(),
            player_recent_room_ids: vec![start_room_id.clone()],
            transcript: Vec::new(),
            last_transcript_line: None,
            inventory: Inventory {
                player_inventory: content
                    .actor(&content.settings.combat.player_actor_id)
                    .map(|actor| seeding::resolve_inventory_specs(&actor.initial_inventory))
                    .unwrap_or_default(),
                room_item_stock: seeded_room_item_stock(content),
                room_item_charges: BTreeMap::new(),
                lingering_room_hazards: BTreeMap::new(),
                actor_inventories: seeded_actor_inventories(content),
                actor_equipment: seeded_actor_equipment(content),
                equipment: content
                    .actor(&content.settings.combat.player_actor_id)
                    .map(|actor| actor.initial_equipment.clone())
                    .unwrap_or_default(),
            },
            scripted_sequences,
            transition_summaries: BTreeMap::new(),
            spawn_counter: 0,
            chalk_anchors: Vec::new(),
            protection_rule_states: BTreeMap::new(),
            offscreen_combat_states: BTreeMap::new(),
            periodic_effects_reported: BTreeMap::new(),
            wave_controllers: BTreeMap::new(),
            dynamic_items: BTreeMap::new(),
            dynamic_actors: BTreeMap::new(),
            dynamic_waves: BTreeMap::new(),
        };
        let _ = crate::engine::waves::step_wave_controllers(&mut state, content);
        state
    }

    pub fn current_room<'a>(&self, content: &'a ContentPack) -> Option<&'a RoomDefinition> {
        content.room(&self.current_room_id)
    }

    /// Whether the player is currently under an active invisibility effect.
    pub fn is_player_invisible(&self) -> bool {
        self.combat
            .invisible_until_minute
            .is_some_and(|until| self.clock.current_time_minutes < until)
    }

    /// Minutes of invisibility remaining for the player, or 0 if visible.
    pub fn player_invisibility_remaining_minutes(&self) -> u32 {
        self.combat
            .invisible_until_minute
            .map(|until| until.saturating_sub(self.clock.current_time_minutes))
            .unwrap_or(0)
    }

    /// Looks up an actor definition by id, checking runtime spawned actors first
    /// and falling back to static pack actors.
    pub fn actor<'a>(
        &'a self,
        content: &'a ContentPack,
        actor_id: &str,
    ) -> Option<&'a ActorDefinition> {
        self.actors
            .spawned_actors
            .get(actor_id)
            .or_else(|| self.dynamic_actors.get(actor_id))
            .or_else(|| content.actor(actor_id))
    }

    /// Looks up an actor's display name, checking runtime name overrides first,
    /// then runtime spawned actors, and finally static pack actors.
    pub fn actor_display_name<'a>(
        &'a self,
        content: &'a ContentPack,
        actor_id: &str,
    ) -> Option<&'a str> {
        if let Some(name) = self.actors.actor_name_overrides.get(actor_id) {
            return Some(name.as_str());
        }
        self.actor(content, actor_id)
            .map(|actor| actor.name.as_str())
    }

    /// Whether the actor is offstage, checking runtime spawned actors and room overrides first.
    pub fn actor_is_offstage(&self, content: &ContentPack, actor_id: &str) -> bool {
        if self.actor_is_defeated(actor_id, &content.settings.combat.health_stat_id) {
            return true;
        }
        if self
            .actors
            .actor_room_overrides
            .get(actor_id)
            .is_some_and(|r| !r.trim().is_empty())
        {
            return false;
        }
        self.actor(content, actor_id)
            .is_some_and(|actor| actor.is_offstage())
    }

    /// Iterates all onstage actors across static content and runtime spawned actors.
    pub fn onstage_actors<'a>(
        &'a self,
        content: &'a ContentPack,
    ) -> impl Iterator<Item = &'a ActorDefinition> {
        content
            .actors
            .iter()
            .filter(move |actor| !self.actor_is_offstage(content, &actor.id))
            .chain(
                self.actors
                    .spawned_actors
                    .values()
                    .filter(move |actor| !self.actor_is_offstage(content, &actor.id)),
            )
    }

    /// Returns true if any onstage actor is currently hostile and not defeated.
    pub fn has_living_hostile_actors(&self, content: &ContentPack) -> bool {
        let health_stat = &content.settings.combat.health_stat_id;
        self.onstage_actors(content).any(|actor| {
            let rel = self.relationship(&actor.id);
            rel.stance == ActorStance::Hostile
                && !rel.follows_player
                && !self.actor_is_defeated(&actor.id, health_stat)
        })
    }

    /// Iterates all actors across static content and runtime spawned actors.
    pub fn actors<'a>(
        &'a self,
        content: &'a ContentPack,
    ) -> impl Iterator<Item = &'a ActorDefinition> {
        content
            .actors
            .iter()
            .chain(self.actors.spawned_actors.values())
    }
}

const MINUTES_PER_DAY: u32 = 24 * 60;

fn feature_key(room_id: &str, feature_id: &str) -> String {
    format!("{room_id}::{feature_id}")
}

fn feature_item_key(room_id: &str, feature_id: &str, item_id: &str) -> String {
    format!("{room_id}::{feature_id}::{item_id}")
}
