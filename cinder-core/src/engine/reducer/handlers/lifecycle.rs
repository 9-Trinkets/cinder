use super::super::context::ReduceCtx;
use crate::engine::reducer::beat_advance::{advance_objective_for_signal, time_reached_signals};
use crate::engine::reducer::tick::{
    advance_actor_stats_on_tick, advance_house_progress_objectives,
    advance_stat_threshold_objectives, increment_shared_room_safety,
};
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
    if advances_time {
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
        for signal in time_reached_signals(previous_time_minutes, state.clock.current_time_minutes)
        {
            lines.extend_lines(advance_objective_for_signal(state, content, &signal));
        }
        lines.extend_lines(advance_house_progress_objectives(state, content));
        lines.extend_lines(advance_stat_threshold_objectives(state, content));
        if let Some(until) = state.combat.invisible_until_minute {
            if state.clock.current_time_minutes >= until {
                state.combat.invisible_until_minute = None;
                state.story_vars.set_unchecked("is_invisible", "false");
                lines.narration("Your invisibility wears off. You fade back into view.");
            }
        }
        // Tick and apply persistent fire patches (from sun-jars)
        let fire_patch_entries: Vec<(String, u32)> = state
            .story_vars
            .values()
            .iter()
            .filter_map(|(k, v)| {
                if k.starts_with("fire_patch_") {
                    v.parse::<u32>().ok().map(|d| (k.clone(), d))
                } else {
                    None
                }
            })
            .collect();

        for (fire_key, duration) in fire_patch_entries {
            let room_id = fire_key.trim_start_matches("fire_patch_");
            let room_title = content
                .room(room_id)
                .map(|r| r.title.as_str())
                .unwrap_or(room_id);

            // Apply burn damage to hostiles currently in the burning room
            let health_stat = &content.settings.combat.health_stat_id;
            let hostiles: Vec<String> = state
                .actors(content)
                .filter(|actor| {
                    if state.actor_is_defeated(&actor.id, health_stat) {
                        return false;
                    }
                    if state.actor_is_offstage(content, &actor.id) {
                        return false;
                    }
                    if state.actor_room_id(&actor.id, &actor.room_id) != room_id {
                        return false;
                    }
                    actor.tags.iter().any(|t| t == "enemy" || t == "alien")
                        || state.stance(&actor.id) == crate::engine::state::ActorStance::Hostile
                })
                .map(|a| a.id.clone())
                .collect();

            if !hostiles.is_empty() {
                if room_id == state.current_room_id {
                    lines.narration(format!(
                        "Radiant flames blaze fiercely in {room_title}, burning {} hostile creature(s)!",
                        hostiles.len()
                    ));
                } else if state.current_room_id == "watchtower_top" {
                    lines.narration(format!(
                        "From the watchtower roof ledge, you watch the fire patch in {room_title} roast {} hostile creature(s)!",
                        hostiles.len()
                    ));
                }
                for target_id in hostiles {
                    let _ = state.adjust_actor_stat(content, &target_id, health_stat, -8);
                    let remaining_hp = state.actor_stat(&target_id, health_stat);
                    if remaining_hp <= 0 {
                        super::super::combat::defeat_actor(
                            state, content, &target_id, room_id, lines,
                        );
                    }
                }
            }

            if duration <= 1 {
                state.story_vars.remove(&fire_key);
                if room_id == state.current_room_id {
                    lines.narration("The roaring amber flames of the sun-jar die down into smoldering embers and white smoke.");
                } else if state.current_room_id == "watchtower_top" {
                    lines.narration(format!("From the watchtower roof ledge, you see the fire patch in {room_title} sputter and fade into smoke."));
                }
            } else {
                state
                    .story_vars
                    .set_unchecked(&fire_key, &(duration - 1).to_string());
            }
        }
    }
    // Strike policy is external (tick workflows, rules or LLM); the reducer
    // only resolves declared HostileStrike events.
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
