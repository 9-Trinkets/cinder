use super::*;
use crate::content::types::{
    ActorMovementTargetRuleDefinition, MovementOrderDefinition, MovementTargetBehavior,
};
use crate::engine::test_fixtures::minimal_test_pack;

fn order_destination(
    content: &ContentPack,
    state: &WorldState,
    actor: &ActorDefinition,
    current_room_id: &str,
    order: &MovementOrderDefinition,
) -> Option<String> {
    resolver::strategy_from_order(order)?.plan_destination(content, state, actor, current_room_id)
}

#[test]
fn order_tokens_map_to_strategies_through_one_registry() {
    let plan = |token: &str, cadence: u32| {
        let order = MovementOrderDefinition {
            token: token.to_string(),
            cadence_ticks: cadence,
            ..Default::default()
        };
        resolver::strategy_from_order(&order).map(|strategy| strategy.cadence_ticks())
    };
    assert_eq!(plan("guard", 9), Some(0));
    assert_eq!(plan("patrol", 3), Some(3));
    assert_eq!(plan("wander", 2), Some(2));
    assert_eq!(plan("advance", 2), Some(2));
    assert_eq!(plan("follow", 1), None);
    assert_eq!(plan("mystery", 1), None);
}

#[test]
fn ai_party_follow_order_tracks_the_leader() {
    use crate::content::types::{PartyController, PartyDefinition};
    let mut content = minimal_test_pack();
    let follower = content.actors[0].id.clone();
    let mut leader = content.actors[1].clone();
    leader.id = "chief".to_string();
    leader.name = "Chief".to_string();
    leader.room_id = "kitchen".to_string();
    content.actors.push(leader);
    content.actors[0].room_id = "lounge".to_string();
    content.settings.parties = vec![PartyDefinition {
        id: "army".to_string(),
        controller: PartyController::Ai,
        leader: Some("chief".to_string()),
        members: vec!["chief".to_string(), follower.clone()],
        initial_orders: std::collections::BTreeMap::from([(
            follower.clone(),
            "follow".to_string(),
        )]),
        ..PartyDefinition::default()
    }];
    crate::engine::test_fixtures::rebuild_test_pack_indexes(&mut content);

    let state = WorldState::new(&content);
    let strategy = DefaultMovementStrategyResolver
        .resolve(&content, &state, &follower)
        .expect("follow resolves to a leader-tracking strategy");
    let actor = content.actor(&follower).unwrap();
    assert_eq!(
        strategy.plan_destination(&content, &state, actor, "lounge"),
        Some("kitchen".to_string())
    );
}

#[test]
fn ai_party_advance_order_chases_the_player() {
    use crate::content::types::{PartyController, PartyDefinition};
    let mut content = minimal_test_pack();
    let rusher = content.actors[1].id.clone();
    content.actors[1].room_id = "lounge".to_string();
    content
        .movement
        .actors
        .entry(rusher.clone())
        .or_default()
        .order = Some(MovementOrderDefinition {
        token: "patrol".to_string(),
        cadence_ticks: 3,
        ..Default::default()
    });
    content.settings.parties = vec![PartyDefinition {
        id: "army".to_string(),
        controller: PartyController::Ai,
        members: vec![rusher.clone()],
        initial_orders: std::collections::BTreeMap::from([(rusher.clone(), "advance".to_string())]),
        ..PartyDefinition::default()
    }];
    crate::engine::test_fixtures::rebuild_test_pack_indexes(&mut content);

    let mut state = WorldState::new(&content);
    state.current_room_id = "kitchen".to_string();
    let strategy = DefaultMovementStrategyResolver
        .resolve(&content, &state, &rusher)
        .expect("advance resolves to a chase strategy");
    assert_eq!(strategy.cadence_ticks(), 3);
    let actor = content.actor(&rusher).unwrap();
    assert_eq!(
        strategy.plan_destination(&content, &state, actor, "lounge"),
        Some("kitchen".to_string())
    );
}

#[test]
fn exit_label_wander_follows_named_exit() {
    let content = minimal_test_pack();
    let order = MovementOrderDefinition {
        token: "exit".to_string(),
        cadence_ticks: 1,
        exit_label: "kitchen".to_string(),
        ..Default::default()
    };
    let state = WorldState::new(&content);
    let dest = order_destination(&content, &state, &content.actors[0], "lounge", &order);
    assert_eq!(dest.as_deref(), Some("kitchen"));
}

#[test]
fn hostile_patrol_never_enters_safe_rooms() {
    let mut content = minimal_test_pack();
    if let Some(kitchen) = content.rooms.iter_mut().find(|r| r.id == "kitchen") {
        kitchen.safe = true;
    }
    let mut state = WorldState::new(&content);
    let actor_id = content.actors[0].id.clone();
    state.set_stance(&actor_id, crate::engine::state::ActorStance::Hostile);
    let order = MovementOrderDefinition {
        token: "patrol".to_string(),
        cadence_ticks: 1,
        ..Default::default()
    };
    let dest = order_destination(&content, &state, &content.actors[0], "lounge", &order);
    assert_ne!(dest.as_deref(), Some("kitchen"));
}

#[test]
fn target_rule_stops_when_forbidden_story_var_is_true() {
    let content = minimal_test_pack();
    let mut state = WorldState::new(&content);
    let rules = ActorMovementRulesDefinition {
        target_rules: vec![ActorMovementTargetRuleDefinition {
            target_room_id: "kitchen".to_string(),
            when: vec![crate::content::types::Condition::Not(Box::new(
                crate::content::types::Condition::StoryVar("lane_stopped".to_string()),
            ))],
            target_behavior: Some(MovementTargetBehavior::Move),
            ..Default::default()
        }],
        ..Default::default()
    };

    assert_eq!(
        required_movement_target_room_id(&content, &state, &rules, "lounge").as_deref(),
        Some("kitchen")
    );

    state.story_vars.set_unchecked("lane_stopped", "true");
    assert_eq!(
        required_movement_target_room_id(&content, &state, &rules, "lounge"),
        None
    );
}

#[test]
fn pathfinding_does_not_cross_locked_story_exit() {
    let mut content = minimal_test_pack();
    let state = WorldState::new(&content);
    content
        .rooms
        .iter_mut()
        .find(|room| room.id == "lounge")
        .expect("lounge exists")
        .exits
        .iter_mut()
        .find(|exit| exit.room_id == "kitchen")
        .expect("kitchen exit exists")
        .when = vec![crate::content::types::Condition::StoryVar(
        "gate_open".to_string(),
    )];

    assert_eq!(
        next_room_toward(&content, &state, "lounge", "kitchen"),
        None
    );

    let mut open_state = state;
    open_state.story_vars.set_unchecked("gate_open", "true");
    assert_eq!(
        next_room_toward(&content, &open_state, "lounge", "kitchen").as_deref(),
        Some("kitchen")
    );
}
