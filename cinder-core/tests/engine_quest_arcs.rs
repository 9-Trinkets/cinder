//! Test tier: integration

use cinder_core::content::loader::load_named_pack;
use cinder_core::content::types::ContentPack;
use cinder_core::engine::campaign::{CampaignCharter, CampaignRequest};
use cinder_core::engine::dialogue::{
    ConversationMemorySummaryRequest, DialogueGenerator, DialogueRequest, MenuIntentDecision,
    MenuIntentRequest,
};
use cinder_core::engine::dungeon::arc::{ArcPlan, ArcPlanningRequest};
use cinder_core::engine::dungeon::{
    DungeonFloorRequest, GeneratedCommissionSpec, GeneratedFloorSpec, QuestObjective, QuestStatus,
    fallback_floor_spec,
};
use cinder_core::engine::generation::structured::DraftError;
use cinder_core::engine::runtime::CinderRuntime;
use cinder_core::engine::state::WorldState;
use serde_json::json;
use std::sync::{Arc, Mutex};

fn load_lyra_pack() -> ContentPack {
    load_named_pack("lyra", Some("en")).expect("load lyra pack")
}

#[derive(Default)]
struct ArcDialogue {
    plans: Mutex<Vec<u32>>,
    fail_floor: Mutex<Option<u32>>,
    fail_opening: Mutex<bool>,
    rescue: bool,
}

impl DialogueGenerator for ArcDialogue {
    fn generate(&self, _: &DialogueRequest) -> Result<String, String> {
        Ok(String::new())
    }

    fn clarify_menu_intent(&self, _: &MenuIntentRequest) -> Result<MenuIntentDecision, String> {
        Err("unused in arc test".into())
    }

    fn summarize_conversation_memory(
        &self,
        _: &ConversationMemorySummaryRequest,
    ) -> Result<String, String> {
        Ok(String::new())
    }

    fn generate_campaign(
        &self,
        _: &CampaignRequest,
        _: Option<&str>,
    ) -> Result<CampaignCharter, DraftError> {
        let kinds = [
            "people",
            "deity",
            "faith",
            "realm",
            "organization",
            "history",
            "dungeon",
            "creature",
            "dungeon",
        ];
        let cast = ["Arven", "Dirin", "Mireth"].map(|name| {
            json!({
                "id": name.to_lowercase(), "name":name, "role":"Surveyor",
                "goal":"Trace the old roads", "connection":"Mapped the outer halls",
            })
        });
        let arcs = ["oath", "guild", "gate"].map(
            |name| json!({"id": name, "title": name, "premise": "A missing expedition returns."}),
        );
        serde_json::from_value(json!({
            "title": "Roads Below",
            "opening": "The Guild has returned with a fragment of a map.",
            "lore": kinds.iter().enumerate().map(|(n, kind)| json!({
                "id": format!("source_{n}"), "kind": kind,
                "statement": if n == 8 { "An abandoned bell foundry signaled changes in floodwater." } else { "The lower roads used to bear survey marks." },
                "topics": [if n == 8 { "bell foundry" } else { "lower roads" }],
                "visibility": if n == 8 { "gm_only" } else { "public" },
            })).collect::<Vec<_>>(),
            "cast": cast,
            "arcs": arcs,
        }))
        .map_err(|error| DraftError::InvalidResponse(error.to_string()))
    }

