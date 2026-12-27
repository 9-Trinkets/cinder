use crate::content::types::{ContentPack, ItemStorageTarget};
use crate::engine::hook_ids;
use crate::engine::hooks::apply_narrating_world_hook_effects;
use crate::engine::narrative::{NarrativeLine, NarrativeLines};
use crate::engine::reducer::beat_advance::advance_objective_for_signal;
use crate::engine::reducer::command_effects::{trigger_placement_hooks, trigger_surrounded_hooks};
use crate::engine::reducer::context::ReduceCtx;
use crate::engine::reducer::observation::render_story_text;
use crate::engine::state::{GamePhase, WorldState};

use super::feedback::{push_message, push_pack_message, rendered_message_lines};

pub(crate) fn handle_item_acquired(
    ctx: &mut ReduceCtx<'_>,
    item_id: &str,
    storage: ItemStorageTarget,
) {
    let state = &mut *ctx.state;
    let content = ctx.content;
    let lines = &mut *ctx.lines;
    let room_id = state.current_room_id.clone();
    if storage == ItemStorageTarget::CurrentRoom
        && content.item(item_id).is_some_and(|item| item.trace_mark)
        && state.has_item_in_storage(item_id, storage, &room_id)
    {
        return;
    }
    let label = content.item_label(item_id);
    state.add_item_to_storage(item_id, storage, &room_id);
    match storage {
        ItemStorageTarget::PlayerInventory => {
            for line in
                render_acquired_lines(content, state, item_id, "item.acquired_inventory", label)
            {
                lines.0.push(line);
            }
            lines.extend_lines(advance_objective_for_signal(
                state,
                content,
                &format!("item_acquired:{item_id}"),
            ));
            lines.extend_lines(advance_objective_for_signal(
                state,
                content,
                "item_acquired",
            ));
            fire_item_hook(state, content, hook_ids::ITEM_ACQUIRED, item_id, lines);
        }
        ItemStorageTarget::CurrentRoom => {
            on_item_placed_in_room(
                state,
                content,
                &content.settings.combat.player_actor_id,
                item_id,
                &room_id,
                Some(label),
                lines,
            );
        }
    }
}

pub(crate) fn on_item_placed_in_room(
    state: &mut WorldState,
    content: &ContentPack,
    actor_id: &str,
    item_id: &str,
    room_id: &str,
    announce_acquired_label: Option<&str>,
    lines: &mut NarrativeLines,
) {
    let item = content.item(item_id);
    if let Some(item_def) = item {
        for skill_id in &item_def.placement_skills {
            crate::engine::reducer::award_actor_skill_sp(
                state, content, actor_id, skill_id, 1, lines,
            );
        }
    }
    if let Some(label) = announce_acquired_label {
        for line in render_acquired_lines(content, state, item_id, "item.acquired_room", label) {
            lines.0.push(line);
        }
    }
    let is_teleport_anchor = item.is_some_and(|item_def| item_def.teleport_anchor);
    if is_teleport_anchor && !content.is_permanent_teleport_room(room_id) {
        register_chalk_anchor(state, content, item_id, room_id, lines);
    }
    // An item appearing in a room can complete a surround or trigger placement.
    trigger_surrounded_hooks(state, content, item_id, room_id, lines);
    trigger_placement_hooks(state, content, item_id, actor_id, room_id, lines);
    if is_teleport_anchor && content.is_permanent_teleport_room(room_id) {
        state.remove_item_from_storage(item_id, ItemStorageTarget::CurrentRoom, room_id);
    }
}

fn register_chalk_anchor(
    state: &mut WorldState,
    content: &ContentPack,
    item_id: &str,
    room_id: &str,
    lines: &mut NarrativeLines,
) {
    let player_id = &content.settings.combat.player_actor_id;
    let capacity = content
        .item(item_id)
        .and_then(|item| {
            item.placement_skills
                .iter()
                .filter_map(|skill_id| {
                    crate::engine::skills::actor_skill_param(
                        content,
                        state,
                        player_id,
                        skill_id,
                        "anchor_capacity",
                    )
                })
                .max()
        })
        .map(|capacity| capacity.max(0) as usize)
        .or(content.teleports.max_chalk_anchors)
        .unwrap_or(1);
    if let Some(evicted_room) = state.add_chalk_anchor(room_id, capacity) {
        state.remove_item_from_storage(item_id, ItemStorageTarget::CurrentRoom, &evicted_room);
        let evicted_title = content
            .room(&evicted_room)
            .map(|r| r.title.as_str())
            .unwrap_or(&evicted_room);
        let anchor_msg = content
            .render_message("item.anchor_evicted", &[("room", evicted_title)])
            .unwrap_or_else(|| {
                format!("The chalk anchor in {evicted_title} fades away as you draw a new one.")
            });
        lines.narration(anchor_msg);
    }
}

