use super::materialize_actors::build_floor_actors;
use super::materialize_rooms::build_floor_rooms;
use super::materialize_tactics::apply_tactical_plan;
use super::skeleton::{FloorRoomRole, FloorSkeleton};
use super::spec::GeneratedFloorSpec;
use super::tactics::{floor_threat_budget, resolve_tactical_plan};
use super::telemetry::PlayerTacticalProfile;
use super::types::GeneratedFloor;
use crate::content::types::{
    Condition, ContentPack, ItemDefinition, ItemKind, MapDefinition, MapRoomDefinition,
};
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
    let budget = floor_threat_budget(skeleton.floor_number, None);
    materialize_floor_with_context(skeleton, spec, content, None, budget)
}

/// Materializes a floor using adaptive player tactical telemetry and threat
/// budget constraints so the AI GM's composed tactical doctrine compiles into
/// native Cinder parties, movement orders, hazards, waves, hooks, and boss phases.
pub fn materialize_floor_with_context(
    skeleton: &FloorSkeleton,
    spec: &GeneratedFloorSpec,
    content: &ContentPack,
    profile: Option<&PlayerTacticalProfile>,
    budget_cap: u32,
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

    let plan = resolve_tactical_plan(f, spec.tactical_plan.as_ref(), profile, budget_cap);
    let unlocked_damage_kinds: &[String] = profile
        .map(|p| p.unlocked_damage_kinds.as_slice())
        .unwrap_or(&[]);

    let mut items = build_floor_items(&ids, spec, content);
    let (mut actors, respawnable_actor_ids) =
        build_floor_actors(skeleton, spec, &ids, &plan, unlocked_damage_kinds, content);
    let (mut rooms, spring_feature_keys) = build_floor_rooms(skeleton, spec, &ids);
    let tactics = apply_tactical_plan(
        skeleton,
        spec,
        &ids,
        &plan,
        unlocked_damage_kinds,
        content,
        &mut actors,
        &mut rooms,
    );
    actors.extend(tactics.extra_actors);
    items.extend(tactics.extra_items);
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
        doctrine_name: plan.doctrine_name.clone(),
        tactical_motifs: plan.motif_strings(),
        parties: tactics.parties,
        movement_actors: tactics.movement_actors,
        waves: tactics.waves,
        hooks: tactics.hooks,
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
    let base_value = if is_boss_relic {
        60 * floor
    } else {
        35 * floor
    };
    ItemDefinition {
        id: id.to_string(),
        label,
        description,
        kind,
        equip_slots: slot.into_iter().collect(),
        stat_bonuses,
        value: Some(base_value),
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

pub(super) fn normalize_element(raw: &str) -> &'static str {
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