    fn plan_quest_arc(
        &self,
        request: &ArcPlanningRequest,
        feedback: Option<&str>,
    ) -> Result<ArcPlan, DraftError> {
        let mut plans = self.plans.lock().unwrap();
        let follow_up_attempt = plans.iter().filter(|ordinal| **ordinal == 2).count();
        plans.push(request.ordinal);
        if request.ordinal == 1 && *self.fail_opening.lock().unwrap() {
            return Err(DraftError::InvalidResponse("invalid opening draft".into()));
        }
        if request.ordinal == 2 {
            assert!(
                request
                    .facts
                    .iter()
                    .any(|fact| fact.statement == "The marks were street addresses.")
            );
            assert_eq!(request.recent_arcs, ["The Survey"]);
            assert_eq!(request.available_primary_lore_ids, ["source_8"]);
            assert_eq!(
                feedback,
                if follow_up_attempt % 2 == 1 {
                    Some("lore_ids[0] must use an eligible primary source: source_8")
                } else {
                    None
                }
            );
        }
        if request.ordinal == 2 && follow_up_attempt >= 3 {
            return serde_json::from_value(json!({
                "title": "The Drowned Bells",
                "central_question": "Why did the last flood bell fall silent?",
                "lore_ids": ["source_8", "source_6"],
                "beats": [
                    {"quest_type":"investigate_site","title":"A Silent Bell","target":"Flood Bell",
                     "objective":"Study the mounting.","discovery":"The warnings were sounded with a Bronze Clapper."},
                    {"quest_type":"retrieve_memento","title":"The Bell Founder's Order","target":"Wax Tablet",
                     "objective":"Recover the order.","discovery":"The founders moved the warnings underground."},
                    {"quest_type":"investigate_site","title":"The Flood Gate","target":"Sluice Frame",
                     "objective":"Read the frame.","discovery":"The bell was wired to open a bypass sluice."}
                ],
                "finale": {
                    "kind":"unlock_location","room_title":"The Bell Foundry",
                    "room_description":"An iron cradle spans a dry channel.",
                    "anticipation":"The old bell hums.",
                    "revelation":"Its lever still controls a hidden sluice that could divert the next flood.",
                    "artifact":{"name":"Bronze Clapper","description":"An etched clapper from the flood bell.","template":"trade_good"}
                }
            })).map_err(|error| DraftError::InvalidResponse(error.to_string()));
        }
        let first_beat = if self.rescue {
            assert!(request.can_revive_delvers);
            json!({"quest_type":"revive_delver","title":"A Missing Surveyor","target":"Neral",
                   "objective":"Bring Neral back to the altar.","discovery":"Neral saw a Civic Seal on the lower road."})
        } else {
            json!({"quest_type":"investigate_site","title":"A Survey Mark","target":"Survey Mark",
                   "objective":"Study the mark.","discovery":"The surveyor authenticated each address with the Civic Seal."})
        };
        serde_json::from_value(json!({
            "title": if request.ordinal == 1 { "The Survey" } else { "The Second Road" },
            "central_question": "What did the survey marks identify?",
            "lore_ids": ["source_6"],
            "beats": [
                first_beat,
                {"quest_type":"retrieve_memento","title":"A Missing Plate","target":"Route Plate",
                 "objective":"Recover the plate.","discovery":"The plate aligns with the mark."},
                {"quest_type":"investigate_site","title":"A Sealed Threshold","target":"Sealed Threshold",
                 "objective":"Read the frame.","discovery":"The marks were street addresses."}
            ],
            "finale": {
                "kind":"unlock_location","room_title":"The Lost Square",
                "room_description":"Old street addresses ring an empty square.",
                "anticipation":"The plate slips into the frame.",
                "revelation":"The marks were street addresses. The Civic Seal authenticated each one.",
                "artifact":{"name":"Civic Seal","description":"An engraved bronze seal.","template":"accessory"}
            }
        })).map_err(|error| DraftError::InvalidResponse(error.to_string()))
    }

    fn generate_dungeon_floor(
        &self,
        request: &DungeonFloorRequest,
    ) -> Result<GeneratedFloorSpec, String> {
        let mut failed = self.fail_floor.lock().unwrap();
        if *failed == Some(request.floor_number) {
            *failed = None;
            return Err("temporary floor writer failure".into());
        }
        let mut floor = fallback_floor_spec(request)?;
        floor.next_floor_commissions.clear();
        if request.floor_number == 1 {
            floor.planned_commission = Some(GeneratedCommissionSpec {
                archetype: "avenge_foe".into(),
                sites: vec![cinder_core::engine::dungeon::QuestSiteDraft {
                    inspect_text: "A scratch in the green stone.".into(),
                    ..Default::default()
                }],
                ..Default::default()
            });
        }
        Ok(floor)
    }
}

