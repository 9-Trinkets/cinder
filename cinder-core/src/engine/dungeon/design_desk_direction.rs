//! Lead Designer creative direction types and Stage 3 gating decision.

use super::design_desk::FloorPitchSpec;
use super::spec::{DungeonFloorRequest, GeneratedNpcFlavor};
use serde::{Deserialize, Serialize};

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
