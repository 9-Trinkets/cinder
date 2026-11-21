use crate::content::types::{ContentPack, ItemDefinition};
use crate::engine::events::WorldEvent;
use crate::engine::state::WorldState;
use crate::engine::turn_runner::types::PlannedTurn;

use super::matching::{
    item_matches_reference, item_matches_tokens, matching_items, reference_tokens,
};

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

    if let Some(filter_text) = parse_take_all_filter(trimmed) {
        return plan_take_all_command(content, &loose, &held, filter_text, planned);
    }

    let in_room = resolve_takeable_room_items(content, trimmed, &loose, &held);

    if in_room.is_empty() {
        planned.events.push(WorldEvent::ActionRejected {
            message: content
                .render_message("item.take_not_here", &[])
                .unwrap_or_default(),
        });
        return false;
    }

    let chosen = choose_takeable_item(&in_room, trimmed);

    if !chosen.is_takeable() {
        planned.events.push(WorldEvent::ActionRejected {
            message: content
                .render_message("item.takedenied", &[("label", &chosen.label)])
                .unwrap_or_default(),
        });
        return false;
    }

    let (actual_item_id, feature_id) = resolve_item_source(chosen, &loose, &held);
    planned.events.push(WorldEvent::PlayerTookItem {
        item_id: actual_item_id,
        feature_id,
    });
    true
}

fn parse_take_all_filter(trimmed: &str) -> Option<Option<&str>> {
    let is_all = trimmed.eq_ignore_ascii_case("all")
        || trimmed.eq_ignore_ascii_case("everything")
        || trimmed.eq_ignore_ascii_case("all items");
    if is_all {
        return Some(None);
    }
    let is_all_husks =
        trimmed.eq_ignore_ascii_case("all husks") || trimmed.eq_ignore_ascii_case("husks");
    if is_all_husks {
        return Some(Some("husk"));
    }
    if trimmed.to_ascii_lowercase().starts_with("all ") {
        return Some(Some(trimmed[4..].trim()));
    }
    None
}

fn resolve_takeable_room_items<'a>(
    content: &'a ContentPack,
    trimmed: &str,
    loose: &[(String, u32)],
    held: &[(String, String, u32)],
) -> Vec<&'a ItemDefinition> {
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

    let room_item_defs: Vec<&ItemDefinition> = loose
        .iter()
        .map(|(id, _)| id)
        .chain(held.iter().map(|(_, id, _)| id))
        .filter_map(|id| content.item(id))
        .collect();

    for item in &room_item_defs {
        if !in_room
            .iter()
            .any(|existing| existing.id.eq_ignore_ascii_case(&item.id))
            && item_matches_reference(item, trimmed, &candidates)
        {
            in_room.push(item);
        }
    }

    if in_room.is_empty() {
        let target_tokens = reference_tokens(trimmed);
        for item in &room_item_defs {
            if !in_room
                .iter()
                .any(|existing| existing.id.eq_ignore_ascii_case(&item.id))
                && item_matches_tokens(item, &target_tokens)
            {
                in_room.push(item);
            }
        }
    }

    in_room
}

fn choose_takeable_item<'a>(in_room: &[&'a ItemDefinition], trimmed: &str) -> &'a ItemDefinition {
    in_room
        .iter()
        .find(|item| {
            item.id.eq_ignore_ascii_case(trimmed) || item.label.eq_ignore_ascii_case(trimmed)
        })
        .copied()
        .or_else(|| in_room.iter().find(|item| item.is_takeable()).copied())
        .unwrap_or(in_room[0])
}

fn resolve_item_source(
    chosen: &ItemDefinition,
    loose: &[(String, u32)],
    held: &[(String, String, u32)],
) -> (String, Option<String>) {
    let exact_loose_id = loose
        .iter()
        .find(|(id, _)| id.eq_ignore_ascii_case(&chosen.id))
        .map(|(id, _)| id.clone());
    if let Some(loose_id) = exact_loose_id {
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
    }
}

fn item_matches_take_all_filter(item: &ItemDefinition, filter_text: Option<&str>) -> bool {
    let Some(filter) = filter_text else {
        return true;
    };
    if filter.eq_ignore_ascii_case("husk") {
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
    }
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
        if !item.is_takeable() || !item_matches_take_all_filter(item, filter_text) {
            continue;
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
        if !item.is_takeable() || !item_matches_take_all_filter(item, filter_text) {
            continue;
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