#[test]
fn planned_arc_waits_for_leads_and_rolls_over_after_the_paced_finale() {
    let recorder = Arc::new(ArcDialogue {
        fail_floor: Mutex::new(Some(3)),
        ..Default::default()
    });
    let dialogue: Arc<dyn DialogueGenerator> = recorder.clone();
    let mut runtime =
        CinderRuntime::new_game_with_dialogue_generator(load_lyra_pack(), Arc::clone(&dialogue), 1)
            .unwrap();
    assert_eq!(*recorder.plans.lock().unwrap(), [1]);

    let descend = |runtime: &mut CinderRuntime, floor| {
        let mut state = runtime.export_state().unwrap();
        let pack = runtime.content().clone();
        state.pending_floor_generation = Some(floor);
        *runtime =
            CinderRuntime::with_dialogue_generator(pack, state, Arc::clone(&dialogue)).unwrap();
        runtime.generate_pending_floor()
    };
    let interact = |runtime: &mut CinderRuntime, floor, feature_id: &str| {
        let state = runtime.export_state().unwrap();
        let (room, feature) = state.generated_world.floors[&floor]
            .rooms
            .iter()
            .find_map(|room| {
                room.features
                    .iter()
                    .find(|feature| feature.id == feature_id)
                    .map(|feature| (room, feature))
            })
            .unwrap();
        let command = format!("do {}:{}", feature.id, feature.interactions[0].id);
        let room_id = room.id.clone();
        let mut state = state;
        state.current_room_id = room_id.clone();
        state.set_actor_room("player", &room_id);
        *runtime = CinderRuntime::with_dialogue_generator(
            runtime.content().clone(),
            state,
            Arc::clone(&dialogue),
        )
        .unwrap();
        runtime.run_turn(&command).unwrap()
    };

    descend(&mut runtime, 1).unwrap();
    let state = runtime.export_state().unwrap();
    let QuestObjective::InvestigateSite { sites, .. } = &state.generated_world.quests[0].objective
    else {
        panic!("planned type must override the writer's type")
    };
    assert_eq!(sites[0].inspect_text, "A scratch in the green stone.");
    descend(&mut runtime, 2).unwrap();
    assert_eq!(
        runtime.export_state().unwrap().generated_world.quests.len(),
        1
    );
    interact(&mut runtime, 1, "quest_site_planned_arc_1_beat_1_1");

    assert!(descend(&mut runtime, 3).is_err());
    assert_eq!(
        runtime.export_state().unwrap().generated_world.quests.len(),
        1
    );
    descend(&mut runtime, 3).unwrap();
    interact(&mut runtime, 3, "quest_memento_planned_arc_1_beat_2");
    descend(&mut runtime, 4).unwrap();
    let before = runtime.export_state().unwrap();
    let floor = &before.generated_world.floors[&4];
    let threshold = floor
        .rooms
        .iter()
        .find(|room| {
            room.exits
                .iter()
                .any(|exit| exit.room_id == "planned_arc_1_beat_3_chamber")
        })
        .unwrap();
    assert!(
        runtime
            .content()
            .resolve_exit_for(&before, &threshold.id, "The Lost Square")
            .is_none()
    );
    assert!(
        !before
            .generated_world
            .chronicle
            .facts
            .iter()
            .any(|fact| fact.statement == "The marks were street addresses.")
    );

    let scene = interact(&mut runtime, 4, "quest_site_planned_arc_1_beat_3_1");
    assert!(runtime.consume_pending_paced_reveal().unwrap());
    let text: Vec<_> = scene.lines.iter().map(|line| line.text.as_str()).collect();
    let anticipation = text
        .iter()
        .position(|line| *line == "The plate slips into the frame.")
        .unwrap();
    assert_eq!(
        text[anticipation + 1],
        "A passage opens to The Lost Square."
    );
    assert!(!text.contains(&"The Lost Square"));
    assert!(!text.iter().any(|line| line.contains("street addresses")));

    let saved: WorldState =
        serde_json::from_str(&serde_json::to_string(&runtime.export_state().unwrap()).unwrap())
            .unwrap();
    assert_eq!(saved.current_room_id, threshold.id);
    assert!(
        runtime
            .content()
            .resolve_exit_for(&saved, &threshold.id, "The Lost Square")
            .is_some()
    );
    runtime = CinderRuntime::with_dialogue_generator(
        runtime.content().clone(),
        saved,
        Arc::clone(&dialogue),
    )
    .unwrap();
    let arrival = runtime.run_turn("go The Lost Square").unwrap();
    assert_eq!(
        runtime.export_state().unwrap().current_room_id,
        "planned_arc_1_beat_3_chamber"
    );
    let room_card = arrival
        .lines
        .iter()
        .position(|line| line.text == "The Lost Square")
        .unwrap();
    assert!(
        arrival.lines[room_card + 1]
            .text
            .contains("Old street addresses ring an empty square.")
    );
    assert!(arrival.lines[room_card + 1].text.contains("Civic Seal"));
    assert!(
        arrival.lines[room_card + 2]
            .text
            .starts_with("The marks were street addresses.")
    );
    let artifact_id = "planned_arc_1_beat_3_artifact";
    assert_eq!(runtime.export_state().unwrap().item_count(artifact_id), 0);
    runtime.run_turn("take Civic Seal").unwrap();
    let claimed: WorldState =
        serde_json::from_str(&serde_json::to_string(&runtime.export_state().unwrap()).unwrap())
            .unwrap();
    assert_eq!(claimed.item_count(artifact_id), 1);
    runtime = CinderRuntime::with_dialogue_generator(
        runtime.content().clone(),
        claimed,
        Arc::clone(&dialogue),
    )
    .unwrap();
    runtime.run_turn("go back").unwrap();
    let revisit = runtime.run_turn("go The Lost Square").unwrap();
    assert!(
        !revisit
            .lines
            .iter()
            .any(|line| line.text.starts_with("The marks were street addresses."))
    );
    assert!(
        !revisit
            .lines
            .iter()
            .any(|line| line.text.contains("Civic Seal"))
    );
    runtime.run_turn("take Civic Seal").unwrap();
    assert_eq!(runtime.export_state().unwrap().item_count(artifact_id), 1);
    assert!(descend(&mut runtime, 5).is_err());
    assert_eq!(*recorder.plans.lock().unwrap(), [1, 2, 2]);
    let pending = runtime.export_state().unwrap();
    assert!(!pending.generated_world.floors.contains_key(&5));
    assert_eq!(pending.pending_floor_generation, Some(5));
    assert_eq!(pending.generated_world.quests.len(), 3);
    runtime.generate_pending_floor().unwrap();
    assert_eq!(*recorder.plans.lock().unwrap(), [1, 2, 2, 2, 2]);
    let after = runtime.export_state().unwrap();
    assert_eq!(
        after.generated_world.quests.last().unwrap().id,
        "planned_arc_2_beat_1"
    );
    assert_eq!(
        after.generated_world.quests.last().unwrap().title,
        "A Silent Bell"
    );
    assert!(
        runtime
            .content()
            .resolve_exit_for(&after, &threshold.id, "The Lost Square")
            .is_some()
    );
}

