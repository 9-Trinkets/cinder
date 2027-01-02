use super::chronicle::WorldChronicle;
use super::quests::{GeneratedQuest, quest_item_definitions};
use super::telemetry::CombatTelemetry;
use crate::content::types::{
    ActorDefinition, ActorMovementRulesDefinition, ContentPack, ItemDefinition, MapDefinition,
    PartyDefinition, RoomDefinition, TeleportAnchorDefinition, WaveControllerDefinition,
    WavesDefinition,
};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;

/// Persistent overlay of AI-generated dungeon floors stored inside `WorldState`.
/// Empty for static packs (omitted from serialized JSON).
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct GeneratedWorld {
    /// Immutable opening charter; absent for older saves and non-campaign packs.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub campaign: Option<crate::engine::campaign::CampaignCharter>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub planned_quest_arcs: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub active_arc: Option<super::arc::ActiveArc>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub(crate) pending_arc_arrivals: BTreeMap<String, String>,
    /// Discovered dungeon floors keyed by 1-based floor number.
    #[serde(default)]
    pub floors: BTreeMap<u32, GeneratedFloor>,
    /// Persistent campaign story bible (arcs, factions, recurring cast, deeds).
    #[serde(default, skip_serializing_if = "WorldChronicle::is_empty")]
    pub chronicle: WorldChronicle,
    /// Rolling combat telemetry feeding the adaptive encounter director.
    #[serde(default, skip_serializing_if = "CombatTelemetry::is_empty")]
    pub telemetry: CombatTelemetry,
    /// Fallen recoverable delvers awaiting recovery and revival, keyed by
    /// their carryable `corpse_item_id`.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub fallen_delvers: BTreeMap<String, FallenDelverRecord>,
    /// Number of times each canonical delver has been revived at the altar.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub delver_revival_counts: BTreeMap<String, u32>,
    /// Unclaimed Guild recovery bounties earned by bringing fallen delvers back
    /// to a `Reviver` altar.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub pending_recovery_bounties: Vec<RecoveryBountyRecord>,
    /// Posted, active, and completed dynamic Guild commissions.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub quests: Vec<GeneratedQuest>,
}

/// Pending Guild bounty record queued when a fallen delver is revived.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RecoveryBountyRecord {
    pub actor_id: String,
    pub actor_name: String,
    pub floor_number: u32,
    pub gold_reward: i32,
    pub xp_reward: u32,
}

/// Persistent record of a fallen `Recoverable` delver whose body can be
/// carried back to a `Reviver` altar.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FallenDelverRecord {
    pub actor_id: String,
    pub actor_name: String,
    pub corpse_item_id: String,
    pub floor_number: u32,
    pub death_room_id: String,
    #[serde(default)]
    pub was_allied: bool,
}

impl GeneratedWorld {
    pub fn is_empty(&self) -> bool {
        self.campaign.is_none()
            && !self.planned_quest_arcs
            && self.active_arc.is_none()
            && self.pending_arc_arrivals.is_empty()
            && self.floors.is_empty()
            && self.chronicle.is_empty()
            && self.telemetry.is_empty()
            && self.fallen_delvers.is_empty()
            && self.delver_revival_counts.is_empty()
            && self.pending_recovery_bounties.is_empty()
            && self.quests.is_empty()
    }

    /// Returns the next uncharted 1-based floor number (1 when no floors exist).
    pub fn next_floor_number(&self) -> u32 {
        self.floors.keys().next_back().map_or(1, |n| n + 1)
    }

