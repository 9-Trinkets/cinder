use super::materialize::{FloorIds, non_empty};
use super::skeleton::{FloorRoomRole, FloorSkeleton, SkeletonRoom};
use super::spec::{GeneratedFloorSpec, GeneratedRoomFlavor};
use crate::content::types::{
    Condition, FeatureDescription, Interaction, PackMessage, RoomDefinition, RoomExitDefinition,
    RoomFeatureDefinition, WorldEffect,
};
use crate::engine::narrative::NarrativeLineKind;
use std::collections::BTreeMap;

pub(super) fn build_floor_rooms(
    skeleton: &FloorSkeleton,
    spec: &GeneratedFloorSpec,
    ids: &FloorIds,
) -> (Vec<RoomDefinition>, Vec<String>) {
    let flavor_by_slot: BTreeMap<&str, &GeneratedRoomFlavor> =
        spec.rooms.iter().map(|r| (r.slot_id.as_str(), r)).collect();
    let slot_to_room_id: BTreeMap<&str, &str> = skeleton
        .rooms
        .iter()
        .map(|r| (r.slot_id.as_str(), r.room_id.as_str()))
        .collect();
    let mut spring_keys = Vec::new();

    let rooms = skeleton
        .rooms
        .iter()
        .map(|skel_room| {
            let flavor = flavor_by_slot.get(skel_room.slot_id.as_str()).copied();
            let title = flavor
                .map(|fl| non_empty(&fl.title, &skel_room.slot_id))
                .unwrap_or_else(|| format!("Floor {} Chamber", ids.floor_number));
            let summary = flavor
                .map(|fl| non_empty(&fl.summary, &spec.summary))
                .unwrap_or_else(|| spec.summary.clone());
            let inspect_text = flavor
                .map(|fl| non_empty(&fl.inspect_text, &summary))
                .unwrap_or_else(|| summary.clone());

            let exits = build_room_exits(skel_room, &slot_to_room_id, &flavor_by_slot);
            let mut features = Vec::new();
            let mut items = BTreeMap::new();
            populate_role_contents(
                skel_room,
                spec,
                ids,
                &mut features,
                &mut items,
                &mut spring_keys,
            );
            if let Some(fl) = flavor
                && !fl.landmark_name.trim().is_empty()
                && features.is_empty()
            {
                features.push(RoomFeatureDefinition {
                    id: "landmark".to_string(),
                    label: fl.landmark_name.trim().to_string(),
                    inspect_text: non_empty(&fl.landmark_inspect, &summary),
                    ..Default::default()
                });
            }

            RoomDefinition {
                id: skel_room.room_id.clone(),
                title,
                summary,
                inspect_text,
                floor: Some(format!("F{}", ids.floor_number)),
                features,
                exits,
                items,
                ..Default::default()
            }
        })
        .collect();

    (rooms, spring_keys)
}

fn build_room_exits(
    skel_room: &SkeletonRoom,
    slot_to_room_id: &BTreeMap<&str, &str>,
    flavor_by_slot: &BTreeMap<&str, &GeneratedRoomFlavor>,
) -> Vec<RoomExitDefinition> {
    skel_room
        .exits
        .iter()
        .map(|exit| {
            let target_id = slot_to_room_id[exit.to_slot.as_str()].to_string();
            let target_title = flavor_by_slot
                .get(exit.to_slot.as_str())
                .map(|fl| fl.title.as_str())
                .filter(|t| !t.trim().is_empty())
                .unwrap_or(exit.direction);
            RoomExitDefinition {
                room_id: target_id,
                label: exit.direction.to_string(),
                aliases: vec![exit.direction.to_ascii_lowercase()],
                menu_label: Some(format!("{} — {target_title}", exit.direction)),
                when: Vec::new(),
            }
        })
        .collect()
}

fn populate_role_contents(
    skel_room: &SkeletonRoom,
    spec: &GeneratedFloorSpec,
    ids: &FloorIds,
    features: &mut Vec<RoomFeatureDefinition>,
    items: &mut BTreeMap<String, u32>,
    spring_keys: &mut Vec<String>,
) {
    match skel_room.role {
        FloorRoomRole::Entrance => features.push(build_waystone_feature(ids)),
        FloorRoomRole::Key => {
            items.insert(ids.key_item_id.clone(), 1);
        }
        FloorRoomRole::Spring => {
            spring_keys.push(format!("{}::healing_spring", skel_room.room_id));
            features.push(build_spring_feature(spec, ids));
        }
        FloorRoomRole::Vault => features.push(build_vault_feature(ids)),
        FloorRoomRole::Guardian => features.push(build_stairs_down_feature(ids)),
        FloorRoomRole::Encounter | FloorRoomRole::Npc => {}
    }
}

fn build_waystone_feature(ids: &FloorIds) -> RoomFeatureDefinition {
    let mut interactions = vec![Interaction {
        id: "return_surface".to_string(),
        label: "Return to Surface Hub".to_string(),
        aliases: vec!["return".to_string(), "surface".to_string()],
        lines: vec![PackMessage::styled(
            NarrativeLineKind::Narration,
            "Warm light wraps around you as the waystone returns you safely to the surface.",
        )],
        effects: vec![
            WorldEffect::RespawnDungeonFloors,
            WorldEffect::MoveActors {
                actor_id: Some(ids.player_actor_id.clone()),
                tag: None,
                stance: None,
                following_player: true,
                room_id: ids.hub_room_id.clone(),
            },
        ],
        repeatable: true,
        ..Default::default()
    }];
    if ids.floor_number > 1 {
        let prev = ids.floor_number - 1;
        interactions.push(Interaction {
            id: format!("ascend_floor_{prev}"),
            label: format!("Ascend Stairs to Floor {prev}"),
            aliases: vec!["up".to_string(), "ascend".to_string()],
            effects: vec![WorldEffect::DescendToFloor {
                floor_number: Some(prev),
            }],
            repeatable: true,
            ..Default::default()
        });
    }
    RoomFeatureDefinition {
        id: "return_waystone".to_string(),
        label: "Return Waystone".to_string(),
        aliases: vec!["waystone".to_string(), "stairs up".to_string()],
        inspect_text: "A Guild-engraved crystal pillar humming with recall magic.".to_string(),
        interactions,
        ..Default::default()
    }
}