#[test]
fn a_new_campaign_requires_a_saved_arc_before_any_descent() {
    let designer = Arc::new(ArcDialogue {
        fail_opening: Mutex::new(true),
        ..Default::default()
    });
    let start =
        || CinderRuntime::new_game_with_dialogue_generator(load_lyra_pack(), designer.clone(), 1);
    assert_eq!(
        start().err().unwrap().to_string(),
        "quest arc planning failed"
    );
    assert_eq!(*designer.plans.lock().unwrap(), [1, 1]);
    *designer.fail_opening.lock().unwrap() = false;
    let world = start().unwrap().export_state().unwrap().generated_world;
    assert!(world.floors.is_empty());
    let snapshot = world.active_arc.unwrap().inspection_snapshot(&world.quests);
    let snapshot = serde_json::to_value(snapshot).unwrap();
    assert_eq!(snapshot["title"], "The Survey");
    assert_eq!(snapshot["beats"].as_array().unwrap().len(), 3);
    assert_eq!(snapshot["beats"][0]["status"], "planned");
}

#[test]
fn a_rescue_beat_advances_only_after_the_named_delver_is_revived() {
    let dialogue: Arc<dyn DialogueGenerator> = Arc::new(ArcDialogue {
        rescue: true,
        ..Default::default()
    });
    let load = |state| {
        CinderRuntime::with_dialogue_generator(load_lyra_pack(), state, Arc::clone(&dialogue))
            .unwrap()
    };
    let mut runtime =
        CinderRuntime::new_game_with_dialogue_generator(load_lyra_pack(), Arc::clone(&dialogue), 1)
            .unwrap();
    let descend = |runtime: &mut CinderRuntime, floor| {
        let mut state = runtime.export_state().unwrap();
        state.pending_floor_generation = Some(floor);
        *runtime = load(state);
        runtime.generate_pending_floor().unwrap();
    };
    descend(&mut runtime, 1);
    let mut state = runtime.export_state().unwrap();
    let QuestObjective::ReviveDelver {
        actor_id,
        actor_name,
    } = &state.generated_world.quests[0].objective
    else {
        panic!("expected a targeted revival");
    };
    assert_eq!(actor_name, "Neral");
    let target = actor_id.clone();
    let corpse = format!("corpse_{target}");
    assert!(state.actor_is_defeated(&target, "hp"));
    state.current_room_id = state.generated_world.fallen_delvers[&corpse]
        .death_room_id
        .clone();
    state.combat.invisible_until_minute = Some(state.clock.current_time_minutes + 10);
    state
        .generated_world
        .delver_revival_counts
        .insert("another_delver".into(), 1);
    runtime = load(state);
    runtime.run_turn(&format!("take {corpse}")).unwrap();
    descend(&mut runtime, 2);

    let mut carried: WorldState =
        serde_json::from_value(serde_json::to_value(runtime.export_state().unwrap()).unwrap())
            .unwrap();
    assert!(carried.has_item(&corpse));
    assert_eq!(carried.generated_world.quests.len(), 1);
    assert_eq!(
        carried.generated_world.quests[0].status,
        QuestStatus::Active
    );
    let clue = "Neral saw a Civic Seal on the lower road.";
    assert!(
        !carried
            .generated_world
            .chronicle
            .facts
            .iter()
            .any(|fact| fact.statement == clue)
    );
    carried.current_room_id = "revival_altar".into();
    runtime = load(carried);
    let revival = runtime
        .run_turn(&format!("do seraphine:revive_{target}"))
        .unwrap();
    assert!(revival.lines.iter().any(|line| line.text == clue));
    let saved = runtime.export_state().unwrap();
    assert_eq!(
        saved.generated_world.quests[0].status,
        QuestStatus::Completed
    );
    assert!(!saved.has_item(&corpse));
    assert!(saved.actor_stat(&target, "hp") > 1);
    assert_eq!(
        saved.actor_current_room_id(runtime.content(), &target),
        "revival_altar"
    );

    descend(&mut runtime, 3);
    let later = runtime.export_state().unwrap();
    assert_eq!(later.generated_world.quests[1].target_floor, 3);
    assert!(!later.generated_world.fallen_delvers.contains_key(&corpse));
}
