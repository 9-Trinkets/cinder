use crate::content::types::{ActorDefinition, ContentPack, MovementOrderDefinition};
use crate::engine::orders::{OrderKind, parse_order};
use crate::engine::state::WorldState;

use super::strategies::{
    DeployStrategy, ExitLabelStrategy, RandomAdjacentStrategy, StayStrategy, ToDestinationStrategy,
    TowardPlayerStrategy,
};

/// Strategy defining movement destination selection and cadence for an actor.
pub(crate) trait MovementStrategy: Send + Sync {
    /// Number of minutes/ticks between movements. 0 means stationary.
    fn cadence_ticks(&self) -> u32;

    /// Plans the next room destination from `current_room_id`.
    fn plan_destination(
        &self,
        content: &ContentPack,
        state: &WorldState,
        actor: &ActorDefinition,
        current_room_id: &str,
    ) -> Option<String>;
}

/// Creates a concrete `MovementStrategy` from a content `MovementOrderDefinition`.
/// A single place maps an order token to a strategy; a new movement behavior is a
/// new token in `engine::orders` plus a new arm here.
pub(crate) fn strategy_from_order(
    order: &MovementOrderDefinition,
) -> Option<Box<dyn MovementStrategy>> {
    let cadence = order.cadence_ticks;
    match parse_order(&order.token)? {
        OrderKind::Hold => Some(Box::new(StayStrategy)),
        OrderKind::Patrol => Some(Box::new(RandomAdjacentStrategy::new(cadence))),
        OrderKind::Hunt => Some(Box::new(TowardPlayerStrategy::new(cadence))),
        OrderKind::Follow | OrderKind::Dismiss => None,
        OrderKind::Deploy(target) => Some(Box::new(DeployStrategy::new(
            cadence,
            order_target(order, target),
        ))),
        OrderKind::Goto(target) => Some(Box::new(ToDestinationStrategy::new(
            cadence,
            order_target(order, target),
        ))),
        OrderKind::Exit(label) => {
            let label = if label.is_empty() {
                order.exit_label.clone()
            } else {
                label
            };
            Some(Box::new(ExitLabelStrategy::new(cadence, label)))
        }
    }
}

/// The target for a target-bearing order, preferring an inline token target and
/// falling back to the authored `target_room_id`.
fn order_target(order: &MovementOrderDefinition, inline: String) -> String {
    if inline.is_empty() {
        order.target_room_id.clone()
    } else {
        inline
    }
}

/// Resolves the movement strategy for a specific actor.
pub(crate) trait MovementStrategyResolver {
    fn resolve(
        &self,
        content: &ContentPack,
        state: &WorldState,
        actor_id: &str,
    ) -> Option<Box<dyn MovementStrategy>>;
}

fn has_unjoined_followers(content: &ContentPack, state: &WorldState, actor_id: &str) -> bool {
    let Some(party) = state.party_of_actor(actor_id) else {
        return false;
    };
    if party.is_player_controlled() || party.leader.as_deref() != Some(actor_id) {
        return false;
    }
    let leader_room = state.actor_current_room_id(content, actor_id);
    if leader_room.is_empty() {
        return false;
    }
    let health_stat_id = if content.settings.combat.health_stat_id.is_empty() {
        "hp"
    } else {
        &content.settings.combat.health_stat_id
    };
    let leader_stance = state.stance(actor_id);
    let followers = state.followers_of(content, actor_id);
    followers.iter().any(|follower_id| {
        state.stance(follower_id) == leader_stance
            && !state.actor_is_offstage(content, follower_id)
            && !state.actor_is_defeated(follower_id, health_stat_id)
            && !state.actor_is_imprisoned(content, follower_id)
            && state.actor_current_room_id(content, follower_id) != leader_room
    })
}

#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct DefaultMovementStrategyResolver;

