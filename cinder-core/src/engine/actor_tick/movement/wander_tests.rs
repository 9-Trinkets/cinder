use super::*;
use crate::content::types::{
    ActorCapability, ActorMovementTargetRuleDefinition, MovementOrderDefinition,
    MovementTargetBehavior,
};
use crate::engine::test_fixtures::minimal_test_pack;

#[test]
fn engaged_hostile_does_not_wander_away_from_player_room() {
    let mut content = minimal_test_pack();
    assert!(content.actors.len() >= 2, "fixture needs two actors");
    content.actors[0].room_id = "lounge".to_string();
    content.actors[1].room_id = "kitchen".to_string();
    let engaged_id = content.actors[0].id.clone();
    let roaming_id = content.actors[1].id.clone();
    content
        .movement
        .actors
        .entry(engaged_id.clone())
        .or_default()
        .order = Some(MovementOrderDefinition {
        token: "patrol".to_string(),
        cadence_ticks: 1,
        ..Default::default()
    });
    content
        .movement
        .actors
        .entry(roaming_id.clone())
        .or_default()
        .order = Some(MovementOrderDefinition {
        token: "patrol".to_string(),
        cadence_ticks: 1,
        ..Default::default()
    });
    let mut state = WorldState::new(&content);
    state.current_room_id = "lounge".to_string();
    state.set_stance(&engaged_id, ActorStance::Hostile);
    state.set_stance(&roaming_id, ActorStance::Hostile);
    state
        .combat
        .actor_stats
        .entry(engaged_id.clone())
        .or_default()
        .insert("hp".to_string(), 5);
    state
        .combat
        .actor_stats
        .entry(roaming_id.clone())
        .or_default()
        .insert("hp".to_string(), 5);

    let events = plan_wander_moves(&content, &state);

    assert!(!events.iter().any(|event| matches!(
        event,
        WorldEvent::ActorMoved { actor_id, .. } if actor_id == &engaged_id
    )));
    assert!(events.iter().any(|event| matches!(
        event,
        WorldEvent::ActorMoved { actor_id, .. } if actor_id == &roaming_id
    )));
}

#[test]
fn living_guard_blocks_hostile_target_rule_movement() {
    let mut content = minimal_test_pack();
    let hostile_id = content.actors[0].id.clone();
    let guard_id = content.actors[1].id.clone();
    content.actors[0].room_id = "lounge".to_string();
    content.actors[1].room_id = "lounge".to_string();
    let rules = ActorMovementRulesDefinition {
        target_rules: vec![ActorMovementTargetRuleDefinition {
            target_room_id: "kitchen".to_string(),
            target_behavior: Some(MovementTargetBehavior::Move),
            ..Default::default()
        }],
        ..Default::default()
    };

    let mut state = WorldState::new(&content);
    state.current_room_id = "kitchen".to_string();
    state.set_stance(&hostile_id, ActorStance::Hostile);
    state.set_stance(&guard_id, ActorStance::Allied);
    state.set_follows_player(&guard_id, false);
    state
        .relations
        .party_orders
        .insert(guard_id.clone(), "guard".to_string());
    state
        .combat
        .actor_stats
        .entry(hostile_id.clone())
        .or_default()
        .insert("hp".to_string(), 10);
    state
        .combat
        .actor_stats
        .entry(guard_id.clone())
        .or_default()
        .insert("hp".to_string(), 10);

    let blocked = decide_movement(
        Arc::new(content.clone()),
        &state,
        &content.actors[0],
        &rules,
        "lounge",
        None,
    )
    .expect("movement resolves");
    assert!(blocked.is_empty());

    state
        .combat
        .actor_stats
        .entry(guard_id)
        .or_default()
        .insert("hp".to_string(), 0);

    let resumed = decide_movement(
        Arc::new(content.clone()),
        &state,
        &content.actors[0],
        &rules,
        "lounge",
        None,
    )
    .expect("movement resolves");
    assert!(matches!(
        resumed.as_slice(),
        [WorldEvent::ActorMoved {
            actor_id,
            from_room_id,
            to_room_id,
        }] if actor_id == &hostile_id
            && from_room_id == "lounge"
            && to_room_id == "kitchen"
    ));
}