    /// Hydrates all generated floors onto `content` idempotently so every
    /// native engine and UI subsystem (minimap, combat, dialogue, inventory,
    /// gate fast-travel) sees them as ordinary content definitions.
    pub fn apply_to(&self, content: &mut ContentPack) {
        if self.floors.is_empty() && self.fallen_delvers.is_empty() && self.quests.is_empty() {
            return;
        }
        for floor in self.floors.values() {
            apply_floor_to_pack(floor, content);
        }
        for item in quest_item_definitions(&self.quests, content) {
            if !content.items.iter().any(|existing| existing.id == item.id) {
                content.items.push(item);
            }
        }
        for record in self.fallen_delvers.values() {
            if !content
                .items
                .iter()
                .any(|existing| existing.id == record.corpse_item_id)
            {
                content
                    .items
                    .push(super::recovery::corpse_item_definition_for_record(record));
            }
        }
        if !self.floors.is_empty() {
            apply_dungeon_teleport_anchors(self, content);
        }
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
    /// Name of the dynamic tactical doctrine composed for this floor.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub doctrine_name: String,
    /// Tactical motif tags compiled into this floor (tracked to avoid repeats).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tactical_motifs: Vec<String>,
    /// Generated AI party definitions (bodyguard courts, counterattack squads, warbands).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub parties: Vec<PartyDefinition>,
    /// Generated per-actor movement rules (hunters, patrols, loop sentries).
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub movement_actors: BTreeMap<String, ActorMovementRulesDefinition>,
    /// Generated clock-driven wave controllers (reinforcements, spawner routs).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub waves: Vec<WaveControllerDefinition>,
    /// Generated `effect_table` hook rules merged onto pack hooks (e.g. `actor.defeated`).
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub hooks: BTreeMap<String, Value>,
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
    apply_floor_rooms(floor, content);
    apply_floor_actors(floor, content);
    apply_floor_extras(floor, content);
}

fn apply_floor_rooms(floor: &GeneratedFloor, content: &mut ContentPack) {
    for room in &floor.rooms {
        if content.room_index.contains_key(&room.id) {
            continue;
        }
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

fn apply_floor_actors(floor: &GeneratedFloor, content: &mut ContentPack) {
    let strike_skill_id = content
        .skill_with_capability(crate::content::types::SkillCapability::PrimaryAttack)
        .map(|skill| skill.id.clone());
    for actor in &floor.actors {
        let mut actor = actor.clone();
        if let Some(skill_id) = strike_skill_id.as_ref()
            && actor.attackable
            && actor.skills.is_empty()
        {
            actor
                .skills
                .push(crate::content::types::ActorSkillAssignment::Id(
                    skill_id.clone(),
                ));
            actor.attack_interval_minutes = None;
        }
        if let Some(&existing_idx) = content.actor_index.get(&actor.id) {
            // Relocating a persistent dungeon NPC onto a deeper floor updates
            // the single canonical actor in place instead of cloning them.
            content.actors[existing_idx] = actor;
        } else {
            let idx = content.actors.len();
            content.actor_index.insert(actor.id.clone(), idx);
            content.actors.push(actor);
        }
    }
}

fn apply_floor_extras(floor: &GeneratedFloor, content: &mut ContentPack) {
    for item in &floor.items {
        if !content.items.iter().any(|existing| existing.id == item.id) {
            let mut hydrated = item.clone();
            if hydrated.label.contains('_') {
                hydrated.label =
                    super::materialize::humanize_label(&hydrated.label, &hydrated.label);
            }
            content.items.push(hydrated);
        }
    }
    for party in &floor.parties {
        if !content
            .settings
            .parties
            .iter()
            .any(|existing| existing.id == party.id)
        {
            content.settings.parties.push(party.clone());
        }
    }
    for (actor_key, rules) in &floor.movement_actors {
        content
            .movement
            .actors
            .entry(actor_key.clone())
            .or_insert_with(|| rules.clone());
    }
    if !floor.waves.is_empty() {
        merge_floor_waves(&floor.waves, &mut content.waves);
    }
    for (hook_id, hook_value) in &floor.hooks {
        merge_floor_hook(hook_id, hook_value, &mut content.hooks);
    }
}

fn merge_floor_waves(waves: &[WaveControllerDefinition], target: &mut WavesDefinition) {
    let existing = match target {
        WavesDefinition::Empty => {
            *target = WavesDefinition::List(Vec::new());
            match target {
                WavesDefinition::List(list) => list,
                _ => unreachable!(),
            }
        }
        WavesDefinition::List(list) => list,
        WavesDefinition::Object { controllers } => controllers,
    };
    for wave in waves {
        if !existing.iter().any(|c| c.id == wave.id) {
            existing.push(wave.clone());
        }
    }
}

fn merge_floor_hook(hook_id: &str, incoming: &Value, target: &mut BTreeMap<String, Value>) {
    let Some(existing) = target.get_mut(hook_id) else {
        target.insert(hook_id.to_string(), incoming.clone());
        return;
    };
    let Some(incoming_rules) = incoming
        .get("input_overlay")
        .and_then(|o| o.get("rules"))
        .and_then(Value::as_array)
    else {
        return;
    };
    if let Some(existing_rules) = existing
        .get_mut("input_overlay")
        .and_then(|o| o.get_mut("rules"))
        .and_then(Value::as_array_mut)
    {
        for rule in incoming_rules {
            if !existing_rules.iter().any(|r| r == rule) {
                existing_rules.push(rule.clone());
            }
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
            doctrine_name: String::new(),
            tactical_motifs: Vec::new(),
            parties: Vec::new(),
            movement_actors: BTreeMap::new(),
            waves: Vec::new(),
            hooks: BTreeMap::new(),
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
    fn apply_to_backfills_authored_attack_capability_for_legacy_monsters() {
        let mut pack = minimal_test_pack();
        pack.skills.skills.push(
            serde_json::from_value(serde_json::json!({
                "id": "slash",
                "label": "Slash",
                "capabilities": ["primary_attack"],
                "kind": "attack",
                "autonomous": [{
                    "id": "hostile-slash",
                    "action": "strike",
                    "target": "player",
                    "rule": {}
                }]
            }))
            .expect("attack capability"),
        );
        pack.skill_index
            .insert("slash".to_string(), pack.skills.skills.len() - 1);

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
        assert!(mob.skill("slash").is_some());
        assert_eq!(mob.attack_interval_minutes, None);
    }
}
