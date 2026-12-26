use super::materialize_rooms::build_floor_rooms;
use super::skeleton::{FloorRoomRole, FloorSkeleton};
use super::spec::{
    GeneratedFloorSpec, GeneratedGuardianFlavor, GeneratedMonsterFlavor, GeneratedNpcFlavor,
};
use super::types::GeneratedFloor;
use crate::content::types::{
    ActorDefinition, ActorPromptContext, ActorSkillAssignment, Condition, ContentPack, DropSpec,
    Interaction, ItemDefinition, ItemKind, MapDefinition, MapRoomDefinition, PackMessage,
};
use crate::engine::narrative::NarrativeLineKind;
use std::collections::BTreeMap;

pub(super) struct FloorIds {
    pub(super) floor_number: u32,
    pub(super) key_item_id: String,
    pub(super) treasure_item_id: String,
    pub(super) relic_item_id: String,
    pub(super) guardian_actor_id: String,
    pub(super) player_actor_id: String,
    pub(super) health_stat_id: String,
    pub(super) has_mp: bool,
}

/// Materializes a deterministic `FloorSkeleton` + AI GM `GeneratedFloorSpec`
/// into a native `GeneratedFloor` with balanced floor-scaled stats and loot.
pub fn materialize_floor(
    skeleton: &FloorSkeleton,
    spec: &GeneratedFloorSpec,
    content: &ContentPack,
) -> GeneratedFloor {
    let f = skeleton.floor_number;
    let ids = FloorIds {
        floor_number: f,
        key_item_id: format!("floor_{f}_vault_key"),
        treasure_item_id: format!("floor_{f}_vault_treasure"),
        relic_item_id: format!("floor_{f}_guardian_relic"),
        guardian_actor_id: format!("floor_{f}_guardian"),
        player_actor_id: content.settings.combat.player_actor_id.clone(),
        health_stat_id: content.settings.combat.health_stat_id.clone(),
        has_mp: content.stats.actor.contains_key("mp"),
    };

    let items = build_floor_items(&ids, spec, content);
    let (actors, respawnable_actor_ids) = build_floor_actors(skeleton, spec, &ids, content);
    let (rooms, spring_feature_keys) = build_floor_rooms(skeleton, spec, &ids);
    let map = build_floor_map(skeleton, spec, &ids.guardian_actor_id);

    let entrance_room_id = skeleton
        .room_by_role(FloorRoomRole::Entrance)
        .map(|r| r.room_id.clone())
        .unwrap_or_else(|| format!("floor_{f}_entrance"));
    let guardian_room_id = skeleton
        .room_by_role(FloorRoomRole::Guardian)
        .map(|r| r.room_id.clone())
        .unwrap_or_else(|| format!("floor_{f}_guardian"));

    GeneratedFloor {
        floor_number: f,
        title: spec.title.trim().to_string(),
        biome: spec.biome.trim().to_string(),
        summary: spec.summary.trim().to_string(),
        entrance_room_id,
        guardian_room_id,
        guardian_actor_id: Some(ids.guardian_actor_id),
        respawnable_actor_ids,
        spring_feature_keys,
        map,
        rooms,
        actors,
        items,
    }
}

fn build_floor_items(
    ids: &FloorIds,
    spec: &GeneratedFloorSpec,
    content: &ContentPack,
) -> Vec<ItemDefinition> {
    let key_item = ItemDefinition {
        id: ids.key_item_id.clone(),
        label: non_empty(
            &spec.vault_key_name,
            &format!("Floor {} Seal Key", ids.floor_number),
        ),
        aliases: vec!["key".to_string(), "seal key".to_string()],
        description: non_empty(
            &spec.vault_key_inspect,
            "An engraved key attuned to the sealed vault on this floor.",
        ),
        kind: ItemKind::Key,
        ..Default::default()
    };
    let treasure_item = build_gear_item(
        &ids.treasure_item_id,
        non_empty(
            &spec.vault_treasure_name,
            &format!("Floor {} Treasure", ids.floor_number),
        ),
        non_empty(
            &spec.vault_treasure_inspect,
            "A finely forged dungeon relic.",
        ),
        &spec.vault_treasure_slot,
        ids.floor_number,
        false,
        content,
    );
    let relic_item = build_gear_item(
        &ids.relic_item_id,
        non_empty(
            &spec.guardian.relic_name,
            &format!("Floor {} Guardian Relic", ids.floor_number),
        ),
        non_empty(
            &spec.guardian.relic_inspect,
            "A trophy claimed from a defeated Floor Guardian.",
        ),
        &spec.guardian.relic_slot,
        ids.floor_number,
        true,
        content,
    );
    vec![key_item, treasure_item, relic_item]
}

