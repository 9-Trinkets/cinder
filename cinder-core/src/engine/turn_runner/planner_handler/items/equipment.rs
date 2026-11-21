use crate::content::types::ContentPack;
use crate::engine::events::WorldEvent;
use crate::engine::state::WorldState;
use crate::engine::turn_runner::types::PlannedTurn;

use super::matching::matching_items;

pub(crate) fn plan_equip_command(
    content: &ContentPack,
    planner_state: &WorldState,
    target: &str,
    planned: &mut PlannedTurn,
) -> bool {
    let target = target.trim();
    let candidates = matching_items(content, target);
    let held = candidates
        .iter()
        .copied()
        .filter(|item| planner_state.has_item(&item.id))
        .collect::<Vec<_>>();
    if held.len() > 1 {
        reject_equipment_command(content, planned, "equipment.ambiguous_item", target);
        return false;
    }
    if let Some(item) = held.first().copied() {
        if !item.is_equippable() {
            reject_equipment_command(content, planned, "equipment.not_equippable", &item.label);
            return false;
        }
        planned.events.push(WorldEvent::PlayerEquippedItem {
            item_id: item.id.clone(),
        });
        return true;
    }
    if candidates
        .iter()
        .any(|item| planner_state.item_is_equipped(item))
    {
        let label = candidates
            .iter()
            .find(|item| planner_state.item_is_equipped(item))
            .map(|item| item.label.as_str())
            .unwrap_or(target);
        reject_equipment_command(content, planned, "equipment.already_equipped", label);
        return false;
    }
    let Some(item) = candidates.first() else {
        reject_equipment_command(content, planned, "equipment.item_not_held", target);
        return false;
    };
    if !item.is_equippable() {
        reject_equipment_command(content, planned, "equipment.not_equippable", &item.label);
        return false;
    }
    reject_equipment_command(content, planned, "equipment.item_not_held", &item.label);
    false
}

pub(crate) fn plan_unequip_command(
    content: &ContentPack,
    planner_state: &WorldState,
    target: &str,
    planned: &mut PlannedTurn,
) -> bool {
    let target = target.trim();
    let equipped_ids = planner_state
        .inventory
        .equipment
        .values()
        .map(String::as_str)
        .collect::<std::collections::BTreeSet<_>>();
    let matched = matching_items(content, target)
        .into_iter()
        .filter(|item| equipped_ids.contains(item.id.as_str()))
        .collect::<Vec<_>>();
    if matched.len() > 1 {
        reject_equipment_command(content, planned, "equipment.ambiguous_item", target);
        return false;
    }
    let Some(item) = matched.first() else {
        reject_equipment_command(content, planned, "equipment.not_equipped", target);
        return false;
    };
    planned.events.push(WorldEvent::PlayerUnequippedItem {
        item_id: item.id.clone(),
    });
    true
}

fn reject_equipment_command(
    content: &ContentPack,
    planned: &mut PlannedTurn,
    message_key: &str,
    item_label: &str,
) {
    planned.events.push(WorldEvent::ActionRejected {
        message: content
            .render_message(message_key, &[("item", item_label)])
            .unwrap_or_default(),
    });
}
