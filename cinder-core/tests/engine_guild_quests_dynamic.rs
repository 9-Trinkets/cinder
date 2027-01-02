//! Test tier: integration

use cinder_core::content::loader::load_named_pack;
use cinder_core::content::types::{ContentPack, DropSpec};
use cinder_core::engine::dialogue::{
    ConversationMemorySummaryRequest, DialogueGenerator, DialogueRequest, MenuIntentDecision,
    MenuIntentRequest,
};
use cinder_core::engine::dungeon::{
    DungeonFloorRequest, GeneratedCommissionSpec, GeneratedFloorSpec, GeneratedItemTemplate,
    QuestObjective, QuestStatus, commission_from_spec, return_to_surface_hub,
};
use cinder_core::engine::runtime::CinderRuntime;
use cinder_core::engine::state::WorldState;
use cinder_core::engine::test_fixtures::sample_dungeon_floor;
use std::sync::{Arc, Mutex};

struct RecordingDialogue {
    prompts: Arc<Mutex<Vec<(String, Vec<String>)>>>,
    quest_requests: Mutex<Vec<DungeonFloorRequest>>,
}

impl DialogueGenerator for RecordingDialogue {
    fn generate(&self, request: &DialogueRequest) -> Result<String, String> {
        self.prompts
            .lock()
            .expect("lock prompts")
            .push((request.actor_id.clone(), request.current_beat_notes.clone()));
        Ok("Logged on the ledger, adventurer—be safe down below.".to_string())
    }

    fn clarify_menu_intent(
        &self,
        _request: &MenuIntentRequest,
    ) -> Result<MenuIntentDecision, String> {
        Err("unused in quest test".to_string())
    }

    fn summarize_conversation_memory(
        &self,
        _request: &ConversationMemorySummaryRequest,
    ) -> Result<String, String> {
        Ok(String::new())
    }

    fn generate_dungeon_floor(
        &self,
        request: &DungeonFloorRequest,
    ) -> Result<GeneratedFloorSpec, String> {
        self.quest_requests.lock().unwrap().push(request.clone());
        let mut floor = sample_dungeon_floor(request);
        if request.floor_number == 2
            && let Some(quest) = floor.next_floor_commissions.first_mut()
        {
            quest.target_label = "Wayfinder Pendant".to_string();
            quest.target_description = "A silver compass worn on a leather cord.".to_string();
            quest.memento_equipment = Some(GeneratedItemTemplate::Accessory);
        } else if let Some(original) = request
            .existing_quests
            .iter()
            .find(|quest| quest.target_floor == 2)
        {
            floor.next_floor_commissions = vec![GeneratedCommissionSpec {
                title: "The Missing Pendant, Part Two".to_string(),
                archetype: "retrieve_memento".to_string(),
                story: "The pendant is still missing.".to_string(),
                target_label: "the Wayfinder Pendant".to_string(),
                follows_quest_id: original.quest_id.clone(),
                ..Default::default()
            }];
        }
        Ok(floor)
    }
}

fn load_lyra_pack() -> ContentPack {
    load_named_pack("lyra", Some("en")).expect("load lyra pack")
}

fn move_runtime_to_room(
    runtime: CinderRuntime,
    dialogue: Arc<dyn DialogueGenerator>,
    room_id: &str,
) -> CinderRuntime {
    let mut state = runtime.export_state().expect("export state");
    let pack = (*runtime.content()).clone();
    state.current_room_id = room_id.to_string();
    state.set_actor_room("player", room_id);
    CinderRuntime::with_dialogue_generator(pack, state, dialogue).expect("rebuild runtime")
}

