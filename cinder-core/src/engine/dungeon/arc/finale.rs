use super::{ArcFinale, GeneratedFloor, GeneratedQuest, QuestObjective, chamber_id, gate_id};
use crate::content::types::{Condition, ContentPack, RoomDefinition, RoomExitDefinition};
use crate::engine::dungeon::{
    item_blueprints::{GeneratedItemBlueprint, GeneratedItemTemplate},
    materialize_items::{equipment_template_slot, materialize_blueprint},
};
use serde::Deserialize;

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
    let QuestObjective::InvestigateSite { sites, .. } = &quest.objective else {
        return None;
    };
    let site = sites.last()?;
    let threshold = floor
        .rooms
        .iter_mut()
        .find(|room| room.features.iter().any(|feature| feature.id == site.id))?;
    let ArcFinale::UnlockLocation {
        room_title,
        room_description,
        artifact,
        ..
    } = finale;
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
