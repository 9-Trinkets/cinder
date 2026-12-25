//! Runtime item transfer tests (player `give` command & NPC `[GIVE: ...]` dialogue tag).

use super::common::*;
use cinder_core::content::types::{
    ActionDefinition, ActionPlayerCommand, ActionPlayerInput, CommandOutcomeMode, ContentPack,
    ItemDefinition, PackMessage, PlayerCommandTargetMode,
};
use cinder_core::engine::dialogue::ScriptedDialogueGenerator;
use cinder_core::engine::runtime::CinderRuntime;
use cinder_core::engine::state::{ActorStance, WorldState};
use std::sync::Arc;

fn give_runtime_pack() -> ContentPack {
    let mut pack = reducer_test_pack();
    pack.settings.equipment_slots = ["chest".to_string()].into_iter().collect();
    pack.items.extend([
        ItemDefinition {
            id: "brass-gear".to_string(),
            label: "brass gear".to_string(),
            ..Default::default()
        },
        ItemDefinition {
            id: "leaf-plate".to_string(),
            label: "leaf plate".to_string(),
            equip_slots: vec!["chest".to_string()],
            ..Default::default()
        },
        ItemDefinition {
            id: "date-flatbread".to_string(),
            label: "date flatbread".to_string(),
            ..Default::default()
        },
    ]);
    pack.actions.extend([
        ActionDefinition {
            id: "give".to_string(),
            player_enabled: true,
            ..Default::default()
        },
        ActionDefinition {
            id: "speak".to_string(),
            command: "SPEAK".to_string(),
            phrases: vec!["talk to".to_string()],
            player_enabled: true,
            outcome_mode: CommandOutcomeMode::Dialogue,
            player_command: Some(ActionPlayerCommand {
                target_mode: PlayerCommandTargetMode::ActorReference,
                input: Some(ActionPlayerInput {
                    required: true,
                    ..Default::default()
                }),
                ..Default::default()
            }),
            ..Default::default()
        },
    ]);
    pack.messages.insert(
        "item.given_to_actor".to_string(),
        PackMessage::Narration("You hand the {label} to {actor}.".to_string()),
    );
    pack.messages.insert(
        "item.received_from_actor".to_string(),
        PackMessage::Narration("{actor} gives you the {label}.".to_string()),
    );
    pack.messages.insert(
        "item.cannot_give_equipped".to_string(),
        PackMessage::Narration("Unequip the {label} before giving it away.".to_string()),
    );
    rebuild_test_pack_indexes(&mut pack);
    pack
}

#[test]
fn runtime_give_command_gives_item_to_companion() {
    let pack = give_runtime_pack();
    let mut state = WorldState::new(&pack);
    state.add_item("brass-gear");
    state.set_stance("blair", ActorStance::Allied);
    state.set_follows_player("blair", true);

    let dialogue = Arc::new(ScriptedDialogueGenerator::new());
    let runtime = CinderRuntime::with_dialogue_generator(pack, state, dialogue).unwrap();

    let outcome = runtime.run_turn("give Brass Gear to Blair").unwrap();
    assert!(outcome.text().contains("Blair"), "got: {}", outcome.text());
    let s = runtime.export_state().unwrap();
    assert_eq!(s.actor_item_count("blair", "brass-gear"), 1);
    assert!(!s.has_item("brass-gear"));
}

#[test]
fn npc_dialogue_gifts_item_to_player_during_conversation() {
    let pack = give_runtime_pack();
    let mut state = WorldState::new(&pack);
    state.actor_add_item("blair", "date-flatbread");
    state.actor_add_item("blair", "date-flatbread");

    let dialogue = Arc::new(ScriptedDialogueGenerator::new().with_reply(
        "blair",
        "Here, take this flatbread; you'll need it. [GIVE: date-flatbread]",
    ));
    let runtime = CinderRuntime::with_dialogue_generator(pack, state, dialogue.clone()).unwrap();

    let outcome = runtime.run_turn("talk to blair").unwrap();
    assert!(
        outcome
            .text()
            .contains("Here, take this flatbread; you'll need it.")
    );
    assert!(!outcome.text().contains("[GIVE"));
    assert!(
        outcome
            .text()
            .contains("Blair gives you the date flatbread.")
    );

    let s = runtime.export_state().unwrap();
    assert_eq!(s.actor_item_count("blair", "date-flatbread"), 1);
    assert_eq!(s.item_count("date-flatbread"), 1);

    let requests = dialogue.request_log().lock().unwrap().clone();
    let blair_req = requests.iter().find(|r| r.actor_id == "blair").unwrap();
    assert!(
        blair_req
            .response_notes
            .iter()
            .any(|n| n.contains("date-flatbread") && n.contains("[GIVE: <item_id>]")),
        "notes: {:?}",
        blair_req.response_notes
    );
}

#[test]
fn runtime_give_duplicate_held_item_auto_equips_on_companion_and_keeps_player_gear() {
    let pack = give_runtime_pack();
    let mut state = WorldState::new(&pack);
    state
        .inventory
        .equipment
        .insert("chest".to_string(), "leaf-plate".to_string());
    state.add_item("leaf-plate");
    state.set_stance("blair", ActorStance::Allied);
    state.set_follows_player("blair", true);

    let dialogue = Arc::new(ScriptedDialogueGenerator::new());
    let runtime = CinderRuntime::with_dialogue_generator(pack, state, dialogue).unwrap();

    let outcome = runtime.run_turn("give leaf plate to Blair").unwrap();
    assert!(outcome.text().contains("Blair"), "got: {}", outcome.text());
    let s = runtime.export_state().unwrap();
    assert_eq!(s.actor_equipped_item("blair", "chest"), Some("leaf-plate"));
    assert_eq!(s.equipped_item("chest"), Some("leaf-plate"));
    assert!(!s.has_item("leaf-plate"));
}

#[test]
fn runtime_give_only_equipped_item_rejects_with_unequip_prompt() {
    let pack = give_runtime_pack();
    let mut state = WorldState::new(&pack);
    state
        .inventory
        .equipment
        .insert("chest".to_string(), "leaf-plate".to_string());
    state.set_stance("blair", ActorStance::Allied);
    state.set_follows_player("blair", true);

    let dialogue = Arc::new(ScriptedDialogueGenerator::new());
    let runtime = CinderRuntime::with_dialogue_generator(pack, state, dialogue).unwrap();

    let outcome = runtime.run_turn("give leaf plate to Blair").unwrap();
    assert!(
        outcome.text().to_lowercase().contains("unequip"),
        "got: {}",
        outcome.text()
    );
    let s = runtime.export_state().unwrap();
    assert_eq!(s.equipped_item("chest"), Some("leaf-plate"));
    assert_eq!(s.actor_equipped_item("blair", "chest"), None);
}
