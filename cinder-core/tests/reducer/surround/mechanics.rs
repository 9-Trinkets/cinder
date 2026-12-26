use super::super::common::*;
use super::{REFUSAL, add_surround_target, surround_test_pack, trace_marker};
use cinder_core::content::types::{
    ActionDefinition, ActionItemCreation, ActorDefinition, CommandEffect, ItemDefinition,
    ItemStorageTarget, PackMessage, RoomDefinition, RoomExitDefinition,
};
use cinder_core::engine::events::{TimestampedWorldEvent, WorldEvent};
use cinder_core::engine::reducer::apply_events;
use cinder_core::engine::state::{ActorStance, WorldState};
use serde_json::json;

#[test]
fn conversion_narration_follows_the_flag_placement() {
    let mut pack = reducer_test_pack();
    pack.actions.push(ActionDefinition {
        id: "place-flag".to_string(),
        command: "place-flag".to_string(),
        effects: vec![CommandEffect::DropItem],
        item_id: "stone-marker".to_string(),
        event_text: "{actor_name} drives a stone marker into the ground.".to_string(),
        ..ActionDefinition::default()
    });
    pack.messages.insert(
        "conversion.encircled".to_string(),
        PackMessage::Narration("The {actor} turns toward you, no longer hostile.".to_string()),
    );
    pack.messages.insert(
        "conversion.encircled_follows".to_string(),
        PackMessage::Narration("The {actor} falls in behind you.".to_string()),
    );
    pack.actors.push(ActorDefinition {
        interactions: Vec::new(),
        id: "golem".to_string(),
        name: "dark golem".to_string(),
        room_id: LOUNGE_ID.to_string(),
        ..test_actor("golem", "dark golem", LOUNGE_ID)
    });
    pack.hooks.insert(
        "actor.surrounded".to_string(),
        effect_hook(vec![json!({
            "kind": "convert_actor_to_ally",
            "actor_id": "$input.actor_id",
            "follows_player": true,
            "messages": ["conversion.encircled", "conversion.encircled_follows"],
        })]),
    );
    rebuild_test_pack_indexes(&mut pack);

    let mut state = WorldState::new(&pack);
    state.current_room_id = LOUNGE_ID.to_string();
    state.add_item("stone-marker");
    state.add_item_to_storage("stone-marker", ItemStorageTarget::CurrentRoom, KITCHEN_ID);

    let lines = drive_actor_command(
        &mut state,
        &pack,
        "place-flag",
        ActorCommandInput {
            actor_id: ACTOR_A_ID,
            actor_name: ACTOR_A_NAME,
            room_id: LOUNGE_ID,
            ..ActorCommandInput::default()
        },
    )
    .lines;

    let placed_at = lines
        .iter()
        .position(|line| line.text.contains("drives a stone marker"))
        .expect("flag placement narration present");
    let conversion_at = lines
        .iter()
        .position(|line| line.text.contains("turns toward you"))
        .expect("conversion narration present");
    assert!(
        placed_at < conversion_at,
        "flag placement must precede the conversion, got {lines:?}"
    );
}

