use std::collections::BTreeSet;

use crate::content::types::{ActorHealthThreshold, ContentPack, StoryTriggerDefinition};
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
        if trigger.on_item_observed.is_some() || trigger.on_item_acquired.is_some() {
            continue;
        }
        if trigger_conditions_met(trigger, state, content, &player_room, health_stat) {
            apply_trigger_outcomes(trigger, state, content, lines);
        }
    }
}

pub(crate) fn evaluate_item_observed_triggers(
    state: &mut WorldState,
    content: &ContentPack,
    item_id: &str,
    lines: &mut NarrativeLines,
) {
    evaluate_item_event_triggers(state, content, item_id, false, lines);
}

pub(crate) fn evaluate_item_acquired_triggers(
    state: &mut WorldState,
    content: &ContentPack,
    item_id: &str,
    lines: &mut NarrativeLines,
) {
    evaluate_item_event_triggers(state, content, item_id, true, lines);
}

fn evaluate_item_event_triggers(
    state: &mut WorldState,
    content: &ContentPack,
    item_id: &str,
    is_acquired: bool,
    lines: &mut NarrativeLines,
) {
    if state.phase != GamePhase::Active {
        return;
    }

    let item_tags: &[String] = content
        .item(item_id)
        .map(|item| item.tags.as_slice())
        .unwrap_or(&[]);
    let health_stat = &content.settings.combat.health_stat_id;
    let player_room = state.current_room_id.clone();

    for trigger in &content.story_triggers {
        let filter = if is_acquired {
            trigger.on_item_acquired.as_ref()
        } else {
            trigger.on_item_observed.as_ref()
        };
        let Some(filter) = filter else {
            continue;
        };
        if !filter.matches(item_id, item_tags) {
            continue;
        }
        if trigger_conditions_met(trigger, state, content, &player_room, health_stat) {
            apply_trigger_outcomes(trigger, state, content, lines);
        }
    }
}

fn trigger_conditions_met(
    trigger: &StoryTriggerDefinition,
    state: &WorldState,
    content: &ContentPack,
    player_room: &str,
    health_stat: &str,
) -> bool {
    if trigger
        .once_var
        .as_deref()
        .is_some_and(|var| state.story_vars.get(var).is_some())
    {
        return false;
    }

    if !trigger.when.is_empty() {
        let ctx = ConditionContext::new(content, state, player_room);
        if !all_hold(&trigger.when, &ctx) {
            return false;
        }
    }

    let actors_present = trigger.actors_in_room.iter().all(|actor_id| {
        content.actor(actor_id).is_some()
            && state.actor_current_room_id(content, actor_id) == player_room
    });
    if !actors_present {
        return false;
    }

    let actors_alive = trigger
        .actors_alive
        .iter()
        .all(|actor_id| state.actor_stat(actor_id, health_stat) > 0);
    if !actors_alive {
        return false;
    }

    if let Some(threshold) = &trigger.actor_below_health_percent
        && !actor_below_health_threshold(state, content, threshold, health_stat)
    {
        return false;
    }

    if trigger.no_hostiles_in_room
        && has_living_hostiles_in_room(state, content, player_room, health_stat)
    {
        return false;
    }

    true
}

fn actor_below_health_threshold(
    state: &WorldState,
    content: &ContentPack,
    threshold: &ActorHealthThreshold,
    health_stat: &str,
) -> bool {
    let Some(actor) = content.actor(&threshold.actor_id) else {
        return false;
    };
    let hp = state.actor_stat(&threshold.actor_id, health_stat);
    let max_hp = actor.initial_stats.get(health_stat).copied().unwrap_or(25);
    hp > 0 && (hp as u64 * 100) <= (max_hp as u64 * threshold.max_percent as u64)
}

fn has_living_hostiles_in_room(
    state: &WorldState,
    content: &ContentPack,
    room_id: &str,
    health_stat: &str,
) -> bool {
    content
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
                && state.actor_current_room_id(content, &id) == room_id
        })
}

fn apply_trigger_outcomes(
    trigger: &StoryTriggerDefinition,
    state: &mut WorldState,
    content: &ContentPack,
    lines: &mut NarrativeLines,
) {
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
