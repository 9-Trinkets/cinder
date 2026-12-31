//! Lead Designer creative direction types, specialist role catalog, and Stage 3 gating.

use super::design_desk::FloorPitchSpec;
use super::spec::{DungeonFloorRequest, GeneratedNpcFlavor};
use serde::{Deserialize, Serialize};

/// Specialist roles collaborating in the Design Desk pipeline.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DesignDeskRole {
    LeadDesigner,
    EnvironmentDesigner,
    EncounterDesigner,
    CharacterWriter,
    QuestDesigner,
}

impl DesignDeskRole {
    pub const ALL: [Self; 5] = [
        Self::LeadDesigner,
        Self::EnvironmentDesigner,
        Self::EncounterDesigner,
        Self::CharacterWriter,
        Self::QuestDesigner,
    ];

    pub const fn role_name(self) -> &'static str {
        match self {
            Self::LeadDesigner => "dungeon_lead_designer",
            Self::EnvironmentDesigner => "dungeon_environment_designer",
            Self::EncounterDesigner => "dungeon_encounter_designer",
            Self::CharacterWriter => "dungeon_character_writer",
            Self::QuestDesigner => "dungeon_quest_designer",
        }
    }

    pub const fn label(self) -> &'static str {
        match self {
            Self::LeadDesigner => "lead designer",
            Self::EnvironmentDesigner => "environment designer",
            Self::EncounterDesigner => "encounter designer",
            Self::CharacterWriter => "character writer",
            Self::QuestDesigner => "quest storyteller",
        }
    }

    pub const fn system_prompt(self) -> &'static str {
        match self {
            Self::LeadDesigner => super::design_desk_prompts::LEAD_DESIGNER_SYSTEM_PROMPT,
            Self::EnvironmentDesigner => {
                super::design_desk_prompts::ENVIRONMENT_DESIGNER_SYSTEM_PROMPT
            }
            Self::EncounterDesigner => super::design_desk_prompts::ENCOUNTER_DESIGNER_SYSTEM_PROMPT,
            Self::CharacterWriter => super::design_desk_prompts::CHARACTER_WRITER_SYSTEM_PROMPT,
            Self::QuestDesigner => super::quest_storyteller::STORYTELLER_SYSTEM_PROMPT,
        }
    }
}

fn default_true() -> bool {
    true
}

/// Creative direction from Stage 1 (`LeadDesigner`) deciding whether this floor
/// features a dungeon NPC and what role/story hook fits the current narrative.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CharacterDirectionBrief {
    #[serde(default = "default_true")]
    pub include_npc: bool,
    #[serde(default)]
    pub guidance: String,
}

impl Default for CharacterDirectionBrief {
    fn default() -> Self {
        Self {
            include_npc: true,
            guidance: String::new(),
        }
    }
}

pub(super) fn should_run_character_writer(
    request: &DungeonFloorRequest,
    pitch: &FloorPitchSpec,
) -> bool {
    if request
        .quest_obligations
        .iter()
        .any(|ob| ob.archetype == "deliver_parcel")
    {
        return true;
    }
    pitch
        .character_direction
        .as_ref()
        .is_none_or(|dir| dir.include_npc)
}

pub(super) fn sanitize_protected_npc(
    request: &DungeonFloorRequest,
    npc: GeneratedNpcFlavor,
) -> GeneratedNpcFlavor {
    let trimmed_name = npc.name.trim();
    if trimmed_name.is_empty() {
        return npc;
    }
    let given_name = trimmed_name
        .split(',')
        .next()
        .unwrap_or(trimmed_name)
        .trim();
    let slug = format!(
        "npc_{}",
        given_name
            .to_ascii_lowercase()
            .chars()
            .map(|c| if c.is_ascii_alphanumeric() { c } else { '_' })
            .collect::<String>()
            .trim_matches('_')
    );
    let requested_id = npc
        .actor_id
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty());
    let matches_protected = request
        .protected_actor_ids
        .iter()
        .any(|id| requested_id.is_some_and(|req_id| req_id == id) || id == &slug)
        || request.party_companions.iter().any(|comp| {
            requested_id.is_some_and(|req_id| req_id == comp.actor_id)
                || comp.actor_id == slug
                || comp.name.eq_ignore_ascii_case(given_name)
        });
    if matches_protected {
        eprintln!(
            "[cinder] floor {} character writer tried to spawn protected companion/fallen actor {:?} (actor_id={:?}); dropping floor NPC before storyteller",
            request.floor_number, npc.name, npc.actor_id
        );
        return GeneratedNpcFlavor::default();
    }
    npc
}

pub(super) fn log_design_desk_outcome(
    floor_number: u32,
    npc: &GeneratedNpcFlavor,
    draft: &super::quest_storyteller::StorytellerQuestDraft,
) {
    let titles: Vec<&str> = draft.commissions.iter().map(|c| c.title.as_str()).collect();
    eprintln!(
        "[cinder] floor {floor_number} storyteller: include_npc={}, commissions={titles:?}, notes={:?}",
        !npc.name.trim().is_empty(),
        draft.storyteller_notes.trim(),
    );
}
