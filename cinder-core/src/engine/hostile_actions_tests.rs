use super::*;
use crate::engine::state::{ActorStance, GamePhase};

/// The strike decision re-declared as a neuron `effect_table` rule: strike
/// when the actor is a living hostile sharing a room with a party target
/// whose attack cooldown has elapsed.
fn strike_default_rule() -> serde_json::Value {
    serde_json::json!({
        "rule": "effect_table",
        "rule_config": {
            "cases_path": "rules",
            "next_on_match": "continue",
            "next_on_default": "continue",
            "default_payload_template": { "effects": [] }
        },
        "input_overlay": {
            "rules": [{
                "conditions": [
                    { "path": "actor.stance", "operator": "equal", "value": "hostile" },
                    { "path": "actor.alive", "operator": "equal", "value": true },
                    { "path": "world.cooldown_elapsed", "operator": "equal", "value": true },
                    { "path": "world.opposing_party_actor_in_room", "operator": "equal", "value": true }
                ],
                "payload_template": { "kind": "strike" }
            }]
        }
    })
}

/// Fixture reusing the synthetic pack's own actors: the first becomes the
/// hostile creature sharing the player's room, the second waits elsewhere.
/// Mutating definitions in place keeps the pack's id index consistent.
fn hostile_fixture() -> (ContentPack, WorldState, String, String) {
    let mut content = crate::engine::test_fixtures::minimal_test_pack();
    assert!(content.actors.len() >= 2, "fixture needs two actors");
    content.skills.skills = vec![crate::content::types::SkillDefinition {
        id: "strike".to_string(),
        label: "Strike".to_string(),
        kind: Some(SkillKind::Attack),
        autonomous: vec![crate::content::types::SkillAutonomousUse {
            id: "hostile-strike".to_string(),
            priority: 20,
            action: SkillAutonomousAction::Strike,
            target: SkillAutonomousTarget::Player,
            rule: strike_default_rule(),
            prefer_self_below_percent: None,
        }],
        ..Default::default()
    }];
    content.skill_index.insert("strike".to_string(), 0);
    let brute_id = content.actors[0].id.clone();
    let bystander_id = content.actors[1].id.clone();
    for actor in &mut content.actors[..2] {
        actor.skills = vec![crate::content::types::ActorSkillAssignment::Id(
            "strike".to_string(),
        )];
    }
    content.actors[0].room_id = "hall".to_string();
    content.actors[0].attack_interval_minutes = Some(3);
    content.actors[1].room_id = "annex".to_string();
    let mut player = content.actors[1].clone();
    player.id = content.settings.combat.player_actor_id.clone();
    player.room_id = "hall".to_string();
    content.actors.push(player);
    crate::engine::test_fixtures::rebuild_test_pack_indexes(&mut content);
    let mut state = WorldState::new(&content);
    state.current_room_id = "hall".to_string();
    state
        .combat
        .actor_stats
        .entry(brute_id.clone())
        .or_default()
        .insert("hp".to_string(), 6);
    state
        .combat
        .actor_stats
        .entry(brute_id.clone())
        .or_default()
        .insert("strength".to_string(), 3);
    (content, state, brute_id, bystander_id)
}

#[test]
fn rules_policy_selects_due_hostile_with_party_target_in_room() {
    let (content, mut state, brute_id, _) = hostile_fixture();
    state.set_stance(&brute_id, ActorStance::Hostile);

    let events = plan_rules_hostile_actions(&content, &state);

    assert_eq!(
        events,
        vec![WorldEvent::HostileStrike { actor_id: brute_id }]
    );
}

#[test]
fn rules_policy_skips_future_cooldown_dead_and_distant_actors() {
    let (content, mut state, brute_id, bystander_id) = hostile_fixture();
    state.set_stance(&brute_id, ActorStance::Hostile);
    state
        .combat
        .next_hostile_strike_at
        .insert(brute_id.clone(), state.clock.current_time_minutes + 5);
    // Dead hostile in the same room.
    state.set_stance(&bystander_id, ActorStance::Hostile);
    state
        .combat
        .actor_stats
        .entry(bystander_id.clone())
        .or_default()
        .insert("hp".to_string(), 0);

    let events = plan_rules_hostile_actions(&content, &state);
    assert!(events.is_empty(), "no actor was eligible, got {events:?}");

    // Ready hostile in another room is also skipped.
    state.combat.next_hostile_strike_at.remove(&brute_id);
    state.current_room_id = "annex".to_string();
    assert!(plan_rules_hostile_actions(&content, &state).is_empty());
}

