use std::collections::BTreeSet;

use crate::content::types::ContentPack;
use crate::engine::conditions::{ConditionContext, all_hold};
use crate::engine::narrative::NarrativeLines;
use crate::engine::reducer::beat_advance::advance_objective_for_signal;
use crate::engine::reducer::handlers::push_message;
use crate::engine::state::{ActorStance, GamePhase, WorldState};

pub fn evaluate_story_triggers(
    state: &mut WorldState,
    content: &ContentPack,
    lines: &mut NarrativeLines,
) {
    if state.phase != GamePhase::Active {
        return;
    }

    let health_stat = &content.settings.combat.health_stat_id;
    let player_room = state.current_room_id.clone();

    for trigger in &content.story_triggers {
        if let Some(var) = &trigger.once_var {
            if state.story_vars.get(var).is_some() {
                continue;
            }
        }

        if !trigger.when.is_empty() {
            let ctx = ConditionContext::new(content, state, &player_room);
            if !all_hold(&trigger.when, &ctx) {
                continue;
            }
        }

        if !trigger.actors_in_room.iter().all(|actor_id| {
            content.actor(actor_id).is_some()
                && state.actor_current_room_id(content, actor_id) == player_room
        }) {
            continue;
        }

        if !trigger
            .actors_alive
            .iter()
            .all(|actor_id| state.actor_stat(actor_id, health_stat) > 0)
        {
            continue;
        }

        if let Some(threshold) = &trigger.actor_below_health_percent {
            if content.actor(&threshold.actor_id).is_none() {
                continue;
            }
            let hp = state.actor_stat(&threshold.actor_id, health_stat);
            let max_hp = content
                .actor(&threshold.actor_id)
                .and_then(|a| a.initial_stats.get(health_stat).copied())
                .unwrap_or(25);
            if hp <= 0 || (hp as u64 * 100) > (max_hp as u64 * threshold.max_percent as u64) {
                continue;
            }
        }

        if trigger.no_hostiles_in_room {
            let hostiles_present = content
                .actors
                .iter()
                .chain(state.actors.spawned_actors.values())
                .map(|a| a.id.clone())
                .collect::<BTreeSet<_>>()
                .into_iter()
                .any(|id| {
                    state.stance(&id) == ActorStance::Hostile
                        && state.actor_stat(&id, health_stat) > 0
                        && !state.actor_is_offstage(content, &id)
                        && state.actor_current_room_id(content, &id) == player_room
                });
            if hostiles_present {
                continue;
            }
        }

        // Apply trigger outcomes
        if let Some(var) = &trigger.once_var {
            state.story_vars.set_unchecked(var, "true");
        }
        for (k, v) in &trigger.set_story_vars {
            state.story_vars.set_unchecked(k, v);
        }
        for signal in &trigger.emit_signals {
            lines.extend_lines(advance_objective_for_signal(state, content, signal));
        }
        for msg_key in &trigger.messages {
            push_message(lines, content, msg_key, &[]);
        }
    }
}
