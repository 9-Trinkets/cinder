use crate::content::types::{ContentPack, ItemDefinition};
use crate::engine::events::WorldEvent;
use crate::engine::state::WorldState;
use crate::engine::turn_runner::types::PlannedTurn;

/// Plans a generic `take <item>` command. Resolves the bare target against
/// loose items lying in the current room (matching by id or label) and moves
/// the first match to the player's inventory. Emits an `ActionRejected` when
/// nothing in the room matches.
pub(crate) fn plan_take_command(
    content: &ContentPack,
    planner_state: &WorldState,
    current_room_id: &str,
    target: &str,
    planned: &mut PlannedTurn,
) -> bool {
    if !content.player_can_take_items() {
        planned.events.push(WorldEvent::UnknownInput {
            raw_input: format!("take {target}"),
        });
        return false;
    }
    let trimmed = target.trim();
    let loose = planner_state.loose_room_items(current_room_id);
    let held = planner_state.takeable_feature_items(content, current_room_id);
    if (loose.is_empty() && held.is_empty()) || trimmed.is_empty() {
        planned.events.push(WorldEvent::ActionRejected {
            message: content
                .render_message("item.take_nothing", &[])
                .unwrap_or_default(),
        });
        return false;
    }

    let is_all = trimmed.eq_ignore_ascii_case("all")
        || trimmed.eq_ignore_ascii_case("everything")
        || trimmed.eq_ignore_ascii_case("all items");
    let is_all_husks =
        trimmed.eq_ignore_ascii_case("all husks") || trimmed.eq_ignore_ascii_case("husks");
    let is_all_prefix = trimmed.to_ascii_lowercase().starts_with("all ");

    if is_all || is_all_husks || is_all_prefix {
        let filter_text = if is_all {
            None
        } else if is_all_husks {
            Some("husk")
        } else {
            Some(trimmed[4..].trim())
        };
        return plan_take_all_command(content, &loose, &held, filter_text, planned);
    }

    let candidates = matching_items(content, trimmed);
    let mut in_room = candidates
        .iter()
        .copied()
        .filter(|item| {
            loose
                .iter()
                .any(|(id, _)| id.eq_ignore_ascii_case(&item.id))
                || held
                    .iter()
                    .any(|(_, id, _)| id.eq_ignore_ascii_case(&item.id))
        })
        .collect::<Vec<_>>();

    // Also resolve items that are actually present in the room (loose or held)
    let room_item_defs: Vec<&ItemDefinition> = loose
        .iter()
        .map(|(id, _)| id)
        .chain(held.iter().map(|(_, id, _)| id))
        .filter_map(|id| content.item(id))
        .collect();

    for item in &room_item_defs {
        if in_room
            .iter()
            .any(|existing| existing.id.eq_ignore_ascii_case(&item.id))
        {
            continue;
        }
        let matches = item.id.eq_ignore_ascii_case(trimmed)
            || item.label.eq_ignore_ascii_case(trimmed)
            || item.aliases.iter().any(|a| a.eq_ignore_ascii_case(trimmed))
            || item.tags.iter().any(|t| t.eq_ignore_ascii_case(trimmed))
            || candidates.iter().any(|cand| {
                cand.id.eq_ignore_ascii_case(&item.id)
                    || item.tags.iter().any(|t| t.eq_ignore_ascii_case(&cand.id))
                    || item
                        .aliases
                        .iter()
                        .any(|a| a.eq_ignore_ascii_case(&cand.id))
            });
        if matches {
            in_room.push(item);
        }
    }

    if in_room.is_empty() {
        let target_tokens = reference_tokens(trimmed);
        if !target_tokens.is_empty() {
            for item in &room_item_defs {
                if in_room
                    .iter()
                    .any(|existing| existing.id.eq_ignore_ascii_case(&item.id))
                {
                    continue;
                }
                let mut item_tokens = reference_tokens(&item.id);
                item_tokens.extend(reference_tokens(&item.label));
                for alias in &item.aliases {
                    item_tokens.extend(reference_tokens(alias));
                }
                for tag in &item.tags {
                    item_tokens.extend(reference_tokens(tag));
                }
                if target_tokens.iter().all(|t| item_tokens.contains(t)) {
                    in_room.push(item);
                }
            }
        }
    }

    if in_room.is_empty() {
        planned.events.push(WorldEvent::ActionRejected {
            message: content
                .render_message("item.take_not_here", &[])
                .unwrap_or_default(),
        });
        return false;
    }

    let chosen = in_room
        .iter()
        .find(|item| {
            item.id.eq_ignore_ascii_case(trimmed) || item.label.eq_ignore_ascii_case(trimmed)
        })
        .copied()
        .or_else(|| in_room.iter().find(|item| item.is_takeable()).copied())
        .unwrap_or(in_room[0]);

    if !chosen.is_takeable() {
        planned.events.push(WorldEvent::ActionRejected {
            message: content
                .render_message("item.takedenied", &[("label", &chosen.label)])
                .unwrap_or_default(),
        });
        return false;
    }

    // An item lying loose is picked up first. Otherwise it comes from the first
    // feature that holds one.
    let exact_loose_id = loose
        .iter()
        .find(|(id, _)| id.eq_ignore_ascii_case(&chosen.id))
        .map(|(id, _)| id.clone());
    let (actual_item_id, feature_id) = if let Some(loose_id) = exact_loose_id {
        (loose_id, None)
    } else {
        let held_item = held
            .iter()
            .find(|(_, id, _)| id.eq_ignore_ascii_case(&chosen.id));
        (
            held_item
                .map(|(_, id, _)| id.clone())
                .unwrap_or_else(|| chosen.id.clone()),
            held_item.map(|(fid, _, _)| fid.clone()),
        )
    };
    planned.events.push(WorldEvent::PlayerTookItem {
        item_id: actual_item_id,
        feature_id,
    });
    true
}

