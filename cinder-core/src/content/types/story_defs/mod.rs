mod effects;
mod presentation;

pub use effects::{
    ActorHealthThreshold, AdvanceEffect, AdvanceSignal, ItemEventFilter, StoryTriggerDefinition,
};
pub use presentation::{
    ActorRelocationDefinition, MenuTriggerMode, MovieCardDefinition, MovieStyle,
    OpeningMenuDefinition, OpeningMenuOptionDefinition, OpeningMovieDefinition,
    OpeningMovieFrameDefinition,
};

pub use super::wave_defs::ActorSpawnScheduleDefinition;
use serde::{Deserialize, Serialize};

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
    /// Pace the opening intro lines step-by-step behind a Continue prompt when
    /// a new chronicle starts.
    #[serde(default)]
    pub paced: bool,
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
    /// Pace this stage's narrative lines (and any transition movie) step-by-step
    /// behind a Continue prompt in the UI. Only honored when no living hostiles
    /// are onstage.
    #[serde(default)]
    pub paced: bool,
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
