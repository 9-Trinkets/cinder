use crate::content::types::{ContentPack, ItemDefinition, ItemHazardDefinition, ItemStorageTarget};
use crate::engine::events::ObservationMode;
use crate::engine::narrative::NarrativeLines;
use crate::engine::reducer::beat_advance::advance_objective_for_signal;
use crate::engine::state::{ActorStance, WorldState};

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
            ObservationMode::Summary,
            lines,
            Some(room_entry_line_start),
        );
    }
}

fn deploy_hazard_item(
    state: &mut WorldState,
    content: &ContentPack,
    item: &ItemDefinition,
    hazard: &ItemHazardDefinition,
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
                    || state.stance(&actor.id) == ActorStance::Hostile)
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
        state.add_item_to_storage(&item.id, ItemStorageTarget::CurrentRoom, &current_room_id);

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