impl MovementStrategyResolver for DefaultMovementStrategyResolver {
    fn resolve(
        &self,
        content: &ContentPack,
        state: &WorldState,
        actor_id: &str,
    ) -> Option<Box<dyn MovementStrategy>> {
        if state.followed_actor(actor_id).is_some() {
            return None;
        }
        if has_unjoined_followers(content, state, actor_id) {
            return Some(Box::new(StayStrategy));
        }
        let rules = state
            .actor(content, actor_id)
            .map(|a| content.movement_rules_for_actor(a))
            .unwrap_or_else(|| content.movement_rules(actor_id));
        let authored = rules.order.as_ref();

        if let Some(order) = state.party_order(content, actor_id) {
            return resolve_party_order_strategy(content, state, actor_id, &order, authored);
        }

        let current_room_id = state.actor_current_room_id(content, actor_id);
        if let Some(strategy) =
            resolve_target_rule_strategy(content, state, &rules, current_room_id)
        {
            return Some(strategy);
        }

        rules
            .order
            .as_ref()
            .or(content.movement.defaults.order.as_ref())
            .and_then(strategy_from_order)
    }
}

fn resolve_party_order_strategy(
    content: &ContentPack,
    state: &WorldState,
    actor_id: &str,
    order: &str,
    authored: Option<&crate::content::types::MovementOrderDefinition>,
) -> Option<Box<dyn MovementStrategy>> {
    let cadence = authored.map_or(1, |order| order.cadence_ticks);
    match parse_order(order)? {
        OrderKind::Hold => Some(Box::new(StayStrategy)),
        OrderKind::Patrol => authored
            .and_then(strategy_from_order)
            .or_else(|| Some(Box::new(RandomAdjacentStrategy::new(1)))),
        OrderKind::Follow => resolve_ai_follow_leader_strategy(content, state, actor_id),
        OrderKind::Hunt => Some(Box::new(TowardPlayerStrategy::new(cadence))),
        OrderKind::Deploy(target) => {
            let target = non_empty_or(target, authored.map(|o| o.target_room_id.as_str()));
            Some(Box::new(DeployStrategy::new(1, target)))
        }
        OrderKind::Goto(target) => {
            let target = non_empty_or(target, authored.map(|o| o.target_room_id.as_str()));
            Some(Box::new(ToDestinationStrategy::new(cadence, target)))
        }
        OrderKind::Exit(label) => {
            let label = non_empty_or(label, authored.map(|o| o.exit_label.as_str()));
            Some(Box::new(ExitLabelStrategy::new(cadence, label)))
        }
        _ => None,
    }
}

fn non_empty_or(value: String, fallback: Option<&str>) -> String {
    if value.is_empty() {
        fallback.unwrap_or_default().to_string()
    } else {
        value
    }
}

fn resolve_ai_follow_leader_strategy(
    content: &ContentPack,
    state: &WorldState,
    actor_id: &str,
) -> Option<Box<dyn MovementStrategy>> {
    // Player-party followers are driven by the follow-player
    // system. For AI parties, "follow" tracks the party leader.
    let leader = state
        .party_of_actor(actor_id)
        .filter(|party| !party.is_player_controlled())
        .and_then(|party| party.leader.clone())
        .filter(|leader| leader != actor_id)?;
    let leader_room = state.actor_current_room_id(content, &leader);
    if leader_room.is_empty() {
        return None;
    }
    Some(Box::new(ToDestinationStrategy::new(
        1,
        leader_room.to_string(),
    )))
}

fn resolve_target_rule_strategy(
    content: &ContentPack,
    state: &WorldState,
    rules: &crate::content::types::ActorMovementRulesDefinition,
    current_room_id: &str,
) -> Option<Box<dyn MovementStrategy>> {
    let target =
        crate::engine::actor_turn::movement::resolved_movement_target(content, state, rules)?;
    match target.behavior {
        crate::content::types::MovementTargetBehavior::Stay => (target.room_id.is_empty()
            || target.room_id == current_room_id)
            .then(|| Box::new(StayStrategy) as Box<dyn MovementStrategy>),
        crate::content::types::MovementTargetBehavior::Move => {
            let cadence = rules.order.as_ref().map_or(1, |o| o.cadence_ticks);
            Some(Box::new(ToDestinationStrategy::new(
                cadence,
                target.room_id,
            )))
        }
    }
}
