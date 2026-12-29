use crate::content::types::ContentPack;
use crate::engine::events::ObservationMode;
use crate::engine::narrative::NarrativeLines;
use crate::engine::reducer::beat_advance::advance_objective_for_signal;
use crate::engine::reducer::movement::deploy_hazard_item;
use crate::engine::state::WorldState;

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
    if content.settings.dungeon.is_some() && item.kind == crate::content::types::ItemKind::Potion {
        state.generated_world.telemetry.record_potion_used();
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

    let health_stat = content.settings.combat.health_stat_id.clone();
    let hp_before = state.effective_actor_stat(content, &player_id, &health_stat);
    let hp_max = state.effective_actor_stat_maximum(content, &player_id, &health_stat);
    let mp_before = content
        .stats
        .actor
        .contains_key("mp")
        .then(|| state.effective_actor_stat(content, &player_id, "mp"));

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
        let hp_restored =
            (state.effective_actor_stat(content, &player_id, &health_stat) - hp_before).max(0);
        let mp_restored = mp_before
            .map(|before| (state.effective_actor_stat(content, &player_id, "mp") - before).max(0))
            .unwrap_or(0);
        if let Some(fallback) =
            render_fallback_item_usage(content, &item.label, hp_restored, hp_max, mp_restored)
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

fn render_fallback_item_usage(
    content: &ContentPack,
    item_label: &str,
    hp_restored: i32,
    hp_max: i32,
    mp_restored: i32,
) -> Option<String> {
    if hp_restored > 0 && content.message("item.used_heal").is_some() {
        let recovery =
            crate::engine::combat_prose::describe_heal_magnitude(content, hp_restored, hp_max);
        return content.render_message(
            "item.used_heal",
            &[("item", item_label), ("recovery", recovery.as_str())],
        );
    }
    if mp_restored > 0 && content.message("item.used_mana").is_some() {
        return content.render_message("item.used_mana", &[("item", item_label)]);
    }
    content.render_message("item.used", &[("item", item_label)])
}
