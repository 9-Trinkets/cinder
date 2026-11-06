use super::common::*;
use cinder_core::content::types::{PackMessage, PackMessageVoice, PartyDefinition};
use cinder_core::engine::events::{TimestampedWorldEvent, WorldEvent};
use cinder_core::engine::narrative::NarrativeLineKind;
use cinder_core::engine::reducer::apply_events;
use cinder_core::engine::state::{ActorStance, WorldState};
use std::collections::BTreeMap;

fn party_order_pack() -> cinder_core::content::types::ContentPack {
    let mut pack = reducer_test_pack();
    pack.settings.parties = vec![PartyDefinition {
        id: "player".to_string(),
        initial_orders: BTreeMap::from([
            (ACTOR_A_ID.to_string(), "guard".to_string()),
            (ACTOR_B_ID.to_string(), "follow".to_string()),
        ]),
        ..PartyDefinition::default()
    }];
    pack.messages.insert(
        "party.order_guard_assigned".to_string(),
        PackMessage::Voiced {
            voice: PackMessageVoice::System,
            text: "{actor} will guard you.".to_string(),
            speaker: None,
            target: None,
        },
    );
    pack.messages.insert(
        "party.order_guard_recalled".to_string(),
        PackMessage::Voiced {
            voice: PackMessageVoice::System,
            text: "{actor} returns to your side and takes up guard position.".to_string(),
            speaker: None,
            target: None,
        },
    );
    pack.messages.insert(
        "party.order_follow_assigned".to_string(),
        PackMessage::Voiced {
            voice: PackMessageVoice::System,
            text: "{actor} will follow you.".to_string(),
            speaker: None,
            target: None,
        },
    );
    pack.messages.insert(
        "party.order_follow_recalled".to_string(),
        PackMessage::Voiced {
            voice: PackMessageVoice::System,
            text: "{actor} returns to your side and falls in.".to_string(),
            speaker: None,
            target: None,
        },
    );
    pack.messages.insert(
        "party.order_patrol_assigned".to_string(),
        PackMessage::Voiced {
            voice: PackMessageVoice::System,
            text: "{actor} will patrol the area.".to_string(),
            speaker: None,
            target: None,
        },
    );
    pack
}

fn allied_party_state(pack: &cinder_core::content::types::ContentPack) -> WorldState {
    let mut state = WorldState::new(pack);
    state.set_stance(ACTOR_A_ID, ActorStance::Allied);
    state.set_stance(ACTOR_B_ID, ActorStance::Allied);
    state
}

#[test]
fn assigning_follow_overrides_guard_and_keeps_the_member_following() {
    let pack = party_order_pack();
    let mut state = allied_party_state(&pack);
    state.set_follows_player(ACTOR_A_ID, false);

    let output = apply_events(
        &mut state,
        &pack,
        &[TimestampedWorldEvent::now(WorldEvent::PartyOrderAssigned {
            actor_id: ACTOR_A_ID.to_string(),
            order: "follow".to_string(),
        })],
    );

    assert_eq!(
        state.party_order(&pack, ACTOR_A_ID),
        Some("follow".to_string())
    );
    assert!(state.follows_player(ACTOR_A_ID));
    assert!(output.lines.iter().any(|line| {
        line.kind == NarrativeLineKind::System && line.text == "Alex will follow you."
    }));
}

#[test]
fn assigning_guard_overrides_follow_with_system_feedback() {
    let pack = party_order_pack();
    let mut state = allied_party_state(&pack);

    let output = apply_events(
        &mut state,
        &pack,
        &[TimestampedWorldEvent::now(WorldEvent::PartyOrderAssigned {
            actor_id: ACTOR_B_ID.to_string(),
            order: "guard".to_string(),
        })],
    );

    assert_eq!(
        state.party_order(&pack, ACTOR_B_ID),
        Some("guard".to_string())
    );
    assert!(!state.follows_player(ACTOR_B_ID));
    assert!(output.lines.iter().any(|line| {
        line.kind == NarrativeLineKind::System && line.text == "Blair will guard you."
    }));
}

#[test]
fn assigning_patrol_detaches_follower_from_following_player() {
    let pack = party_order_pack();
    let mut state = allied_party_state(&pack);
    state.set_follows_player(ACTOR_A_ID, true);

    let output = apply_events(
        &mut state,
        &pack,
        &[TimestampedWorldEvent::now(WorldEvent::PartyOrderAssigned {
            actor_id: ACTOR_A_ID.to_string(),
            order: "patrol".to_string(),
        })],
    );

    assert_eq!(
        state.party_order(&pack, ACTOR_A_ID),
        Some("patrol".to_string())
    );
    assert!(!state.follows_player(ACTOR_A_ID));
    assert!(output.lines.iter().any(|line| {
        line.kind == NarrativeLineKind::System && line.text == "Alex will patrol the area."
    }));
}