/// Moves a loose item from the current room into the player's inventory in
/// response to the generic `take <item>` command.
pub(crate) fn handle_player_took_item(
    ctx: &mut ReduceCtx<'_>,
    item_id: &str,
    feature_id: Option<&str>,
) {
    let state = &mut *ctx.state;
    let content = ctx.content;
    let lines = &mut *ctx.lines;
    let room_id = state.current_room_id.clone();
    let label = content.item_label(item_id);
    if content
        .item(item_id)
        .is_some_and(|item| !item.is_takeable())
    {
        push_message(lines, content, "item.takedenied", &[("label", label)]);
        return;
    }
    let taken = match feature_id {
        Some(feature_id) => state.remove_feature_item(&room_id, feature_id, item_id),
        None => state.remove_item_from_storage(item_id, ItemStorageTarget::CurrentRoom, &room_id),
    };
    if taken {
        let exclusive_group = content
            .item(item_id)
            .map(|item| item.exclusive_group.as_str())
            .unwrap_or("");
        let mut returned_label: Option<String> = None;
        if !exclusive_group.is_empty() {
            let to_return: Vec<String> = state
                .inventory
                .player_inventory
                .keys()
                .filter(|carried_id| {
                    *carried_id != item_id
                        && content
                            .item(carried_id)
                            .is_some_and(|item| item.exclusive_group == exclusive_group)
                })
                .cloned()
                .collect();
            for old_id in to_return {
                // A returned item goes back where it belongs: the feature that
                // lists it here, or else onto the floor.
                let home = content.room(&room_id).and_then(|room| {
                    room.features
                        .iter()
                        .find(|feature| feature.items.contains_key(&old_id))
                });
                while state.remove_item(&old_id) {
                    match home {
                        Some(feature) => state.add_feature_item(&room_id, &feature.id, &old_id, 1),
                        None => state.add_item_to_storage(
                            &old_id,
                            ItemStorageTarget::CurrentRoom,
                            &room_id,
                        ),
                    }
                }
                if returned_label.is_none() {
                    returned_label = Some(content.item_label(&old_id).to_string());
                }
            }
        }
        state.add_item(item_id);
        if let Some(ref returned) = returned_label
            && content.message("item.swapped").is_some()
        {
            push_message(
                lines,
                content,
                "item.swapped",
                &[("returned", returned.as_str()), ("label", label)],
            );
        } else {
            push_message(lines, content, "item.taken", &[("label", label)]);
        }
        lines.extend_lines(advance_objective_for_signal(
            state,
            content,
            &format!("item_acquired:{item_id}"),
        ));
        lines.extend_lines(advance_objective_for_signal(
            state,
            content,
            "item_acquired",
        ));
        fire_item_hook(state, content, hook_ids::ITEM_ACQUIRED, item_id, lines);
    }
}

pub(crate) fn handle_player_took_all_items(
    ctx: &mut ReduceCtx<'_>,
    items: &[(String, Option<String>, u32)],
) {
    let state = &mut *ctx.state;
    let content = ctx.content;
    let lines = &mut *ctx.lines;
    let room_id = state.current_room_id.clone();

    let mut collected: Vec<(String, u32)> = Vec::new();

    for (item_id, feature_id, count) in items {
        let mut actually_taken = 0;
        for _ in 0..*count {
            let taken = match feature_id {
                Some(f_id) => state.remove_feature_item(&room_id, f_id, item_id),
                None => state.remove_item_from_storage(
                    item_id,
                    ItemStorageTarget::CurrentRoom,
                    &room_id,
                ),
            };
            if taken {
                state.add_item(item_id);
                actually_taken += 1;
                lines.extend_lines(advance_objective_for_signal(
                    state,
                    content,
                    &format!("item_acquired:{item_id}"),
                ));
                lines.extend_lines(advance_objective_for_signal(
                    state,
                    content,
                    "item_acquired",
                ));
                fire_item_hook(state, content, hook_ids::ITEM_ACQUIRED, item_id, lines);
            }
        }
        if actually_taken > 0 {
            collected.push((item_id.clone(), actually_taken));
        }
    }

    if !collected.is_empty() {
        let mut parts = Vec::new();
        for (item_id, c) in &collected {
            let label = content.item_label(item_id);
            if *c > 1 {
                parts.push(format!("{label} ×{c}"));
            } else {
                parts.push(label.to_string());
            }
        }
        let total: u32 = collected.iter().map(|(_, c)| *c).sum();
        let summary = content.join_list_natural(parts).unwrap_or_default();
        if total == 1 {
            push_message(lines, content, "item.taken", &[("label", &summary)]);
        } else {
            lines.narration(format!("You collect {summary}."));
        }
    }
}

