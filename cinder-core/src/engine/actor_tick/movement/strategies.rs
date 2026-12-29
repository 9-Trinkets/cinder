use super::{MovementStrategy, next_room_toward};
use crate::content::types::{ActorCapability, ActorDefinition, ContentPack};
use crate::engine::state::WorldState;
use rand::Rng;

/// Stationary strategy for guarding orders.
#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct StayStrategy;

impl MovementStrategy for StayStrategy {
    fn cadence_ticks(&self) -> u32 {
        0
    }

    fn plan_destination(
        &self,
        _content: &ContentPack,
        _state: &WorldState,
        _actor: &ActorDefinition,
        _current_room_id: &str,
    ) -> Option<String> {
        None
    }
}

/// Randomly chooses an adjacent reachable room.
#[derive(Debug, Clone, Copy)]
pub(crate) struct RandomAdjacentStrategy {
    pub cadence: u32,
}

impl RandomAdjacentStrategy {
    pub(crate) fn new(cadence: u32) -> Self {
        Self { cadence }
    }
}

impl MovementStrategy for RandomAdjacentStrategy {
    fn cadence_ticks(&self) -> u32 {
        self.cadence
    }

    fn plan_destination(
        &self,
        content: &ContentPack,
        state: &WorldState,
        actor: &ActorDefinition,
        current_room_id: &str,
    ) -> Option<String> {
        let room = content.room(current_room_id)?;
        let is_hostile = state.stance(&actor.id) == crate::engine::state::ActorStance::Hostile;
        let is_non_hostile_wanderer =
            !is_hostile && actor.has_capability(ActorCapability::Wanderer);
        let neighbors: Vec<_> = room
            .exits
            .iter()
            .filter(|exit| {
                content.room_is_reachable(&exit.room_id)
                    && content.exit_is_open(state, current_room_id, exit)
                    && (!is_hostile || !content.room(&exit.room_id).is_some_and(|dest| dest.safe))
                    && (!is_non_hostile_wanderer
                        || wanderer_can_enter_room(content, state, actor, room, &exit.room_id))
            })
            .map(|exit| exit.room_id.clone())
            .collect();
        if neighbors.is_empty() {
            return None;
        }
        let index = rand::thread_rng().gen_range(0..neighbors.len());
        Some(neighbors[index].clone())
    }
}

fn wanderer_can_enter_room(
    content: &ContentPack,
    state: &WorldState,
    actor: &ActorDefinition,
    current_room: &crate::content::types::RoomDefinition,
    dest_room_id: &str,
) -> bool {
    let Some(dest_room) = content.room(dest_room_id) else {
        return false;
    };
    if dest_room.floor != current_room.floor {
        return false;
    }
    if actor.has_capability(ActorCapability::DungeonDelver) {
        return true;
    }
    let health_stat = &content.settings.combat.health_stat_id;
    !state.onstage_actors(content).any(|other| {
        other.has_capability(ActorCapability::MajorEnemy)
            && state.actor_is_in_room(content, &other.id, dest_room_id)
            && !state.actor_is_defeated(&other.id, health_stat)
    })
}

/// Pathfinds toward the player's current room.
#[derive(Debug, Clone, Copy)]
pub(crate) struct TowardPlayerStrategy {
    pub cadence: u32,
}

impl TowardPlayerStrategy {
    pub(crate) fn new(cadence: u32) -> Self {
        Self { cadence }
    }
}

impl MovementStrategy for TowardPlayerStrategy {
    fn cadence_ticks(&self) -> u32 {
        self.cadence
    }

    fn plan_destination(
        &self,
        content: &ContentPack,
        state: &WorldState,
        actor: &ActorDefinition,
        current_room_id: &str,
    ) -> Option<String> {
        let next = next_room_toward(content, state, current_room_id, &state.current_room_id)?;
        let is_hostile = state.stance(&actor.id) == crate::engine::state::ActorStance::Hostile;
        if is_hostile && content.room(&next).is_some_and(|dest| dest.safe) {
            return None;
        }
        Some(next)
    }
}

/// Pathfinds toward a designated destination room.
#[derive(Debug, Clone)]
pub(crate) struct ToDestinationStrategy {
    pub cadence: u32,
    pub destination_room_id: String,
}

impl ToDestinationStrategy {
    pub(crate) fn new(cadence: u32, destination_room_id: String) -> Self {
        Self {
            cadence,
            destination_room_id,
        }
    }
}

impl MovementStrategy for ToDestinationStrategy {
    fn cadence_ticks(&self) -> u32 {
        self.cadence
    }

    fn plan_destination(
        &self,
        content: &ContentPack,
        state: &WorldState,
        actor: &ActorDefinition,
        current_room_id: &str,
    ) -> Option<String> {
        let destination = if self.destination_room_id.is_empty() {
            &actor.room_id
        } else {
            &self.destination_room_id
        };
        next_room_toward(content, state, current_room_id, destination)
    }
}

/// Follows a named exit label or alias from the current room.
#[derive(Debug, Clone)]
pub(crate) struct ExitLabelStrategy {
    pub cadence: u32,
    pub exit_label: String,
}

impl ExitLabelStrategy {
    pub(crate) fn new(cadence: u32, exit_label: String) -> Self {
        Self {
            cadence,
            exit_label,
        }
    }
}

impl MovementStrategy for ExitLabelStrategy {
    fn cadence_ticks(&self) -> u32 {
        self.cadence
    }

    fn plan_destination(
        &self,
        content: &ContentPack,
        state: &WorldState,
        _actor: &ActorDefinition,
        current_room_id: &str,
    ) -> Option<String> {
        let room = content.room(current_room_id)?;
        let target_exit = room.exits.iter().find(|exit| {
            (exit.label.eq_ignore_ascii_case(&self.exit_label)
                || exit
                    .aliases
                    .iter()
                    .any(|alias| alias.eq_ignore_ascii_case(&self.exit_label)))
                && content.exit_is_open(state, current_room_id, exit)
        })?;
        if content.room_is_reachable(&target_exit.room_id) {
            Some(target_exit.room_id.clone())
        } else {
            None
        }
    }
}

/// Moves an actor toward a target room. Once in the room, they hold position.
#[derive(Debug, Clone)]
pub(crate) struct DeployStrategy {
    pub cadence: u32,
    pub target_room_id: String,
}

impl DeployStrategy {
    pub(crate) fn new(cadence: u32, target_room_id: String) -> Self {
        Self {
            cadence,
            target_room_id,
        }
    }
}

impl MovementStrategy for DeployStrategy {
    fn cadence_ticks(&self) -> u32 {
        self.cadence
    }

    fn plan_destination(
        &self,
        content: &ContentPack,
        state: &WorldState,
        _actor: &ActorDefinition,
        current_room_id: &str,
    ) -> Option<String> {
        let target = self.target_room_id.trim();
        if target.is_empty() || target == current_room_id {
            return None;
        }
        next_room_toward(content, state, current_room_id, target)
    }
}
