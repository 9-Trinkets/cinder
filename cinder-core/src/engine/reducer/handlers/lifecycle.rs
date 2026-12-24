use super::super::context::ReduceCtx;
use crate::content::types::ContentPack;
use crate::engine::narrative::NarrativeLines;
use crate::engine::reducer::beat_advance::{advance_objective_for_signal, time_reached_signals};
use crate::engine::reducer::movement::tick_lingering_room_hazards;
use crate::engine::reducer::tick::{
    advance_actor_stats_on_tick, advance_house_progress_objectives,
    advance_stat_threshold_objectives, increment_shared_room_safety,
};
use crate::engine::state::WorldState;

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

pub(crate) fn handle_act_ended(ctx: &mut ReduceCtx<'_>) {
    let state = &mut *ctx.state;
    state.phase = crate::engine::state::GamePhase::ActEnded;
}
