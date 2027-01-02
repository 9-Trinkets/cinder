//! Climax payoffs for reactive story-thread quests: hidden chamber unlocks
//! (with proper minimap registration) and literary aftermath resolutions.

use super::chronicle_facts::{WorldFactKind, WorldFactUpdate, WorldFactVisibility};
use super::item_blueprints::{GeneratedItemBlueprint, GeneratedItemTemplate};
use super::materialize_items::{equipment_template_slot, materialize_blueprint};
use super::quests::{GeneratedQuest, QuestObjective};
use super::quests_spec::deserialize_null_default;
use super::types::GeneratedFloor;
use crate::content::types::{
    Condition, ContentPack, MapRoomDefinition, RoomDefinition, RoomExitDefinition,
};
use crate::engine::narrative::{NarrativeLine, NarrativeLines};
use crate::engine::state::WorldState;
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

/// Optional climax payoff attached to a story-thread quest when it resolves
/// an active arc.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum QuestFinale {
    UnlockChamber {
        room_title: String,
        room_description: String,
        anticipation: String,
        revelation: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        artifact: Option<GeneratedItemBlueprint>,
        #[serde(default, skip_serializing_if = "String::is_empty")]
        resolution_summary: String,
    },
    Resolution {
        scene: String,
        #[serde(default, skip_serializing_if = "String::is_empty")]
        resolution_summary: String,
    },
}

/// Fault-tolerant JSON draft emitted by Stage 4 Storyteller for an optional
/// quest climax payoff. Null or incomplete drafts cleanly degrade to `None`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct QuestFinaleDraft {
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub kind: String,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub room_title: String,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub room_description: String,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub anticipation: String,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub revelation: String,
    #[serde(default)]
    pub artifact: Option<GeneratedItemBlueprint>,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub scene: String,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub resolution_summary: String,
}

impl QuestFinale {
    pub fn resolution_summary(&self) -> Option<&str> {
        let text = match self {
            Self::UnlockChamber {
                resolution_summary, ..
            }
            | Self::Resolution {
                resolution_summary, ..
            } => resolution_summary.trim(),
        };
        (!text.is_empty()).then_some(text)
    }

    pub fn chamber_title(&self) -> Option<&str> {
        match self {
            Self::UnlockChamber { room_title, .. } if !room_title.trim().is_empty() => {
                Some(room_title.trim())
            }
            _ => None,
        }
    }
}

pub(crate) fn chamber_gate_id(quest_id: &str) -> String {
    format!("{quest_id}_passage_open")
}

pub(crate) fn chamber_room_id(quest_id: &str) -> String {
    format!("{quest_id}_chamber")
}

/// Artifact templates supported by the active content pack's equipment slots.
pub(crate) fn artifact_templates(content: &ContentPack) -> Vec<GeneratedItemTemplate> {
    use GeneratedItemTemplate::*;
    [Weapon, Armor, Accessory, TradeGood]
        .into_iter()
        .filter(|&template| {
            template == TradeGood
                || equipment_template_slot(template)
                    .is_some_and(|slot| content.settings.equipment_slots.contains(slot))
        })
        .collect()
}

/// Converts a Stage 4 `QuestFinaleDraft` into a validated [`QuestFinale`],
/// degrading gracefully to `None` when required fields are missing.
pub(super) fn parse_finale_draft(
    draft: Option<&QuestFinaleDraft>,
    content: &ContentPack,
) -> Option<QuestFinale> {
    let draft = draft?;
    let valid_templates = artifact_templates(content);
    let summary = draft.resolution_summary.trim().to_string();
    match draft.kind.trim().to_ascii_lowercase().as_str() {
        "unlock_chamber" | "unlock_location" => {
            let room_title = draft.room_title.trim();
            let room_description = draft.room_description.trim();
            let revelation = draft.revelation.trim();
            if room_title.is_empty() || room_description.is_empty() || revelation.is_empty() {
                return None;
            }
            let anticipation = {
                let raw = draft.anticipation.trim();
                if raw.is_empty() {
                    format!("A hidden threshold gives way, revealing the path into {room_title}.")
                } else {
                    raw.to_string()
                }
            };
            let artifact = draft.artifact.as_ref().and_then(|bp| {
                let name = bp.name.trim();
                let desc = bp.description.trim();
                if name.is_empty() || desc.is_empty() {
                    return None;
                }
                let template = if valid_templates.contains(&bp.template) {
                    bp.template
                } else {
                    GeneratedItemTemplate::TradeGood
                };
                Some(GeneratedItemBlueprint {
                    name: name.to_string(),
                    description: desc.to_string(),
                    template,
                })
            });
            Some(QuestFinale::UnlockChamber {
                room_title: room_title.to_string(),
                room_description: room_description.to_string(),
                anticipation,
                revelation: revelation.to_string(),
                artifact,
                resolution_summary: summary,
            })
        }
        "resolution" | "aftermath" => {
            let scene = draft.scene.trim();
            if scene.is_empty() {
                return None;
            }
            Some(QuestFinale::Resolution {
                scene: scene.to_string(),
                resolution_summary: summary,
            })
        }
        _ => None,
    }
}

