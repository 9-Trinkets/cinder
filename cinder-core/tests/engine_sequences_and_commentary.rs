//! Test tier: integration
//!
//! Synthetic engine integration tests for scripted sequences, transition
//! commentary, and zero-advance clock mode.

use cinder_core::content::types::{
    ActionDefinition, ActionPlayerCommand, ActorDefinition, Condition, ContentPack, MapDefinition,
    MapRoomDefinition, PackMessage, RoomDefinition, RoomExitDefinition, ScriptedLine,
    ScriptedSequence, SequencesDefinition, WorldEffect,
};
use cinder_core::engine::dialogue::ScriptedDialogueGenerator;
use cinder_core::engine::narrative::NarrativeLineKind;
use cinder_core::engine::runtime::CinderRuntime;
use cinder_core::engine::state::WorldState;
use cinder_core::engine::test_fixtures::{minimal_test_pack, rebuild_test_pack_indexes};
use std::collections::BTreeMap;
use std::sync::Arc;

fn sequence_pack() -> ContentPack {
    let mut pack = minimal_test_pack();
    pack.settings.combat.player_actor_id = "player".to_string();
    pack.settings.combat.health_stat_id = "stamina".to_string();
    pack.rooms = vec![
        RoomDefinition {
            id: "lounge".to_string(),
            title: "Lounge".to_string(),
            summary: "A quiet lounge.".to_string(),
            inspect_text: "A quiet lounge.".to_string(),
            exits: vec![RoomExitDefinition {
                room_id: "kitchen".to_string(),
                label: "Kitchen".to_string(),
                aliases: vec!["kitchen".to_string()],
                menu_label: None,
                when: Vec::new(),
            }],
            ..Default::default()
        },
        RoomDefinition {
            id: "kitchen".to_string(),
            title: "Kitchen".to_string(),
            summary: "A bright kitchen.".to_string(),
            inspect_text: "A bright kitchen.".to_string(),
            exits: vec![RoomExitDefinition {
                room_id: "lounge".to_string(),
                label: "Lounge".to_string(),
                aliases: vec!["lounge".to_string()],
                menu_label: None,
                when: Vec::new(),
            }],
            ..Default::default()
        },
    ];
    pack.maps = vec![
        MapDefinition {
            id: "area_one".to_string(),
            label: "Area One".to_string(),
            rooms: vec![MapRoomDefinition {
                room_id: "lounge".to_string(),
                x: 0.0,
                y: 0.0,
                has_stairs: None,
            }],
            ..Default::default()
        },
        MapDefinition {
            id: "area_two".to_string(),
            label: "Area Two".to_string(),
            rooms: vec![MapRoomDefinition {
                room_id: "kitchen".to_string(),
                x: 0.0,
                y: 0.0,
                has_stairs: None,
            }],
            ..Default::default()
        },
    ];
    pack.actors = vec![ActorDefinition {
        id: "player".to_string(),
        name: "Player".to_string(),
        room_id: "lounge".to_string(),
        initial_stats: BTreeMap::from([("stamina".to_string(), 20)]),
        ..Default::default()
    }];
    pack.actions.push(ActionDefinition {
        id: "wait".to_string(),
        command: "WAIT".to_string(),
        phrases: vec!["wait".to_string()],
        player_enabled: true,
        player_command: Some(ActionPlayerCommand {
            advances_time: true,
            ..Default::default()
        }),
        event_text: "A moment passes.".to_string(),
        ..Default::default()
    });
    pack.messages.insert(
        "area.enter_two".to_string(),
        PackMessage::Styled {
            kind: NarrativeLineKind::Channel,
            text: "Fallback entering Area Two.".to_string(),
            speaker: Some("Handler".to_string()),
            target: None,
        },
    );
    rebuild_test_pack_indexes(&mut pack);
    pack
}

#[test]
fn scripted_sequence_pauses_when_condition_breaks_and_fires_completion_effects() {
    let mut pack = sequence_pack();
    pack.sequences = SequencesDefinition {
        sequences: vec![ScriptedSequence {
            id: "countdown".to_string(),
            label: "Countdown".to_string(),
            when: vec![Condition::InRoom("lounge".to_string())],
            steps: vec![
                ScriptedLine::Narrate {
                    line: PackMessage::Narration("Three...".to_string()),
                },
                ScriptedLine::Narrate {
                    line: PackMessage::Narration("Boom!".to_string()),
                },
            ],
            completion_effects: vec![WorldEffect::SetStoryVar {
                key: "detonated".to_string(),
                value: "true".to_string(),
                messages: Vec::new(),
            }],
        }],
    };
    rebuild_test_pack_indexes(&mut pack);

    let mut state = WorldState::new(&pack);
    state.queue_scripted_sequence("countdown");
    let runtime = CinderRuntime::from_state(pack, state, false).unwrap();

    // Leaving lounge pauses countdown so it does not detonate even across advancing turns.
    runtime.run_turn("go kitchen").unwrap();
    runtime.run_turn("wait").unwrap();
    assert_eq!(
        runtime.export_state().unwrap().story_vars.get("detonated"),
        None
    );

    // Returning to lounge and advancing turns completes the sequence and fires completion_effects.
    runtime.run_turn("go lounge").unwrap();
    runtime.run_turn("wait").unwrap();
    runtime.run_turn("wait").unwrap();
    assert_eq!(
        runtime.export_state().unwrap().story_vars.get("detonated"),
        Some("true")
    );
}

#[test]
fn transition_commentary_and_zero_advance_clock_mode() {
    let mut pack = sequence_pack();
    pack.settings.tick_minutes_per_turn = 0;
    pack.hooks.insert(
        "player.moved".to_string(),
        serde_json::json!({
            "rule": "effect_table",
            "rule_config": {
                "cases_path": "rules",
                "next_on_match": "complete",
                "next_on_default": "complete",
                "default_payload_template": { "effects": [] }
            },
            "input_overlay": {
                "rules": [{
                    "conditions": [
                        { "path": "to_room_id", "operator": "equal", "value": "kitchen" },
                        { "path": "first_visit", "operator": "equal", "value": true }
                    ],
                    "payload_template": {
                        "kind": "narrate_message",
                        "key": "area.enter_two",
                        "generate_commentary": true
                    }
                }]
            }
        }),
    );
    rebuild_test_pack_indexes(&mut pack);

    let state = WorldState::new(&pack);
    let start_min = state.clock.current_time_minutes;
    let dialogue = Arc::new(
        ScriptedDialogueGenerator::new().with_transition_commentary_lines(
            "kitchen",
            vec![
                "Summary of Area One.".to_string(),
                "Welcome to Area Two.".to_string(),
            ],
        ),
    );
    let runtime = CinderRuntime::with_dialogue_generator(pack, state, dialogue).unwrap();

    let moved = runtime.run_turn("go kitchen").unwrap();
    assert!(
        moved.text().contains("Summary of Area One."),
        "{}",
        moved.text()
    );
    assert!(
        moved.text().contains("Welcome to Area Two."),
        "{}",
        moved.text()
    );

    let s = runtime.export_state().unwrap();
    assert_eq!(
        s.clock.current_time_minutes, start_min,
        "zero-advance clock stays stationary"
    );
    assert!(s.transition_summaries.contains_key("area_one"));
}