#[test]
fn floor_2_storyteller_activates_memento_directly_and_auto_completes_on_discovery() {
    let pack = load_lyra_pack();
    let state = WorldState::new(&pack);
    let prompts = Arc::new(Mutex::new(Vec::new()));
    let recorder = Arc::new(RecordingDialogue {
        prompts: Arc::clone(&prompts),
        quest_requests: Mutex::default(),
    });
    let dialogue: Arc<dyn DialogueGenerator> = recorder.clone();
    let mut runtime = CinderRuntime::with_dialogue_generator(pack, state, Arc::clone(&dialogue))
        .expect("build runtime");

    // Generate Floor 2 directly: Storyteller authors a Floor 2 RetrieveMemento quest,
    // adds it immediately as Active, and materializes its cache on Floor 2!
    {
        let mut st = runtime.export_state().expect("state");
        st.pending_floor_generation = Some(2);
        let content = (*runtime.content()).clone();
        runtime = CinderRuntime::with_dialogue_generator(content, st, Arc::clone(&dialogue))
            .expect("rebuild");
    }
    runtime.capture_gameplay_events().unwrap();
    runtime.generate_pending_floor().expect("generate floor 2");

    let active = runtime.quest_summaries().expect("active quests");
    let f2_quest = active
        .iter()
        .find(|q| q.target_floor == Some(2))
        .expect("Floor 2 memento quest should activate directly on Floor 2 generation");
    assert_eq!(f2_quest.status, "active");
    assert_eq!(f2_quest.kind, "memento");
    let f2_quest_id = f2_quest.quest_id.clone();
    let events = runtime.take_gameplay_events().unwrap();
    assert!(matches!(
        &events[0].kind,
        cinder_core::engine::gameplay_events::GameplayEventKind::QuestAssigned {
            quest_id, quest_type: "memento", automatic: true
        } if quest_id == &f2_quest_id
    ));
    assert_eq!(events.len(), 1);

    let (cache_room, cache_feature, cache_interaction) = {
        let exported = runtime.export_state().expect("export state");
        let floor2 = exported.generated_world.floors.get(&2).expect("floor 2");
        floor2
            .rooms
            .iter()
            .find_map(|room| {
                room.features
                    .iter()
                    .find(|f| f.id == format!("quest_memento_{f2_quest_id}"))
                    .map(|f| (room.id.clone(), f.id.clone(), f.interactions[0].id.clone()))
            })
            .expect("memento cache should exist on Floor 2")
    };

    let gold_before = runtime
        .export_state()
        .expect("st")
        .actor_stat("player", "gold");
    runtime = move_runtime_to_room(runtime, Arc::clone(&dialogue), &cache_room);
    runtime
        .run_turn(&format!("do {cache_feature}:{cache_interaction}"))
        .expect("search memento cache");
    let events = runtime.take_gameplay_events().unwrap();
    assert!(matches!(
        &events[0].kind,
        cinder_core::engine::gameplay_events::GameplayEventKind::QuestCompleted {
            quest_id, quest_type: "memento"
        } if quest_id == &f2_quest_id
    ));
    assert_eq!(events.len(), 1);

    // Searching the cache auto-completes the quest immediately (no Elda turn-in needed!).
    let after = runtime.export_state().expect("after");
    assert!(after.actor_stat("player", "gold") > gold_before);
    assert!(
        after
            .generated_world
            .chronicle
            .player_ledger
            .iter()
            .any(|deed| deed.contains("Floor 2")),
        "completing a quest should record a chronicle deed"
    );
    let done = runtime.quest_summaries().expect("done");
    let done_f2 = done
        .iter()
        .find(|q| q.quest_id == f2_quest_id)
        .expect("completed f2 memento");
    assert_eq!(done_f2.status, "completed");
    assert_eq!(done_f2.kind, "memento");
    assert!(done_f2.lore.is_some());

    let item_id = format!("item_{f2_quest_id}");
    assert_eq!(after.item_count(&item_id), 1);
    assert_eq!(
        runtime.content().item(&item_id).unwrap().occupied_slots(),
        ["accessory"]
    );
    runtime
        .run_turn(&format!("equip {item_id}"))
        .expect("equip recovered memento");
    let mut state = runtime.export_state().expect("equipped state");
    assert_eq!(state.equipped_item("accessory"), Some(item_id.as_str()));

    state.pending_floor_generation = Some(3);
    let mut runtime = CinderRuntime::with_dialogue_generator(load_lyra_pack(), state, dialogue)
        .expect("reloaded runtime");
    runtime
        .generate_pending_floor()
        .expect("generate next floor");
    let requests = recorder.quest_requests.lock().unwrap();
    let previous = requests
        .last()
        .unwrap()
        .existing_quests
        .iter()
        .find(|quest| quest.quest_id == f2_quest_id)
        .expect("completed quest in floor request");
    assert_eq!(
        previous.completion_outcome.as_deref(),
        Some("The adventurer recovered Wayfinder Pendant on Floor 2. It is no longer missing.")
    );
    assert!(
        !runtime
            .quest_summaries()
            .unwrap()
            .iter()
            .any(|quest| quest.target_floor == Some(3))
    );
}