/// Attaches a hidden chamber room, gated passage, optional artifact, and
/// non-overlapping minimap coordinate onto `floor` for `QuestFinale::UnlockChamber`.
pub(super) fn attach_finale_to_floor(
    floor: &mut GeneratedFloor,
    quest: &GeneratedQuest,
    content: &ContentPack,
) {
    let Some(QuestFinale::UnlockChamber {
        room_title,
        room_description,
        artifact,
        ..
    }) = &quest.finale
    else {
        return;
    };
    let room_id = chamber_room_id(&quest.id);
    if floor.rooms.iter().any(|r| r.id == room_id) {
        return;
    }
    let Some(threshold_idx) = find_threshold_room_index(floor, quest) else {
        return;
    };
    let threshold_id = floor.rooms[threshold_idx].id.clone();
    let threshold_title = floor.rooms[threshold_idx].title.clone();
    let threshold_floor = floor.rooms[threshold_idx].floor.clone();

    floor.rooms[threshold_idx].exits.push(RoomExitDefinition {
        room_id: room_id.clone(),
        label: room_title.clone(),
        aliases: Vec::new(),
        menu_label: None,
        when: vec![Condition::StoryVar(chamber_gate_id(&quest.id))],
    });

    let mut chamber = RoomDefinition {
        id: room_id.clone(),
        title: room_title.clone(),
        summary: room_description.clone(),
        inspect_text: room_description.clone(),
        safe: true,
        floor: threshold_floor,
        exits: vec![RoomExitDefinition {
            room_id: threshold_id.clone(),
            label: threshold_title,
            aliases: vec!["back".into()],
            menu_label: None,
            when: Vec::new(),
        }],
        ..Default::default()
    };
    if let Some(artifact) = artifact {
        let item_id = format!("{}_artifact", quest.id);
        let item = materialize_blueprint(
            &item_id,
            artifact,
            floor.floor_number,
            true,
            content,
            &mut floor.hooks,
        );
        chamber.items.insert(item_id, 1);
        floor.items.push(item);
    }
    floor.rooms.push(chamber);
    register_chamber_on_map(floor, &threshold_id, &room_id);
}

fn find_threshold_room_index(floor: &GeneratedFloor, quest: &GeneratedQuest) -> Option<usize> {
    match &quest.objective {
        QuestObjective::InvestigateSite { sites, .. } => {
            if let Some(site) = sites.last()
                && let Some(idx) = floor
                    .rooms
                    .iter()
                    .position(|room| room.features.iter().any(|f| f.id == site.id))
            {
                return Some(idx);
            }
        }
        QuestObjective::RetrieveMemento { .. } => {
            let feature_id = format!("quest_memento_{}", quest.id);
            if let Some(idx) = floor
                .rooms
                .iter()
                .position(|room| room.features.iter().any(|f| f.id == feature_id))
            {
                return Some(idx);
            }
        }
        QuestObjective::AvengeFoe {
            quarry_actor_id, ..
        } => {
            if let Some(actor) = floor.actors.iter().find(|a| a.id == *quarry_actor_id)
                && let Some(idx) = floor.rooms.iter().position(|r| r.id == actor.room_id)
            {
                return Some(idx);
            }
        }
        _ => {}
    }
    super::quests_materialize::candidate_room_indices(floor)
        .last()
        .copied()
}

