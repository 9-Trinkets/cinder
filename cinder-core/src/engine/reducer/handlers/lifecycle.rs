use super::super::context::ReduceCtx;
use crate::content::types::{ContentPack, ItemHazardDefinition};
use crate::engine::narrative::NarrativeLines;
use crate::engine::reducer::beat_advance::{advance_objective_for_signal, time_reached_signals};
use crate::engine::reducer::tick::{
    advance_actor_stats_on_tick, advance_house_progress_objectives,
    advance_stat_threshold_objectives, increment_shared_room_safety,
};
use crate::engine::state::{ActorStance, WorldState};

pub(crate) fn handle_turn_started(
    ctx: &mut ReduceCtx<'_>,
    turn_number: u32,
    _raw_input: &str,
    advances_time: bool,
) {
    let state = &mut *ctx.state;
    let content = ctx.content;
    let suppressed_actor_stats = ctx.suppressed_actor_stats;
    let lines = &mut *ctx.lines;
    state.clock.turn_number = turn_number;
    if !advances_time {
        return;
    }

    advance_world_clock_and_objectives(state, content, suppressed_actor_stats, lines);
    tick_invisibility_expiry(state, content, lines);
    tick_lingering_room_hazards(state, content, lines);
    // Strike policy is external (tick workflows, rules or LLM); the reducer
    // only resolves declared HostileStrike events.
}

fn advance_world_clock_and_objectives(
    state: &mut WorldState,
    content: &ContentPack,
    suppressed_actor_stats: &[(&str, &str)],
    lines: &mut NarrativeLines,
) {
    state.decrement_action_cooldowns();
    increment_shared_room_safety(state, content);
    state.clear_stale_pending_replies();
    let seconds_per_tick = if content.settings.npc_tick_interval_ms > 0 {
        (content.settings.npc_tick_interval_ms / 1000).max(1) as u32
    } else {
        1
    };
    state.clock.current_time_seconds += seconds_per_tick;
    let previous_time_minutes = state.clock.current_time_minutes;
    state.clock.current_time_minutes += content.settings.tick_minutes_per_turn;
    advance_actor_stats_on_tick(
        state,
        content,
        previous_time_minutes,
        state.clock.current_time_minutes,
        suppressed_actor_stats,
    );
    for signal in time_reached_signals(previous_time_minutes, state.clock.current_time_minutes) {
        lines.extend_lines(advance_objective_for_signal(state, content, &signal));
    }
    lines.extend_lines(advance_house_progress_objectives(state, content));
    lines.extend_lines(advance_stat_threshold_objectives(state, content));
}

fn tick_invisibility_expiry(
    state: &mut WorldState,
    content: &ContentPack,
    lines: &mut NarrativeLines,
) {
    if let Some(until) = state.combat.invisible_until_minute
        && state.clock.current_time_minutes >= until
    {
        state.combat.invisible_until_minute = None;
        state.story_vars.set_unchecked("is_invisible", "false");
        let msg = content
            .render_message("status.invisibility_expired", &[])
            .unwrap_or_else(|| "Your invisibility wears off. You fade back into view.".to_string());
        lines.narration(msg);
    }
}

fn tick_lingering_room_hazards(
    state: &mut WorldState,
    content: &ContentPack,
    lines: &mut NarrativeLines,
) {
    let entries: Vec<(String, u32)> = state
        .story_vars
        .values()
        .iter()
        .filter_map(|(k, v)| {
            k.starts_with("fire_patch_")
                .then(|| v.parse::<u32>().ok().map(|d| (k.clone(), d)))
                .flatten()
        })
        .collect();
    if entries.is_empty() {
        return;
    }

    let hazard = content
        .items
        .iter()
        .find_map(|item| item.hazard.as_ref().filter(|h| h.linger_turns.is_some()));

    for (fire_key, duration) in entries {
        apply_lingering_hazard_tick(state, content, hazard, &fire_key, duration, lines);
    }
}

fn apply_lingering_hazard_tick(
    state: &mut WorldState,
    content: &ContentPack,
    hazard: Option<&ItemHazardDefinition>,
    fire_key: &str,
    duration: u32,
    lines: &mut NarrativeLines,
) {
    let room_id = fire_key.trim_start_matches("fire_patch_");
    let room_title = content
        .room(room_id)
        .map(|r| r.title.as_str())
        .unwrap_or(room_id);
    let health_stat = &content.settings.combat.health_stat_id;
    let hostiles = living_hostiles_for_hazard(state, content, room_id, health_stat);
    let in_room = room_id == state.current_room_id;
    let in_overlook = !in_room
        && content
            .room(&state.current_room_id)
            .is_some_and(|r| r.overlook);

    if !hostiles.is_empty() {
        let count_str = hostiles.len().to_string();
        narrate_hazard_event(
            content,
            in_room,
            in_overlook,
            hazard.and_then(|h| h.linger_tick_message.as_deref()),
            hazard.and_then(|h| h.linger_tick_overlook_message.as_deref()),
            &[("room_title", room_title), ("count", &count_str)],
            lines,
        );
        let damage = hazard.and_then(|h| h.linger_damage).unwrap_or(8);
        for target_id in hostiles {
            let _ = state.adjust_actor_stat(content, &target_id, health_stat, -damage);
            if state.actor_stat(&target_id, health_stat) <= 0 {
                super::super::combat::defeat_actor(state, content, &target_id, room_id, lines);
            }
        }
    }

    if duration <= 1 {
        state.story_vars.remove(fire_key);
        narrate_hazard_event(
            content,
            in_room,
            in_overlook,
            hazard.and_then(|h| h.linger_expire_message.as_deref()),
            hazard.and_then(|h| h.linger_expire_overlook_message.as_deref()),
            &[("room_title", room_title)],
            lines,
        );
    } else {
        state
            .story_vars
            .set_unchecked(fire_key, &(duration - 1).to_string());
    }
}

fn living_hostiles_for_hazard(
    state: &WorldState,
    content: &ContentPack,
    room_id: &str,
    health_stat: &str,
) -> Vec<String> {
    state
        .actors(content)
        .filter(|actor| {
            !state.actor_is_defeated(&actor.id, health_stat)
                && !state.actor_is_offstage(content, &actor.id)
                && state.actor_room_id(&actor.id, &actor.room_id) == room_id
                && (actor.tags.iter().any(|t| t == "enemy" || t == "alien")
                    || state.stance(&actor.id) == ActorStance::Hostile)
        })
        .map(|actor| actor.id.clone())
        .collect()
}

fn narrate_hazard_event(
    content: &ContentPack,
    in_room: bool,
    in_overlook: bool,
    local_key: Option<&str>,
    overlook_key: Option<&str>,
    replacements: &[(&str, &str)],
    lines: &mut NarrativeLines,
) {
    let key = if in_room {
        local_key
    } else if in_overlook {
        overlook_key
    } else {
        None
    };
    if let Some(key) = key {
        let rendered = content
            .render_message(key, replacements)
            .unwrap_or_else(|| content.render_template(key, replacements));
        lines.narration(rendered);
    }
}

/// Generic mechanics for a declared hostile strike: validates eligibility,
/// applies stat-based damage, emits the pack-authored narration, and reschedules
/// the actor's cooldown. Strike *policy* (who strikes, when) lives in tick
/// behaviors, never here.
/// First living, following actor with the `guard` role in the room, if any.
pub(crate) fn handle_act_ended(ctx: &mut ReduceCtx<'_>) {
    let state = &mut *ctx.state;
    state.phase = crate::engine::state::GamePhase::ActEnded;
}