#[test]
fn patrolling_allied_member_wanders_via_movement_engine() {
    let mut content = minimal_test_pack();
    let ally_id = content.actors[0].id.clone();
    content.actors[0].room_id = "lounge".to_string();

    let mut state = WorldState::new(&content);
    state.current_room_id = "kitchen".to_string();
    state.set_stance(&ally_id, ActorStance::Allied);
    state.set_follows_player(&ally_id, false);
    state
        .relations
        .party_orders
        .insert(ally_id.clone(), "patrol".to_string());
    state
        .combat
        .actor_stats
        .entry(ally_id.clone())
        .or_default()
        .insert("hp".to_string(), 10);

    let events = plan_wander_moves(&content, &state);
    assert!(events.iter().any(|event| matches!(
        event,
        WorldEvent::ActorMoved { actor_id, from_room_id, .. }
            if actor_id == &ally_id && from_room_id == "lounge"
    )));
}

#[test]
fn neutral_wanderer_patrols_until_the_player_engages_them() {
    let mut content = minimal_test_pack();
    let wanderer_id = content.actors[0].id.clone();
    content.actors[0].room_id = "lounge".to_string();
    content.actors[0].profiles = vec!["wanderer".to_string()];
    content.actors[0].add_capability(ActorCapability::Wanderer);
    content
        .movement
        .actors
        .entry("wanderer".to_string())
        .or_default()
        .order = Some(MovementOrderDefinition {
        token: "patrol".to_string(),
        cadence_ticks: 1,
        ..Default::default()
    });

    let mut state = WorldState::new(&content);
    state.current_room_id = "kitchen".to_string();
    state
        .combat
        .actor_stats
        .entry(wanderer_id.clone())
        .or_default()
        .insert("hp".to_string(), 10);

    let roaming = plan_wander_moves(&content, &state);
    assert!(roaming.iter().any(|event| matches!(
        event,
        WorldEvent::ActorMoved { actor_id, from_room_id, .. }
            if actor_id == &wanderer_id && from_room_id == "lounge"
    )));

    let resume_minute = state.clock.current_time_minutes + 4;
    state.engage_actor(&wanderer_id, 3);
    assert!(plan_wander_moves(&content, &state).is_empty());

    state.clock.current_time_minutes = resume_minute;
    assert!(!state.actor_is_engaged(&wanderer_id));
    assert!(!plan_wander_moves(&content, &state).is_empty());
}

#[test]
fn guarding_allied_member_stays_put() {
    let mut content = minimal_test_pack();
    let ally_id = content.actors[0].id.clone();
    content.actors[0].room_id = "lounge".to_string();

    let mut state = WorldState::new(&content);
    state.current_room_id = "kitchen".to_string();
    state.set_stance(&ally_id, ActorStance::Allied);
    state.set_follows_player(&ally_id, false);
    state
        .relations
        .party_orders
        .insert(ally_id.clone(), "guard".to_string());
    state
        .combat
        .actor_stats
        .entry(ally_id.clone())
        .or_default()
        .insert("hp".to_string(), 10);

    let events = plan_wander_moves(&content, &state);
    assert!(!events.iter().any(|event| matches!(
        event,
        WorldEvent::ActorMoved { actor_id, .. } if actor_id == &ally_id
    )));
}