fn build_gear_item(
    id: &str,
    label: String,
    description: String,
    requested_slot: &str,
    floor: u32,
    is_boss_relic: bool,
    content: &ContentPack,
) -> ItemDefinition {
    let slot = resolve_equipment_slot(requested_slot, content);
    let bonus_tier = floor as i32 + i32::from(is_boss_relic);
    let mut stat_bonuses = BTreeMap::new();
    let kind = match slot.as_deref() {
        Some("weapon") => {
            insert_if_declared(
                content,
                &mut stat_bonuses,
                &content.settings.combat.attack_stat_id,
                2 + bonus_tier,
            );
            insert_if_declared(
                content,
                &mut stat_bonuses,
                "intelligence",
                1 + bonus_tier / 2,
            );
            ItemKind::Weapon
        }
        Some("armor") => {
            insert_if_declared(
                content,
                &mut stat_bonuses,
                &content.settings.combat.defense_stat_id,
                2 + bonus_tier,
            );
            insert_if_declared(
                content,
                &mut stat_bonuses,
                &content.settings.combat.health_stat_id,
                4 + bonus_tier * 2,
            );
            ItemKind::Armor
        }
        Some(_) => {
            insert_if_declared(content, &mut stat_bonuses, "intelligence", 2 + bonus_tier);
            insert_if_declared(content, &mut stat_bonuses, "mp", 4 + bonus_tier * 2);
            ItemKind::Trinket
        }
        None => ItemKind::Misc,
    };
    ItemDefinition {
        id: id.to_string(),
        label,
        description,
        kind,
        equip_slots: slot.into_iter().collect(),
        stat_bonuses,
        ..Default::default()
    }
}

fn resolve_equipment_slot(requested: &str, content: &ContentPack) -> Option<String> {
    let lower = requested.trim().to_ascii_lowercase();
    if content.settings.equipment_slots.contains(&lower) {
        return Some(lower);
    }
    content.settings.equipment_slots.iter().next().cloned()
}

fn insert_if_declared(
    content: &ContentPack,
    bonuses: &mut BTreeMap<String, i32>,
    stat_id: &str,
    value: i32,
) {
    if content.stats.actor.contains_key(stat_id) && value != 0 {
        bonuses.insert(stat_id.to_string(), value);
    }
}

fn build_floor_actors(
    skeleton: &FloorSkeleton,
    spec: &GeneratedFloorSpec,
    ids: &FloorIds,
    content: &ContentPack,
) -> (Vec<ActorDefinition>, Vec<String>) {
    let mut actors = Vec::new();
    let mut respawnable = Vec::new();
    let encounter_rooms = skeleton.rooms_by_role(FloorRoomRole::Encounter);
    let f = ids.floor_number;

    for (idx, room) in encounter_rooms.iter().enumerate() {
        let flavor = spec.monsters.get(idx % spec.monsters.len().max(1));
        let actor_id = format!("floor_{f}_mob_{}", idx + 1);
        let monster = build_regular_monster(&actor_id, &room.room_id, f, flavor, content);
        respawnable.push(actor_id);
        actors.push(monster);
    }

    if let Some(npc_room) = skeleton.room_by_role(FloorRoomRole::Npc) {
        actors.push(build_wandering_npc(
            f,
            &npc_room.room_id,
            &spec.npc,
            content,
        ));
    }

    if let Some(guardian_room) = skeleton.room_by_role(FloorRoomRole::Guardian) {
        actors.push(build_guardian_actor(
            &ids.guardian_actor_id,
            &guardian_room.room_id,
            f,
            &spec.guardian,
            &ids.relic_item_id,
            content,
        ));
    }

    (actors, respawnable)
}