#[test]
fn avenge_foe_spawns_non_respawning_quarry_with_physical_trophy_proof() {
    let pack = load_lyra_pack();
    let mut state = WorldState::new(&pack);
    let spec = GeneratedCommissionSpec {
        archetype: "avenge_foe".to_string(),
        title: "Slay the Pale Jaw".to_string(),
        patron_name: "Scout Captain Dara".to_string(),
        story: "A scarred stalker ambushed Dara's squad on Floor 2.".to_string(),
        target_label: "Pale Jaw Fang".to_string(),
        target_description: "A jagged ivory fang proving the Pale Jaw is slain.".to_string(),
        quarry_name: "The Pale Jaw".to_string(),
        quarry_inspect: "A scarred beast prowling the stone halls.".to_string(),
        lore_fact_id: "pale_jaw_slain".to_string(),
        lore_topics: vec!["The Pale Jaw".to_string()],
        lore_statement: "The Pale Jaw that hunted scouts on Floor 2 was slain by a Guild delver."
            .to_string(),
        ..Default::default()
    };
    let mut vendetta = commission_from_spec(&spec, 2, &pack).expect("build vendetta");
    assert!(
        matches!(&vendetta.objective, QuestObjective::AvengeFoe { trophy_label, .. }
        if trophy_label == "Pale Jaw Fang")
    );
    vendetta.status = QuestStatus::Active;
    let quest_id = vendetta.id.clone();
    let (quarry_id, trophy_id) = match &vendetta.objective {
        QuestObjective::AvengeFoe {
            quarry_actor_id,
            trophy_item_id,
            ..
        } => (quarry_actor_id.clone(), trophy_item_id.clone()),
        _ => panic!("expected avenge_foe"),
    };
    state.generated_world.quests.push(vendetta);
    state.pending_floor_generation = Some(2);

    let prompts = Arc::new(Mutex::new(Vec::new()));
    let dialogue: Arc<dyn DialogueGenerator> = Arc::new(RecordingDialogue {
        prompts: Arc::clone(&prompts),
        quest_requests: Mutex::default(),
    });
    let mut runtime = CinderRuntime::with_dialogue_generator(pack, state, Arc::clone(&dialogue))
        .expect("build runtime");
    runtime
        .generate_pending_floor()
        .expect("generate floor 2 with quarry");

    let quarry_room = {
        let exported = runtime.export_state().expect("exported");
        let floor2 = exported.generated_world.floors.get(&2).expect("floor 2");
        assert!(
            !floor2.respawnable_actor_ids.contains(&quarry_id),
            "vendetta quarry must NOT be respawnable"
        );
        let quarry = floor2
            .actors
            .iter()
            .find(|a| a.id == quarry_id)
            .expect("quarry actor spawned on floor 2");
        assert!(quarry.attackable && quarry.initial_hostile);
        assert_eq!(quarry.drops.get(&trophy_id), Some(&DropSpec::Always(1)));
        quarry.room_id.clone()
    };

    // Move to quarry's room, drop its HP to 1, and slay it so it drops its trophy.
    {
        let mut st = runtime.export_state().expect("st");
        let content = (*runtime.content()).clone();
        st.current_room_id = quarry_room.clone();
        st.set_actor_room("player", &quarry_room);
        let q_hp = st.actor_stat(&quarry_id, "hp");
        let _ = st.adjust_actor_stat(&content, &quarry_id, "hp", -(q_hp - 1));
        runtime = CinderRuntime::with_dialogue_generator(content, st, Arc::clone(&dialogue))
            .expect("rebuild");
    }

    runtime
        .run_turn(&format!("attack {quarry_id}"))
        .expect("slay quarry");

    // Trophy is on the floor—not ready until the player picks up the physical proof!
    let mid = runtime.quest_summaries().expect("mid");
    assert!(
        !mid.iter()
            .find(|q| q.quest_id == quest_id)
            .expect("vendetta")
            .ready_to_turn_in,
        "vendetta requires picking up the physical trophy proof"
    );

    // Picking up the trophy auto-completes the vendetta immediately!
    runtime
        .run_turn(&format!("take {trophy_id}"))
        .expect("take trophy");
    let after = runtime.export_state().expect("after");
    assert_eq!(after.item_count(&trophy_id), 0);
    let done = runtime.quest_summaries().expect("done");
    let done_vendetta = done
        .iter()
        .find(|q| q.quest_id == quest_id)
        .expect("completed vendetta");
    assert_eq!(done_vendetta.status, "completed");
    assert_eq!(done_vendetta.kind, "vendetta");
    assert!(done_vendetta.lore.is_some());

    // Returning to Surface Hub triggers respawn_dungeon_floors; quarry must stay dead!
    {
        let mut st = runtime.export_state().expect("st");
        let content = (*runtime.content()).clone();
        return_to_surface_hub(&mut st, &content, None);
        assert!(
            st.actor_is_defeated(&quarry_id, "hp"),
            "slain vendetta quarry must stay defeated across surface respawns"
        );
    }
}

