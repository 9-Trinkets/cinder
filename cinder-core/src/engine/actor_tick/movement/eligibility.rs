use std::collections::BTreeSet;

use super::room_is_in_tick_scope;
use crate::content::types::{ActorCapability, ActorDefinition, ContentPack};
use crate::engine::behavior::should_hold;
use crate::engine::combat_targets::{living_hostiles_in_room, room_has_living_guard};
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
        if content.is_player_actor(&actor.id) || !has_roaming_role(state, actor) {
            return false;
        }
        if state.follows_player(&actor.id)
            || state.followed_actor(&actor.id).is_some()
            || state.actor_is_engaged(&actor.id)
            || state.actor_stat(&actor.id, &content.settings.combat.health_stat_id) <= 0
        {
            return false;
        }
        let current_room_id = state.actor_room_id(&actor.id, &actor.room_id);
        if !room_is_in_tick_scope(scope_room_ids, current_room_id)
            || is_blocked_by_combat(content, state, actor, current_room_id)
        {
            return false;
        }
        !should_hold(content, state, &actor.id) && !state.actor_is_imprisoned(content, &actor.id)
    }
}

fn has_roaming_role(state: &WorldState, actor: &ActorDefinition) -> bool {
    let stance = state.stance(&actor.id);
    stance == ActorStance::Hostile
        || (stance == ActorStance::Allied && !state.follows_player(&actor.id))
        || actor.has_capability(ActorCapability::Wanderer)
}

fn is_blocked_by_combat(
    content: &ContentPack,
    state: &WorldState,
    actor: &ActorDefinition,
    room_id: &str,
) -> bool {
    if state.stance(&actor.id) == ActorStance::Hostile {
        return room_has_living_guard(content, state, room_id);
    }
    actor.has_capability(ActorCapability::DungeonDelver)
        && !living_hostiles_in_room(content, state, room_id).is_empty()
}