#[test]
fn creating_an_item_in_a_room_can_complete_a_surround() {
    let mut pack = reducer_test_pack();
    pack.actions.push(ActionDefinition {
        id: "trace".to_string(),
        command: "trace".to_string(),
        item_creation: Some(ActionItemCreation {
            creates_item: "marker".to_string(),
            storage: ItemStorageTarget::CurrentRoom,
            ..ActionItemCreation::default()
        }),
        event_text: "{actor_name} draws chalk across the floor.".to_string(),
        ..ActionDefinition::default()
    });
    pack.messages.insert(
        "conversion.encircled".to_string(),
        PackMessage::Narration("The {actor} turns toward you, no longer hostile.".to_string()),
    );
    pack.actors.push(ActorDefinition {
        interactions: Vec::new(),
        id: "golem".to_string(),
        name: "dark golem".to_string(),
        room_id: LOUNGE_ID.to_string(),
        ..test_actor("golem", "dark golem", LOUNGE_ID)
    });
    pack.hooks.insert(
        "actor.surrounded".to_string(),
        effect_hook(vec![json!({
            "kind": "convert_actor_to_ally",
            "actor_id": "$input.actor_id",
            "follows_player": true,
            "messages": ["conversion.encircled"],
        })]),
    );
    rebuild_test_pack_indexes(&mut pack);

    let mut state = WorldState::new(&pack);
    state.current_room_id = KITCHEN_ID.to_string();

    let lines = drive_actor_command(
        &mut state,
        &pack,
        "trace",
        ActorCommandInput {
            actor_id: ACTOR_A_ID,
            actor_name: ACTOR_A_NAME,
            room_id: KITCHEN_ID,
            ..ActorCommandInput::default()
        },
    )
    .lines;

    assert!(state.has_item_in_storage("marker", ItemStorageTarget::CurrentRoom, KITCHEN_ID));
    assert_eq!(state.stance("golem"), ActorStance::Allied);
    assert!(
        state.actor_is_in_room(&pack, "golem", KITCHEN_ID),
        "a converted golem must be drawn into the room the ring was drawn in"
    );
    assert!(
        lines
            .iter()
            .any(|line| line.text.contains("turns toward you")),
        "got: {lines:?}"
    );
}

#[test]
fn surrounding_with_unmatched_item_does_not_refuse_or_consume_items() {
    let mut pack = surround_test_pack();
    add_surround_target(&mut pack, "elf-pawn", 3, 3);
    pack.hooks.insert(
        "actor.surrounded".to_string(),
        json!({
            "rule": "effect_table",
            "rule_config": {
                "cases_path": "rules",
                "next_on_match": "complete",
                "next_on_default": "complete",
                "default_payload_template": {
                    "effects": []
                }
            },
            "input_overlay": {
                "rules": [
                    {
                        "conditions": [
                            {
                                "path": "item_id",
                                "operator": "equal",
                                "value": "specific-marker"
                            }
                        ],
                        "payload_template": {
                            "kind": "convert_actor_to_ally",
                            "actor_id": "$input.actor_id",
                            "follows_player": true,
                            "messages": ["conversion.encircled"]
                        }
                    }
                ]
            }
        }),
    );
    let mut state = WorldState::new(&pack);
    state.current_room_id = KITCHEN_ID.to_string();

    let output = trace_marker(&mut state, &pack);

    assert_ne!(state.stance("elf-pawn"), ActorStance::Allied);
    assert!(
        !output.lines.iter().any(|line| line.text.contains(REFUSAL)),
        "unmatched item must not trigger surround refusal"
    );
    assert!(
        state.has_item_in_storage("marker", ItemStorageTarget::CurrentRoom, KITCHEN_ID),
        "unmatched item must remain in storage and not be consumed"
    );
}

