//! Test tier: integration

mod support;

use cinder_core::content::loader::load_named_pack;
use cinder_core::content::types::{ContentPack, DropSpec, PanelDataSource};
use cinder_core::engine::dialogue::{
    ConversationMemorySummaryRequest, DialogueGenerator, DialogueRequest, MenuIntentDecision,
    MenuIntentRequest,
};
use cinder_core::engine::dungeon::{
    DungeonFloorRequest, GatherSource, GeneratedFloorSpec, GeneratedQuest, QuestObjective,
    QuestReward, QuestStatus, WorldFactVisibility, build_floor_skeleton, fallback_floor_spec,
    materialize_floor, materialize_floor_quests,
};
use cinder_core::engine::narrative::NarrativeLineKind;
use cinder_core::engine::runtime::CinderRuntime;
use cinder_core::engine::state::WorldState;
use std::sync::{Arc, Mutex};
use support::scripted_dungeon_floor;

struct RecordingDialogue {
    prompts: Arc<Mutex<Vec<(String, Vec<String>)>>>,
}

impl DialogueGenerator for RecordingDialogue {
    fn generate(&self, request: &DialogueRequest) -> Result<String, String> {
        self.prompts
            .lock()
            .expect("lock prompts")
            .push((request.actor_id.clone(), request.current_beat_notes.clone()));
        Ok("Logged on the ledger, adventurer—keep your lantern up on Floor 1.".to_string())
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
fn starter_gathering_quest_flows_from_board_through_floor_1_to_elda_turn_in() {
    let pack = load_lyra_pack();
    let state = WorldState::new(&pack);
    let prompts = Arc::new(Mutex::new(Vec::new()));
    let dialogue: Arc<dyn DialogueGenerator> = Arc::new(RecordingDialogue {
        prompts: Arc::clone(&prompts),
    });
    let mut runtime = CinderRuntime::with_dialogue_generator(pack, state, Arc::clone(&dialogue))
        .expect("build runtime");

    // Starter quest is seeded as Posted: visible on board, not yet in active journal.
    assert!(
        runtime
            .quest_summaries()
            .expect("quest summaries")
            .is_empty()
    );
    let board_options = runtime
        .panel_options(&PanelDataSource::FeatureInteractions)
        .expect("feature interactions");
    assert!(
        board_options
            .iter()
            .any(|opt| opt.id == "quest_board:read_quest_starter_luminous_moss")
    );
    assert!(
        board_options
            .iter()
            .any(|opt| opt.id == "quest_board:accept_quest_starter_luminous_moss")
    );

    // Reading an individual commission emits a focused single-quest Note card.
    let read_outcome = runtime
        .run_turn("do quest_board:read_quest_starter_luminous_moss")
        .expect("read quest slip");
    assert!(read_outcome.lines.iter().any(|line| {
        line.kind == NarrativeLineKind::Note
            && line.speaker.as_deref() == Some("Luminous Moss for the Apothecary")
            && line.text.contains("Apothecary Vesper")
    }));

    // Accepting on the board activates the quest AND triggers Elda's spontaneous reaction.
    let accept_outcome = runtime
        .run_turn("do quest_board:accept_quest_starter_luminous_moss")
        .expect("accept quest");
    assert!(
        accept_outcome.lines.iter().any(|line| {
            line.kind == NarrativeLineKind::Speech && line.speaker.as_deref() == Some("Elda")
        }),
        "accepting a commission on the board should trigger Elda's spontaneous reaction: {:?}",
        accept_outcome.lines
    );
    {
        let recorded = prompts.lock().expect("lock prompts");
        assert_eq!(recorded.len(), 1);
        assert_eq!(recorded[0].0, "elda");
        assert!(
            recorded[0]
                .1
                .iter()
                .any(|note| note.contains("Luminous Moss for the Apothecary"))
        );
    }

    let active_quests = runtime.quest_summaries().expect("active quests");
    assert_eq!(active_quests.len(), 1);
    assert_eq!(active_quests[0].status, "active");
    assert_eq!(
        active_quests[0].patron.as_deref(),
        Some("Apothecary Vesper")
    );
    assert_eq!(active_quests[0].target_floor, Some(1));
    assert_eq!(
        active_quests[0].progress.as_deref(),
        Some("0 / 2 Luminous Moss Cap")
    );
    assert!(!active_quests[0].ready_to_turn_in);

    // Descend to Floor 1 and verify two harvestable flora clusters materialized.
    runtime.run_turn("move south").expect("move to gate");
    runtime
        .run_turn("do descent_gate:descend_floor_1")
        .expect("queue floor 1");
    runtime.generate_pending_floor().expect("generate floor 1");

    let flora_rooms: Vec<(String, String, String)> = {
        let exported = runtime.export_state().expect("export state");
        let floor = exported
            .generated_world
            .floors
            .get(&1)
            .expect("floor 1 exists");
        floor
            .rooms
            .iter()
            .flat_map(|room| {
                room.features
                    .iter()
                    .filter(|f| f.id.starts_with("quest_flora_starter_luminous_moss_"))
                    .map(|f| (room.id.clone(), f.id.clone(), f.interactions[0].id.clone()))
                    .collect::<Vec<_>>()
            })
            .collect()
    };
    assert_eq!(
        flora_rooms.len(),
        2,
        "Floor 1 should materialize 2 harvestable flora clusters"
    );

    // Harvest both clusters.
    for (room_id, feature_id, interaction_id) in flora_rooms {
        runtime = move_runtime_to_room(runtime, Arc::clone(&dialogue), &room_id);
        runtime
            .run_turn(&format!("do {feature_id}:{interaction_id}"))
            .expect("harvest flora");
    }

    let ready_quests = runtime.quest_summaries().expect("ready quests");
    assert_eq!(
        ready_quests[0].progress.as_deref(),
        Some("2 / 2 Luminous Moss Cap")
    );
    assert!(ready_quests[0].ready_to_turn_in);

    // Return to Guild Hall and turn in to Elda.
    runtime = move_runtime_to_room(runtime, Arc::clone(&dialogue), "guild_hall");
    let elda_options = runtime
        .panel_options(&PanelDataSource::ActorInteractions)
        .expect("actor interactions");
    assert!(
        elda_options
            .iter()
            .any(|opt| opt.id == "elda:complete_quest_starter_luminous_moss"),
        "Elda should offer Turn In interaction once items are gathered: {elda_options:?}"
    );

    let before_state = runtime.export_state().expect("state before turn-in");
    let gold_before = before_state.actor_stat("player", "gold");
    let draught_before = before_state.item_count("herb_draught");

    let turn_in_outcome = runtime
        .run_turn("do elda:complete_quest_starter_luminous_moss")
        .expect("turn in quest");
    assert!(
        turn_in_outcome.lines.iter().any(|line| {
            line.kind == NarrativeLineKind::Speech && line.speaker.as_deref() == Some("Elda")
        }),
        "turning in a commission should trigger Elda's grounded thank-you speech"
    );

    let after_state = runtime.export_state().expect("state after turn-in");
    assert_eq!(after_state.item_count("quest_luminous_moss_cap"), 0);
    assert_eq!(after_state.actor_stat("player", "gold"), gold_before + 45);
    assert_eq!(after_state.item_count("herb_draught"), draught_before + 1);
    assert!(
        after_state
            .generated_world
            .chronicle
            .facts
            .iter()
            .any(|fact| {
                fact.id == "vesper_luminous_draughts"
                    && fact.visibility == WorldFactVisibility::Public
            }),
        "completing the commission should record its public WorldFact"
    );
    assert!(
        after_state
            .generated_world
            .chronicle
            .rumors
            .iter()
            .any(|rumor| rumor.contains("Luminous Moss for the Apothecary")
                && !rumor.contains("Lyra")),
        "rumor should celebrate the completed commission without leaking the player's name"
    );

    let completed_quests = runtime.quest_summaries().expect("completed quests");
    assert_eq!(completed_quests.len(), 1);
    assert_eq!(completed_quests[0].status, "completed");
    assert!(!completed_quests[0].ready_to_turn_in);
    assert!(completed_quests[0].lore.is_some());
}

#[test]
fn monster_drop_gathering_quests_attach_drops_to_regular_floor_monsters() {
    let pack = load_lyra_pack();
    let skeleton = build_floor_skeleton(1, 42);
    let spec = scripted_dungeon_floor(&pack, 1);
    let mut floor = materialize_floor(&skeleton, &spec, &pack);

    let quest = GeneratedQuest {
        id: "gather_glands".to_string(),
        title: "Venom Glands for the Alchemist".to_string(),
        patron_name: "Alchemist Corin".to_string(),
        story: "Needs venom glands from Floor 1 creatures.".to_string(),
        target_floor: 1,
        status: QuestStatus::Active,
        objective: QuestObjective::GatherItems {
            item_id: "quest_venom_gland".to_string(),
            item_label: "Venom Gland".to_string(),
            item_description: "A pungent alchemical reagent.".to_string(),
            required_count: 2,
            source: GatherSource::MonsterDrop,
        },
        reward: QuestReward {
            gold: 40,
            xp: 30,
            reward_item_id: None,
        },
        lore: None,
    };

    materialize_floor_quests(&mut floor, &[quest], &pack, &[], &[]);

    let total_drop_count: u32 = floor
        .actors
        .iter()
        .filter(|actor| {
            actor.attackable && floor.guardian_actor_id.as_deref() != Some(actor.id.as_str())
        })
        .filter_map(|actor| actor.drops.get("quest_venom_gland"))
        .map(|spec| match spec {
            DropSpec::Always(n) => *n,
            _ => 0,
        })
        .sum();
    assert_eq!(total_drop_count, 2);
}
