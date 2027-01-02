use super::item_blueprints::{GeneratedItemBlueprint, GeneratedItemTemplate};
use super::materialize::{FloorIds, humanize_label, non_empty};
use super::spec::{GeneratedFloorSpec, GeneratedMonsterFlavor};
use crate::content::types::{ActorCapability, ContentPack, ItemDefinition, ItemKind};
use serde_json::{Value, json};
use std::collections::BTreeMap;

pub(super) struct MaterializedFloorItems {
    pub items: Vec<ItemDefinition>,
    pub hooks: BTreeMap<String, Value>,
    pub monster_drop_ids: Vec<String>,
    pub merchant_stock_ids: Vec<String>,
    pub choice_reward_ids: Vec<Option<String>>,
}

pub(super) fn build_floor_items(
    ids: &FloorIds,
    spec: &GeneratedFloorSpec,
    content: &ContentPack,
) -> MaterializedFloorItems {
    let key_item = ItemDefinition {
        id: ids.key_item_id.clone(),
        label: humanize_label(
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
    let treasure = GeneratedItemBlueprint {
        name: non_empty(
            &spec.vault_treasure_name,
            &format!("Floor {} Treasure", ids.floor_number),
        ),
        description: non_empty(
            &spec.vault_treasure_inspect,
            "A finely forged dungeon relic.",
        ),
        template: template_for_slot(&spec.vault_treasure_slot),
    };
    let relic = GeneratedItemBlueprint {
        name: non_empty(
            &spec.guardian.relic_name,
            &format!("Floor {} Guardian Relic", ids.floor_number),
        ),
        description: non_empty(
            &spec.guardian.relic_inspect,
            "A trophy claimed from a defeated Floor Guardian.",
        ),
        template: template_for_slot(&spec.guardian.relic_slot),
    };
    let mut hooks = BTreeMap::new();
    let mut items = vec![
        key_item,
        materialize_blueprint(
            &ids.treasure_item_id,
            &treasure,
            ids.floor_number,
            false,
            content,
            &mut hooks,
        ),
        materialize_blueprint(
            &ids.relic_item_id,
            &relic,
            ids.floor_number,
            true,
            content,
            &mut hooks,
        ),
    ];

    let monster_drop_ids = spec
        .monsters
        .iter()
        .enumerate()
        .map(|(index, monster)| {
            let blueprint = monster
                .economic_drop
                .clone()
                .unwrap_or_else(|| fallback_economic_drop(monster));
            if blueprint.template.is_consumable() {
                let item_id = format!("floor_{}_monster_tonic_{}", ids.floor_number, index + 1);
                items.push(materialize_consumable(
                    &item_id,
                    &blueprint,
                    ids.floor_number,
                    content,
                    &mut hooks,
                ));
                item_id
            } else {
                let item_id = format!(
                    "floor_{}_monster_trade_good_{}",
                    ids.floor_number,
                    index + 1
                );
                let value = economic_drop_value(ids.floor_number, &monster.profile_id, content);
                items.push(materialize_trade_good(&item_id, &blueprint, value));
                item_id
            }
        })
        .collect();

    let is_merchant = spec.has_npc()
        && spec.npc.profiles.iter().any(|profile_id| {
            content
                .actor_profile(profile_id)
                .is_some_and(|profile| profile.capabilities.contains(&ActorCapability::Merchant))
        });
    let merchant_stock = if !is_merchant {
        Vec::new()
    } else if spec.npc.merchant_stock.is_empty() {
        fallback_merchant_stock(spec)
    } else {
        spec.npc.merchant_stock.clone()
    };
    let merchant_stock_ids = merchant_stock
        .iter()
        .enumerate()
        .map(|(index, blueprint)| {
            let item_id = format!("floor_{}_merchant_stock_{}", ids.floor_number, index + 1);
            items.push(materialize_blueprint(
                &item_id,
                blueprint,
                ids.floor_number,
                false,
                content,
                &mut hooks,
            ));
            item_id
        })
        .collect();

    let choice_reward_ids = spec
        .npc
        .choices
        .iter()
        .enumerate()
        .map(|(index, choice)| {
            choice.reward_blueprint.as_ref().map(|blueprint| {
                let item_id = format!("floor_{}_npc_reward_{}", ids.floor_number, index + 1);
                items.push(materialize_blueprint(
                    &item_id,
                    blueprint,
                    ids.floor_number,
                    false,
                    content,
                    &mut hooks,
                ));
                item_id
            })
        })
        .collect();

    MaterializedFloorItems {
        items,
        hooks,
        monster_drop_ids,
        merchant_stock_ids,
        choice_reward_ids,
    }
}

fn fallback_merchant_stock(spec: &GeneratedFloorSpec) -> Vec<GeneratedItemBlueprint> {
    vec![
        GeneratedItemBlueprint {
            name: format!("{} Wayfarer's Blade", spec.title),
            description: format!(
                "A practical weapon adapted to the hazards of the {}.",
                spec.biome
            ),
            template: GeneratedItemTemplate::Weapon,
        },
        GeneratedItemBlueprint {
            name: format!("{} Warding Charm", spec.title),
            description: format!(
                "A protective charm fashioned from materials found in the {}.",
                spec.biome
            ),
            template: GeneratedItemTemplate::Accessory,
        },
    ]
}

fn fallback_economic_drop(monster: &GeneratedMonsterFlavor) -> GeneratedItemBlueprint {
    let name = monster.name.trim();
    let creature = if name.is_empty() {
        "Dungeon Creature"
    } else {
        name
    };
    GeneratedItemBlueprint {
        name: format!("{creature} Remnant"),
        description: format!(
            "A valuable remnant recovered from a {creature}, sought by dungeon merchants."
        ),
        template: GeneratedItemTemplate::TradeGood,
    }
}

fn economic_drop_value(floor: u32, profile_id: &str, content: &ContentPack) -> u32 {
    let xp = content
        .actor_profile(profile_id)
        .and_then(|profile| profile.combat.as_ref())
        .map(|combat| combat.xp.resolve(floor).max(0) as u32)
        .unwrap_or(18 + 8 * floor);
    ((xp / 2).max(5) / 5).max(1) * 5
}

fn materialize_trade_good(
    id: &str,
    blueprint: &GeneratedItemBlueprint,
    value: u32,
) -> ItemDefinition {
    ItemDefinition {
        id: id.to_string(),
        label: humanize_label(&blueprint.name, "Dungeon Remnant"),
        description: non_empty(
            &blueprint.description,
            "A curious remnant valued by dungeon merchants.",
        ),
        kind: ItemKind::Misc,
        tags: vec!["trade_good".to_string(), "generated".to_string()],
        value: Some(value),
        ..Default::default()
    }
}

fn materialize_consumable(
    id: &str,
    blueprint: &GeneratedItemBlueprint,
    floor: u32,
    content: &ContentPack,
    hooks: &mut BTreeMap<String, Value>,
) -> ItemDefinition {
    let floor = floor.max(1);
    let is_mana = blueprint.template == GeneratedItemTemplate::ManaTonic
        && content.stats.actor.contains_key("mp");
    let (stat_id, delta, subtitle, value, default_name, default_desc) = if is_mana {
        (
            "mp".to_string(),
            (10 + 4 * floor) as i32,
            "Restores mana",
            18 + 5 * floor,
            "Aether Tonic",
            "A distilled dungeon draught that refreshes your mana.",
        )
    } else {
        (
            content.settings.combat.health_stat_id.clone(),
            (14 + 6 * floor) as i32,
            "Restores health",
            15 + 5 * floor,
            "Restorative Tonic",
            "A restorative dungeon remedy that knits your wounds.",
        )
    };
    let hook_id = format!("item.{id}_used");
    hooks.insert(
        hook_id.clone(),
        json!({
            "rule": "effect_table",
            "rule_config": {
                "cases_path": "rules",
                "next_on_match": "complete",
                "next_on_default": "complete",
                "default_payload_template": { "effects": [] }
            },
            "input_overlay": {
                "rules": [
                    {
                        "conditions": [],
                        "payload_template": {
                            "kind": "adjust_actor_stat",
                            "actor_id": "$input.actor_id",
                            "stat": stat_id,
                            "delta": delta
                        }
                    }
                ]
            }
        }),
    );
    ItemDefinition {
        id: id.to_string(),
        label: humanize_label(&blueprint.name, default_name),
        description: non_empty(&blueprint.description, default_desc),
        kind: ItemKind::Potion,
        use_hook: hook_id,
        use_subtitle: Some(subtitle.to_string()),
        tags: vec!["consumable".to_string(), "generated".to_string()],
        value: Some(value),
        ..Default::default()
    }
}

pub(super) fn materialize_blueprint(
    id: &str,
    blueprint: &GeneratedItemBlueprint,
    floor: u32,
    premium: bool,
    content: &ContentPack,
    hooks: &mut BTreeMap<String, Value>,
) -> ItemDefinition {
    if blueprint.template == GeneratedItemTemplate::TradeGood {
        let value = (15 * floor.max(1)) + u32::from(premium) * 20;
        return materialize_trade_good(id, blueprint, value);
    }
    if blueprint.template.is_consumable() {
        return materialize_consumable(id, blueprint, floor, content, hooks);
    }
    materialize_equipment(id, blueprint, floor, premium, content)
}

pub(super) fn materialize_equipment(
    id: &str,
    blueprint: &GeneratedItemBlueprint,
    floor: u32,
    premium: bool,
    content: &ContentPack,
) -> ItemDefinition {
    let slot = resolve_equipment_slot(blueprint.template, content);
    let bonus_tier = floor as i32 + i32::from(premium);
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
    let base_value = if premium { 60 * floor } else { 35 * floor };
    ItemDefinition {
        id: id.to_string(),
        label: humanize_label(&blueprint.name, "Dungeon Relic"),
        description: non_empty(&blueprint.description, "A finely wrought dungeon relic."),
        kind,
        equip_slots: slot.into_iter().collect(),
        stat_bonuses,
        value: Some(base_value.max(1)),
        tags: vec!["generated".to_string()],
        ..Default::default()
    }
}

fn template_for_slot(slot: &str) -> GeneratedItemTemplate {
    match slot.trim().to_ascii_lowercase().as_str() {
        "armor" => GeneratedItemTemplate::Armor,
        "accessory" => GeneratedItemTemplate::Accessory,
        _ => GeneratedItemTemplate::Weapon,
    }
}

fn resolve_equipment_slot(
    template: GeneratedItemTemplate,
    content: &ContentPack,
) -> Option<String> {
    let requested = equipment_template_slot(template)?;
    if content.settings.equipment_slots.contains(requested) {
        return Some(requested.to_string());
    }
    content.settings.equipment_slots.iter().next().cloned()
}

pub(super) fn equipment_template_slot(template: GeneratedItemTemplate) -> Option<&'static str> {
    match template {
        GeneratedItemTemplate::Weapon => Some("weapon"),
        GeneratedItemTemplate::Armor => Some("armor"),
        GeneratedItemTemplate::Accessory => Some("accessory"),
        _ => None,
    }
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