/// Moves an inventory item into the current room in response to the generic
/// `drop <item>` command.
pub(crate) fn handle_player_dropped_item(ctx: &mut ReduceCtx<'_>, item_id: &str) {
    let state = &mut *ctx.state;
    let content = ctx.content;
    let lines = &mut *ctx.lines;
    let room_id = state.current_room_id.clone();
    let label = content.item_label(item_id);
    if content
        .item(item_id)
        .is_some_and(|item| !item.is_takeable())
    {
        push_message(lines, content, "item.takedenied", &[("label", label)]);
        return;
    }
    if state.remove_item(item_id) {
        state.add_item_to_storage(item_id, ItemStorageTarget::CurrentRoom, &room_id);
        push_message(lines, content, "item.dropped", &[("label", label)]);
        trigger_surrounded_hooks(state, content, item_id, &room_id, lines);
        trigger_placement_hooks(
            state,
            content,
            item_id,
            &content.settings.combat.player_actor_id,
            &room_id,
            lines,
        );
    }
}

/// `item.<id>.<generic key>` to override the message; an empty override
/// suppresses the line entirely. Returns the rendered text together with the
/// voice of whichever key (specific or generic) supplies it.
fn render_acquired_lines(
    content: &ContentPack,
    state: &WorldState,
    item_id: &str,
    generic_key: &str,
    label: &str,
) -> Vec<NarrativeLine> {
    let specific_key = format!(
        "item.{item_id}.{}",
        generic_key.strip_prefix("item.").unwrap_or(generic_key)
    );
    if content.message(&specific_key).is_some() {
        return rendered_message_lines(content, Some(state), &specific_key, &[("label", label)]);
    }
    rendered_message_lines(content, Some(state), generic_key, &[("label", label)])
}

pub(crate) fn handle_item_consumed(
    ctx: &mut ReduceCtx<'_>,
    item_id: &str,
    storage: ItemStorageTarget,
    consumer_id: Option<&str>,
    consumer_name: Option<&str>,
) {
    let state = &mut *ctx.state;
    let content = ctx.content;
    let lines = &mut *ctx.lines;
    let label = content.item_label(item_id);
    let room_id = state.current_room_id.clone();
    if state.remove_item_from_storage(item_id, storage, &room_id) {
        if consumer_id == Some(content.settings.combat.player_actor_id.as_str()) {
            push_message(lines, content, "item.consumed_player", &[("label", label)]);
        } else if let Some(consumer_name) = consumer_name {
            push_message(
                lines,
                content,
                "item.consumed_actor",
                &[("consumer_name", consumer_name), ("label", label)],
            );
        } else {
            push_message(lines, content, "item.consumed_use", &[("label", label)]);
        }
    }
}

pub(crate) fn handle_item_observed(ctx: &mut ReduceCtx<'_>, item_id: &str) {
    let state = &mut *ctx.state;
    let content = ctx.content;
    let lines = &mut *ctx.lines;
    if let Some(item) = content.item(item_id) {
        if !item.inspect_lines.is_empty() {
            for msg in &item.inspect_lines {
                let rendered = render_story_text(msg.text(), state);
                push_pack_message(lines, content, Some(state), msg, rendered);
            }
        } else {
            lines.narration(item.description.clone());
        }
    } else {
        lines.narration(content.presentation.error_text.feature_unknown.clone());
    }
    lines.extend_lines(advance_objective_for_signal(
        state,
        content,
        &format!("item_observed:{item_id}"),
    ));
    fire_item_hook(state, content, hook_ids::ITEM_OBSERVED, item_id, lines);
}

fn fire_item_hook(
    state: &mut WorldState,
    content: &ContentPack,
    hook_id: &str,
    item_id: &str,
    lines: &mut NarrativeLines,
) {
    if state.phase != GamePhase::Active || content.hook(hook_id).is_none() {
        return;
    }
    let tags: Vec<String> = content
        .item(item_id)
        .map(|item| item.tags.clone())
        .unwrap_or_default();
    if let Err(error) = apply_narrating_world_hook_effects(
        state,
        content,
        hook_id,
        serde_json::json!({
            "item_id": item_id,
            "tags": tags,
            "story_vars": state.story_vars.values(),
        }),
        lines,
    ) {
        eprintln!("[cinder] hook warning ({hook_id}): {error}");
    }
}
