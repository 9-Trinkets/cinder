use cinder_core::content::types::ContentPack;
use cinder_core::engine::runtime::CinderRuntime;
use cinder_core::engine::state::WorldState;

use super::super::panels::{item_group, item_group_heading};
use super::super::{EquippedItem, InventoryItem, PanelOptionData};
use std::collections::{BTreeMap, BTreeSet};

pub(crate) fn build_equipped_items_from_map(
    equipment: &std::collections::BTreeMap<String, String>,
    content: &ContentPack,
) -> Vec<EquippedItem> {
    // A multi-slot item (e.g. a two-hand weapon) is listed once, with its
    // slots joined in the pack's declared order.
    let declared = &content.settings.equipment_slots;
    let slot_rank = |slot: &str| {
        declared
            .iter()
            .position(|declared_slot| declared_slot == slot)
            .unwrap_or(usize::MAX)
    };
    let mut slot_by_item: std::collections::BTreeMap<&str, Vec<&str>> =
        std::collections::BTreeMap::new();
    for (slot, item_id) in equipment {
        slot_by_item.entry(item_id).or_default().push(slot);
    }
    let mut items: Vec<EquippedItem> = slot_by_item
        .into_iter()
        .map(|(item_id, mut slots)| {
            slots.sort_by_key(|slot| slot_rank(slot));
            let label = content.item_label(item_id).to_string();
            EquippedItem {
                slot: slots.join("+"),
                label,
                id: Some(item_id.to_string()),
            }
        })
        .collect();
    items.sort_by_key(|item| {
        item.slot
            .split('+')
            .map(slot_rank)
            .min()
            .unwrap_or(usize::MAX)
    });
    items
}

pub(crate) fn build_equipped_items(state: &WorldState, content: &ContentPack) -> Vec<EquippedItem> {
    build_equipped_items_from_map(&state.inventory.equipment, content)
}

pub(crate) fn build_inventory(
    runtime: &CinderRuntime,
    state: &WorldState,
    content: &ContentPack,
    use_options: &[PanelOptionData],
) -> Vec<InventoryItem> {
    let equipped_ids: BTreeSet<&str> = state
        .inventory
        .equipment
        .values()
        .map(String::as_str)
        .collect();
    let use_by_id: BTreeMap<&str, &PanelOptionData> = use_options
        .iter()
        .map(|opt| (opt.id.as_str(), opt))
        .collect();
    let mut inventory = runtime
        .inventory_items()
        .unwrap_or_default()
        .into_iter()
        .map(|(id, count)| {
            let label = content.item_label(&id).to_string();
            let item_def = content.item(&id);
            let use_opt = use_by_id.get(id.as_str()).copied();
            let usable =
                use_opt.is_some() || item_def.is_some_and(|item| !item.use_hook.is_empty());
            let equippable = item_def.is_some_and(|item| item.is_equippable())
                && !equipped_ids.contains(id.as_str());
            InventoryItem {
                label,
                count,
                group: item_group_heading(content, &id).or_else(|| {
                    (item_group(item_def) == "equipment").then(|| "equipment".to_string())
                }),
                id: Some(id),
                usable,
                equippable,
                use_command: use_opt.and_then(|opt| opt.command.clone()),
                use_label: use_opt.map(|opt| opt.title.clone()),
                items: Vec::new(),
            }
        })
        .collect::<Vec<_>>();
    inventory.sort_by(|left, right| left.label.cmp(&right.label));
    group_inventory_items_by_label(inventory)
}

pub(crate) fn build_current_room_items(
    content: &ContentPack,
    state: &WorldState,
    current_room_id: &str,
) -> Vec<InventoryItem> {
    let items = state
        .loose_room_items(current_room_id)
        .into_iter()
        .filter(|(item_id, _)| content.item(item_id).is_none_or(|item| item.is_takeable()))
        .chain(
            state
                .takeable_feature_items(content, current_room_id)
                .into_iter()
                .map(|(_, item_id, count)| (item_id, count)),
        )
        .map(|(item_id, count)| {
            let label = content.item_label(&item_id).to_string();
            InventoryItem {
                label,
                count,
                group: item_group_heading(content, &item_id),
                id: Some(item_id),
                ..Default::default()
            }
        })
        .collect::<Vec<_>>();
    group_inventory_items_by_label(items)
}

pub(crate) fn group_inventory_items_by_label(items: Vec<InventoryItem>) -> Vec<InventoryItem> {
    let mut groups: BTreeMap<(Option<String>, String), Vec<InventoryItem>> = BTreeMap::new();
    let mut order: Vec<(Option<String>, String)> = Vec::new();

    for item in items {
        let key = (item.group.clone(), item.label.clone());
        if !groups.contains_key(&key) {
            order.push(key.clone());
        }
        groups.entry(key).or_default().push(item);
    }

    let mut result = Vec::new();
    for key in order {
        let group_items = groups.remove(&key).unwrap_or_default();
        if group_items.len() > 1 {
            let total_count: u32 = group_items.iter().map(|i| i.count).sum();
            let base_label = key.1;
            let group = key.0;
            let first = &group_items[0];
            let first_id = first.id.clone();
            let usable = group_items.iter().any(|i| i.usable);
            let equippable = group_items.iter().any(|i| i.equippable);
            let use_command = group_items.iter().find_map(|i| i.use_command.clone());
            let use_label = group_items.iter().find_map(|i| i.use_label.clone());
            result.push(InventoryItem {
                label: base_label,
                count: total_count,
                id: first_id,
                usable,
                equippable,
                use_command,
                use_label,
                group,
                items: group_items,
            });
        } else if let Some(single) = group_items.into_iter().next() {
            result.push(single);
        }
    }
    result
}
