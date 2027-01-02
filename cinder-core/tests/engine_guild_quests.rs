//! Test tier: integration

mod support;

use cinder_core::content::loader::load_named_pack;
use cinder_core::content::types::{ContentPack, DropSpec};
use cinder_core::engine::dialogue::{
    ConversationMemorySummaryRequest, DialogueGenerator, DialogueRequest, MenuIntentDecision,
    MenuIntentRequest,
};
use cinder_core::engine::dungeon::{
    DungeonFloorRequest, GatherSource, GeneratedCommissionSpec, GeneratedFloorSpec, GeneratedQuest,
    QuestObjective, QuestReward, QuestStatus, WorldFactVisibility, build_floor_skeleton,
    commission_from_spec, materialize_floor, materialize_floor_quests,
};
use cinder_core::engine::narrative::NarrativeLineKind;
use cinder_core::engine::runtime::CinderRuntime;
use cinder_core::engine::state::WorldState;
use cinder_core::engine::test_fixtures::sample_dungeon_floor;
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
        Ok(sample_dungeon_floor(request))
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
fn flora_gathering_quest_materializes_on_floor_1_and_auto_completes_on_harvest() {
    let pack = load_lyra_pack();
    let mut state = WorldState::new(&pack);
    assert!(
        state.generated_world.quests.is_empty(),
        "new run should start with no hardcoded starter quest"
    );
    let spec = GeneratedCommissionSpec {
        archetype: "gather_flora".into(),
        title: "Luminous Moss for the Exchange".into(),
        patron_name: "Maren".into(),
        story: "Maren needs fresh caps of pale bioluminescent moss from Floor 1.".into(),
        target_label: "Luminous Moss Cap".into(),
        target_description: "A velvety cap of subterranean moss.".into(),
        location_label: "Near the damp flagstones by the stairs".into(),
        location_inspect: "Pale emerald moss clings to the damp flagstones.".into(),
        required_count: 2,
        lore_fact_id: "maren_luminous_draughts".into(),
        lore_topics: vec!["Maren".into(), "luminous moss".into()],
        lore_statement: "Maren brews night-sight draughts from Floor 1 bioluminescent moss.".into(),
        ..Default::default()
    };
    let mut quest = commission_from_spec(&spec, 1, &pack).expect("build flora commission");
    quest.status = QuestStatus::Active;
    quest.patron_actor_id = Some("maren".into());
    quest.reward = QuestReward {
        gold: 45,
        xp: 35,
        reward_item_id: Some("herb_draught".into()),
    };
    let flora_id_prefix = format!("quest_flora_{}_", quest.id);
    let item_id = format!("item_{}", quest.id);
    state.generated_world.quests.push(quest);
    let prompts = Arc::new(Mutex::new(Vec::new()));
    let dialogue: Arc<dyn DialogueGenerator> = Arc::new(RecordingDialogue {
        prompts: Arc::clone(&prompts),
    });
    let mut runtime = CinderRuntime::with_dialogue_generator(pack, state, Arc::clone(&dialogue))
        .expect("build runtime");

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
            .flat_map(|room| room.features.iter().map(move |feature| (room, feature)))
            .filter(|(_, feature)| feature.id.starts_with(&flora_id_prefix))
            .map(|(room, feature)| {
                assert_eq!(feature.label, spec.target_label);
                assert_eq!(feature.inspect_text, spec.location_inspect);
                assert_eq!(feature.interactions[0].label, "Harvest Luminous Moss Cap");
                (
                    room.id.clone(),
                    feature.id.clone(),
                    feature.interactions[0].id.clone(),
                )
            })
            .collect()
    };
    assert_eq!(
        flora_rooms.len(),
        2,
        "Floor 1 should materialize 2 harvestable flora clusters"
    );

    let before_state = runtime.export_state().expect("state before harvest");
    let gold_before = before_state.actor_stat("player", "gold");
    let draught_before = before_state.item_count("herb_draught");

    // Harvest both clusters -> quest completes automatically on the second cluster!
    for (index, (room_id, feature_id, interaction_id)) in flora_rooms.into_iter().enumerate() {
        runtime = move_runtime_to_room(runtime, Arc::clone(&dialogue), &room_id);
        let turn = runtime
            .run_turn(&format!("do {feature_id}:{interaction_id}"))
            .expect("harvest flora");
        assert_eq!(
            turn.lines.iter().any(|line| {
                line.kind == NarrativeLineKind::Note
                    && line.speaker.as_deref() == Some("Guild Commission Fulfilled")
                    && line.text.contains("Luminous Moss for the Exchange")
                    && line.text.contains("45 Gold")
            }),
            index == 1,
            "expected the completion note only on the final harvest"
        );
    }

    let after_state = runtime.export_state().expect("state after auto-complete");
    assert_eq!(after_state.item_count(&item_id), 0);
    assert_eq!(after_state.actor_stat("player", "gold"), gold_before + 45);
    assert_eq!(after_state.item_count("herb_draught"), draught_before + 1);
    assert!(
        after_state
            .generated_world
            .chronicle
            .facts
            .iter()
            .any(|fact| {
                fact.id == "maren_luminous_draughts"
                    && fact.visibility == WorldFactVisibility::Public
            }),
        "completing the quest should record its public WorldFact"
    );
    assert!(
        after_state
            .generated_world
            .chronicle
            .rumors
            .iter()
            .any(
                |rumor| rumor.contains("Luminous Moss for the Exchange") && !rumor.contains("Lyra")
            ),
        "rumor should celebrate the completed quest without leaking the player's name"
    );

    let completed_quests = runtime.quest_summaries().expect("completed quests");
    assert_eq!(completed_quests.len(), 1);
    assert_eq!(completed_quests[0].status, "completed");
    assert!(!completed_quests[0].ready_to_turn_in);
    assert!(completed_quests[0].lore.is_some());
    assert!(prompts.lock().expect("lock prompts").is_empty());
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
        patron_actor_id: None,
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
        arc_id: None,
        arc_title: None,
        follows_quest_id: None,
        chain_step: None,
        arc_stage: None,
        finale: None,
    };

    let mut quests = vec![quest];
    materialize_floor_quests(&mut floor, &mut quests, &pack, &[], &[]);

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
