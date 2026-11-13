pub(crate) mod eligibility;
pub(crate) mod pathfinding;
pub(crate) mod resolver;
pub(crate) mod strategies;

#[cfg(test)]
mod strategy_tests;
#[cfg(test)]
mod wander_tests;

use super::{room_is_in_tick_scope, tick_scope_room_ids};
use crate::content::types::{ActorDefinition, ActorMovementRulesDefinition, ContentPack};
use crate::engine::actor_turn::movement::required_movement_target_room_id;
use crate::engine::behavior::should_hold;
use crate::engine::combat_targets::room_has_living_guard;
use crate::engine::events::WorldEvent;
use crate::engine::orders::{OrderKind, parse_order};
use crate::engine::state::{ActorStance, GamePhase, WorldState};
use std::error::Error;
use std::sync::Arc;

pub(crate) use eligibility::{DefaultMovementEligibilityPolicy, MovementEligibilityPolicy};
pub(crate) use pathfinding::next_room_toward;
pub(crate) use resolver::{
    DefaultMovementStrategyResolver, MovementStrategy, MovementStrategyResolver,
};

/// Plans wander moves using default eligibility policy and strategy resolver.
pub(crate) fn plan_wander_moves(content: &ContentPack, state: &WorldState) -> Vec<WorldEvent> {
    plan_wander_moves_with_dependencies(
        content,
        state,
        &DefaultMovementEligibilityPolicy,
        &DefaultMovementStrategyResolver,
    )
}

/// Plans wander moves with injected eligibility policy and strategy resolver.
pub(crate) fn plan_wander_moves_with_dependencies(
    content: &ContentPack,
    state: &WorldState,
    eligibility: &impl MovementEligibilityPolicy,
    resolver: &impl MovementStrategyResolver,
) -> Vec<WorldEvent> {
    if state.phase != GamePhase::Active {
        return Vec::new();
    }
    let scope_room_ids = tick_scope_room_ids(content, state);

    state
        .onstage_actors(content)
        .filter(|actor| eligibility.is_eligible(content, state, actor, &scope_room_ids))
        .filter_map(|actor| {
            let strategy = resolver.resolve(content, state, &actor.id)?;
            let cadence = strategy.cadence_ticks();
            if cadence == 0 || !state.clock.current_time_minutes.is_multiple_of(cadence) {
                return None;
            }
            let current_room_id = state.actor_room_id(&actor.id, &actor.room_id);
            let to_room_id = strategy.plan_destination(content, state, actor, current_room_id)?;
            if to_room_id == current_room_id {
                return None;
            }
            Some(WorldEvent::ActorMoved {
                actor_id: actor.id.clone(),
                from_room_id: current_room_id.to_string(),
                to_room_id,
            })
        })
        .collect()
}

pub(crate) fn decide_movement(
    content: Arc<ContentPack>,
    state: &WorldState,
    actor: &ActorDefinition,
    rules: &ActorMovementRulesDefinition,
    current_room_id: &str,
    preferred_target_room_id: Option<&str>,
) -> Result<Vec<WorldEvent>, Box<dyn Error>> {
    let hold = should_hold(&content, state, &actor.id);
    let guard = state.stance(&actor.id) == ActorStance::Hostile
        && room_has_living_guard(&content, state, current_room_id);
    let followed = state.followed_actor(&actor.id).is_some();
    if hold {
        return Ok(vec![]);
    }
    if guard {
        return Ok(vec![]);
    }
    if followed {
        return Ok(vec![]);
    }
    let target_room_id = if let Some(order) = state.party_order(&content, &actor.id)
        && let Some(OrderKind::Deploy(target)) = parse_order(&order)
    {
        let target = target.trim();
        if !target.is_empty() && content.room(target).is_some() {
            Some(target.to_string())
        } else {
            None
        }
    } else {
        required_movement_target_room_id(&content, state, rules, current_room_id)
            .or_else(|| {
                let content_rules = content.movement_rules_for_actor(actor);
                required_movement_target_room_id(&content, state, &content_rules, current_room_id)
            })
            .or_else(|| preferred_target_room_id.map(str::to_string))
    };
    let Some(target_room_id) = target_room_id else {
        return Ok(vec![]);
    };
    if target_room_id == current_room_id {
        return Ok(vec![]);
    }
    Ok(
        next_room_toward(&content, state, current_room_id, &target_room_id)
            .map(|next_room_id| {
                vec![WorldEvent::ActorMoved {
                    actor_id: actor.id.clone(),
                    from_room_id: current_room_id.to_string(),
                    to_room_id: next_room_id,
                }]
            })
            .unwrap_or_default(),
    )
}