fn register_chamber_on_map(floor: &mut GeneratedFloor, threshold_id: &str, chamber_id: &str) {
    if floor.map.rooms.iter().any(|r| r.room_id == chamber_id) {
        return;
    }
    let occupied: BTreeSet<(i32, i32)> = floor
        .map
        .rooms
        .iter()
        .map(|r| (r.x.round() as i32, r.y.round() as i32))
        .collect();
    let (tx, ty) = floor
        .map
        .rooms
        .iter()
        .find(|r| r.room_id == threshold_id)
        .map(|r| (r.x.round() as i32, r.y.round() as i32))
        .unwrap_or((0, 0));

    let (cx, cy) = pick_adjacent_grid_slot(tx, ty, &occupied);
    floor.map.rooms.push(MapRoomDefinition {
        room_id: chamber_id.to_string(),
        x: f64::from(cx),
        y: f64::from(cy),
        has_stairs: Some(false),
    });
}

fn pick_adjacent_grid_slot(tx: i32, ty: i32, occupied: &BTreeSet<(i32, i32)>) -> (i32, i32) {
    for radius in 1..=4 {
        let candidates = [
            (tx, ty - radius),
            (tx + radius, ty),
            (tx, ty + radius),
            (tx - radius, ty),
            (tx + radius, ty - radius),
            (tx + radius, ty + radius),
            (tx - radius, ty + radius),
            (tx - radius, ty - radius),
        ];
        for pos in candidates {
            if !occupied.contains(&pos) {
                return pos;
            }
        }
    }
    (tx + 1, ty)
}

/// Fires any scripted revival speech and/or [`QuestFinale`] when a quest
/// completes, returning an optional settled arc resolution summary.
pub(super) fn play_quest_finale(
    state: &mut WorldState,
    content: &ContentPack,
    quest: &GeneratedQuest,
    mut lines: Option<&mut NarrativeLines>,
) -> Option<String> {
    if let QuestObjective::ReviveDelver {
        actor_id,
        actor_name,
        delver: Some(delver),
    } = &quest.objective
        && !delver.revival_speech.trim().is_empty()
    {
        let speech = delver.revival_speech.trim();
        state.generated_world.chronicle.record_personal_memory(
            content.actor_memory_id(actor_id),
            format!("After being revived, I told the adventurer: {speech}"),
        );
        if let Some(lines) = lines.as_deref_mut() {
            let speaker = state
                .actor_display_name(content, actor_id)
                .unwrap_or(actor_name);
            lines.speech(speaker, None, speech);
        }
    }

    let finale = quest.finale.as_ref()?;
    match finale {
        QuestFinale::UnlockChamber {
            room_title,
            anticipation,
            revelation,
            resolution_summary,
            ..
        } => {
            state
                .story_vars
                .set_unchecked(&chamber_gate_id(&quest.id), "true");
            state
                .generated_world
                .pending_arc_arrivals
                .insert(chamber_room_id(&quest.id), revelation.clone());
            if let Some(lines) = lines.as_deref_mut() {
                lines
                    .0
                    .push(NarrativeLine::note(None, anticipation.clone()));
                let passage = content
                    .render_message("quest.arc_passage_opened", &[("room_title", room_title)])
                    .unwrap_or_else(|| format!("A passage opens to {room_title}."));
                lines.narration(passage);
                state.pending_paced_reveal = true;
            }
            let fact_text = if !resolution_summary.trim().is_empty() {
                resolution_summary.trim().to_string()
            } else {
                revelation.clone()
            };
            record_finale_fact(state, quest, &fact_text);
            Some(fact_text)
        }
        QuestFinale::Resolution {
            scene,
            resolution_summary,
        } => {
            if let Some(lines) = lines.as_deref_mut() {
                lines.0.push(NarrativeLine::note(None, scene.clone()));
                state.pending_paced_reveal = true;
            }
            let fact_text = if !resolution_summary.trim().is_empty() {
                resolution_summary.trim().to_string()
            } else {
                scene.clone()
            };
            record_finale_fact(state, quest, &fact_text);
            Some(fact_text)
        }
    }
}

fn record_finale_fact(state: &mut WorldState, quest: &GeneratedQuest, statement: &str) {
    let mut topics = vec![quest.title.clone()];
    if let Some(arc_title) = quest.arc_title.as_deref() {
        topics.push(arc_title.to_string());
    }
    state.generated_world.chronicle.record_fact(
        quest.target_floor,
        WorldFactUpdate {
            id: format!("{}_resolution", quest.id),
            topics,
            kind: WorldFactKind::History,
            statement: statement.to_string(),
            visibility: WorldFactVisibility::Public,
        },
    );
}