#[test]
fn surround_removes_all_surrounding_sigils_on_success() {
    let mut pack = surround_test_pack();
    pack.items.push(ItemDefinition {
        id: "charm-sigil".to_string(),
        label: "charm sigil".to_string(),
        description: "A chalk ring.".to_string(),
        trace_mark: true,
        consumed_on_surround_conversion: true,
        ..ItemDefinition::default()
    });
    pack.actions.push(ActionDefinition {
        id: "trace-charm".to_string(),
        command: "trace-charm".to_string(),
        item_creation: Some(ActionItemCreation {
            creates_item: "charm-sigil".to_string(),
            storage: ItemStorageTarget::CurrentRoom,
            ..ActionItemCreation::default()
        }),
        event_text: "{actor_name} draws chalk across the floor.".to_string(),
        ..ActionDefinition::default()
    });
    pack.rooms.push(RoomDefinition {
        items: Default::default(),
        id: "center".to_string(),
        title: "Center".to_string(),
        summary: String::new(),
        inspect_text: String::new(),
        features: vec![],
        exits: ["north", "south", "east"]
            .into_iter()
            .map(|r| RoomExitDefinition {
                room_id: r.to_string(),
                label: r.to_string(),
                aliases: vec![],
                menu_label: None,
                when: Vec::new(),
            })
            .collect(),
        descriptions: vec![],
        floor: None,
        overlook: false,
        safe: false,
    });
    for r in ["north", "south", "east"] {
        pack.rooms.push(RoomDefinition {
            items: Default::default(),
            id: r.to_string(),
            title: r.to_string(),
            summary: String::new(),
            inspect_text: String::new(),
            features: vec![],
            exits: vec![RoomExitDefinition {
                room_id: "center".to_string(),
                label: "Center".to_string(),
                aliases: vec![],
                menu_label: None,
                when: Vec::new(),
            }],
            descriptions: vec![],
            floor: None,
            overlook: false,
            safe: false,
        });
    }

    let mut mob = test_actor("mob", "mob", "center");
    mob.initial_stats.insert("intelligence".to_string(), 1);
    mob.level = 1;
    pack.actors.push(mob);
    rebuild_test_pack_indexes(&mut pack);

    let mut state = WorldState::new(&pack);
    state.current_room_id = "east".to_string();
    state.add_item_to_storage("charm-sigil", ItemStorageTarget::CurrentRoom, "north");
    state.add_item_to_storage("charm-sigil", ItemStorageTarget::CurrentRoom, "south");

    let output = drive_actor_command(
        &mut state,
        &pack,
        "trace-charm",
        ActorCommandInput {
            actor_id: ACTOR_A_ID,
            actor_name: ACTOR_A_NAME,
            room_id: "east",
            ..ActorCommandInput::default()
        },
    );

    assert_eq!(state.stance("mob"), ActorStance::Allied);
    assert!(
        output
            .lines
            .iter()
            .any(|l| l.text.contains("turns toward you"))
    );
    for room in ["north", "south", "east"] {
        assert!(!state.has_item_in_storage("charm-sigil", ItemStorageTarget::CurrentRoom, room));
    }
}

#[test]
fn surround_converts_all_mobs_in_the_surrounded_room() {
    let mut pack = surround_test_pack();
    add_surround_target(&mut pack, "mob-1", 1, 1);
    add_surround_target(&mut pack, "mob-2", 1, 1);
    add_surround_target(&mut pack, "mob-3", 2, 1);
    let mut state = WorldState::new(&pack);
    state.current_room_id = KITCHEN_ID.to_string();

    let output = trace_marker(&mut state, &pack);

    for id in ["mob-1", "mob-2", "mob-3"] {
        assert_eq!(state.stance(id), ActorStance::Allied);
        assert!(state.actor_is_in_room(&pack, id, KITCHEN_ID));
    }
    assert!(!output.lines.iter().any(|l| l.text.contains(REFUSAL)));
}

#[test]
fn enemy_walking_into_a_completed_ring_is_converted() {
    let mut pack = surround_test_pack();
    let mut golem = test_actor("golem", "dark golem", KITCHEN_ID);
    golem.initial_stats.insert("intelligence".to_string(), 1);
    pack.actors.push(golem);
    rebuild_test_pack_indexes(&mut pack);

    let mut state = WorldState::new(&pack);
    state.current_room_id = KITCHEN_ID.to_string();
    state.add_item_to_storage("marker", ItemStorageTarget::CurrentRoom, KITCHEN_ID);

    assert_ne!(state.stance("golem"), ActorStance::Allied);

    let output = apply_events(
        &mut state,
        &pack,
        &[TimestampedWorldEvent::now(WorldEvent::ActorMoved {
            actor_id: "golem".to_string(),
            from_room_id: KITCHEN_ID.to_string(),
            to_room_id: LOUNGE_ID.to_string(),
        })],
    );

    assert_eq!(state.stance("golem"), ActorStance::Allied);
    assert!(
        output
            .lines
            .iter()
            .any(|line| line.text.contains("turns toward you")),
        "conversion narration missing, got: {:?}",
        output.lines
    );
}
