//! Test tier: integration

#[path = "reactive_arc_fixtures/mod.rs"]
mod fixtures;

use cinder_core::content::types::{ActorCapability, DungeonGenerationConfig};
use cinder_core::engine::dungeon::{
    DesignDeskRole, DungeonFloorRequest, QuestObjective, QuestStatus, build_floor_skeleton,
    run_design_desk_pipeline,
};
use cinder_core::engine::runtime::CinderRuntime;
use fixtures::{ReactiveDialogue, Scenario, descend, interact_feature, load_lyra_pack};
use serde_json::json;
use std::collections::BTreeSet;
use std::sync::{Arc, Mutex};

#[test]
fn reactive_story_thread_unlocks_mapped_hidden_chamber_without_deadlocking_on_skipped_quests() {
    let pack = load_lyra_pack();
    let dialogue = Arc::new(ReactiveDialogue::new(Scenario::HiddenChamber));
    let mut runtime =
        CinderRuntime::new_game_with_dialogue_generator(pack, dialogue.clone(), 7).unwrap();

    descend(&mut runtime, &dialogue, 1);
    let q1_id = runtime
        .export_state()
        .unwrap()
        .generated_world
        .quests
        .iter()
        .find(|q| q.title == "Floodgate Brass Marks")
        .unwrap()
        .id
        .clone();
    let site1_id = format!("quest_site_{q1_id}_1");
    let study1 = interact_feature(&mut runtime, &dialogue, 1, &site1_id);
    assert!(
        study1
            .lines
            .iter()
            .any(|l| l.text.contains("sealed bell vault below"))
    );
    let world_after_f1 = runtime.export_state().unwrap().generated_world;
    let mystery_f1 = world_after_f1
        .chronicle
        .arcs
        .iter()
        .find(|a| a.id == "arc_mystery")
        .unwrap();
    assert_eq!(mystery_f1.stage, "investigated");

    // Floor 2 has an uncompleted quest — skipping it MUST NOT stall Floor 3 or arc_mystery.
    descend(&mut runtime, &dialogue, 2);
    descend(&mut runtime, &dialogue, 3);

    let state_f3 = runtime.export_state().unwrap();
    let q3 = state_f3
        .generated_world
        .quests
        .iter()
        .find(|q| q.title == "The Foundry Threshold")
        .unwrap()
        .clone();
    assert_eq!(q3.follows_quest_id.as_deref(), Some(q1_id.as_str()));
    assert_eq!(q3.chain_step, Some(2));

    let floor3 = state_f3.generated_world.floors.get(&3).unwrap();
    let chamber_id = format!("{}_chamber", q3.id);
    assert!(floor3.rooms.iter().any(|r| r.id == chamber_id));
    let map_coords: BTreeSet<(i32, i32)> = floor3
        .map
        .rooms
        .iter()
        .map(|r| (r.x.round() as i32, r.y.round() as i32))
        .collect();
    assert!(floor3.map.rooms.iter().any(|r| r.room_id == chamber_id));
    assert_eq!(map_coords.len(), floor3.map.rooms.len());

    let site3_id = format!("quest_site_{}_1", q3.id);
    let outcome = interact_feature(&mut runtime, &dialogue, 3, &site3_id);
    assert!(
        outcome
            .lines
            .iter()
            .any(|l| l.text.contains("releases the counterweight"))
    );
    assert!(
        outcome
            .lines
            .iter()
            .any(|l| l.text.contains("Counterweights groan"))
    );
    assert!(
        outcome
            .lines
            .iter()
            .any(|l| l.text.contains("Drowned Bell Chamber"))
    );

    let moved = runtime.run_turn("go Drowned Bell Chamber").unwrap();
    assert!(moved.lines.iter().any(|l| {
        l.text
            .contains("warn delvers before the lower shafts flooded")
    }));
    let final_state = runtime.export_state().unwrap();
    let artifact_id = format!("{}_artifact", q3.id);
    assert!(
        final_state
            .loose_room_items(&chamber_id)
            .iter()
            .any(|(id, _)| id == &artifact_id)
    );
    let resolved_arc = final_state
        .generated_world
        .chronicle
        .arcs
        .iter()
        .find(|a| a.id == "arc_mystery")
        .unwrap();
    assert_eq!(resolved_arc.stage, "resolved");
    assert!(
        resolved_arc
            .resolution
            .as_deref()
            .is_some_and(|r| r.contains("Drowned Bell Chamber"))
    );
}