#[test]
fn living_guard_blocks_hostile_movement_until_no_longer_defending_room() {
    let mut content = minimal_test_pack();
    let hostile_id = content.actors[0].id.clone();
    let guard_id = content.actors[1].id.clone();
    content.actors[0].room_id = "lounge".to_string();
    content.actors[1].room_id = "lounge".to_string();

    let mut state = WorldState::new(&content);
    state.current_room_id = "kitchen".to_string();
    state.set_stance(&hostile_id, ActorStance::Hostile);
    state.set_stance(&guard_id, ActorStance::Allied);
    state.set_follows_player(&guard_id, false);
    state
        .relations
        .party_orders
        .insert(guard_id.clone(), "guard".to_string());
    state
        .combat
        .actor_stats
        .entry(hostile_id.clone())
        .or_default()
        .insert("hp".to_string(), 10);
    state
        .combat
        .actor_stats
        .entry(guard_id.clone())
        .or_default()
        .insert("hp".to_string(), 10);

    let policy = DefaultMovementEligibilityPolicy;
    assert!(!policy.is_eligible(&content, &state, &content.actors[0], &None));

    state
        .combat
        .actor_stats
        .entry(guard_id.clone())
        .or_default()
        .insert("hp".to_string(), 0);
    assert!(policy.is_eligible(&content, &state, &content.actors[0], &None));

    state
        .combat
        .actor_stats
        .entry(guard_id.clone())
        .or_default()
        .insert("hp".to_string(), 10);
    state
        .actors
        .actor_room_overrides
        .insert(guard_id, "kitchen".to_string());
    assert!(policy.is_eligible(&content, &state, &content.actors[0], &None));
}

#[test]
fn following_allied_member_does_not_wander_independently() {
    let mut content = minimal_test_pack();
    let ally_id = content.actors[0].id.clone();
    content.actors[0].room_id = "lounge".to_string();

    let mut state = WorldState::new(&content);
    state.current_room_id = "kitchen".to_string();
    state.set_stance(&ally_id, ActorStance::Allied);
    state.set_follows_player(&ally_id, true);
    state
        .relations
        .party_orders
        .insert(ally_id.clone(), "follow".to_string());
    state
        .combat
        .actor_stats
        .entry(ally_id.clone())
        .or_default()
        .insert("hp".to_string(), 10);

    let events = plan_wander_moves(&content, &state);
    assert!(!events.iter().any(|event| matches!(
        event,
        WorldEvent::ActorMoved { actor_id, .. } if actor_id == &ally_id
    )));
}

#[test]
fn plan_wander_moves_with_injected_dependencies() {
    struct AlwaysEligiblePolicy;
    impl MovementEligibilityPolicy for AlwaysEligiblePolicy {
        fn is_eligible(
            &self,
            _content: &ContentPack,
            _state: &WorldState,
            _actor: &ActorDefinition,
            _scope_room_ids: &Option<std::collections::BTreeSet<String>>,
        ) -> bool {
            true
        }
    }

    struct FixedDestinationStrategy {
        target: String,
    }
    impl MovementStrategy for FixedDestinationStrategy {
        fn cadence_ticks(&self) -> u32 {
            1
        }
        fn plan_destination(
            &self,
            _content: &ContentPack,
            _state: &WorldState,
            _actor: &ActorDefinition,
            _current_room_id: &str,
        ) -> Option<String> {
            Some(self.target.clone())
        }
    }

    struct InjectedResolver;
    impl MovementStrategyResolver for InjectedResolver {
        fn resolve(
            &self,
            _content: &ContentPack,
            _state: &WorldState,
            _actor_id: &str,
        ) -> Option<Box<dyn MovementStrategy>> {
            Some(Box::new(FixedDestinationStrategy {
                target: "secret_vault".to_string(),
            }))
        }
    }

    let content = minimal_test_pack();
    let mut state = WorldState::new(&content);
    state.clock.current_time_minutes = 1;

    let events = plan_wander_moves_with_dependencies(
        &content,
        &state,
        &AlwaysEligiblePolicy,
        &InjectedResolver,
    );

    assert!(!events.is_empty());
    assert_eq!(
        events[0],
        WorldEvent::ActorMoved {
            actor_id: content.actors[0].id.clone(),
            from_room_id: content.actors[0].room_id.clone(),
            to_room_id: "secret_vault".to_string(),
        }
    );
}
