//! Background-tick movement execution and movement-target rule evaluation for NPCs.

use crate::content::types::{
    ActorDefinition, ActorMovementRulesDefinition, ActorMovementTargetRuleDefinition, ContentPack,
    MovementTargetBehavior,
};
use crate::engine::actor_tick::decide_movement;
use crate::engine::events::WorldEvent;
use crate::engine::orders::{OrderKind, parse_order};
use crate::engine::state::WorldState;
use std::error::Error;
use std::sync::Arc;

/// Executes one background movement tick for `actor` according to its party
/// order or authored movement rules.
pub fn run_actor_turn(
    content: Arc<ContentPack>,
    state: &WorldState,
    actor: &ActorDefinition,
    rules: &ActorMovementRulesDefinition,
) -> Result<Vec<WorldEvent>, Box<dyn Error>> {
    if is_actor_movement_locked(content.as_ref(), state, &actor.id) {
        return Ok(Vec::new());
    }
    let cadence = if let Some(order) = state.party_order(content.as_ref(), &actor.id) {
        match parse_order(&order) {
            Some(OrderKind::Hold) => 0,
            Some(OrderKind::Deploy(_)) => 1,
            Some(OrderKind::Follow) => 1,
            _ => rules.order.as_ref().map(|o| o.cadence_ticks).unwrap_or(1),
        }
    } else {
        rules
            .order
            .as_ref()
            .map(|o| o.cadence_ticks)
            .or_else(|| {
                content
                    .movement
                    .defaults
                    .order
                    .as_ref()
                    .map(|o| o.cadence_ticks)
            })
            .unwrap_or(1)
    };
    if cadence == 0 || !state.clock.current_time_minutes.is_multiple_of(cadence) {
        return Ok(Vec::new());
    }
    let current_room_id = state.actor_room_id(&actor.id, &actor.room_id).to_string();
    decide_movement(content, state, actor, rules, &current_room_id, None)
}

/// The single gate for "can this actor move right now": defeated, active
/// stage-lock, or anchored to a room by an explicit stay rule.
fn is_actor_movement_locked(content: &ContentPack, state: &WorldState, actor_id: &str) -> bool {
    if state.actor_is_defeated(actor_id, &content.settings.combat.health_stat_id) {
        return true;
    }
    if state.actor_is_engaged(actor_id) {
        return true;
    }
    if content
        .movement
        .stage_locks
        .iter()
        .any(|stage_id| state.active_objective_stage_ids.contains(stage_id))
    {
        return true;
    }
    let current_room_id = state.actor_current_room_id(content, actor_id);
    let rules = state
        .actor(content, actor_id)
        .map(|a| content.movement_rules_for_actor(a))
        .unwrap_or_else(|| content.movement_rules(actor_id));
    actor_is_locked_to_target_room(content, state, &rules, current_room_id)
}

pub(crate) fn required_movement_target_room_id(
    content: &ContentPack,
    state: &WorldState,
    rules: &ActorMovementRulesDefinition,
    current_room_id: &str,
) -> Option<String> {
    let target = resolved_movement_target(content, state, rules)?;
    if target.room_id == current_room_id {
        None
    } else {
        Some(target.room_id)
    }
}

#[derive(Debug, Clone)]
pub(crate) struct ResolvedMovementTarget {
    pub(crate) room_id: String,
    pub(crate) behavior: MovementTargetBehavior,
}

pub(crate) fn resolved_movement_target(
    content: &ContentPack,
    state: &WorldState,
    rules: &ActorMovementRulesDefinition,
) -> Option<ResolvedMovementTarget> {
    let rule = rules
        .target_rules
        .iter()
        .find(|rule| movement_target_rule_matches(content, state, rule))?;
    let room_id = if !rule.target_from_story_var.is_empty() {
        state
            .story_vars
            .get(&rule.target_from_story_var)?
            .to_string()
    } else {
        rule.target_room_id.clone()
    };
    let behavior = rule.target_behavior?;
    if room_id.is_empty() {
        None
    } else {
        Some(ResolvedMovementTarget { room_id, behavior })
    }
}

fn movement_target_rule_matches(
    content: &ContentPack,
    state: &WorldState,
    rule: &ActorMovementTargetRuleDefinition,
) -> bool {
    (rule.when_player_room_id.is_empty() || rule.when_player_room_id == state.current_room_id)
        && crate::engine::conditions::all_hold(
            &rule.when,
            &crate::engine::conditions::ConditionContext::new(
                content,
                state,
                &state.current_room_id,
            ),
        )
        && (rule.any_active_stage_ids.is_empty()
            || rule
                .any_active_stage_ids
                .iter()
                .any(|stage_id| state.active_objective_stage_ids.contains(stage_id)))
}

fn actor_is_locked_to_target_room(
    content: &ContentPack,
    state: &WorldState,
    rules: &ActorMovementRulesDefinition,
    current_room_id: &str,
) -> bool {
    matches!(
        resolved_movement_target(content, state, rules),
        Some(ResolvedMovementTarget {
            room_id,
            behavior: MovementTargetBehavior::Stay,
        }) if room_id == current_room_id
    )
}