#[test]
fn bounty_trophy_has_a_distinct_label_in_new_and_existing_quests() {
    let pack = load_lyra_pack();
    let spec = GeneratedCommissionSpec {
        archetype: "avenge_foe".into(),
        title: "The Prism Lord".into(),
        story: "Bring back a fragment of its crystalline crown.".into(),
        quarry_name: "Prism Lord".into(),
        target_label: "<Quarry> Trophy".into(),
        target_description: "A fragment of a crystalline crown.".into(),
        ..Default::default()
    };
    let mut quest = commission_from_spec(&spec, 2, &pack).unwrap();
    let QuestObjective::AvengeFoe {
        trophy_label,
        trophy_item_id,
        ..
    } = &mut quest.objective
    else {
        panic!("expected a bounty");
    };
    assert_eq!(trophy_label, "Prism Lord Trophy");
    let item_id = trophy_item_id.clone();
    quest.status = QuestStatus::Active;
    let mut state = WorldState::new(&pack);
    state.generated_world.quests.push(quest);
    state.pending_floor_generation = Some(2);
    let dialogue = Arc::new(RecordingDialogue {
        prompts: Arc::default(),
        quest_requests: Mutex::default(),
    });
    let mut runtime =
        CinderRuntime::with_dialogue_generator(pack.clone(), state, dialogue.clone()).unwrap();
    runtime.generate_pending_floor().unwrap();

    let mut saved = runtime.export_state().unwrap();
    let QuestObjective::AvengeFoe { trophy_label, .. } =
        &mut saved.generated_world.quests[0].objective
    else {
        panic!("expected a bounty");
    };
    *trophy_label = "<Quarry> Trophy".into();
    let item = saved
        .generated_world
        .floors
        .get_mut(&2)
        .unwrap()
        .items
        .iter_mut()
        .find(|item| item.id == item_id)
        .unwrap();
    item.label.clone_from(trophy_label);
    item.aliases = vec!["<quarry> trophy".into()];
    let loaded = CinderRuntime::with_dialogue_generator(pack, saved, dialogue).unwrap();
    let item = loaded.content().item(&item_id).unwrap();
    assert_eq!(item.label, "Prism Lord Trophy");
    assert_eq!(item.description, spec.target_description);
    assert!(
        item.aliases
            .iter()
            .any(|alias| alias == "prism lord trophy")
    );
    assert!(!item.aliases.iter().any(|alias| alias.contains('<')));
    let saved_again = loaded.export_state().unwrap();
    assert!(
        saved_again.generated_world.floors[&2]
            .items
            .iter()
            .any(|item| item.id == item_id && item.label == "Prism Lord Trophy")
    );
    assert!(
        loaded
            .quest_summaries()
            .unwrap()
            .iter()
            .any(|quest| quest.summary.contains("claim Prism Lord Trophy"))
    );
}