#[test]
fn ordering_distant_follower_to_guard_recalls_them_to_player_room() {
    let pack = party_order_pack();
    let mut state = allied_party_state(&pack);
    // Put Blair in another room and give patrol order
    state
        .actors
        .actor_room_overrides
        .insert(ACTOR_B_ID.to_string(), "distant-room".to_string());
    state
        .relations
        .party_orders
        .insert(ACTOR_B_ID.to_string(), "patrol".to_string());
    state.set_follows_player(ACTOR_B_ID, false);

    assert_ne!(
        state.actor_room_id(ACTOR_B_ID, "distant-room"),
        state.current_room_id
    );

    let output = apply_events(
        &mut state,
        &pack,
        &[TimestampedWorldEvent::now(WorldEvent::PartyOrderAssigned {
            actor_id: ACTOR_B_ID.to_string(),
            order: "guard".to_string(),
        })],
    );

    // Blair should now be in the player's room, guarding (not following)
    assert_eq!(
        state.actor_room_id(ACTOR_B_ID, "distant-room"),
        state.current_room_id
    );
    assert_eq!(
        state.party_order(&pack, ACTOR_B_ID),
        Some("guard".to_string())
    );
    assert!(!state.follows_player(ACTOR_B_ID));
    assert!(output.lines.iter().any(|line| {
        line.kind == NarrativeLineKind::System
            && line.text == "Blair returns to your side and takes up guard position."
    }));
}

#[test]
fn ordering_distant_follower_to_follow_recalls_them_to_player_room() {
    let pack = party_order_pack();
    let mut state = allied_party_state(&pack);
    state
        .actors
        .actor_room_overrides
        .insert(ACTOR_B_ID.to_string(), "distant-room".to_string());
    state
        .relations
        .party_orders
        .insert(ACTOR_B_ID.to_string(), "patrol".to_string());
    state.set_follows_player(ACTOR_B_ID, false);

    let output = apply_events(
        &mut state,
        &pack,
        &[TimestampedWorldEvent::now(WorldEvent::PartyOrderAssigned {
            actor_id: ACTOR_B_ID.to_string(),
            order: "follow".to_string(),
        })],
    );

    assert_eq!(
        state.actor_room_id(ACTOR_B_ID, "distant-room"),
        state.current_room_id
    );
    assert_eq!(
        state.party_order(&pack, ACTOR_B_ID),
        Some("follow".to_string())
    );
    assert!(state.follows_player(ACTOR_B_ID));
    assert!(output.lines.iter().any(|line| {
        line.kind == NarrativeLineKind::System
            && line.text == "Blair returns to your side and falls in."
    }));
}

#[test]
fn ordering_distant_follower_to_patrol_does_not_recall_them() {
    let pack = party_order_pack();
    let mut state = allied_party_state(&pack);
    state
        .actors
        .actor_room_overrides
        .insert(ACTOR_B_ID.to_string(), "distant-room".to_string());
    state
        .relations
        .party_orders
        .insert(ACTOR_B_ID.to_string(), "guard".to_string());
    state.set_follows_player(ACTOR_B_ID, false);

    let output = apply_events(
        &mut state,
        &pack,
        &[TimestampedWorldEvent::now(WorldEvent::PartyOrderAssigned {
            actor_id: ACTOR_B_ID.to_string(),
            order: "patrol".to_string(),
        })],
    );

    // Blair remains in distant-room
    assert_eq!(
        state.actor_room_id(ACTOR_B_ID, "distant-room"),
        "distant-room"
    );
    assert_eq!(
        state.party_order(&pack, ACTOR_B_ID),
        Some("patrol".to_string())
    );
    assert!(!state.follows_player(ACTOR_B_ID));
    assert!(output.lines.iter().any(|line| {
        line.kind == NarrativeLineKind::System && line.text == "Blair will patrol the area."
    }));
}

#[test]
fn ordering_follower_to_deploy_assigns_deploy_order_and_sets_follows_player_false() {
    let mut pack = party_order_pack();
    pack.messages.insert(
        "party.order_deploy_assigned".to_string(),
        PackMessage::Voiced {
            voice: PackMessageVoice::System,
            text: "{actor} will deploy to {target}.".to_string(),
            speaker: None,
            target: None,
        },
    );
    let mut state = allied_party_state(&pack);
    let output = apply_events(
        &mut state,
        &pack,
        &[TimestampedWorldEvent::now(WorldEvent::PartyOrderAssigned {
            actor_id: ACTOR_B_ID.to_string(),
            order: "deploy courtyard_center".to_string(),
        })],
    );

    assert_eq!(
        state.party_order(&pack, ACTOR_B_ID),
        Some("deploy courtyard_center".to_string())
    );
    assert!(!state.follows_player(ACTOR_B_ID));
    assert!(output.lines.iter().any(|line| {
        line.kind == NarrativeLineKind::System
            && line.text == "Blair will deploy to courtyard_center."
    }));
}
