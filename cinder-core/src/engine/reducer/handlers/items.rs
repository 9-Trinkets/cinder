use crate::content::types::{ContentPack, ItemStorageTarget, PackMessageVoice};
use crate::engine::narrative::NarrativeLines;
use crate::engine::reducer::beat_advance::advance_objective_for_signal;
use crate::engine::reducer::command_effects::{trigger_placement_hooks, trigger_surrounded_hooks};
use crate::engine::reducer::context::ReduceCtx;
use crate::engine::state::WorldState;

use super::feedback::{push_message, push_rendered_message};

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
            if let Some((line, voice)) =
                render_acquired_line(content, item_id, "item.acquired_inventory", label)
            {
                push_rendered_message(lines, content, line, voice);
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
            if item_id == "family_diary"
                || content
                    .item(item_id)
                    .is_some_and(|item| item.tags.iter().any(|t| t == "diary"))
            {
                state.story_vars.set_unchecked("clue_diary_found", "true");
                lines.extend_lines(advance_objective_for_signal(
                    state,
                    content,
                    "clue_diary_found",
                ));
            }
        }
        ItemStorageTarget::CurrentRoom => {
            if content.item(item_id).is_some_and(|item| item.trace_mark) {
                let player_id = &content.settings.combat.player_actor_id;
                crate::engine::reducer::award_actor_skill_sp(
                    state, content, player_id, "trace", 1, lines,
                );
                match item_id {
                    "charm-sigil" => {
                        crate::engine::reducer::award_actor_skill_sp(
                            state, content, player_id, "charm", 1, lines,
                        );
                    }
                    "drain-sigil" => {
                        crate::engine::reducer::award_actor_skill_sp(
                            state, content, player_id, "drain", 1, lines,
                        );
                    }
                    "teleport-sigil" => {
                        crate::engine::reducer::award_actor_skill_sp(
                            state, content, player_id, "teleport", 1, lines,
                        );
                    }
                    _ => {}
                }
            }
            if let Some((line, voice)) =
                render_acquired_line(content, item_id, "item.acquired_room", label)
            {
                push_rendered_message(lines, content, line, voice);
            }
            if item_id == "teleport-sigil"
                && !content.is_permanent_teleport_room(&room_id)
                && let Some(evicted_room) = {
                    let player_id = &content.settings.combat.player_actor_id;
                    let teleport_level = state.actor_skill_level(player_id, "teleport");
                    let capacity = content
                        .skill("teleport")
                        .and_then(|s| s.param_value("anchor_capacity", teleport_level))
                        .map(|c| c as usize)
                        .unwrap_or_else(|| {
                            crate::engine::skills::teleport_anchor_capacity(teleport_level)
                        });
                    state.add_chalk_anchor(&room_id, capacity)
                }
            {
                state.remove_item_from_storage(
                    "teleport-sigil",
                    ItemStorageTarget::CurrentRoom,
                    &evicted_room,
                );
                let evicted_title = content
                    .room(&evicted_room)
                    .map(|r| r.title.as_str())
                    .unwrap_or(&evicted_room);
                let anchor_msg = content
                    .render_message("item.anchor_evicted", &[("room", evicted_title)])
                    .unwrap_or_else(|| {
                        format!(
                            "The chalk anchor in {evicted_title} fades away as you draw a new one."
                        )
                    });
                lines.narration(anchor_msg);
            }
            // An item appearing in a room can complete a surround or trigger placement.
            trigger_surrounded_hooks(state, content, item_id, &room_id, lines);
            trigger_placement_hooks(
                state,
                content,
                item_id,
                &content.settings.combat.player_actor_id,
                &room_id,
                lines,
            );
            if item_id == "teleport-sigil" && room_id == "teleport_platform" {
                state.remove_item_from_storage(
                    "teleport-sigil",
                    ItemStorageTarget::CurrentRoom,
                    &room_id,
                );
            }
        }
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
                if item_id == "family_diary"
                    || content
                        .item(item_id)
                        .is_some_and(|item| item.tags.iter().any(|t| t == "diary"))
                {
                    state.story_vars.set_unchecked("clue_diary_found", "true");
                    lines.extend_lines(advance_objective_for_signal(
                        state,
                        content,
                        "clue_discovered:clue_diary_found",
                    ));
                }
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

