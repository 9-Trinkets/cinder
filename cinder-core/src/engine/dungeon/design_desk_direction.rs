//! Lead Designer creative direction types, Stage 3/4 gating decisions, and
//! Quest Designer JSON parser.

use super::design_desk::FloorPitchSpec;
use super::quests::GeneratedCommissionSpec;
use super::spec::{DungeonFloorRequest, GeneratedNpcFlavor, extract_json_object};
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

/// Creative direction from Stage 1 (`LeadDesigner`) deciding whether to post a
/// fresh Guild Commission for Floor `F + 1`, plus patron, archetype, and arc guidance.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct QuestDirectionBrief {
    #[serde(default)]
    pub post_commission: bool,
    #[serde(default)]
    pub archetype: String,
    #[serde(default)]
    pub patron_guidance: String,
    #[serde(default)]
    pub hook_guidance: String,
    #[serde(default)]
    pub continues_quest_id: String,
    #[serde(default)]
    pub arc_title: String,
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

pub(super) fn should_run_quest_designer(
    request: &DungeonFloorRequest,
    pitch: &FloorPitchSpec,
) -> bool {
    let next_floor = request.floor_number.saturating_add(1);
    if request
        .existing_quests
        .iter()
        .any(|q| q.target_floor == next_floor)
    {
        return false;
    }
    !pitch
        .quest_direction
        .as_ref()
        .is_some_and(|dir| !dir.post_commission)
}

pub(super) fn log_design_desk_outcome(
    floor_number: u32,
    pitch: &FloorPitchSpec,
    npc: &GeneratedNpcFlavor,
    commission: Option<&GeneratedCommissionSpec>,
) {
    eprintln!(
        "[cinder] floor {floor_number} design desk: include_npc={}, quest_direction={:?} -> commission={:?}",
        !npc.name.trim().is_empty(),
        pitch
            .quest_direction
            .as_ref()
            .map(|d| (d.post_commission, d.archetype.as_str())),
        commission.map(|c| (c.archetype.as_str(), c.title.as_str())),
    );
}

pub fn parse_quest_commission_spec(raw: &str) -> Result<Option<GeneratedCommissionSpec>, String> {
    let slice = extract_json_object(raw, "quest designer")?;
    #[derive(Deserialize)]
    struct WrappedCommission {
        #[serde(default)]
        commission: Option<GeneratedCommissionSpec>,
    }
    let wrapped: WrappedCommission =
        serde_json::from_str(slice).map_err(|e| format!("invalid quest commission JSON: {e}"))?;
    Ok(wrapped.commission)
}