fn build_regular_monster(
    actor_id: &str,
    room_id: &str,
    floor: u32,
    flavor: Option<&GeneratedMonsterFlavor>,
    content: &ContentPack,
) -> ActorDefinition {
    let f = floor as i32;
    let archetype = flavor.map(|m| m.archetype.as_str()).unwrap_or("skirmisher");
    let (hp, atk, def, xp) = match archetype {
        "brute" => (20 + 7 * f, 6 + 2 * f, 3 + f, 24 + 10 * floor),
        "caster" => (12 + 4 * f, 7 + 3 * f, 1 + f / 2, 22 + 9 * floor),
        _ => (14 + 5 * f, 5 + 2 * f, 1 + f / 2, 18 + 8 * floor),
    };
    let name = flavor
        .map(|m| non_empty(&m.name, "Dungeon Stalker"))
        .unwrap_or_else(|| "Dungeon Stalker".to_string());
    let inspect_text = flavor
        .map(|m| {
            non_empty(
                &m.inspect_text,
                "A hostile dungeon creature watching your approach.",
            )
        })
        .unwrap_or_else(|| "A hostile dungeon creature watching your approach.".to_string());

    let mut initial_stats = BTreeMap::new();
    initial_stats.insert(content.settings.combat.health_stat_id.clone(), hp);
    initial_stats.insert(content.settings.combat.attack_stat_id.clone(), atk);
    initial_stats.insert(content.settings.combat.defense_stat_id.clone(), def);

    let mut resistances = BTreeMap::new();
    if let Some(m) = flavor {
        let weak = normalize_element(&m.weakness);
        resistances.insert(weak.to_string(), -(4 + f));
        if let Some(res) = m.resistance.as_deref().map(normalize_element)
            && res != weak
        {
            resistances.insert(res.to_string(), 3 + f);
        }
    }

    let mut drops = BTreeMap::new();
    if content.item("herb_draught").is_some() {
        drops.insert(
            "herb_draught".to_string(),
            DropSpec::Chance(crate::content::types::DropChanceSpec {
                count: 1,
                chance_percent: 35,
            }),
        );
    }

    let skills = if content.skill("strike").is_some() {
        vec![ActorSkillAssignment::Id("strike".to_string())]
    } else {
        Vec::new()
    };

    ActorDefinition {
        id: actor_id.to_string(),
        name,
        room_id: room_id.to_string(),
        level: floor,
        initial_stats,
        tags: vec!["monster".to_string(), format!("floor_{floor}")],
        inspect_text,
        attackable: true,
        initial_hostile: true,
        xp_drop: xp,
        drops,
        resistances,
        skills,
        attack_interval_minutes: None,
        ..Default::default()
    }
}

