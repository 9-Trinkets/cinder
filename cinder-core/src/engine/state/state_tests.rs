use super::*;

#[test]
fn offstage_actor_has_no_seeded_home_room_but_keeps_identity() {
    let mut content = crate::engine::test_fixtures::minimal_test_pack();
    content
        .actors
        .iter_mut()
        .find(|actor| actor.id == "blair")
        .unwrap()
        .room_id
        .clear();
    let state = WorldState::new(&content);

    assert!(content.actor("blair").unwrap().is_offstage());
    assert!(
        !state.actors.actor_known_room_ids.contains_key("blair"),
        "offstage actor must not be seeded a (nonexistent) home room"
    );
    assert!(
        !state.actor_stats_snapshot("blair").is_empty(),
        "offstage actor must still carry its authored identity and stats"
    );
}

#[test]
fn authored_initial_relationship_seeds_allied_over_shorthand_hostile() {
    let mut content = crate::engine::test_fixtures::minimal_test_pack();
    let blair = content
        .actors
        .iter_mut()
        .find(|actor| actor.id == "blair")
        .unwrap();
    blair.initial_hostile = true;
    blair.initial_relationship = Some(ActorRelationship {
        stance: ActorStance::Allied,
        follows_player: false,
    });
    let state = WorldState::new(&content);

    let relationship = state.relationship("blair");
    assert_eq!(relationship.stance, ActorStance::Allied);
    assert!(!relationship.follows_player);
}

#[test]
fn hostility_uses_relationship_state_not_legacy_actor_tags() {
    let mut content = crate::engine::test_fixtures::minimal_test_pack();
    let actor_id = content.actors[0].id.clone();
    content.actors[0].initial_hostile = false;
    content.actors[0].tags.push("enemy".to_string());
    let mut state = WorldState::new(&content);

    assert!(!state.is_hostile_actor(&content, &actor_id));

    state.set_stance(&actor_id, ActorStance::Hostile);
    assert!(state.is_hostile_actor(&content, &actor_id));
}

#[test]
fn from_saved_json_accepts_current_v2_state_unchanged() {
    let mut content = crate::engine::test_fixtures::minimal_test_pack();
    content
        .actors
        .iter_mut()
        .find(|actor| actor.id == "blair")
        .unwrap()
        .initial_relationship = Some(ActorRelationship {
        stance: ActorStance::Allied,
        follows_player: true,
    });
    let state = WorldState::new(&content);
    let raw = serde_json::to_string(&state).expect("current state serializes");
    let reloaded = WorldState::from_saved_json(&raw).expect("current v2 roundtrips");
    assert_eq!(reloaded.state_version, WORLD_STATE_VERSION);
    assert_eq!(reloaded.current_room_id, state.current_room_id);
    assert_eq!(reloaded.clock.turn_number, state.clock.turn_number);
    assert_eq!(reloaded.transition_summaries, state.transition_summaries);
    assert_eq!(
        reloaded.relations.relationships,
        state.relations.relationships
    );
}

#[test]
fn restored_state_backfills_authored_skills_without_losing_acquired_skills() {
    let mut content = crate::engine::test_fixtures::minimal_test_pack();
    let actor_id = content.actors[0].id.clone();
    content.actors[0].skills = vec![crate::content::types::ActorSkillAssignment::Id(
        "strike".to_string(),
    )];
    content
        .actions
        .push(crate::content::types::ActionDefinition {
            id: "teleport".to_string(),
            skill_id: "teleport".to_string(),
            available: crate::content::types::ActionAvailability {
                when: vec![crate::content::types::Condition::StoryVar(
                    "knows_teleport".to_string(),
                )],
                ..Default::default()
            },
            ..Default::default()
        });
    let mut state = WorldState::new(&content);
    state.combat.actor_skills.clear();
    state.grant_actor_skill(&actor_id, "learned");
    state.story_vars.set_unchecked("knows_teleport", "true");

    state.reconcile_authored_actor_skills(&content);

    assert!(state.actor_has_skill(&actor_id, "strike"));
    assert!(state.actor_has_skill(&actor_id, "learned"));
    assert!(state.actor_has_skill(&content.settings.combat.player_actor_id, "teleport"));
}

#[test]
fn combat_attack_bonus_uses_capability_instead_of_a_canonical_skill_id() {
    let mut content = crate::engine::test_fixtures::minimal_test_pack();
    let actor_id = content.actors[0].id.clone();
    content.skills.skills = vec![
        serde_json::from_value(serde_json::json!({
            "id": "blade_mastery",
            "label": "Blade Mastery",
            "capabilities": ["primary_attack"],
            "kind": "attack",
            "scaling": {
                "parameters": {
                    "bonus_damage": { "base": 4 }
                }
            }
        }))
        .expect("attack skill"),
    ];
    content.actors[0].skills = vec![crate::content::types::ActorSkillAssignment::Id(
        "blade_mastery".to_string(),
    )];
    crate::engine::test_fixtures::rebuild_test_pack_indexes(&mut content);

    let state = WorldState::new(&content);
    let base =
        state.effective_actor_stat(&content, &actor_id, &content.settings.combat.attack_stat_id);

    assert_eq!(state.actor_combat_attack(&content, &actor_id), base + 4);
}
