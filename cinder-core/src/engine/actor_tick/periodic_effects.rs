use super::{room_is_in_tick_scope, tick_scope_room_ids};
use crate::content::types::{ContentPack, HazardTargets, HazardTriggerMode, ItemStorageTarget};
use crate::engine::events::WorldEvent;
use crate::engine::state::{ActorStance, GamePhase, WorldState};

pub(crate) fn plan_room_hazard_events(
    content: &ContentPack,
    state: &WorldState,
) -> Vec<WorldEvent> {
    if state.phase != GamePhase::Active {
        return Vec::new();
    }
    let scope_room_ids = tick_scope_room_ids(content, state);
    let mut events = Vec::new();
    for item in &content.items {
        let Some(hazard) = item
            .hazard
            .as_ref()
            .filter(|h| h.trigger == HazardTriggerMode::OnTick)
        else {
            continue;
        };
        for actor in state.onstage_actors(content) {
            if !hazard_target_matches(content, state, &actor.id, hazard.targets) {
                continue;
            }
            let room_id = state.actor_current_room_id(content, &actor.id);
            if !room_is_in_tick_scope(&scope_room_ids, room_id) {
                continue;
            }
            if !state.has_item_in_storage(&item.id, ItemStorageTarget::CurrentRoom, room_id) {
                continue;
            }
            events.push(WorldEvent::RoomHazardTriggered {
                actor_id: actor.id.clone(),
                item_id: item.id.clone(),
            });
        }
    }
    events
}

pub(crate) fn hazard_target_matches(
    content: &ContentPack,
    state: &WorldState,
    actor_id: &str,
    targets: HazardTargets,
) -> bool {
    if state.actor_stat(actor_id, &content.settings.combat.health_stat_id) <= 0 {
        return false;
    }
    match targets {
        HazardTargets::HostileLiving => state.stance(actor_id) == ActorStance::Hostile,
        HazardTargets::AlliedLiving => {
            content.is_player_actor(actor_id) || state.stance(actor_id) == ActorStance::Allied
        }
        HazardTargets::AnyLiving => true,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::content::types::{
        ActorTickScope, ItemDefinition, ItemHazardDefinition, RoomDefinition,
    };

    fn hazard_fixture(scope: ActorTickScope) -> (ContentPack, WorldState, String) {
        let mut content = crate::engine::test_fixtures::minimal_test_pack();
        let actor_id = content.actors[0].id.clone();
        content.settings.actor_tick_scope = scope;
        content.settings.combat.health_stat_id = "stamina".to_string();
        content.items.push(ItemDefinition {
            id: "hazard-token".to_string(),
            hazard: Some(ItemHazardDefinition {
                trigger: HazardTriggerMode::OnTick,
                targets: HazardTargets::HostileLiving,
                damage: 2,
                trigger_message: Some("combat.hazard".to_string()),
                ..ItemHazardDefinition::default()
            }),
            ..ItemDefinition::default()
        });
        let mut state = WorldState::new(&content);
        state.set_stance(&actor_id, ActorStance::Hostile);
        (content, state, actor_id)
    }

    #[test]
    fn plans_configured_hazard_for_matching_target_and_room_item() {
        let (content, mut state, actor_id) = hazard_fixture(ActorTickScope::CurrentBoard);
        let room_id = state
            .actor_room_id(&actor_id, &content.actors[0].room_id)
            .to_string();
        state.add_item_to_storage("hazard-token", ItemStorageTarget::CurrentRoom, &room_id);

        assert_eq!(
            plan_room_hazard_events(&content, &state),
            vec![WorldEvent::RoomHazardTriggered {
                actor_id,
                item_id: "hazard-token".to_string(),
            }]
        );
    }

    #[test]
    fn current_board_scope_excludes_hazards_on_disconnected_rooms() {
        let (mut content, mut state, actor_id) = hazard_fixture(ActorTickScope::CurrentBoard);
        content.rooms.push(RoomDefinition {
            items: Default::default(),
            id: "remote".to_string(),
            title: "Remote".to_string(),
            summary: String::new(),
            inspect_text: String::new(),
            overlook: false,
            safe: false,
            floor: None,
            features: Vec::new(),
            exits: Vec::new(),
            descriptions: Vec::new(),
        });
        state
            .actors
            .actor_room_overrides
            .insert(actor_id.clone(), "remote".to_string());
        state.add_item_to_storage("hazard-token", ItemStorageTarget::CurrentRoom, "remote");

        assert!(plan_room_hazard_events(&content, &state).is_empty());
        content.settings.actor_tick_scope = ActorTickScope::AllRooms;
        assert_eq!(plan_room_hazard_events(&content, &state).len(), 1);
    }

    #[test]
    fn typed_targets_distinguish_hostile_allied_and_any_living() {
        let (content, mut state, actor_id) = hazard_fixture(ActorTickScope::AllRooms);

        assert!(hazard_target_matches(
            &content,
            &state,
            &actor_id,
            HazardTargets::HostileLiving
        ));
        state.set_stance(&actor_id, ActorStance::Allied);
        assert!(hazard_target_matches(
            &content,
            &state,
            &actor_id,
            HazardTargets::AlliedLiving
        ));
        state.set_stance(&actor_id, ActorStance::Neutral);
        assert!(hazard_target_matches(
            &content,
            &state,
            &actor_id,
            HazardTargets::AnyLiving
        ));
    }

    #[test]
    fn actor_tick_scope_defaults_to_current_board_and_accepts_all_rooms() {
        assert_eq!(ActorTickScope::default(), ActorTickScope::CurrentBoard);
        assert_eq!(
            serde_json::from_str::<ActorTickScope>("\"all_rooms\"").unwrap(),
            ActorTickScope::AllRooms
        );
    }
}