fn build_guardian_actor(
    actor_id: &str,
    room_id: &str,
    floor: u32,
    guardian: &GeneratedGuardianFlavor,
    relic_item_id: &str,
    content: &ContentPack,
) -> ActorDefinition {
    let f = floor as i32;
    let mut initial_stats = BTreeMap::new();
    initial_stats.insert(content.settings.combat.health_stat_id.clone(), 36 + 14 * f);
    initial_stats.insert(content.settings.combat.attack_stat_id.clone(), 8 + 3 * f);
    initial_stats.insert(content.settings.combat.defense_stat_id.clone(), 4 + f);

    let mut resistances = BTreeMap::new();
    let weak = normalize_element(&guardian.weakness);
    resistances.insert(weak.to_string(), -(5 + f));
    if let Some(res) = guardian.resistance.as_deref().map(normalize_element)
        && res != weak
    {
        resistances.insert(res.to_string(), 4 + f);
    }

    let mut drops = BTreeMap::new();
    drops.insert(relic_item_id.to_string(), DropSpec::Always(1));
    if content.item("mana_crystal").is_some() {
        drops.insert("mana_crystal".to_string(), DropSpec::Always(1));
    }

    let skills = if content.skill("strike").is_some() {
        vec![ActorSkillAssignment::Id("strike".to_string())]
    } else {
        Vec::new()
    };

    ActorDefinition {
        id: actor_id.to_string(),
        name: non_empty(&guardian.name, &format!("Floor {floor} Guardian")),
        room_id: room_id.to_string(),
        level: floor + 1,
        initial_stats,
        tags: vec![
            "guardian".to_string(),
            "boss".to_string(),
            format!("floor_{floor}"),
        ],
        inspect_text: non_empty(
            &guardian.inspect_text,
            "A formidable Floor Guardian blocking the stairs downward.",
        ),
        attackable: true,
        initial_hostile: true,
        xp_drop: 60 + 25 * floor,
        drops,
        resistances,
        skills,
        attack_interval_minutes: None,
        ..Default::default()
    }
}

fn build_wandering_npc(
    floor: u32,
    room_id: &str,
    npc: &GeneratedNpcFlavor,
    content: &ContentPack,
) -> ActorDefinition {
    let mut initial_stats = BTreeMap::new();
    initial_stats.insert(content.settings.combat.health_stat_id.clone(), 30);
    let name = non_empty(&npc.name, "Wandering Delver");
    let greeting = non_empty(
        &npc.greeting,
        "Stay sharp down here, adventurer. Watch for elemental weaknesses.",
    );
    ActorDefinition {
        id: format!("floor_{floor}_npc"),
        name: name.clone(),
        room_id: room_id.to_string(),
        level: floor,
        initial_stats,
        tags: vec!["npc".to_string(), format!("floor_{floor}")],
        inspect_text: non_empty(
            &npc.inspect_text,
            "A weathered dungeon explorer resting by lantern light.",
        ),
        attackable: false,
        initial_hostile: false,
        prompt_context: ActorPromptContext {
            character_notes: npc.persona_notes.clone(),
            response_notes: vec![
                "Speak briefly and warmly in 1-2 sentences like a fellow JRPG dungeon explorer."
                    .to_string(),
            ],
            ..Default::default()
        },
        interactions: vec![Interaction {
            id: "greet".to_string(),
            label: format!("Speak with {name}"),
            lines: vec![PackMessage::styled(
                NarrativeLineKind::Speech,
                format!("{name}: \"{greeting}\""),
            )],
            repeatable: true,
            ..Default::default()
        }],
        ..Default::default()
    }
}

fn build_floor_map(
    skeleton: &FloorSkeleton,
    spec: &GeneratedFloorSpec,
    guardian_actor_id: &str,
) -> MapDefinition {
    let f = skeleton.floor_number;
    MapDefinition {
        id: format!("floor_{f}"),
        label: format!("Floor {f} — {}", spec.title.trim()),
        floor: Some(format!("F{f}")),
        fog: true,
        reveal_when: vec![Condition::Defeated(guardian_actor_id.to_string())],
        rooms: skeleton
            .rooms
            .iter()
            .map(|r| MapRoomDefinition {
                room_id: r.room_id.clone(),
                x: f64::from(r.x),
                y: f64::from(r.y),
                has_stairs: Some(matches!(
                    r.role,
                    FloorRoomRole::Entrance | FloorRoomRole::Guardian
                )),
            })
            .collect(),
    }
}

fn normalize_element(raw: &str) -> &'static str {
    match raw.trim().to_ascii_lowercase().as_str() {
        "fire" | "flame" => "fire",
        "ice" | "frost" | "cold" => "ice",
        "arcane" | "magic" | "light" | "star" => "arcane",
        _ => "physical",
    }
}

pub(super) fn non_empty(value: &str, fallback: &str) -> String {
    let trimmed = value.trim();
    if trimmed.is_empty() {
        fallback.to_string()
    } else {
        trimmed.to_string()
    }
}