fn plan_take_all_command(
    content: &ContentPack,
    loose: &[(String, u32)],
    held: &[(String, String, u32)],
    filter_text: Option<&str>,
    planned: &mut PlannedTurn,
) -> bool {
    let mut to_take: Vec<(String, Option<String>, u32)> = Vec::new();

    // 1. Loose items
    for (id, count) in loose {
        if *count == 0 {
            continue;
        }
        let Some(item) = content.item(id) else {
            continue;
        };
        if !item.is_takeable() {
            continue;
        }
        if let Some(filter) = filter_text {
            let matches = if filter.eq_ignore_ascii_case("husk") {
                item.id.to_ascii_lowercase().contains("husk")
                    || item.label.to_ascii_lowercase().contains("husk")
                    || item
                        .tags
                        .iter()
                        .any(|t| t.to_ascii_lowercase().contains("husk") || t == "burnable")
            } else {
                item.id.eq_ignore_ascii_case(filter)
                    || item.label.eq_ignore_ascii_case(filter)
                    || item.aliases.iter().any(|a| a.eq_ignore_ascii_case(filter))
                    || item.tags.iter().any(|t| t.eq_ignore_ascii_case(filter))
            };
            if !matches {
                continue;
            }
        }
        to_take.push((id.clone(), None, *count));
    }

    // 2. Held items
    for (fid, id, count) in held {
        if *count == 0 {
            continue;
        }
        let Some(item) = content.item(id) else {
            continue;
        };
        if !item.is_takeable() {
            continue;
        }
        if let Some(filter) = filter_text {
            let matches = if filter.eq_ignore_ascii_case("husk") {
                item.id.to_ascii_lowercase().contains("husk")
                    || item.label.to_ascii_lowercase().contains("husk")
                    || item
                        .tags
                        .iter()
                        .any(|t| t.to_ascii_lowercase().contains("husk") || t == "burnable")
            } else {
                item.id.eq_ignore_ascii_case(filter)
                    || item.label.eq_ignore_ascii_case(filter)
                    || item.aliases.iter().any(|a| a.eq_ignore_ascii_case(filter))
                    || item.tags.iter().any(|t| t.eq_ignore_ascii_case(filter))
            };
            if !matches {
                continue;
            }
        }
        to_take.push((id.clone(), Some(fid.clone()), *count));
    }

    if to_take.is_empty() {
        let key = if filter_text.is_some() {
            "item.take_not_here"
        } else {
            "item.take_nothing"
        };
        planned.events.push(WorldEvent::ActionRejected {
            message: content.render_message(key, &[]).unwrap_or_default(),
        });
        return false;
    }

    planned
        .events
        .push(WorldEvent::PlayerTookAllItems { items: to_take });
    true
}

/// Plans a generic `drop <item>` command. Resolves the bare target against the
/// player's inventory (matching by id or label) and moves the first match from
/// the inventory into the current room. Equipped items must be unequipped
/// first and are never droppable. Emits an `ActionRejected` when the item is
/// missing or currently equipped.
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
        if in_inventory.iter().any(|existing| existing.id == item.id) {
            continue;
        }
        let matches = item.id.eq_ignore_ascii_case(trimmed)
            || item.label.eq_ignore_ascii_case(trimmed)
            || item.aliases.iter().any(|a| a.eq_ignore_ascii_case(trimmed))
            || item.tags.iter().any(|t| t.eq_ignore_ascii_case(trimmed))
            || candidates.iter().any(|cand| {
                cand.id == item.id
                    || item.tags.contains(&cand.id)
                    || item.aliases.contains(&cand.id)
            });
        if matches {
            in_inventory.push(item);
        }
    }

    if in_inventory.is_empty() {
        let target_tokens = reference_tokens(trimmed);
        if !target_tokens.is_empty() {
            for item in &inv_item_defs {
                if in_inventory.iter().any(|existing| existing.id == item.id) {
                    continue;
                }
                let mut item_tokens = reference_tokens(&item.id);
                item_tokens.extend(reference_tokens(&item.label));
                for alias in &item.aliases {
                    item_tokens.extend(reference_tokens(alias));
                }
                for tag in &item.tags {
                    item_tokens.extend(reference_tokens(tag));
                }
                if target_tokens.iter().all(|t| item_tokens.contains(t)) {
                    in_inventory.push(item);
                }
            }
        }
    }

    if in_inventory.is_empty() {
        if target_is_equipped {
            planned.events.push(WorldEvent::ActionRejected {
                message: content
                    .render_message("item.drop_equipped", &[])
                    .unwrap_or_default(),
            });
            return false;
        }
        planned.events.push(WorldEvent::ActionRejected {
            message: content
                .render_message("item.drop_not_have", &[])
                .unwrap_or_default(),
        });
        return false;
    }

    let chosen = in_inventory
        .iter()
        .find(|item| {
            item.id.eq_ignore_ascii_case(trimmed) || item.label.eq_ignore_ascii_case(trimmed)
        })
        .copied()
        .unwrap_or(in_inventory[0]);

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

