//! Test tier: integration
//!
//! Verifies that separate NPC conversations receive the same canonical facts
//! for shared items, recurring dungeon features, and discovered floors.

use cinder_core::content::loader::load_named_pack;
use cinder_core::engine::dialogue::{ScriptedDialogueGenerator, SynapseDialogueGenerator};
use cinder_core::engine::dungeon::{
    DungeonFloorRequest, WorldFactKind, WorldFactUpdate, WorldFactVisibility, build_floor_skeleton,
    fallback_floor_spec,
};
use cinder_core::engine::generation::collect;
use cinder_core::engine::neuron::load_workflow;
use cinder_core::engine::runtime::CinderRuntime;
use cinder_core::engine::state::WorldState;
use cinder_core::engine::workflows::cinder_npc_tick_workflow_path;
use std::sync::Arc;

#[test]
fn actor_dialogue_records_a_failed_generation_in_a_non_dungeon_pack() {
    let pack = load_named_pack("ella", Some("en")).unwrap();
    let mut state = WorldState::new(&pack);
    state.current_room_id = "kitchen".into();
    // This workflow has no actor_dialogue role, so the real provider path fails locally.
    let workflow = load_workflow(&cinder_npc_tick_workflow_path()).unwrap();
    assert!(workflow.role("actor_dialogue").is_none());
    let dialogue = Arc::new(SynapseDialogueGenerator::new(workflow).unwrap());
    let runtime = CinderRuntime::with_dialogue_generator(pack, state, dialogue).unwrap();
    let (_, attempts) = collect(|| runtime.run_turn("talk to dad How are you?").unwrap());
    assert_eq!(attempts.len(), 1);
    assert_eq!(attempts[0].operation.code(), "dialogue");
    assert_eq!(attempts[0].failure.unwrap().reason, "dialogue.missing_role");
}

#[test]
fn different_npcs_receive_the_same_magic_stone_fact() {
    let pack = load_named_pack("lyra", Some("en")).expect("load lyra pack");
    let state = WorldState::new(&pack);
    let dialogue = Arc::new(
        ScriptedDialogueGenerator::default()
            .with_reply("elda", "The Guild knows their worth.")
            .with_reply("maren", "I appraise them here."),
    );
    let log = dialogue.request_log();
    let runtime =
        CinderRuntime::with_dialogue_generator(pack, state, dialogue).expect("boot runtime");

    runtime
        .run_turn("talk to elda What does a Magic Stone do?")
        .unwrap();
    runtime.run_turn("go west").unwrap();
    runtime
        .run_turn("talk to maren What does a Magic Stone do?")
        .unwrap();

    let logged = log.lock().unwrap();
    assert_eq!(logged.len(), 2);
    assert_eq!(logged[0].canonical_facts, logged[1].canonical_facts);
    assert!(
        logged[0]
            .canonical_facts
            .iter()
            .any(|fact| fact.contains("Guild appraisers exchange these for Gold at full value"))
    );
}

#[test]
fn discovered_floor_and_recurring_feature_facts_are_consistent_across_npcs() {
    let pack = load_named_pack("lyra", Some("en")).expect("load lyra pack");
    let skeleton = build_floor_skeleton(1, 1);
    let dungeon = pack.settings.dungeon.as_ref().expect("dungeon settings");
    let request = DungeonFloorRequest::from_skeleton(&skeleton, 1, "en", "Lyra", Vec::new())
        .with_fallback_content(
            dungeon.fallback_themes.clone(),
            dungeon.fallback_aid_choice.clone(),
        );
    let floor_spec = fallback_floor_spec(&request).expect("test floor");
    let state = WorldState::new(&pack);
    let mut runtime = CinderRuntime::with_dialogue_generator(
        pack,
        state,
        Arc::new(ScriptedDialogueGenerator::default().with_dungeon_floor(1, floor_spec)),
    )
    .expect("boot runtime");

    runtime.run_turn("go dungeon_gate").unwrap();
    runtime.run_turn("do descent_gate:descend_floor_1").unwrap();
    runtime.generate_pending_floor().unwrap();

    let mut state = runtime.export_state().unwrap();
    let floor = state.generated_world.floors.get(&1).unwrap().clone();
    state.current_room_id = "guild_hall".to_string();
    let dialogue = Arc::new(
        ScriptedDialogueGenerator::default()
            .with_reply("elda", "The reports agree.")
            .with_reply("maren", "That matches the Guild ledger."),
    );
    let log = dialogue.request_log();
    let runtime =
        CinderRuntime::with_dialogue_generator(runtime.content().clone(), state, dialogue)
            .expect("resume runtime");

    let question = "What was Floor 1 like, and how do its Magic Springs and Treasure Chests work?";
    let elda_question = format!("talk to elda {question}");
    runtime.run_turn(&elda_question).unwrap();
    runtime.run_turn("go west").unwrap();
    let maren_question = format!("talk to maren {question}");
    runtime.run_turn(&maren_question).unwrap();

    let logged = log.lock().unwrap();
    assert_eq!(logged.len(), 2);
    assert_eq!(logged[0].canonical_facts, logged[1].canonical_facts);
    let facts = logged[0].canonical_facts.join("\n");
    assert!(facts.contains(&floor.title));
    assert!(facts.contains(&floor.biome));
    assert!(facts.contains("completely restores a delver's health and mana"));
    assert!(facts.contains("remains open and its treasure remains claimed"));
}

#[test]
fn public_gm_facts_ground_all_npcs_without_exposing_hidden_lore() {
    let pack = load_named_pack("lyra", Some("en")).expect("load lyra pack");
    let mut state = WorldState::new(&pack);
    state.generated_world.chronicle.record_fact(
        2,
        WorldFactUpdate {
            id: "moon_moths".to_string(),
            topics: vec!["Moon Moths".to_string()],
            statement: "Moon Moths carry memories in the silver dust of their wings.".to_string(),
            kind: WorldFactKind::Species,
            visibility: WorldFactVisibility::Public,
        },
    );
    state.generated_world.chronicle.record_fact(
        2,
        WorldFactUpdate {
            id: "moon_moth_origin".to_string(),
            topics: vec!["Moon Moths".to_string()],
            statement: "The first Moon Moth was shaped from a forgotten goddess's final dream."
                .to_string(),
            kind: WorldFactKind::Mythology,
            visibility: WorldFactVisibility::GmOnly,
        },
    );
    let dialogue = Arc::new(
        ScriptedDialogueGenerator::default()
            .with_reply("elda", "Their silver dust is well documented.")
            .with_reply("maren", "Collectors prize the dust."),
    );
    let log = dialogue.request_log();
    let runtime =
        CinderRuntime::with_dialogue_generator(pack, state, dialogue).expect("boot runtime");

    runtime
        .run_turn("talk to elda What are Moon Moths?")
        .unwrap();
    runtime.run_turn("go west").unwrap();
    runtime
        .run_turn("talk to maren What are Moon Moths?")
        .unwrap();

    let logged = log.lock().unwrap();
    assert_eq!(logged[0].canonical_facts, logged[1].canonical_facts);
    let facts = logged[0].canonical_facts.join("\n");
    assert!(facts.contains("carry memories in the silver dust"));
    assert!(!facts.contains("forgotten goddess"));
}
