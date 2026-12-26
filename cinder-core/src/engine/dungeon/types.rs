use crate::content::types::{
    ActorDefinition, ContentPack, ItemDefinition, MapDefinition, RoomDefinition,
    TeleportAnchorDefinition,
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
        apply_dungeon_teleport_anchors(self, content);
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

fn apply_dungeon_teleport_anchors(world: &GeneratedWorld, content: &mut ContentPack) {
    if content.settings.dungeon.is_none() {
        return;
    }
    // Rebuild generated floor anchors idempotently in deepest-first order
    // while preserving any non-dungeon static permanent anchors.
    content
        .teleports
        .permanent_anchors
        .retain(|anchor| anchor.floor_number.is_none());
    for floor in world.floors.values().rev() {
        let mut aliases = vec![
            format!("floor {}", floor.floor_number),
            format!("f{}", floor.floor_number),
            floor.floor_number.to_string(),
        ];
        if !floor.title.is_empty() {
            aliases.push(floor.title.clone());
        }
        content
            .teleports
            .permanent_anchors
            .push(TeleportAnchorDefinition {
                room_id: floor.entrance_room_id.clone(),
                when: Vec::new(),
                title: format!("Floor {}", floor.floor_number),
                subtitle: (!floor.title.is_empty()).then(|| floor.title.clone()),
                group: None,
                aliases,
                floor_number: Some(floor.floor_number),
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
    fn apply_to_is_idempotent_and_hydrates_dungeon_teleport_anchors() {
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
        world.floors.insert(2, sample_floor(2));
        world.apply_to(&mut pack);
        world.apply_to(&mut pack);

        assert!(pack.room("floor_1_entrance").is_some());
        assert!(pack.room("floor_2_entrance").is_some());
        assert_eq!(pack.maps.iter().filter(|m| m.id == "floor_1").count(), 1);
        assert_eq!(pack.teleports.permanent_anchors.len(), 2);
        assert_eq!(pack.teleports.permanent_anchors[0].floor_number, Some(2));
        assert_eq!(pack.teleports.permanent_anchors[0].title, "Floor 2");
        assert_eq!(
            pack.teleports.permanent_anchors[0].subtitle.as_deref(),
            Some("Sunken Vault 2")
        );
        assert_eq!(pack.teleports.permanent_anchors[1].floor_number, Some(1));
        assert_eq!(pack.teleports.permanent_anchors[1].title, "Floor 1");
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
