use crate::content::types::SystemTextDefinition;
use crate::engine::state::ConversationMemoryLine;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DialogueRequest {
    pub actor_id: String,
    pub actor_name: String,
    pub current_room_id: String,
    pub other_person_id: String,
    pub other_person_name: String,
    pub locale: String,
    pub system_text: SystemTextDefinition,
    pub character_notes: Vec<String>,
    pub setting_notes: Vec<String>,
    #[serde(default)]
    pub canonical_facts: Vec<String>,
    pub current_beat_notes: Vec<String>,
    pub subtext_notes: Vec<String>,
    pub behavior_examples: Vec<String>,
    pub response_notes: Vec<String>,
    pub other_person_message: Option<String>,
    pub recent_memory_summary: Option<String>,
    pub recent_memory: Vec<ConversationMemoryLine>,
    #[serde(default = "default_true")]
    pub include_conversation_summary_section: bool,
    #[serde(default = "default_true")]
    pub include_latest_line_section: bool,
}

pub fn default_true() -> bool {
    true
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MenuIntentRequest {
    pub menu_id: String,
    pub actor_id: String,
    pub actor_name: String,
    pub other_person_id: String,
    pub other_person_name: String,
    pub locale: String,
    pub system_text: SystemTextDefinition,
    pub setting_notes: Vec<String>,
    pub current_beat_notes: Vec<String>,
    pub recent_memory: Vec<ConversationMemoryLine>,
    pub other_person_message: Option<String>,
    pub intent_guidance: String,
    pub option_titles: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MenuIntentDecision {
    pub should_open: bool,
    pub label: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ConversationMemorySummaryRequest {
    pub locale: String,
    pub system_text: SystemTextDefinition,
    pub participant_a_id: String,
    pub participant_a_name: String,
    pub participant_b_id: String,
    pub participant_b_name: String,
    pub existing_summary: Option<String>,
    pub recent_lines: Vec<ConversationMemoryLine>,
}

/// Request for the transition-commentary upgrade: generate commentary for the
/// player moving from a completed area into a destination area, in the pack's
/// voice. Triggered by a pack-declared `narrate_message` hook effect carrying
/// `generate_commentary`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TransitionCommentaryRequest {
    pub locale: String,
    pub system_text: SystemTextDefinition,
    pub destination_area_name: String,
    pub destination_room_id: String,
    pub completed_area_name: String,
    pub recent_transcript: Vec<String>,
    pub fallback_text: String,
    #[serde(default)]
    pub previous_area_summaries: Vec<String>,
    #[serde(default)]
    pub party_members: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CommsDispatchRequest {
    pub locale: String,
    pub system_text: SystemTextDefinition,
    pub reporter_id: String,
    pub reporter_name: String,
    pub room_id: String,
    pub room_name: String,
    pub milestone: crate::engine::narrative::CommsMilestone,
    pub fallback_text: String,
    pub enemies_remaining: usize,
    pub ally_names: Vec<String>,
    pub character_notes: Vec<String>,
    pub response_notes: Vec<String>,
    pub subtext_notes: Vec<String>,
}