pub(crate) fn plan_use_command(
    content: &ContentPack,
    planner_state: &WorldState,
    target: &str,
    planned: &mut PlannedTurn,
) -> bool {
    let target = target.trim();
    if target.is_empty() {
        planned.events.push(WorldEvent::ActionRejected {
            message: content
                .render_message("error.use_empty", &[])
                .unwrap_or_else(|| "What do you want to use?".to_string()),
        });
        return false;
    }
    let candidates = matching_items(content, target);
    let held = candidates
        .iter()
        .copied()
        .filter(|item| planner_state.has_item(&item.id))
        .collect::<Vec<_>>();
    if held.len() > 1 {
        planned.events.push(WorldEvent::ActionRejected {
            message: content
                .render_message("error.use_ambiguous", &[("target", target)])
                .unwrap_or_else(|| format!("Which item do you mean by '{target}'?")),
        });
        return false;
    }
    if let Some(item) = held.first().copied() {
        if item.use_hook.is_empty() {
            let is_key = item.kind == crate::content::types::ItemKind::Key;
            let message = if is_key {
                content
                    .render_message("error.use_no_unlock", &[("item", item.label.as_str())])
                    .unwrap_or_else(|| {
                        format!("There is nothing to unlock here with the {}.", item.label)
                    })
            } else {
                content
                    .render_message("error.use_cannot", &[("item", item.label.as_str())])
                    .unwrap_or_else(|| format!("You cannot use the {}.", item.label))
            };
            planned.events.push(WorldEvent::ActionRejected { message });
            return false;
        }
        planned.events.push(WorldEvent::PlayerUsedItem {
            item_id: item.id.clone(),
        });
        return true;
    }
    if let Some(item) = candidates.first() {
        planned.events.push(WorldEvent::ActionRejected {
            message: content
                .render_message("error.use_not_carrying", &[("item", item.label.as_str())])
                .unwrap_or_else(|| format!("You are not carrying the {}.", item.label)),
        });
    } else {
        planned.events.push(WorldEvent::ActionRejected {
            message: content
                .render_message("error.use_not_have", &[("target", target)])
                .unwrap_or_else(|| format!("You don't have '{target}'.")),
        });
    }
    false
}

pub(crate) fn matching_items<'a>(
    content: &'a ContentPack,
    target: &str,
) -> Vec<&'a crate::content::types::ItemDefinition> {
    let target_trimmed = target.trim();
    if target_trimmed.is_empty() {
        return Vec::new();
    }

    // Direct lookup by item ID or normalized dynamic ID first
    if let Some(item) = content.item(target_trimmed) {
        return vec![item];
    }
    let target_lower = target_trimmed.to_ascii_lowercase();
    if let Some(item) = content.item(&target_lower) {
        return vec![item];
    }

    let exact = content
        .all_items()
        .into_iter()
        .filter(|item| {
            item.id.eq_ignore_ascii_case(target_trimmed)
                || item.label.eq_ignore_ascii_case(target_trimmed)
                || item
                    .aliases
                    .iter()
                    .any(|alias| alias.eq_ignore_ascii_case(target_trimmed))
        })
        .collect::<Vec<_>>();
    if !exact.is_empty() {
        return exact;
    }
    let target_tokens = reference_tokens(target_trimmed);
    if target_tokens.is_empty() {
        return Vec::new();
    }
    content
        .all_items()
        .into_iter()
        .filter(|item| {
            let mut item_tokens = reference_tokens(&item.id);
            item_tokens.extend(reference_tokens(&item.label));
            for alias in &item.aliases {
                item_tokens.extend(reference_tokens(alias));
            }
            target_tokens
                .iter()
                .all(|target_token| item_tokens.contains(target_token))
        })
        .collect()
}

fn reference_tokens(reference: &str) -> std::collections::BTreeSet<String> {
    reference
        .split(|character: char| !character.is_ascii_alphanumeric())
        .filter(|token| !token.is_empty())
        .map(str::to_ascii_lowercase)
        .filter(|token| !matches!(token.as_str(), "a" | "an" | "the"))
        .collect()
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
