use crate::content::types::{ContentPack, ItemDefinition};
use crate::engine::events::WorldEvent;
use crate::engine::state::WorldState;
use crate::engine::turn_runner::types::PlannedTurn;

use super::matching::{
    item_matches_reference, item_matches_tokens, matching_items, reference_tokens,
};

pub(crate) fn plan_drop_command(
    content: &ContentPack,
    planner_state: &WorldState,
    target: &str,
    planned: &mut PlannedTurn,
) -> bool {
    if !content.player_can_drop_items() {
        planned.events.push(WorldEvent::UnknownInput {
            raw_input: format!("drop {target}"),
        });
        return false;
    }
    let trimmed = target.trim();
    if trimmed.is_empty() {
        planned.events.push(WorldEvent::ActionRejected {
            message: content
                .render_message("item.drop_nothing", &[])
                .unwrap_or_default(),
        });
        return false;
    }

    let candidates = matching_items(content, trimmed);
    let target_is_equipped = candidates.iter().any(|item| {
        planner_state
            .inventory
            .equipment
            .values()
            .any(|equipped_id| equipped_id == &item.id)
    });

    let in_inventory =
        resolve_droppable_inventory_items(content, planner_state, trimmed, &candidates);

    if in_inventory.is_empty() {
        let message_key = if target_is_equipped {
            "item.drop_equipped"
        } else {
            "item.drop_not_have"
        };
        planned.events.push(WorldEvent::ActionRejected {
            message: content.render_message(message_key, &[]).unwrap_or_default(),
        });
        return false;
    }

    let chosen = choose_droppable_item(&in_inventory, trimmed);

    if !chosen.is_takeable() {
        planned.events.push(WorldEvent::ActionRejected {
            message: content
                .render_message("item.takedenied", &[("label", &chosen.label)])
                .unwrap_or_default(),
        });
        return false;
    }

    planned.events.push(WorldEvent::PlayerDroppedItem {
        item_id: chosen.id.clone(),
    });
    true
}

fn resolve_droppable_inventory_items<'a>(
    content: &'a ContentPack,
    planner_state: &WorldState,
    trimmed: &str,
    candidates: &[&'a ItemDefinition],
) -> Vec<&'a ItemDefinition> {
    let mut in_inventory = candidates
        .iter()
        .copied()
        .filter(|item| planner_state.has_item(&item.id))
        .collect::<Vec<_>>();

    let inv_item_defs: Vec<&ItemDefinition> = planner_state
        .inventory
        .player_inventory
        .keys()
        .filter_map(|id| content.item(id))
        .collect();

    for item in &inv_item_defs {
        if !in_inventory.iter().any(|existing| existing.id == item.id)
            && item_matches_reference(item, trimmed, candidates)
        {
            in_inventory.push(item);
        }
    }

    if in_inventory.is_empty() {
        let target_tokens = reference_tokens(trimmed);
        for item in &inv_item_defs {
            if !in_inventory.iter().any(|existing| existing.id == item.id)
                && item_matches_tokens(item, &target_tokens)
            {
                in_inventory.push(item);
            }
        }
    }

    in_inventory
}

fn choose_droppable_item<'a>(items: &[&'a ItemDefinition], trimmed: &str) -> &'a ItemDefinition {
    items
        .iter()
        .find(|item| {
            item.id.eq_ignore_ascii_case(trimmed) || item.label.eq_ignore_ascii_case(trimmed)
        })
        .copied()
        .unwrap_or(items[0])
}
