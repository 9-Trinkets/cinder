//! Item consumption tests: generic `use`/`eat`/`drink` commands and hook effect reduction.

use super::super::common::*;
use super::item;
use cinder_core::content::types::{ActionDefinition, CommandEffect, ContentPack, PackMessage};
use cinder_core::engine::events::{TimestampedWorldEvent, WorldEvent};
use cinder_core::engine::reducer::apply_events;
use cinder_core::engine::runtime::CinderRuntime;
use cinder_core::engine::state::WorldState;

fn consumable_test_pack() -> ContentPack {
    let mut pack = reducer_test_pack();
    let mut flatbread = item(
        "date-flatbread",
        "date flatbread",
        "Warm roasted flatbread.",
    );
    flatbread.aliases = vec!["bread".to_string(), "flatbread".to_string()];
    flatbread.use_hook = "item.flatbread_used".to_string();
    let gear = item("brass-gear", "brass gear", "A heavy cog.");
    pack.items = vec![flatbread, gear];
    pack.actions.push(ActionDefinition {
        id: "use".to_string(),
        player_enabled: true,
        effects: vec![CommandEffect::UseItem],
        ..ActionDefinition::default()
    });
    pack.messages.insert(
        "item.consumed_use".to_string(),
        PackMessage::Narration("You eat the {label}.".to_string()),
    );
    pack.hooks.insert(
        "item.flatbread_used".to_string(),
        serde_json::json!({
            "rule": "effect_table",
            "rule_config": {
                "cases_path": "rules",
                "next_on_match": "complete",
                "next_on_default": "complete",
                "default_payload_template": { "effects": [] }
            },
            "input_overlay": {
                "rules": [
                    {
                        "conditions": [],
                        "payload_template": {
                            "kind": "adjust_actor_stat",
                            "actor_id": "$input.actor_id",
                            "stat": "stamina",
                            "delta": 4
                        }
                    }
                ]
            }
        }),
    );
    rebuild_test_pack_indexes(&mut pack);
    pack
}

#[test]
fn player_used_item_event_consumes_item_and_runs_hook() {
    let pack = consumable_test_pack();
    let player_id = pack.settings.combat.player_actor_id.clone();
    let mut state = WorldState::new(&pack);
    state
        .combat
        .actor_stats
        .entry(player_id.clone())
        .or_default()
        .insert("stamina".to_string(), 5);
    state.add_item("date-flatbread");

    let outcome = apply_events(
        &mut state,
        &pack,
        &[TimestampedWorldEvent::now(WorldEvent::PlayerUsedItem {
            item_id: "date-flatbread".to_string(),
        })],
    );

    assert_eq!(state.item_count("date-flatbread"), 0);
    assert_eq!(state.actor_stat(&player_id, "stamina"), 9);
    assert!(
        outcome
            .lines
            .iter()
            .any(|line| line.text.contains("date flatbread"))
    );
}

#[test]
fn player_can_eat_and_use_consumable_by_full_name_id_or_alias() {
    let pack = consumable_test_pack();
    let player_id = pack.settings.combat.player_actor_id.clone();
    let mut state = WorldState::new(&pack);
    state
        .combat
        .actor_stats
        .entry(player_id.clone())
        .or_default()
        .insert("stamina".to_string(), 4);
    state.add_item("date-flatbread");
    state.add_item("date-flatbread");
    state.add_item("date-flatbread");

    let runtime = CinderRuntime::from_state(pack, state, false).expect("runtime creates");

    let out1 = runtime.run_turn("eat date flatbread").expect("turn runs");
    assert!(
        out1.text().contains("date flatbread"),
        "got: {}",
        out1.text()
    );
    let s1 = runtime.export_state().unwrap();
    assert_eq!(s1.item_count("date-flatbread"), 2);
    assert_eq!(s1.actor_stat(&player_id, "stamina"), 8);

    let out2 = runtime.run_turn("use date-flatbread").expect("turn runs");
    assert!(
        out2.text().contains("date flatbread"),
        "got: {}",
        out2.text()
    );
    assert_eq!(
        runtime.export_state().unwrap().item_count("date-flatbread"),
        1
    );

    let out3 = runtime.run_turn("eat bread").expect("turn runs");
    assert!(
        out3.text().contains("date flatbread"),
        "got: {}",
        out3.text()
    );
    assert_eq!(
        runtime.export_state().unwrap().item_count("date-flatbread"),
        0
    );
}

#[test]
fn rejects_using_unheld_or_non_usable_item() {
    let pack = consumable_test_pack();
    let mut state = WorldState::new(&pack);
    state.add_item("brass-gear");

    let runtime = CinderRuntime::from_state(pack, state, false).expect("runtime creates");

    let out1 = runtime.run_turn("eat date flatbread").expect("turn runs");
    assert!(out1.text().contains("not carrying") || out1.text().contains("don't have"));

    let out2 = runtime.run_turn("use brass-gear").expect("turn runs");
    assert!(out2.text().contains("cannot use"));
}
