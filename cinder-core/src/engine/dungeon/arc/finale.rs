use super::{
    ArcBeat, ArcFinale, GeneratedFloor, GeneratedQuest, QuestObjective, chamber_id, gate_id,
};
use crate::content::types::{Condition, ContentPack, RoomDefinition, RoomExitDefinition};
use crate::engine::dungeon::{
    item_blueprints::{GeneratedItemBlueprint, GeneratedItemTemplate},
    materialize_items::{equipment_template_slot, materialize_blueprint},
};
use crate::engine::narrative::{NarrativeLine, NarrativeLines};
use crate::engine::state::WorldState;
use serde::Deserialize;

impl ArcFinale {
    pub(super) fn resolution(&self) -> (&str, &str) {
        match self {
            Self::UnlockLocation {
                room_title,
                revelation,
                ..
            } => (room_title, revelation),
            Self::Aftermath { scene } => ("", scene),
        }
    }
}

pub(super) fn play(
    state: &mut WorldState,
    content: &ContentPack,
    quest: &GeneratedQuest,
    lines: Option<&mut NarrativeLines>,
) {
    let quest_id = &quest.id;
    let arc = state
        .generated_world
        .active_arc
        .as_mut()
        .expect("an active arc just completed");
    arc.resolved = true;
    let Some(beat) = arc.plan.beats.last() else {
        return;
    };
    match &arc.plan.finale {
        ArcFinale::UnlockLocation {
            room_title,
            anticipation,
            revelation,
            ..
        } => {
            state.story_vars.set_unchecked(&gate_id(quest_id), "true");
            state
                .generated_world
                .pending_arc_arrivals
                .insert(chamber_id(quest_id), revelation.clone());
            if let Some(lines) = lines {
                lines
                    .0
                    .push(NarrativeLine::note(None, anticipation.clone()));
                let passage = content
                    .render_message("quest.arc_passage_opened", &[("room_title", room_title)])
                    .unwrap_or_else(|| format!("A passage opens to {room_title}."));
                lines.narration(passage);
                state.pending_paced_reveal = true;
            }
        }
        ArcFinale::Aftermath { scene } => {
            let scene = scene.clone();
            let discovery = discovery_note(beat);
            let spoken = if let QuestObjective::ReviveDelver {
                actor_id,
                actor_name,
                delver: Some(delver),
            } = &quest.objective
            {
                state.generated_world.chronicle.record_personal_memory(
                    content.actor_memory_id(actor_id),
                    format!(
                        "After being revived, I told the adventurer: {}",
                        delver.revival_speech.trim()
                    ),
                );
                Some((
                    state
                        .actor_display_name(content, actor_id)
                        .unwrap_or(actor_name),
                    delver.revival_speech.trim(),
                ))
            } else {
                None
            };
            if let Some(lines) = lines {
                if let Some((name, speech)) = spoken {
                    lines.speech(name, None, speech);
                } else {
                    lines.0.push(discovery);
                }
                lines.0.push(NarrativeLine::note(None, scene));
                state.pending_paced_reveal = true;
            }
        }
    }
}

pub(super) fn discovery_note(beat: &ArcBeat) -> NarrativeLine {
    NarrativeLine::note(Some(beat.title.clone()), beat.discovery.clone())
}

#[derive(Deserialize)]
pub(super) struct ArtifactDraft {
    name: String,
    description: String,
    template: GeneratedItemTemplate,
}

impl From<ArtifactDraft> for GeneratedItemBlueprint {
    fn from(draft: ArtifactDraft) -> Self {
        Self {
            name: draft.name,
            description: draft.description,
            template: draft.template,
        }
    }
}

pub(super) fn artifact_templates(content: &ContentPack) -> Vec<GeneratedItemTemplate> {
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

pub(super) fn attach(
    floor: &mut GeneratedFloor,
    quest: &GeneratedQuest,
    finale: &ArcFinale,
    content: &ContentPack,
) -> Option<()> {
    let ArcFinale::UnlockLocation {
        room_title,
        room_description,
        artifact,
        ..
    } = finale
    else {
        return Some(());
    };
    let QuestObjective::InvestigateSite { sites, .. } = &quest.objective else {
        return None;
    };
    let site = sites.last()?;
    let threshold = floor
        .rooms
        .iter_mut()
        .find(|room| room.features.iter().any(|feature| feature.id == site.id))?;
    let room_id = chamber_id(&quest.id);
    threshold.exits.push(RoomExitDefinition {
        room_id: room_id.clone(),
        label: room_title.clone(),
        aliases: Vec::new(),
        menu_label: None,
        when: vec![Condition::StoryVar(gate_id(&quest.id))],
    });
    let mut room = RoomDefinition {
        id: room_id,
        title: room_title.clone(),
        summary: room_description.clone(),
        inspect_text: room_description.clone(),
        safe: true,
        floor: threshold.floor.clone(),
        exits: vec![RoomExitDefinition {
            room_id: threshold.id.clone(),
            label: threshold.title.clone(),
            aliases: vec!["back".into()],
            menu_label: None,
            when: Vec::new(),
        }],
        ..Default::default()
    };
    if let Some(artifact) = artifact {
        let id = format!("{}_artifact", quest.id);
        let item = materialize_blueprint(
            &id,
            artifact,
            floor.floor_number,
            true,
            content,
            &mut floor.hooks,
        );
        room.items.insert(id, 1);
        floor.items.push(item);
    }
    floor.rooms.push(room);
    Some(())
}
