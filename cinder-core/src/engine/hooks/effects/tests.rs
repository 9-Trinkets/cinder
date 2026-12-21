use super::*;
use crate::engine::test_fixtures::{minimal_test_pack, rebuild_test_pack_indexes};

fn effect(value: serde_json::Value) -> WorldHookEffect {
    serde_json::from_value(value).expect("deserialize hook effect")
}

#[test]
fn set_party_order_effect_drives_non_allied_ai_party_members() {
    let mut content = minimal_test_pack();
    content.settings.combat.health_stat_id = "stamina".to_string();
    content
        .actors
        .iter_mut()
        .find(|actor| actor.id == "casey")
        .expect("casey fixture")
        .tags = vec!["pawn".to_string()];
    rebuild_test_pack_indexes(&mut content);
    let mut state = WorldState::new(&content);
    state.set_stance("casey", ActorStance::Hostile);

    let single = effect(serde_json::json!({
        "kind": "set_party_order",
        "actor_id": "casey",
        "order": "deploy d7c1",
    }));
    single
        .apply(&mut state, &content, &serde_json::json!({}), None)
        .expect("apply single order");
    assert_eq!(
        state.party_order(&content, "casey"),
        Some("deploy d7c1".to_string())
    );

    let by_tag = effect(serde_json::json!({
        "kind": "set_party_order_by_tag",
        "tag": "pawn",
        "order": "advance",
    }));
    by_tag
        .apply(&mut state, &content, &serde_json::json!({}), None)
        .expect("apply order by tag");
    assert_eq!(
        state.party_order(&content, "casey"),
        Some("advance".to_string())
    );
}

#[test]
fn move_actors_by_tag_and_alias_moves_actors() {
    let mut content = minimal_test_pack();
    content.settings.combat.health_stat_id = "stamina".to_string();
    content
        .actors
        .iter_mut()
        .find(|actor| actor.id == "casey")
        .expect("casey fixture")
        .tags = vec!["minion".to_string()];
    rebuild_test_pack_indexes(&mut content);
    let mut state = WorldState::new(&content);
    state.current_room_id = "room_b".to_string();
    state.set_actor_room("casey", "room_a");
    state.set_stance("casey", ActorStance::Allied);

    // move_actors by tag to "player"
    let move_tag = effect(serde_json::json!({
        "kind": "move_actors",
        "tag": "minion",
        "stance": "allied",
        "room_id": "player",
    }));
    move_tag
        .apply(&mut state, &content, &serde_json::json!({}), None)
        .expect("apply move_actors by tag");
    assert_eq!(state.actor_room_id("casey", ""), "room_b");

    // legacy alias "move_actor" for single actor to explicit room
    let move_single = effect(serde_json::json!({
        "kind": "move_actor",
        "actor_id": "casey",
        "room_id": "garden",
    }));
    move_single
        .apply(&mut state, &content, &serde_json::json!({}), None)
        .expect("apply move_actor alias");
    assert_eq!(state.actor_room_id("casey", ""), "garden");
}
