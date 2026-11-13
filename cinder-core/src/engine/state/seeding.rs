use super::WorldState;
use super::feature_item_key;
use crate::content::types::{ContentPack, DropPoolSpec, DropSpec, StatDefinition};
use rand::Rng;
use rand::seq::SliceRandom;
use std::collections::{BTreeMap, BTreeSet};

pub(super) fn seeded_pair_stats(
    content: &ContentPack,
    pair_stat_defs: &BTreeMap<String, StatDefinition>,
) -> BTreeMap<String, BTreeMap<String, i32>> {
    let mut pair_stats = BTreeMap::new();
    for actor in &content.actors {
        for (other_actor_id, authored_stats) in &actor.initial_pair_stats {
            let key = WorldState::conversation_key(&actor.id, other_actor_id);
            let entry = pair_stats.entry(key).or_insert_with(BTreeMap::new);
            for (stat_key, stat_value) in authored_stats {
                if let Some(definition) = pair_stat_defs.get(stat_key) {
                    entry.insert(stat_key.clone(), definition.clamp(*stat_value));
                }
            }
        }
    }
    pair_stats
}

pub(super) fn seeded_actor_stats(
    content: &ContentPack,
    actor_stat_defs: &BTreeMap<String, StatDefinition>,
) -> BTreeMap<String, BTreeMap<String, i32>> {
    content
        .actors
        .iter()
        .map(|actor| {
            let mut stats = actor_stat_defs
                .iter()
                .map(|(key, definition)| (key.clone(), definition.default))
                .collect::<BTreeMap<_, _>>();
            for (stat_key, stat_value) in &actor.initial_stats {
                if let Some(definition) = actor_stat_defs.get(stat_key) {
                    stats.insert(stat_key.clone(), definition.clamp(*stat_value));
                }
            }
            (actor.id.clone(), stats)
        })
        .collect()
}

pub(super) fn seeded_actor_levels(content: &ContentPack) -> BTreeMap<String, u32> {
    content
        .actors
        .iter()
        .map(|actor| (actor.id.clone(), actor.level.max(1)))
        .collect()
}

pub(super) fn seeded_actor_skills(content: &ContentPack) -> BTreeMap<String, BTreeSet<String>> {
    content
        .actors
        .iter()
        .map(|actor| {
            (
                actor.id.clone(),
                actor
                    .skills
                    .iter()
                    .map(|skill| skill.id().to_string())
                    .collect(),
            )
        })
        .collect()
}

pub(super) fn seeded_actor_skill_levels(
    content: &ContentPack,
) -> BTreeMap<String, BTreeMap<String, u32>> {
    let player_id = &content.settings.combat.player_actor_id;
    content
        .actors
        .iter()
        .map(|actor| {
            let char_level = actor.level.max(1).min(10);
            let skill_levels = actor
                .skills
                .iter()
                .map(|skill| {
                    let lvl = if actor.id == *player_id {
                        1
                    } else {
                        skill.level().unwrap_or(char_level).clamp(1, 10)
                    };
                    (skill.id().to_string(), lvl)
                })
                .collect();
            (actor.id.clone(), skill_levels)
        })
        .collect()
}

pub(super) fn seeded_actor_skill_sp(
    content: &ContentPack,
    skill_levels: &BTreeMap<String, BTreeMap<String, u32>>,
) -> BTreeMap<String, BTreeMap<String, u32>> {
    let player_id = &content.settings.combat.player_actor_id;
    let mut result = BTreeMap::new();
    for (actor_id, skills) in skill_levels {
        let mut sp_map = BTreeMap::new();
        for (skill_id, &level) in skills {
            let sp = if actor_id == player_id {
                0
            } else {
                crate::engine::skills::skill_sp_for_level(level)
            };
            sp_map.insert(skill_id.clone(), sp);
        }
        result.insert(actor_id.clone(), sp_map);
    }
    result
}

