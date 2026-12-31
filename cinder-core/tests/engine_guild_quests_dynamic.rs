//! Test tier: integration

use cinder_core::content::loader::load_named_pack;
use cinder_core::content::types::{ContentPack, DropSpec, PanelDataSource};
use cinder_core::engine::dialogue::{
    ConversationMemorySummaryRequest, DialogueGenerator, DialogueRequest, MenuIntentDecision,
    MenuIntentRequest,
};
use cinder_core::engine::dungeon::{
    DungeonFloorRequest, GeneratedCommissionSpec, GeneratedFloorSpec, QuestObjective, QuestStatus,
    commission_from_spec, fallback_floor_spec, return_to_surface_hub,
};
use cinder_core::engine::runtime::CinderRuntime;
use cinder_core::engine::state::WorldState;
use std::sync::{Arc, Mutex};

struct RecordingDialogue {
    prompts: Arc<Mutex<Vec<(String, Vec<String>)>>>,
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
        fallback_floor_spec(request)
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
fn clearing_floor_1_guardian_posts_floor_2_commission_from_surface_patron_and_completes_on_floor_2()
{
    let pack = load_lyra_pack();
    let state = WorldState::new(&pack);
    let prompts = Arc::new(Mutex::new(Vec::new()));
    let dialogue: Arc<dyn DialogueGenerator> = Arc::new(RecordingDialogue {
        prompts: Arc::clone(&prompts),
    });
    let mut runtime = CinderRuntime::with_dialogue_generator(pack, state, Arc::clone(&dialogue))
        .expect("build runtime");

    // Ignore the Floor 1 starter quest and descend straight to Floor 1.
    runtime.run_turn("move south").expect("move to gate");
    runtime
        .run_turn("do descent_gate:descend_floor_1")
        .expect("queue floor 1");
    runtime.generate_pending_floor().expect("generate floor 1");

    // Merely entering Floor 1 does NOT prematurely post Floor 2's commission.
    {
        let st = runtime.export_state().expect("st");
        assert!(
            !st.generated_world
                .quests
                .iter()
                .any(|q| q.target_floor == 2),
            "Floor 2 commission should wait until Floor 1 Guardian is defeated"
        );
    }

    // Defeat Floor 1's Guardian -> reactively posts a Floor 2 commission from a real surface patron!
    let (guardian_room, guardian_id) = {
        let st = runtime.export_state().expect("st");
        let f1 = st.generated_world.floors.get(&1).expect("floor 1");
        (
            f1.guardian_room_id.clone(),
            f1.guardian_actor_id.clone().expect("guardian id"),
        )
    };
    {
        let mut st = runtime.export_state().expect("st");
        let content = (*runtime.content()).clone();
        st.current_room_id = guardian_room.clone();
        st.set_actor_room("player", &guardian_room);
        st.combat
            .actor_stats
            .entry(guardian_id.clone())
            .or_default()
            .insert("hp".to_string(), 1);
        st.combat
            .actor_stats
            .entry("player".to_string())
            .or_default()
            .insert("strength".to_string(), 200);
        runtime = CinderRuntime::with_dialogue_generator(content, st, Arc::clone(&dialogue))
            .expect("rebuild");
    }
    runtime
        .run_turn(&format!("attack {guardian_id}"))
        .expect("defeat floor 1 guardian");

    // Return to Guild Hall: Floor 2 commission should now be posted alongside
    // the unclaimed Floor 1 starter quest, listed deepest-floor-first, from Maren.
    runtime = move_runtime_to_room(runtime, Arc::clone(&dialogue), "guild_hall");
    let board_options = runtime
        .panel_options(&PanelDataSource::FeatureInteractions)
        .expect("board options");
    let accept_ids: Vec<&str> = board_options
        .iter()
        .filter(|opt| opt.id.starts_with("quest_board:accept_quest_"))
        .map(|opt| opt.id.as_str())
        .collect();
    assert_eq!(
        accept_ids.len(),
        2,
        "ignoring Floor 1 starter quest must not block Floor 2 commission: {accept_ids:?}"
    );
    assert!(
        accept_ids[0].contains("quest_f2_"),
        "deepest-floor commission should appear first on board: {accept_ids:?}"
    );
    let f2_accept_cmd = format!("do {}", accept_ids[0]);
    let f2_quest_id = accept_ids[0]
        .strip_prefix("quest_board:accept_quest_")
        .expect("quest id")
        .to_string();
    {
        let st = runtime.export_state().expect("st");
        let f2_quest = st
            .generated_world
            .quests
            .iter()
            .find(|q| q.id == f2_quest_id)
            .expect("f2 quest");
        assert_eq!(f2_quest.patron_actor_id.as_deref(), Some("maren"));
        assert_eq!(f2_quest.patron_name, "Maren");
        assert!(
            f2_quest.arc_title.is_none(),
            "standalone starts without orphan Part 1"
        );
    }

    runtime
        .run_turn(&f2_accept_cmd)
        .expect("accept f2 commission");
    let active = runtime.quest_summaries().expect("active quests");
    assert_eq!(active.len(), 1);
    assert_eq!(active[0].target_floor, Some(2));
    assert!(!active[0].ready_to_turn_in);

    // Generate Floor 2 and verify its objective materialized cleanly.
    {
        let mut st = runtime.export_state().expect("state");
        st.pending_floor_generation = Some(2);
        let content = (*runtime.content()).clone();
        runtime = CinderRuntime::with_dialogue_generator(content, st, Arc::clone(&dialogue))
            .expect("rebuild");
    }
    runtime.generate_pending_floor().expect("generate floor 2");

    // Complete Floor 2's commission (handles deliver_parcel or retrieve_memento cleanly).
    let (objective_kind, recipient_id) = {
        let st = runtime.export_state().expect("st");
        let q = st
            .generated_world
            .quests
            .iter()
            .find(|q| q.id == f2_quest_id)
            .expect("q");
        match &q.objective {
            cinder_core::engine::dungeon::QuestObjective::DeliverParcel {
                recipient_actor_id,
                ..
            } => ("delivery", recipient_actor_id.clone()),
            _ => ("other", None),
        }
    };
    let gold_before = runtime
        .export_state()
        .expect("st")
        .actor_stat("player", "gold");
    if objective_kind == "delivery" {
        let rec_id = recipient_id.expect("bound delivery recipient on Floor 2");
        let rec_room = {
            let st = runtime.export_state().expect("st");
            st.actor_current_room_id(runtime.content(), &rec_id)
                .to_string()
        };
        runtime = move_runtime_to_room(runtime, Arc::clone(&dialogue), &rec_room);
        runtime
            .run_turn(&format!("do {rec_id}:deliver_quest_{f2_quest_id}"))
            .expect("deliver parcel on Floor 2");
    } else {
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
        runtime = move_runtime_to_room(runtime, Arc::clone(&dialogue), &cache_room);
        runtime
            .run_turn(&format!("do {cache_feature}:{cache_interaction}"))
            .expect("search memento cache");
        runtime = move_runtime_to_room(runtime, Arc::clone(&dialogue), "guild_hall");
        runtime
            .run_turn(&format!("do elda:complete_quest_{f2_quest_id}"))
            .expect("complete memento");
    }

    let after = runtime.export_state().expect("after");
    assert!(after.actor_stat("player", "gold") > gold_before);
    assert!(
        after
            .generated_world
            .chronicle
            .player_ledger
            .iter()
            .any(|deed| deed.contains("Floor 2")),
        "completing a commission should record a chronicle deed"
    );
    // Completing the Floor 2 standalone commission reactively posts Part 2 on Floor 3
    // for the same patron (Maren) and stamps identical arc metadata on both!
    let parent = after
        .generated_world
        .quests
        .iter()
        .find(|q| q.id == f2_quest_id)
        .expect("completed parent");
    let sequel = after
        .generated_world
        .quests
        .iter()
        .find(|q| q.follows_quest_id.as_deref() == Some(f2_quest_id.as_str()))
        .expect("reactive Part 2 sequel should post on completion");
    assert_eq!(sequel.target_floor, 3);
    assert_eq!(sequel.patron_actor_id.as_deref(), Some("maren"));
    assert_eq!(sequel.patron_name, parent.patron_name);
    assert_eq!(parent.chain_step, Some(1));
    assert_eq!(sequel.chain_step, Some(2));
    assert_eq!(parent.arc_title, sequel.arc_title);
    assert!(parent.arc_title.is_some());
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

    runtime
        .run_turn(&format!("take {trophy_id}"))
        .expect("take trophy");
    let ready = runtime.quest_summaries().expect("ready");
    let vendetta_summary = ready
        .iter()
        .find(|q| q.quest_id == quest_id)
        .expect("vendetta ready");
    assert!(vendetta_summary.ready_to_turn_in);
    assert_eq!(vendetta_summary.kind, "vendetta");

    // Returning to Surface Hub triggers respawn_dungeon_floors; quarry must stay dead!
    {
        let mut st = runtime.export_state().expect("st");
        let content = (*runtime.content()).clone();
        return_to_surface_hub(&mut st, &content, None);
        assert!(
            st.actor_is_defeated(&quarry_id, "hp"),
            "slain vendetta quarry must stay defeated across surface respawns"
        );
        st.current_room_id = "guild_hall".to_string();
        st.set_actor_room("player", "guild_hall");
        runtime = CinderRuntime::with_dialogue_generator(content, st, Arc::clone(&dialogue))
            .expect("rebuild");
    }

    // Turn in physical trophy proof to Elda.
    runtime
        .run_turn(&format!("do elda:complete_quest_{quest_id}"))
        .expect("turn in vendetta");
    let after = runtime.export_state().expect("after");
    assert_eq!(after.item_count(&trophy_id), 0);
    let done = runtime.quest_summaries().expect("done");
    let done_vendetta = done
        .iter()
        .find(|q| q.quest_id == quest_id)
        .expect("completed vendetta");
    assert_eq!(done_vendetta.status, "completed");
    assert!(done_vendetta.lore.is_some());
}
