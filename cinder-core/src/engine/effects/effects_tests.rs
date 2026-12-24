use super::{EffectContext, apply_world_effect};
use crate::content::types::WorldEffect;
use crate::engine::state::{ActorStance, WorldState};
use crate::engine::test_fixtures::{minimal_test_pack, rebuild_test_pack_indexes};

fn effect(value: serde_json::Value) -> WorldEffect {
    serde_json::from_value(value).expect("deserialize world effect")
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

    let input = serde_json::json!({});
    let single = effect(serde_json::json!({
        "kind": "set_party_order",
        "actor_id": "casey",
        "order": "deploy d7c1",
    }));
    apply_world_effect(
        &mut state,
        &content,
        &single,
        EffectContext::hook(&input),
        None,
    )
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
    apply_world_effect(
        &mut state,
        &content,
        &by_tag,
        EffectContext::hook(&input),
        None,
    )
    .expect("apply order by tag");
    assert_eq!(
        state.party_order(&content, "casey"),
        Some("advance".to_string())
    );
}

#[test]
fn move_actors_by_tag_and_actor_id_moves_actors() {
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

    let input = serde_json::json!({});
    let move_tag = effect(serde_json::json!({
        "kind": "move_actors",
        "tag": "minion",
        "stance": "allied",
        "room_id": "player",
    }));
    apply_world_effect(
        &mut state,
        &content,
        &move_tag,
        EffectContext::hook(&input),
        None,
    )
    .expect("apply move_actors by tag");
    assert_eq!(state.actor_room_id("casey", ""), "room_b");

    let move_single = effect(serde_json::json!({
        "kind": "move_actors",
        "actor_id": "casey",
        "room_id": "garden",
    }));
    apply_world_effect(
        &mut state,
        &content,
        &move_single,
        EffectContext::hook(&input),
        None,
    )
    .expect("apply move_actors by actor_id");
    assert_eq!(state.actor_room_id("casey", ""), "garden");
}
