use crate::content::types::{ActionDefinition, ContentPack, ItemStorageTarget};
use crate::engine::item_creation::{
    craftable_available, craftable_unlocked, item_creation_storage,
};
use crate::engine::narrative::NarrativeLines;
use crate::engine::state::WorldState;

use super::ActorCommandContext;
use crate::engine::reducer::surround::{trigger_placement_hooks, trigger_surrounded_hooks};

pub(super) fn resolved_created_item_id(
    state: &WorldState,
    content: &ContentPack,
    command: &ActionDefinition,
    context: &ActorCommandContext<'_>,
) -> Option<String> {
    let creation = command.item_creation.as_ref()?;
    let default_item_id = &creation.creates_item;
    if !creation.craftable_items.is_empty() {
        if let Some(input) = context
            .freeform_text
            .map(str::trim)
            .filter(|s| !s.is_empty())
        {
            let normalized = input.to_ascii_lowercase().replace(' ', "");
            if let Some(item_id) = creation.craftable_items.iter().find(|item_id| {
                item_id.eq_ignore_ascii_case(input)
                    && craftable_unlocked(content, state, creation, item_id, context.room_id)
            }) {
                return Some(item_id.clone());
            }
            if let Some(item_id) = creation.craftable_items.iter().find(|item_id| {
                craftable_unlocked(content, state, creation, item_id, context.room_id)
                    && content.item(item_id).is_some_and(|item| {
                        item.label.to_ascii_lowercase().replace(' ', "") == normalized
                    })
            }) {
                return Some(item_id.clone());
            }
        }
        return creation
            .craftable_items
            .iter()
            .find(|item_id| craftable_available(content, state, creation, item_id, context.room_id))
            .cloned();
    }
    if !creation.creates_item_target_template.is_empty() {
        return Some(creation.resolve_target_item_id(context.target_actor_id));
    }
    Some(
        (!creation.creates_item_story_var.is_empty())
            .then_some(creation.creates_item_story_var.as_str())
            .and_then(|key| state.story_vars.get(key))
            .map(str::to_string)
            .unwrap_or_else(|| default_item_id.clone()),
    )
}

pub(super) fn finalize_created_item(
    state: &mut WorldState,
    content: &ContentPack,
    command: &ActionDefinition,
    item_id: &str,
    command_context: &ActorCommandContext<'_>,
    lines: &mut NarrativeLines,
) {
    let storage = item_creation_storage(command);
    deduct_created_item_mp(state, content, command_context.actor_id, item_id);
    state.add_item_to_storage(item_id, storage, command_context.room_id);

    if storage != ItemStorageTarget::CurrentRoom {
        return;
    }

    let item = content.item(item_id);
    if let Some(item_def) = item {
        for skill_id in &item_def.placement_skills {
            crate::engine::reducer::award_actor_skill_sp(
                state,
                content,
                command_context.actor_id,
                skill_id,
                1,
                lines,
            );
        }
    }
    let is_teleport_anchor = item.is_some_and(|item_def| item_def.teleport_anchor);
    if is_teleport_anchor && !content.is_permanent_teleport_room(command_context.room_id) {
        crate::engine::reducer::handlers::register_chalk_anchor(
            state,
            content,
            item_id,
            command_context.room_id,
            lines,
        );
    }
    trigger_surrounded_hooks(state, content, item_id, command_context.room_id, lines);
    trigger_placement_hooks(
        state,
        content,
        item_id,
        command_context.actor_id,
        command_context.room_id,
        lines,
    );
    if is_teleport_anchor && content.is_permanent_teleport_room(command_context.room_id) {
        state.remove_item_from_storage(
            item_id,
            ItemStorageTarget::CurrentRoom,
            command_context.room_id,
        );
    }
}

fn deduct_created_item_mp(
    state: &mut WorldState,
    content: &ContentPack,
    actor_id: &str,
    item_id: &str,
) {
    let Some(item) = content.item(item_id) else {
        return;
    };
    let mp_cost = if item.trace_mark {
        let trace_lvl = state.actor_skill_level(actor_id, "trace");
        crate::engine::skills::effective_trace_mp_cost_for_pack(content, item.mp_cost, trace_lvl)
    } else {
        item.mp_cost
    };
    if mp_cost > 0 {
        state
            .adjust_actor_stat(content, actor_id, "mp", -(mp_cost as i32))
            .unwrap_or_else(|e| eprintln!("[cinder] mp deduct error: {e}"));
    }
}