fn build_spring_feature(spec: &GeneratedFloorSpec, ids: &FloorIds) -> RoomFeatureDefinition {
    let label = non_empty(&spec.spring_name, "Healing Spring");
    let mut effects = vec![WorldEffect::AdjustActorStat {
        actor_id: ids.player_actor_id.clone(),
        stat: ids.health_stat_id.clone(),
        delta: 9999,
    }];
    if ids.has_mp {
        effects.push(WorldEffect::AdjustActorStat {
            actor_id: ids.player_actor_id.clone(),
            stat: "mp".to_string(),
            delta: 9999,
        });
    }
    effects.push(WorldEffect::SetFeatureState {
        feature: String::new(),
        state: "spent".to_string(),
    });
    RoomFeatureDefinition {
        id: "healing_spring".to_string(),
        label: label.clone(),
        aliases: vec!["spring".to_string(), "water".to_string()],
        inspect_text: non_empty(
            &spec.spring_inspect,
            "Luminous subterranean water brimming with restorative mana.",
        ),
        states: vec!["full".to_string(), "spent".to_string()],
        state: "full".to_string(),
        descriptions: vec![FeatureDescription {
            when: vec![Condition::FeatureIs {
                feature: "healing_spring".to_string(),
                state: "spent".to_string(),
            }],
            inspect_text: format!(
                "The waters of {label} have stilled for now. Returning to the surface will replenish them."
            ),
        }],
        interactions: vec![Interaction {
            id: "drink_spring".to_string(),
            label: format!("Drink from {label} (Full HP & MP)"),
            aliases: vec!["drink".to_string(), "rest".to_string()],
            when: vec![Condition::FeatureIs {
                feature: "healing_spring".to_string(),
                state: "full".to_string(),
            }],
            lines: vec![PackMessage::styled(
                NarrativeLineKind::Narration,
                "Cool luminous water restores your vitality and fills your mana completely.",
            )],
            effects,
            repeatable: true,
            ..Default::default()
        }],
        ..Default::default()
    }
}

fn build_vault_feature(ids: &FloorIds) -> RoomFeatureDefinition {
    RoomFeatureDefinition {
        id: "vault_chest".to_string(),
        label: "Sealed Vault Coffer".to_string(),
        aliases: vec![
            "chest".to_string(),
            "vault".to_string(),
            "coffer".to_string(),
        ],
        inspect_text: "A heavy ironbound coffer locked by a resonant floor seal.".to_string(),
        states: vec!["locked".to_string(), "opened".to_string()],
        state: "locked".to_string(),
        descriptions: vec![FeatureDescription {
            when: vec![Condition::FeatureIs {
                feature: "vault_chest".to_string(),
                state: "opened".to_string(),
            }],
            inspect_text: "The ironbound coffer stands open, its treasure already claimed."
                .to_string(),
        }],
        interactions: vec![Interaction {
            id: "unlock_vault".to_string(),
            label: "Unlock Sealed Vault Coffer".to_string(),
            aliases: vec!["unlock".to_string(), "open chest".to_string()],
            when: vec![
                Condition::FeatureIs {
                    feature: "vault_chest".to_string(),
                    state: "locked".to_string(),
                },
                Condition::Carries(ids.key_item_id.clone()),
            ],
            lines: vec![PackMessage::styled(
                NarrativeLineKind::Narration,
                "The floor key turns with a resonant chime, unsealing the vault treasure within.",
            )],
            effects: vec![
                WorldEffect::ConsumeItem {
                    item_id: ids.key_item_id.clone(),
                },
                WorldEffect::SetFeatureState {
                    feature: String::new(),
                    state: "opened".to_string(),
                },
                WorldEffect::AcquireItem {
                    item_id: ids.treasure_item_id.clone(),
                    from_actor_id: None,
                },
            ],
            repeatable: false,
            ..Default::default()
        }],
        ..Default::default()
    }
}

fn build_stairs_down_feature(ids: &FloorIds) -> RoomFeatureDefinition {
    let next_floor = ids.floor_number + 1;
    RoomFeatureDefinition {
        id: "stairs_down".to_string(),
        label: format!("Stairs to Floor {next_floor}"),
        aliases: vec![
            "stairs".to_string(),
            "down".to_string(),
            "descend".to_string(),
        ],
        inspect_text: format!(
            "Worn stone steps spiral down toward Floor {next_floor}, sealed while the Floor Guardian lives."
        ),
        descriptions: vec![FeatureDescription {
            when: vec![Condition::Defeated(ids.guardian_actor_id.clone())],
            inspect_text: format!(
                "With the Floor Guardian defeated, the way down to Floor {next_floor} stands open."
            ),
        }],
        interactions: vec![Interaction {
            id: format!("descend_floor_{next_floor}"),
            label: format!("Descend to Floor {next_floor}"),
            aliases: vec!["descend".to_string(), "down".to_string()],
            when: vec![Condition::Defeated(ids.guardian_actor_id.clone())],
            effects: vec![WorldEffect::DescendToFloor {
                floor_number: Some(next_floor),
            }],
            repeatable: true,
            ..Default::default()
        }],
        ..Default::default()
    }
}
