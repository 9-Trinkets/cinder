use crate::content::types::{
    ActorDefinition, ContentPack, Interaction, ItemDefinition, MapDefinition, RoomDefinition,
    WorldEffect,
};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Persistent overlay of AI-generated dungeon floors stored inside `WorldState`.
/// Empty for static packs (omitted from serialized JSON).
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct GeneratedWorld {
    /// Discovered dungeon floors keyed by 1-based floor number.
    #[serde(default)]
    pub floors: BTreeMap<u32, GeneratedFloor>,
}

impl GeneratedWorld {
    pub fn is_empty(&self) -> bool {
        self.floors.is_empty()
    }

    /// Returns the next uncharted 1-based floor number (1 when no floors exist).
    pub fn next_floor_number(&self) -> u32 {
        self.floors.keys().next_back().map_or(1, |n| n + 1)
    }

    /// Hydrates all generated floors onto `content` idempotently so every
    /// native engine and UI subsystem (minimap, combat, dialogue, inventory,
    /// gate fast-travel) sees them as ordinary content definitions.
    pub fn apply_to(&self, content: &mut ContentPack) {
        if self.floors.is_empty() {
            return;
        }
        for floor in self.floors.values() {
            apply_floor_to_pack(floor, content);
        }
        apply_hub_gate_interactions(self, content);
    }
}

/// One generated dungeon floor materialized into native Cinder definitions.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GeneratedFloor {
    pub floor_number: u32,
    pub title: String,
    pub biome: String,
    pub summary: String,
    pub entrance_room_id: String,
    pub guardian_room_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub guardian_actor_id: Option<String>,
    /// Regular (non-boss) monster ids that respawn on Surface return.
    #[serde(default)]
    pub respawnable_actor_ids: Vec<String>,
    /// Healing spring feature keys (`room_id::feature_id`) refreshed on Surface return.
    #[serde(default)]
    pub spring_feature_keys: Vec<String>,
    pub map: MapDefinition,
    pub rooms: Vec<RoomDefinition>,
    pub actors: Vec<ActorDefinition>,
    pub items: Vec<ItemDefinition>,
}

/// UI metadata describing an in-progress floor transition waiting on generation.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PendingTransitionInfo {
    pub floor_number: u32,
    pub heading: String,
    pub subtitle: String,
}

fn apply_floor_to_pack(floor: &GeneratedFloor, content: &mut ContentPack) {
    if !content.maps.iter().any(|map| map.id == floor.map.id) {
        content.maps.push(floor.map.clone());
    }
    for room in &floor.rooms {
        if !content.room_index.contains_key(&room.id) {
            let mut room = room.clone();
            for exit in &mut room.exits {
                let redundant_prefix = format!("{} — ", exit.label);
                if exit
                    .menu_label
                    .as_deref()
                    .is_some_and(|label| label.starts_with(&redundant_prefix))
                {
                    exit.menu_label = Some(exit.label.clone());
                }
            }
            let idx = content.rooms.len();
            content.room_index.insert(room.id.clone(), idx);
            content.rooms.push(room);
        }
    }
    let has_strike = content.skill("strike").is_some();
    for actor in &floor.actors {
        if !content.actor_index.contains_key(&actor.id) {
            let mut actor = actor.clone();
            if has_strike && actor.attackable && actor.skills.is_empty() {
                actor
                    .skills
                    .push(crate::content::types::ActorSkillAssignment::Id(
                        "strike".to_string(),
                    ));
                actor.attack_interval_minutes = None;
            }
            let idx = content.actors.len();
            content.actor_index.insert(actor.id.clone(), idx);
            content.actors.push(actor);
        }
    }
    for item in &floor.items {
        if !content.items.iter().any(|existing| existing.id == item.id) {
            content.items.push(item.clone());
        }
    }
}

