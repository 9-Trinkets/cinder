use super::Condition;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct OpeningDefinition {
    pub id: String,
    pub title: String,
    pub start_room_id: String,
    /// Optional list of candidate spawn rooms. When non-empty, the player
    /// starts in one chosen uniformly at random (fog of war: no fixed
    /// spawn). `start_room_id` remains the fallback when this is empty.
    #[serde(default)]
    pub start_room_ids: Vec<String>,
    #[serde(default = "default_opening_start_time_minutes")]
    pub start_time_minutes: u32,
    #[serde(default)]
    pub intro_text: String,
    #[serde(default)]
    pub intro_lines: Vec<crate::content::types::messages::PackMessage>,
    /// Cold system-voice lines layered under `intro_text` at session start,
    /// rendered as `NarrativeLineKind::System` (e.g. sigil teaching lines).
    #[serde(default)]
    pub system_lines: Vec<String>,
    /// Id of a scripted conversation sequence queued to play at session start
    /// (one line per advancing turn, before and alongside normal play). The
    /// opening exchange between Layla's narration and the handler uses this.
    #[serde(default)]
    pub opening_sequence_id: Option<String>,
    pub help_text: String,
    #[serde(default)]
    pub prompt_context: OpeningPromptContext,
}

fn default_opening_start_time_minutes() -> u32 {
    20 * 60
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct OpeningPromptContext {
    #[serde(default)]
    pub setting_notes: Vec<String>,
    #[serde(default)]
    pub subtext_notes: Vec<String>,
}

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

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SurvivorRewardDefinition {
    pub actor_id: String,
    pub unlock_story_var: String,
    pub item_id: String,
    #[serde(default)]
    pub message: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StageAssignmentDefinition {
    #[serde(default)]
    pub selection_label: String,
    #[serde(default)]
    pub prompt_instructions: String,
    #[serde(default)]
    pub initiator_actor_id: String,
    #[serde(default)]
    pub selected_room_id: String,
    #[serde(default)]
    pub remaining_room_id: String,
    #[serde(default)]
    pub selected_room_story_var: String,
    #[serde(default)]
    pub remaining_room_story_var: String,
    #[serde(default)]
    pub selected_host_story_var: String,
    #[serde(default)]
    pub remaining_host_story_var: String,
    #[serde(default = "default_stage_assignment_max_selected")]
    pub max_selected_actors: usize,
    #[serde(default = "default_stage_assignment_min_selected")]
    pub min_selected_actors: usize,
    #[serde(default = "default_stage_assignment_score_threshold")]
    pub score_threshold: i32,
    #[serde(default)]
    pub initiator_line_template: String,
    #[serde(default)]
    pub selected_line_template: String,
    #[serde(default)]
    pub remaining_line_template: String,
    #[serde(default)]
    pub group_story_var_key: String,
    #[serde(default)]
    pub remaining_group_story_var_key: String,
}

impl Default for StageAssignmentDefinition {
    fn default() -> Self {
        Self {
            selection_label: String::new(),
            prompt_instructions: String::new(),
            initiator_actor_id: String::new(),
            selected_room_id: String::new(),
            remaining_room_id: String::new(),
            selected_room_story_var: String::new(),
            remaining_room_story_var: String::new(),
            selected_host_story_var: String::new(),
            remaining_host_story_var: String::new(),
            max_selected_actors: default_stage_assignment_max_selected(),
            min_selected_actors: default_stage_assignment_min_selected(),
            score_threshold: default_stage_assignment_score_threshold(),
            initiator_line_template: String::new(),
            selected_line_template: String::new(),
            remaining_line_template: String::new(),
            group_story_var_key: String::new(),
            remaining_group_story_var_key: String::new(),
        }
    }
}

fn default_stage_assignment_max_selected() -> usize {
    2
}

fn default_stage_assignment_min_selected() -> usize {
    1
}

fn default_stage_assignment_score_threshold() -> i32 {
    50
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct BeatsDefinition {
    #[serde(default)]
    pub initial_stage_ids: Vec<String>,
    #[serde(default)]
    pub stages: Vec<BeatDefinition>,
    /// Topic keyword rules fired on player-involving speech. The engine only
    /// emits the declared advance signals; which words count as a topic is
    /// pack-authored content, not engine logic.
    #[serde(default)]
    pub topic_signals: Vec<SpeechTopicSignal>,
}

/// A pack-declared mapping from spoken topic keywords to beat advance signals.
/// The engine fires every `signals` entry when any `keywords` appear in the
/// spoken line or any `reply_keywords` appear in the line it replies to.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct SpeechTopicSignal {
    /// Advance signals emitted when a topic matches (e.g.
    /// `speech_topic:save_zayd`). Beats reference these in `advance_signals`.
    pub signals: Vec<String>,
    /// Lower-case substrings matched against the spoken line's text.
    #[serde(default)]
    pub keywords: Vec<String>,
    /// Lower-case substrings matched against the line the message replies to.
    #[serde(default)]
    pub reply_keywords: Vec<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct BeatDefinition {
    pub id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub quest_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub quest_title: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub quest_kind: Option<String>,
    #[serde(default)]
    pub summary: String,
    #[serde(default)]
    pub beat_note: String,
    #[serde(default)]
    pub update_message: String,
    /// Pack message key played once when this stage completes.
    ///
    /// Fires against the stage that was *completed*, not the stage being
    /// entered, so it also works for terminal stages (no `next_stage_ids`) —
    /// which `on_advance_effects` cannot, since those are read off the next
    /// stage and terminal stages return before any of them are applied. The
    /// message's own `voice` decides the line kind, so a
    /// `{ "voice": "handler" }` message renders as Handler comms.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub completion_message: Option<String>,
    /// Content-authored rewards and state changes applied once when this stage
    /// completes. Unlike `on_advance_effects`, these also work on terminal
    /// quest stages with no successor.
    #[serde(default)]
    pub completion_effects: Vec<AdvanceEffect>,
    #[serde(default)]
    pub next_chapter_preview: String,
    #[serde(default)]
    pub actor_relocations: Vec<ActorRelocationDefinition>,
    #[serde(default)]
    pub actor_spawn_schedule: Option<ActorSpawnScheduleDefinition>,
    #[serde(default)]
    pub protection_rule: Option<ProtectionRuleDefinition>,
    #[serde(default)]
    pub narrative_lines: Vec<String>,
    #[serde(default)]
    pub elapsed_minutes: u32,
    #[serde(default)]
    pub projector_sequence_var_key: String,
    /// A movie to play when this stage begins, by id.
    #[serde(default)]
    pub movie_id: String,
    /// Show the stage's narrative lines before its movie plays. By default they
    /// wait until the movie is closed.
    #[serde(default)]
    pub lines_before_movie: bool,
    #[serde(default)]
    pub end_act: bool,
    #[serde(default)]
    pub end_game: bool,
    #[serde(default)]
    pub advance_signals: Vec<AdvanceSignal>,
    #[serde(default)]
    pub next_stage_ids: Vec<String>,
    #[serde(default)]
    pub on_advance_effects: Vec<AdvanceEffect>,
    #[serde(default)]
    pub stage_assignment: Option<StageAssignmentDefinition>,
    #[serde(default)]
    pub open_menu: String,
    #[serde(default)]
    pub target_actor_story_var: String,
}

pub use super::wave_defs::ActorSpawnScheduleDefinition;

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ProtectionRuleDefinition {
    pub room_id: String,
    pub hostile_tag: String,
    #[serde(default)]
    pub protected_actor_ids: Vec<String>,
    pub breach_minutes: u32,
    #[serde(default)]
    pub warning_message: String,
    #[serde(default)]
    pub cleared_message: String,
    #[serde(default)]
    pub death_message: String,
    #[serde(default)]
    pub death_count_story_var: String,
    #[serde(default)]
    pub failure_death_count: usize,
    #[serde(default)]
    pub failure_story_var: String,
    #[serde(default)]
    pub failure_signal: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum MenuTriggerMode {
    Agreement,
    IntentClarified,
    #[default]
    AnySpeak,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct OpeningMenuDefinition {
    pub id: String,
    #[serde(default)]
    pub actor_id: String,
    #[serde(default)]
    pub stage_id: String,
    #[serde(default)]
    pub trigger_mode: MenuTriggerMode,
    #[serde(default)]
    pub dynamic: bool,
    #[serde(default)]
    pub generation_role: String,
    #[serde(default)]
    pub proposal_line: String,
    #[serde(default)]
    pub intent_guidance: String,
    #[serde(default)]
    pub selection_prompt: String,
    #[serde(default)]
    pub invalid_choice_text: String,
    #[serde(default)]
    pub selection_confirmation: String,
    #[serde(default)]
    pub selection_var_key: String,
    #[serde(default)]
    pub selection_id_var_key: String,
    #[serde(default)]
    pub max_selections: usize,
    #[serde(default)]
    pub min_selections: usize,
    /// The choices are only offered, and only accepted, while the player is in
    /// the same room as `actor_id`. Away from that actor the menu waits.
    #[serde(default)]
    pub requires_actor_present: bool,
    #[serde(default)]
    pub multi_selection_var_keys: Vec<String>,
    #[serde(default)]
    pub multi_selection_room_var_keys: Vec<String>,
    #[serde(default)]
    pub multi_selection_host_var_keys: Vec<String>,
    #[serde(default)]
    pub opening_narrative_lines: Vec<String>,
    #[serde(default)]
    pub narrative_lines: Vec<String>,
    #[serde(default)]
    pub options: Vec<OpeningMenuOptionDefinition>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ActorRelocationDefinition {
    pub actor_id: String,
    pub to_room_id: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct OpeningMenuOptionDefinition {
    pub id: String,
    pub title: String,
    pub menu_text: String,
    #[serde(default)]
    pub narrative_lines: Vec<String>,
    #[serde(default)]
    pub room_id: String,
    #[serde(default)]
    pub host_actor_id: String,
}

/// How a movie is presented.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MovieStyle {
    /// A card in the pack's own look that covers the transcript: a page, a title
    /// card, a passing of time. Each frame fades into the next.
    #[default]
    Card,
}

/// Look of a `card` movie. Every setting is optional and falls back to the pack
/// theme, so a pack with no settings gets a plain dark card in its prose font.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct MovieCardDefinition {
    /// Card background: a theme color name (`base`, `surface`, `overlay`, ...)
    /// or a CSS color. Empty uses the theme's base color.
    #[serde(default)]
    pub background: String,
    /// Text color, as for `background`. Empty uses the theme's text color.
    #[serde(default)]
    pub text_color: String,
    /// `prose`, `mono` or `hand`. `hand` uses the theme's handwriting font.
    #[serde(default)]
    pub font: String,
    /// `center` or `left`.
    #[serde(default)]
    pub align: String,
    /// A slow layer behind the text: `none`, `drift`, `snow`, `rain` or `leaves`.
    #[serde(default)]
    pub ambient: String,
    /// How text appears: `fade` or `type` (one letter at a time).
    #[serde(default)]
    pub reveal: String,
    /// How long a frame takes to fade into the next, in milliseconds.
    #[serde(default)]
    pub fade_ms: u64,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct OpeningMovieDefinition {
    pub id: String,
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub match_value: String,
    #[serde(default)]
    pub style: MovieStyle,
    #[serde(default)]
    pub card: MovieCardDefinition,
    #[serde(default)]
    pub frames: Vec<OpeningMovieFrameDefinition>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct OpeningMovieFrameDefinition {
    /// A short line set apart above the text, such as a date or a place.
    #[serde(default)]
    pub heading: String,
    /// Background tint for this frame (a theme color name or CSS color). Changing
    /// it from frame to frame shows a change of season or time of day.
    #[serde(default)]
    pub tint: String,
    /// Text color for this frame, as for the card's `text_color`. Empty keeps the
    /// card's, so a dark frame can carry light text.
    #[serde(default)]
    pub text_color: String,
    /// A slow layer for this frame, as for the card's `ambient`. Empty keeps the
    /// card's.
    #[serde(default)]
    pub ambient: String,
    #[serde(default)]
    pub text: String,
    /// Take the text from an item's description, so a card can show a page the
    /// player has already read without writing it twice.
    #[serde(default)]
    pub text_item: String,
    #[serde(default)]
    pub duration_ms: u64,
    /// Hold this frame until the player clicks or taps, however long it takes to
    /// read. Without it the frame moves on by itself after `duration_ms`.
    #[serde(default)]
    pub wait_for_click: bool,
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