#[test]
fn current_board_scope_skips_hostiles_on_other_floors() {
    let (mut content, mut state, brute_id, bystander_id) = hostile_fixture();
    // Add a disconnected floor room containing the hostile brute and an allied party member.
    content.rooms.push(crate::content::types::RoomDefinition {
        id: "floor_2_room".to_string(),
        title: "Floor 2 Room".to_string(),
        ..Default::default()
    });
    crate::engine::test_fixtures::rebuild_test_pack_indexes(&mut content);
    state.current_room_id = "hall".to_string();
    state
        .actors
        .actor_room_overrides
        .insert(brute_id.clone(), "floor_2_room".to_string());
    state
        .actors
        .actor_room_overrides
        .insert(bystander_id.clone(), "floor_2_room".to_string());
    state.set_stance(&brute_id, ActorStance::Hostile);
    state.set_stance(&bystander_id, ActorStance::Allied);
    state
        .combat
        .actor_stats
        .entry(bystander_id.clone())
        .or_default()
        .insert("hp".to_string(), 10);

    content.settings.actor_tick_scope = crate::content::types::ActorTickScope::CurrentBoard;
    assert!(plan_rules_hostile_actions(&content, &state).is_empty());

    content.settings.actor_tick_scope = crate::content::types::ActorTickScope::AllRooms;
    assert_eq!(
        plan_rules_hostile_actions(&content, &state),
        vec![WorldEvent::HostileStrike { actor_id: brute_id }]
    );
}

#[test]
fn rules_policy_yields_nothing_when_not_active() {
    let (content, mut state, brute_id, _) = hostile_fixture();
    state.phase = GamePhase::GameEnded;
    state.set_stance(&brute_id, ActorStance::Hostile);

    assert!(plan_rules_hostile_actions(&content, &state).is_empty());
}

/// Healing potency and narration stay on the actor's skill assignment.
#[test]
fn hostile_healing_keeps_each_actors_own_potency_and_line() {
    let mut content = crate::engine::test_fixtures::minimal_test_pack();
    assert!(content.actors.len() >= 2, "fixture needs two actors");
    content.skills.skills = vec![crate::content::types::SkillDefinition {
        id: "heal".to_string(),
        label: "Heal".to_string(),
        kind: Some(SkillKind::Heal),
        ..Default::default()
    }];
    content.skill_index.insert("heal".to_string(), 0);
    let healer_id = content.actors[0].id.clone();
    let bare_id = content.actors[1].id.clone();
    content.actors[0].skills = vec![crate::content::types::ActorSkillAssignment::Configured(
        crate::content::types::ActorSkillConfig {
            id: "heal".to_string(),
            power: Some(10),
            level: None,
            narration_key: Some("combat.sylvan_heal".to_string()),
            ..Default::default()
        },
    )];
    content.actors[1].skills = vec![crate::content::types::ActorSkillAssignment::Configured(
        crate::content::types::ActorSkillConfig {
            id: "heal".to_string(),
            power: Some(4),
            level: None,
            narration_key: Some("combat.bishop_heal".to_string()),
            ..Default::default()
        },
    )];
    let state = WorldState::new(&content);

    assert_eq!(
        hostile_healing_spec(&content, &state, &healer_id, "heal"),
        Some((10, "combat.sylvan_heal".to_string()))
    );
    assert_eq!(
        hostile_healing_spec(&content, &state, &bare_id, "heal"),
        Some((4, "combat.bishop_heal".to_string()))
    );
}

#[test]
fn an_actor_without_the_heal_skill_cannot_heal() {
    let content = crate::engine::test_fixtures::minimal_test_pack();
    let state = WorldState::new(&content);
    assert_eq!(
        hostile_healing_spec(&content, &state, &content.actors[0].id, "heal"),
        None
    );
}
