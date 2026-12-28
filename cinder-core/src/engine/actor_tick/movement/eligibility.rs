use std::collections::BTreeSet;

use super::room_is_in_tick_scope;
use crate::content::types::{ActorDefinition, ContentPack};
use crate::engine::behavior::should_hold;
use crate::engine::combat_targets::room_has_living_guard;
use crate::engine::state::{ActorStance, WorldState};

/// Policy governing whether an actor is eligible to wander on this tick.
pub(crate) trait MovementEligibilityPolicy {
    fn is_eligible(
        &self,
        content: &ContentPack,
        state: &WorldState,
        actor: &ActorDefinition,
        scope_room_ids: &Option<BTreeSet<String>>,
    ) -> bool;
}

#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct DefaultMovementEligibilityPolicy;

impl MovementEligibilityPolicy for DefaultMovementEligibilityPolicy {
    fn is_eligible(
        &self,
        content: &ContentPack,
        state: &WorldState,
        actor: &ActorDefinition,
        scope_room_ids: &Option<BTreeSet<String>>,
    ) -> bool {
        if content.is_player_actor(&actor.id) {
            return false;
        }
        let is_hostile = state.stance(&actor.id) == ActorStance::Hostile;
        let is_autonomous_ally =
            state.stance(&actor.id) == ActorStance::Allied && !state.follows_player(&actor.id);
        let is_wanderer = actor.has_capability(crate::content::types::ActorCapability::Wanderer);
        if !is_hostile && !is_autonomous_ally && !is_wanderer {
            return false;
        }
        if state.followed_actor(&actor.id).is_some() {
            return false;
        }
        if state.actor_is_engaged(&actor.id) {
            return false;
        }
        if state.actor_stat(&actor.id, &content.settings.combat.health_stat_id) <= 0 {
            return false;
        }
        let current_room_id = state.actor_room_id(&actor.id, &actor.room_id);
        if !room_is_in_tick_scope(scope_room_ids, current_room_id) {
            return false;
        }
        if is_hostile && room_has_living_guard(content, state, current_room_id) {
            return false;
        }
        if should_hold(content, state, &actor.id) {
            return false;
        }
        if state.actor_is_imprisoned(content, &actor.id) {
            return false;
        }
        true
    }
}