#[test]
fn reactive_rescue_climax_seeds_corpse_plays_revival_speech_and_resolves_arc() {
    let pack = load_lyra_pack();
    let dialogue = Arc::new(ReactiveDialogue::new(Scenario::Rescue));
    let mut runtime =
        CinderRuntime::new_game_with_dialogue_generator(pack, dialogue.clone(), 11).unwrap();
    descend(&mut runtime, &dialogue, 1);

    let reqs = dialogue.seen_requests.lock().unwrap();
    assert!(reqs[0].can_revive_delvers);
    assert!(!reqs[0].rescue_profiles.is_empty());
    drop(reqs);

    let state = runtime.export_state().unwrap();
    let (corpse_id, record) = state
        .generated_world
        .fallen_delvers
        .iter()
        .next()
        .expect("fallen delver seeded on Floor 1");
    assert_eq!(record.actor_name, "Neral");
    let corpse_id = corpse_id.clone();
    let actor_id = record.actor_id.clone();

    let reviver = runtime
        .content()
        .actors
        .iter()
        .find(|a| a.has_capability(ActorCapability::Reviver))
        .unwrap()
        .clone();
    let mut state = runtime.export_state().unwrap();
    state.add_item(&corpse_id);
    state.current_room_id = reviver.room_id.clone();
    let runtime =
        CinderRuntime::with_dialogue_generator(runtime.content().clone(), state, dialogue.clone())
            .unwrap();
    let outcome = runtime
        .run_turn(&format!("do {}:revive_{actor_id}", reviver.id))
        .unwrap();
    assert!(
        outcome
            .lines
            .iter()
            .any(|l| l.text.contains("service stair runs beneath it"))
    );
    assert!(
        outcome
            .lines
            .iter()
            .any(|l| l.text.contains("Neral sketches the service stair"))
    );

    let final_state = runtime.export_state().unwrap();
    assert!(
        final_state
            .generated_world
            .quests
            .iter()
            .any(|q| q.title == "Bring Arven Home" && q.status == QuestStatus::Completed)
    );
    let arc = final_state
        .generated_world
        .chronicle
        .arcs
        .iter()
        .find(|a| a.id == "arc_personal")
        .unwrap();
    assert_eq!(arc.stage, "resolved");
    assert!(
        arc.resolution
            .as_deref()
            .is_some_and(|r| r.contains("Revived Neral"))
    );
}

#[test]
fn reactive_delivery_climax_passes_warning_context_to_surface_resident_and_resolves_arc() {
    let pack = load_lyra_pack();
    let dialogue = Arc::new(ReactiveDialogue::new(Scenario::WarningDelivery));
    let mut runtime =
        CinderRuntime::new_game_with_dialogue_generator(pack, dialogue.clone(), 19).unwrap();
    descend(&mut runtime, &dialogue, 1);

    let state = runtime.export_state().unwrap();
    let quest = state
        .generated_world
        .quests
        .iter()
        .find(|q| q.title == "Seal Warning Dispatch")
        .unwrap()
        .clone();
    let QuestObjective::DeliverParcel {
        parcel_item_id,
        destination: Some(dest),
        ..
    } = &quest.objective
    else {
        panic!("expected DeliverParcel with destination");
    };
    let dest_room = runtime
        .content()
        .actor(&dest.actor_id)
        .unwrap()
        .room_id
        .clone();

    let mut state = runtime.export_state().unwrap();
    state.add_item(parcel_item_id);
    state.current_room_id = dest_room;
    let runtime =
        CinderRuntime::with_dialogue_generator(runtime.content().clone(), state, dialogue.clone())
            .unwrap();
    let outcome = runtime
        .run_turn(&format!("do {}:deliver_quest_{}", dest.actor_id, quest.id))
        .unwrap();
    assert!(
        outcome
            .lines
            .iter()
            .any(|l| l.text.contains("flags the lower supply routes"))
    );

    let final_state = runtime.export_state().unwrap();
    let dialogue_inputs = dialogue.seen_dialogue.lock().unwrap();
    assert!(
        dialogue_inputs
            .iter()
            .any(|note| note.contains("lower sluices are failing")
                && note.contains("Corroded sluice pins")),
        "expected surface resident reaction to receive delivery note and lore, got: {dialogue_inputs:?}"
    );
    let arc = final_state
        .generated_world
        .chronicle
        .arcs
        .iter()
        .find(|a| a.id == "arc_faction")
        .unwrap();
    assert_eq!(arc.stage, "resolved");
}