/// Consumes an item from player inventory in response to generic `use` / `eat` command,
/// fires its use_hook, narrating the effect and emitting signals.
pub(crate) fn handle_player_used_item(
    state: &mut WorldState,
    content: &ContentPack,
    item_id: &str,
    lines: &mut NarrativeLines,
) {
    let Some(item) = content.item(item_id) else {
        return;
    };
    if item.use_hook.is_empty() || !state.remove_item(item_id) {
        return;
    }
    let player_id = content.settings.combat.player_actor_id.clone();
    let initial_room_id = state.current_room_id.clone();

    if item.hides_player_minutes > 0 {
        state.combat.invisible_until_minute =
            Some(state.clock.current_time_minutes + item.hides_player_minutes);
        state.story_vars.set_unchecked("is_invisible", "true");
    }

    if let Some(hazard) = &item.hazard {
        deploy_hazard_item(state, content, item, hazard, lines);
        return;
    }

    let specific_key = format!("item.{item_id}.used");
    let specific_line = if content.message(&specific_key).is_some() {
        content.render_message(&specific_key, &[("item", item.label.as_str())])
    } else {
        None
    };
    if let Some(ref line) = specific_line {
        lines.narration(line.clone());
    }

    let room_entry_line_start = lines.0.len();

    if let Err(error) = crate::engine::hooks::apply_narrating_world_hook_effects(
        state,
        content,
        &item.use_hook,
        serde_json::json!({
            "actor_id": player_id,
            "actor_name": super::super::command_effects::actor_display_name(state, content, &player_id),
            "item_id": item.id,
            "item_label": item.label,
        }),
        lines,
    ) {
        eprintln!("[cinder] hook warning ({}): {error}", item.use_hook);
    }

    if specific_line.is_none() && lines.is_empty() {
        if let Some(fallback) =
            content.render_message("item.used", &[("item", item.label.as_str())])
        {
            lines.narration(fallback);
        }
    }

    lines.extend_lines(advance_objective_for_signal(
        state,
        content,
        &format!("item_used:{item_id}"),
    ));
    lines.extend_lines(advance_objective_for_signal(
        state,
        content,
        &format!("item_consumed:{item_id}"),
    ));
    lines.extend_lines(advance_objective_for_signal(
        state,
        content,
        "item_consumed",
    ));

    if state.current_room_id != initial_room_id {
        let new_room_id = state.current_room_id.clone();
        super::observation::handle_current_room_observed(
            state,
            content,
            &new_room_id,
            crate::engine::events::ObservationMode::Summary,
            lines,
            Some(room_entry_line_start),
        );
    }
}