pub(super) fn seeded_feature_item_stock(content: &ContentPack) -> BTreeMap<String, u32> {
    let mut stock = BTreeMap::new();
    for room in &content.rooms {
        for feature in &room.features {
            for (item_id, count) in &feature.items {
                stock.insert(feature_item_key(&room.id, &feature.id, item_id), *count);
            }
        }
    }
    stock
}

pub(super) fn seeded_actor_equipment(
    content: &ContentPack,
) -> BTreeMap<String, BTreeMap<String, String>> {
    let mut equipment = BTreeMap::new();
    for actor in &content.actors {
        if actor.id != content.settings.combat.player_actor_id
            && !actor.initial_equipment.is_empty()
        {
            equipment.insert(actor.id.clone(), actor.initial_equipment.clone());
        }
    }
    equipment
}

pub(super) fn seeded_actor_inventories(
    content: &ContentPack,
) -> BTreeMap<String, std::collections::HashMap<String, u32>> {
    let mut inventories = BTreeMap::new();
    for actor in &content.actors {
        if actor.id != content.settings.combat.player_actor_id {
            let specs = if !actor.initial_inventory.is_empty() {
                &actor.initial_inventory
            } else {
                &actor.drops
            };
            if !specs.is_empty() {
                let resolved = resolve_inventory_specs(specs);
                if !resolved.is_empty() {
                    inventories.insert(actor.id.clone(), resolved);
                }
            }
        }
    }
    inventories
}

pub fn resolve_inventory_specs(
    specs: &BTreeMap<String, DropSpec>,
) -> std::collections::HashMap<String, u32> {
    let mut resolved = std::collections::HashMap::new();
    let mut rng = rand::thread_rng();
    for (key, spec) in specs {
        resolve_single_inventory_spec(&mut rng, key, spec, &mut resolved);
    }
    resolved
}

fn resolve_single_inventory_spec(
    rng: &mut impl Rng,
    key: &str,
    spec: &DropSpec,
    resolved: &mut std::collections::HashMap<String, u32>,
) {
    match spec {
        DropSpec::Always(count) => {
            if *count > 0 {
                *resolved.entry(key.to_string()).or_insert(0) += *count;
            }
        }
        DropSpec::Chance(chance) => {
            if chance.count > 0 && rng.gen_range(0..100) < chance.chance_percent {
                *resolved.entry(key.to_string()).or_insert(0) += chance.count;
            }
        }
        DropSpec::Weighted(pool) => {
            resolve_weighted_pool(rng, pool, resolved);
        }
        DropSpec::Conditional(cond) => {
            if cond.count > 0 {
                *resolved.entry(key.to_string()).or_insert(0) += cond.count;
            }
        }
    }
}

fn resolve_weighted_pool(
    rng: &mut impl Rng,
    pool: &DropPoolSpec,
    resolved: &mut std::collections::HashMap<String, u32>,
) {
    if pool.rolls == 0 || pool.entries.is_empty() {
        return;
    }
    for _ in 0..pool.rolls {
        if let Ok(entry) = pool.entries.choose_weighted(rng, |entry| entry.weight) {
            if entry.count > 0 && !entry.item_id.is_empty() {
                *resolved.entry(entry.item_id.clone()).or_insert(0) += entry.count;
            }
        }
    }
}

pub(super) fn seeded_room_item_stock(content: &ContentPack) -> BTreeMap<String, u32> {
    content
        .rooms
        .iter()
        .flat_map(|room| {
            room.items
                .iter()
                .filter(|(_, count)| **count > 0)
                .map(|(item_id, count)| {
                    (super::inventory::room_item_key(&room.id, item_id), *count)
                })
        })
        .collect()
}

pub(super) fn initial_stage_menu_id(content: &ContentPack) -> Option<String> {
    content.beats.initial_stage_ids.iter().find_map(|stage_id| {
        content
            .beats
            .stages
            .iter()
            .find(|stage| stage.id == *stage_id)
            .map(|stage| stage.open_menu.as_str())
            .filter(|menu_id| !menu_id.is_empty())
            .map(str::to_string)
    })
}