#[test]
fn design_desk_propagates_story_focus_and_guarantees_climax_quest_slot() {
    let skeleton = build_floor_skeleton(3, 5);
    let mut config = DungeonGenerationConfig::default();
    config.quest_count_weights = [1, 0, 0];
    let request = DungeonFloorRequest::from_skeleton(&skeleton, 3, "en", "Lyra", vec![])
        .with_generation_config(config, 99)
        .with_climax_capabilities(true, vec!["delver_spellblade".into()], vec![]);

    let seen_storyteller_prompt = Mutex::new(String::new());
    let seen_env_prompt = Mutex::new(String::new());
    let spec = run_design_desk_pipeline(&request, &|role, prompt, _sys| match role {
        DesignDeskRole::LeadDesigner => Ok(json!({
            "title": "Drowned Foundry",
            "biome": "flooded bronze vault",
            "summary": "Submerged bells hum behind rusted sluices.",
            "story_focus": {
                "arc_id": "arc_mystery",
                "beat_goal": "Unseal the drowned bell chamber.",
                "is_climax": true
            }
        })
        .to_string()),
        DesignDeskRole::EnvironmentDesigner => {
            *seen_env_prompt.lock().unwrap() = prompt;
            let rooms: Vec<_> = request
                .rooms
                .iter()
                .map(|r| {
                    json!({
                        "slot_id": r.slot_id,
                        "title": format!("Hall {}", r.slot_id),
                        "summary": "Damp bronze masonry.",
                        "inspect_text": "Salt crusts the bronze seams."
                    })
                })
                .collect();
            Ok(json!({"rooms": rooms}).to_string())
        }
        DesignDeskRole::EncounterDesigner => Ok(json!({
            "monsters": [],
            "guardian": {
                "name": "Sluice Warden",
                "inspect_text": "An iron automaton.",
                "relic_name": "Bronze Keyring",
                "relic_inspect": "Heavy bronze rings."
            }
        })
        .to_string()),
        DesignDeskRole::CharacterWriter => Ok(json!({
            "name": "Vess",
            "inspect_text": "A lantern-bearing scout.",
            "greeting": "Watch the sluice gates."
        })
        .to_string()),
        DesignDeskRole::QuestDesigner => {
            *seen_storyteller_prompt.lock().unwrap() = prompt;
            Ok(json!({
                "storyteller_notes": "Concludes arc_mystery.",
                "commissions": [{
                    "archetype": "revive_delver",
                    "title": "Bellkeeper's Return",
                    "patron_name": "Elda",
                    "story": "Recover the fallen bellkeeper.",
                    "arc_id": "arc_mystery",
                    "arc_title": "The Bell Foundry",
                    "arc_stage": "resolved",
                    "target_label": "Orin",
                    "finale": {
                        "kind": "resolution",
                        "scene": "The bells fall silent at last.",
                        "resolution_summary": "Recovered Orin and ended the mystery."
                    }
                }]
            })
            .to_string())
        }
    })
    .expect("design desk pipeline succeeds");

    assert!(seen_env_prompt.lock().unwrap().contains("arc_mystery"));
    assert!(
        seen_storyteller_prompt
            .lock()
            .unwrap()
            .contains("CLIMAX PAYOFF")
    );
    assert!(
        seen_storyteller_prompt
            .lock()
            .unwrap()
            .contains("revive_delver")
    );
    assert_eq!(spec.next_floor_commissions.len(), 1);
    assert_eq!(spec.next_floor_commissions[0].archetype, "revive_delver");
}