fn deploy_hazard_item(
    state: &mut WorldState,
    content: &ContentPack,
    item: &crate::content::types::ItemDefinition,
    hazard: &crate::content::types::ItemHazardDefinition,
    lines: &mut NarrativeLines,
) {
    let current_room_id = state.current_room_id.clone();
    let room_title = content
        .room(&current_room_id)
        .map(|r| r.title.as_str())
        .unwrap_or(&current_room_id);

    if let Some(arm_msg) = &hazard.arm_message {
        let msg = render_hazard_msg(
            content,
            arm_msg,
            &[("item", &item.label), ("room_title", room_title)],
        );
        lines.narration(msg);
    }

    let health_stat = &content.settings.combat.health_stat_id;
    let hostiles_in_room: Vec<String> = state
        .actors(content)
        .filter(|actor| {
            !state.actor_is_defeated(&actor.id, health_stat)
                && !state.actor_is_offstage(content, &actor.id)
                && state.actor_room_id(&actor.id, &actor.room_id) == current_room_id
                && (actor.tags.iter().any(|t| t == "enemy" || t == "alien")
                    || state.stance(&actor.id) == crate::engine::state::ActorStance::Hostile)
        })
        .map(|a| a.id.clone())
        .collect();

    if let Some(linger) = hazard.linger_turns {
        let fire_var = format!("fire_patch_{current_room_id}");
        state
            .story_vars
            .set_unchecked(&fire_var, &linger.to_string());

        for target_id in &hostiles_in_room {
            let _ = state.adjust_actor_stat(content, target_id, health_stat, -hazard.damage);
            let remaining_hp = state.actor_stat(target_id, health_stat);
            if remaining_hp <= 0 {
                super::super::combat::defeat_actor(
                    state,
                    content,
                    target_id,
                    &current_room_id,
                    lines,
                );
            }
        }
    } else {
        state.add_item_to_storage(
            &item.id,
            crate::content::types::ItemStorageTarget::CurrentRoom,
            &current_room_id,
        );

        if !hostiles_in_room.is_empty() {
            super::super::movement::trigger_room_defenses(
                state,
                content,
                None,
                &current_room_id,
                lines,
            );
        }
    }

    lines.extend_lines(advance_objective_for_signal(
        state,
        content,
        &format!("item_used:{}", item.id),
    ));
    lines.extend_lines(advance_objective_for_signal(
        state,
        content,
        &format!("item_used_kind:{}", item.kind.as_str()),
    ));
}

fn render_hazard_msg(content: &ContentPack, msg_or_key: &str, params: &[(&str, &str)]) -> String {
    if let Some(rendered) = content.render_message(msg_or_key, params) {
        rendered
    } else {
        let mut text = msg_or_key.to_string();
        for (k, v) in params {
            text = text.replace(&format!("{{{k}}}"), v);
        }
        text
    }
}

/// `item.<id>.<generic key>` to override the message; an empty override
/// suppresses the line entirely. Returns the rendered text together with the
/// voice of whichever key (specific or generic) supplies it.
fn render_acquired_line(
    content: &ContentPack,
    item_id: &str,
    generic_key: &str,
    label: &str,
) -> Option<(String, PackMessageVoice)> {
    let specific_key = format!(
        "item.{item_id}.{}",
        generic_key.strip_prefix("item.").unwrap_or(generic_key)
    );
    if content.message(&specific_key).is_some() {
        let text = content.render_message(&specific_key, &[("label", label)])?;
        if text.trim().is_empty() {
            return None;
        }
        return Some((text, content.message_voice(&specific_key)));
    }
    Some((
        content.render_message(generic_key, &[("label", label)])?,
        content.message_voice(generic_key),
    ))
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
        lines.narration(item.description.clone());
        if item.tags.iter().any(|tag| tag == "husk") {
            state.story_vars.set_unchecked("clue_husk_found", "true");
        }
        if item_id == "family_diary" || item.tags.iter().any(|tag| tag == "diary") {
            state.story_vars.set_unchecked("clue_diary_found", "true");
        }
    } else {
        lines.narration(content.presentation.error_text.feature_unknown.clone());
    }
    lines.extend_lines(advance_objective_for_signal(
        state,
        content,
        &format!("item_observed:{item_id}"),
    ));
    if let Some(item) = content.item(item_id) {
        if item.tags.iter().any(|tag| tag == "husk") {
            lines.extend_lines(advance_objective_for_signal(
                state,
                content,
                "clue_husk_found",
            ));
        }
        if item_id == "family_diary" || item.tags.iter().any(|tag| tag == "diary") {
            lines.extend_lines(advance_objective_for_signal(
                state,
                content,
                "clue_diary_found",
            ));
        }
    }
}