fn apply_hub_gate_interactions(world: &GeneratedWorld, content: &mut ContentPack) {
    let Some(dungeon) = content.settings.dungeon.clone() else {
        return;
    };
    let Some(gate_feature_id) = dungeon.gate_feature_id.as_deref() else {
        return;
    };
    let Some(&room_idx) = content.room_index.get(&dungeon.hub_room_id) else {
        return;
    };
    let Some(feature) = content.rooms[room_idx]
        .features
        .iter_mut()
        .find(|f| f.id == gate_feature_id)
    else {
        return;
    };
    for floor in world.floors.values() {
        let interaction_id = format!("enter_floor_{}", floor.floor_number);
        if feature
            .interactions
            .iter()
            .any(|existing| existing.id == interaction_id)
        {
            continue;
        }
        feature.interactions.push(Interaction {
            id: interaction_id,
            label: format!("Descend to Floor {}: {}", floor.floor_number, floor.title),
            aliases: vec![format!("floor {}", floor.floor_number)],
            when: Vec::new(),
            lines: Vec::new(),
            effects: vec![WorldEffect::DescendToFloor {
                floor_number: Some(floor.floor_number),
            }],
            repeatable: true,
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::content::types::{
        DungeonSettingsDefinition, MapRoomDefinition, RoomFeatureDefinition,
    };
    use crate::engine::test_fixtures::minimal_test_pack;

    fn sample_floor(floor_number: u32) -> GeneratedFloor {
        let entrance = format!("floor_{floor_number}_entrance");
        GeneratedFloor {
            floor_number,
            title: format!("Sunken Vault {floor_number}"),
            biome: "flooded crypt".to_string(),
            summary: "Mossy stone corridors.".to_string(),
            entrance_room_id: entrance.clone(),
            guardian_room_id: entrance.clone(),
            guardian_actor_id: None,
            respawnable_actor_ids: Vec::new(),
            spring_feature_keys: Vec::new(),
            map: MapDefinition {
                id: format!("floor_{floor_number}"),
                label: format!("Floor {floor_number}"),
                floor: Some(format!("F{floor_number}")),
                rooms: vec![MapRoomDefinition {
                    room_id: entrance.clone(),
                    x: 0.0,
                    y: 0.0,
                    has_stairs: Some(true),
                }],
                ..Default::default()
            },
            rooms: vec![RoomDefinition {
                id: entrance,
                title: "Safe Landing".to_string(),
                summary: "Torches flicker.".to_string(),
                ..Default::default()
            }],
            actors: Vec::new(),
            items: Vec::new(),
        }
    }

    #[test]
    fn apply_to_is_idempotent_and_adds_hub_gate_interactions() {
        let mut pack = minimal_test_pack();
        let hub_room_id = pack.rooms[0].id.clone();
        pack.settings.dungeon = Some(DungeonSettingsDefinition {
            hub_room_id,
            gate_feature_id: Some("gate".to_string()),
            ..Default::default()
        });
        pack.rooms[0].features.push(RoomFeatureDefinition {
            id: "gate".to_string(),
            label: "Descent Gate".to_string(),
            ..Default::default()
        });

        let mut world = GeneratedWorld::default();
        world.floors.insert(1, sample_floor(1));

        world.apply_to(&mut pack);
        world.apply_to(&mut pack);

        assert!(pack.room("floor_1_entrance").is_some());
        assert_eq!(pack.maps.iter().filter(|m| m.id == "floor_1").count(), 1);
        let gate = &pack.rooms[0].features[0];
        let floor_1_opts: Vec<_> = gate
            .interactions
            .iter()
            .filter(|i| i.id == "enter_floor_1")
            .collect();
        assert_eq!(floor_1_opts.len(), 1);
        assert!(floor_1_opts[0].repeatable);
    }

    #[test]
    fn apply_to_backfills_strike_and_clears_stale_attack_interval_for_legacy_monsters() {
        let mut pack = minimal_test_pack();
        pack.skills
            .skills
            .push(crate::content::types::SkillDefinition {
                id: "strike".to_string(),
                label: "Strike".to_string(),
                ..Default::default()
            });
        pack.skill_index
            .insert("strike".to_string(), pack.skills.skills.len() - 1);

        let mut floor = sample_floor(1);
        floor.rooms[0]
            .exits
            .push(crate::content::types::RoomExitDefinition {
                room_id: "floor_1_encounter_1".to_string(),
                label: "East".to_string(),
                aliases: vec!["east".to_string()],
                menu_label: Some("East — Starlit Tidepool".to_string()),
                when: Vec::new(),
            });
        floor.actors.push(ActorDefinition {
            id: "floor_1_mob_1".to_string(),
            name: "Legacy Wyrm".to_string(),
            room_id: "floor_1_entrance".to_string(),
            attackable: true,
            initial_hostile: true,
            skills: Vec::new(),
            attack_interval_minutes: Some(4),
            ..Default::default()
        });

        let mut world = GeneratedWorld::default();
        world.floors.insert(1, floor);
        world.apply_to(&mut pack);

        let entrance = pack.room("floor_1_entrance").expect("hydrated room");
        assert_eq!(entrance.exits[0].menu_label.as_deref(), Some("East"));
        let mob = pack.actor("floor_1_mob_1").expect("hydrated mob");
        assert!(mob.skill("strike").is_some());
        assert_eq!(mob.attack_interval_minutes, None);
    }
}
