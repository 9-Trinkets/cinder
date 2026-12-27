use crate::content::types::{ContentPack, DropChanceSpec, DropSpec, DungeonDropDefinition};
use std::collections::BTreeMap;

pub(super) fn regular_monster_drops(
    floor: u32,
    content: &ContentPack,
) -> BTreeMap<String, DropSpec> {
    content
        .settings
        .dungeon
        .as_ref()
        .map(|dungeon| authored_drops(floor, &dungeon.regular_monster_drops))
        .unwrap_or_default()
}

pub(super) fn guardian_drops(
    floor: u32,
    relic_item_id: &str,
    content: &ContentPack,
) -> BTreeMap<String, DropSpec> {
    let mut drops = content
        .settings
        .dungeon
        .as_ref()
        .map(|dungeon| authored_drops(floor, &dungeon.guardian_drops))
        .unwrap_or_default();
    drops.insert(relic_item_id.to_string(), DropSpec::Always(1));
    drops
}

fn authored_drops(floor: u32, definitions: &[DungeonDropDefinition]) -> BTreeMap<String, DropSpec> {
    definitions
        .iter()
        .filter(|drop| drop.applies_to_floor(floor))
        .map(|drop| {
            let spec = if drop.chance_percent == 100 {
                DropSpec::Always(drop.count)
            } else {
                DropSpec::Chance(DropChanceSpec {
                    count: drop.count,
                    chance_percent: drop.chance_percent,
                })
            };
            (drop.item_id.clone(), spec)
        })
        .collect()
}
