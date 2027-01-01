use super::materialize::humanize_label;
use super::quests::QuestObjective;
use super::quests_spec::GeneratedCommissionSpec;
use crate::content::types::{ActorCapability, ActorDefinition, ContentPack};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DeliveryDestination {
    pub actor_id: String,
    pub room_title: String,
}

pub(super) fn destination_label(destination: Option<&DeliveryDestination>) -> &str {
    destination.map_or("the Guild Hall", |destination| {
        destination.room_title.as_str()
    })
}

pub(super) fn actor_accepts_delivery(objective: &QuestObjective, actor: &ActorDefinition) -> bool {
    match objective {
        QuestObjective::DeliverParcel {
            destination: Some(destination),
            ..
        } => actor.id == destination.actor_id,
        QuestObjective::DeliverParcel {
            destination: None, ..
        } => actor.has_capability(ActorCapability::QuestRegistrar),
        _ => false,
    }
}

pub(super) fn build_delivery_objective(
    quest_id: &str,
    spec: &GeneratedCommissionSpec,
    target_floor: u32,
    content: &ContentPack,
) -> Option<QuestObjective> {
    let actor_id = spec.delivery_destination_actor_id.trim();
    let destination = if actor_id.is_empty() {
        None
    } else {
        Some(resolve_destination(content, actor_id)?)
    };
    let recipient_name = humanize_label(&spec.recipient_name, "Guild Scout");
    let (label, description) = if spec.parcel_label.trim().is_empty() {
        (&spec.target_label, &spec.target_description)
    } else {
        (&spec.parcel_label, &spec.parcel_description)
    };
    let name = normalized_name(label);
    let label_is_place = !name.is_empty()
        && (name == normalized_name(&spec.location_label)
            || content.rooms.iter().any(|room| {
                name == normalized_name(&room.title) || name == normalized_name(&room.id)
            }));
    let parcel_label = if label_is_place { "" } else { label };
    let parcel_description = if label_is_place {
        ""
    } else {
        description.trim()
    };
    let parcel_description = if parcel_description.is_empty() {
        format!(
            "A parcel entrusted to you on Floor {target_floor} for delivery to {}.",
            destination_label(destination.as_ref())
        )
    } else {
        parcel_description.to_string()
    };

    Some(QuestObjective::DeliverParcel {
        parcel_item_id: format!("parcel_{quest_id}"),
        parcel_label: humanize_label(parcel_label, "Sealed Guild Dispatch"),
        parcel_description,
        recipient_name,
        recipient_actor_id: None,
        recipient_role_hint: if spec.recipient_role_hint.trim().is_empty() {
            "a delver camping on the floor".to_string()
        } else {
            spec.recipient_role_hint.trim().to_string()
        },
        delivery_note: spec.delivery_note.trim().to_string(),
        destination,
    })
}

fn resolve_destination(content: &ContentPack, actor_id: &str) -> Option<DeliveryDestination> {
    let actor = content.actor(actor_id)?;
    if content.is_player_actor(actor_id)
        || actor.attackable
        || actor.is_offstage()
        || actor.has_capability(ActorCapability::Nonverbal)
    {
        return None;
    }
    let room = content.room(&actor.room_id)?;
    Some(DeliveryDestination {
        actor_id: actor.id.clone(),
        room_title: room.title.clone(),
    })
}

pub(super) fn normalized_name(name: &str) -> String {
    let name = name.trim().to_lowercase();
    name.strip_prefix("the ")
        .unwrap_or(&name)
        .chars()
        .filter(|ch| ch.is_alphanumeric())
        .collect()
}
