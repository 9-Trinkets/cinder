//! Test tier: integration

use cinder_core::content::loader::load_named_pack;
use cinder_core::content::types::{ContentPack, PanelDataSource};
use cinder_core::engine::dialogue::{
    ConversationMemorySummaryRequest, DialogueGenerator, DialogueRequest, MenuIntentDecision,
    MenuIntentRequest,
};
use cinder_core::engine::dungeon::{
    DungeonFloorRequest, GeneratedCommissionSpec, GeneratedFloorSpec, QuestObjective,
    QuestSiteDraft, QuestStatus, WorldFactVisibility, commission_from_spec, fallback_floor_spec,
};
use cinder_core::engine::narrative::NarrativeLineKind;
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
        Ok("Thank you—I was beginning to think this would never reach me down here.".to_string())
    }

    fn clarify_menu_intent(
        &self,
        _request: &MenuIntentRequest,
    ) -> Result<MenuIntentDecision, String> {
        Err("unused in quest variety test".to_string())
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
fn investigate_site_studies_two_lore_sites_with_no_fetch_items_and_turns_in_to_elda() {
    let pack = load_lyra_pack();
    let mut state = WorldState::new(&pack);
    let spec = GeneratedCommissionSpec {
        archetype: "investigate_site".to_string(),
        title: "Glyphs of the Second Stratum".to_string(),
        patron_name: "Scribe Veyra of the High Archive".to_string(),
        story: "Scribe Veyra needs two carved survey markers examined on Floor 2.".to_string(),
        sites: vec![
            QuestSiteDraft {
                label: "Cracked Boundary Stele".to_string(),
                inspect_text: "A basalt pillar scored with deep vertical runes.".to_string(),
                clue: "The stele dates this floor centuries before the surface Guild.".to_string(),
            },
            QuestSiteDraft {
                label: "Sunken Waystone Plinth".to_string(),
                inspect_text: "A half-buried ring of brass and pale stone.".to_string(),
                clue: "Matching runes confirm the strata were deliberately sealed.".to_string(),
            },
        ],
        lore_fact_id: "second_stratum_seals".to_string(),
        lore_topics: vec!["Scribe Veyra".to_string(), "Boundary Stele".to_string()],
        lore_statement:
            "Ancient survey markers on Floor 2 prove the Labyrinth's strata were intentionally sealed."
                .to_string(),
        ..Default::default()
    };
    let mut quest = commission_from_spec(&spec, 2, &pack).expect("build investigation quest");
    quest.status = cinder_core::engine::dungeon::QuestStatus::Active;
    let quest_id = quest.id.clone();
    state.generated_world.quests.push(quest);
    assert!(
        state.opportunities.is_empty(),
        "assignment is not a player choice"
    );

    let prompts = Arc::new(Mutex::new(Vec::new()));
    let dialogue: Arc<dyn DialogueGenerator> = Arc::new(RecordingDialogue {
        prompts: Arc::clone(&prompts),
    });
    let mut runtime = CinderRuntime::with_dialogue_generator(pack, state, Arc::clone(&dialogue))
        .expect("build runtime");

    let active = runtime.quest_summaries().expect("active");
    let inv_quest = active
        .iter()
        .find(|q| q.quest_id == quest_id)
        .expect("active investigation");
    assert_eq!(inv_quest.kind, "investigation");
    assert_eq!(inv_quest.progress.as_deref(), Some("0 / 2 sites examined"));
    assert!(!inv_quest.ready_to_turn_in);

    // Generate Floor 2 and verify two studyable lore sites materialized.
    {
        let mut st = runtime.export_state().expect("st");
        st.pending_floor_generation = Some(2);
        let content = (*runtime.content()).clone();
        runtime = CinderRuntime::with_dialogue_generator(content, st, Arc::clone(&dialogue))
            .expect("rebuild");
    }
    runtime.generate_pending_floor().expect("generate floor 2");

    let site_targets: Vec<(String, String, String)> = {
        let exported = runtime.export_state().expect("exported");
        let floor2 = exported.generated_world.floors.get(&2).expect("floor 2");
        floor2
            .rooms
            .iter()
            .flat_map(|room| {
                room.features
                    .iter()
                    .filter(|f| f.id.starts_with(&format!("quest_site_{quest_id}_")))
                    .map(|f| (room.id.clone(), f.id.clone(), f.interactions[0].id.clone()))
                    .collect::<Vec<_>>()
            })
            .collect()
    };
    assert_eq!(
        site_targets.len(),
        2,
        "expected 2 investigation sites on Floor 2"
    );

    // Study first site -> emits Note clue and updates progress to 1 / 2.
    runtime = move_runtime_to_room(runtime, Arc::clone(&dialogue), &site_targets[0].0);
    let study1 = runtime
        .run_turn(&format!("do {}:{}", site_targets[0].1, site_targets[0].2))
        .expect("study site 1");
    assert!(study1.lines.iter().any(|l| {
        l.kind == NarrativeLineKind::Note
            && (l.text.contains("centuries") || l.text.contains("deliberately sealed"))
    }));
    let mid = runtime.quest_summaries().expect("mid");
    let mid_inv = mid
        .iter()
        .find(|q| q.quest_id == quest_id)
        .expect("mid inv");
    assert_eq!(mid_inv.progress.as_deref(), Some("1 / 2 sites examined"));
    assert!(!mid_inv.ready_to_turn_in);

    // Study second site -> auto-completes immediately with zero items carried!
    runtime = move_runtime_to_room(runtime, Arc::clone(&dialogue), &site_targets[1].0);
    runtime
        .run_turn(&format!("do {}:{}", site_targets[1].1, site_targets[1].2))
        .expect("study site 2");

    let after = runtime.export_state().expect("after");
    let record = after
        .opportunities
        .records()
        .find(|row| row.id == quest_id)
        .unwrap();
    assert_eq!(record.category, "investigate_site");
    assert_eq!(
        record.presented_turn, None,
        "do not infer a presentation from pursuit"
    );
    let selection = record.selection.as_ref().unwrap();
    let outcome = record.outcome.as_ref().unwrap();
    assert_eq!(selection.code, "studied_site");
    assert_eq!(outcome.code, "completed");
    assert!(selection.turn < outcome.turn);
    assert!(after.generated_world.chronicle.facts.iter().any(|fact| {
        fact.id == "second_stratum_seals" && fact.visibility == WorldFactVisibility::Public
    }));
    let done = runtime.quest_summaries().expect("done");
    let done_inv = done
        .iter()
        .find(|q| q.quest_id == quest_id)
        .expect("done inv");
    assert_eq!(done_inv.status, "completed");
    assert_eq!(done_inv.kind, "investigation");
}

#[test]
fn deliver_parcel_collects_from_floor_npc_and_delivers_to_elda() {
    let pack = load_lyra_pack();
    let mut state = WorldState::new(&pack);
    let spec = GeneratedCommissionSpec {
        archetype: "deliver_parcel".to_string(),
        title: "Survey Dispatch from Floor 2".to_string(),
        patron_name: "Bram the Tinker".to_string(),
        story: "Bram needs a wax-sealed cipher tube carried from Floor 2 back to Elda at the Guild Hall."
            .to_string(),
        target_label: "Wax-Sealed Cipher Tube".to_string(),
        target_description: "A cushioned brass tube stamped with Bram's wax mark.".to_string(),
        recipient_name: "Bram the Tinker".to_string(),
        recipient_role_hint: "a soot-streaked smith on Floor 2".to_string(),
        delivery_note: "Bram presses the wax-sealed tube into your hands with quiet relief."
            .to_string(),
        lore_fact_id: "corin_cipher_lens".to_string(),
        lore_topics: vec!["Bram the Tinker".to_string(), "cipher tube".to_string()],
        lore_statement: "Floor 2 delvers send wax-sealed brass tubes back to the Guild Hall."
            .to_string(),
        ..Default::default()
    };
    let mut quest = commission_from_spec(&spec, 2, &pack).expect("build delivery quest");
    quest.status = cinder_core::engine::dungeon::QuestStatus::Active;
    let quest_id = quest.id.clone();
    let parcel_id = match &quest.objective {
        QuestObjective::DeliverParcel { parcel_item_id, .. } => parcel_item_id.clone(),
        _ => panic!("expected deliver_parcel"),
    };
    state.generated_world.quests.push(quest);

    let prompts = Arc::new(Mutex::new(Vec::new()));
    let dialogue: Arc<dyn DialogueGenerator> = Arc::new(RecordingDialogue {
        prompts: Arc::clone(&prompts),
    });
    let mut runtime = CinderRuntime::with_dialogue_generator(pack, state, Arc::clone(&dialogue))
        .expect("build runtime");

    // Before picking up the parcel from Floor 2's NPC: player doesn't have it yet,
    // ready_to_turn_in is false, and Elda does NOT offer Deliver.
    assert_eq!(
        runtime.export_state().expect("st").item_count(&parcel_id),
        0
    );
    let elda_opts = runtime
        .panel_options(&PanelDataSource::ActorInteractions)
        .expect("elda interactions");
    assert!(
        !elda_opts.iter().any(|opt| opt.id.contains(&quest_id)),
        "Elda must not offer Deliver before parcel is collected: {elda_opts:?}"
    );
    let active = runtime.quest_summaries().expect("active");
    let delivery = active
        .iter()
        .find(|q| q.quest_id == quest_id)
        .expect("active delivery");
    assert_eq!(delivery.kind, "delivery");
    assert!(!delivery.ready_to_turn_in);

    // Generate Floor 2: sender NPC is bound on Floor 2.
    {
        let mut st = runtime.export_state().expect("st");
        st.pending_floor_generation = Some(2);
        let content = (*runtime.content()).clone();
        runtime = CinderRuntime::with_dialogue_generator(content, st, Arc::clone(&dialogue))
            .expect("rebuild");
    }

    runtime.generate_pending_floor().expect("generate floor 2");

    let (sender_id, sender_room) = {
        let exported = runtime.export_state().expect("exported");
        let q = exported
            .generated_world
            .quests
            .iter()
            .find(|q| q.id == quest_id)
            .expect("delivery quest");
        let rid = match &q.objective {
            QuestObjective::DeliverParcel {
                recipient_actor_id, ..
            } => recipient_actor_id
                .clone()
                .expect("sender actor_id bound on Floor 2"),
            _ => panic!("expected deliver_parcel"),
        };
        let room = exported
            .generated_world
            .floors
            .get(&2)
            .expect("floor 2")
            .actors
            .iter()
            .find(|a| a.id == rid)
            .expect("sender actor on floor 2")
            .room_id
            .clone();
        (rid, room)
    };

    // Visit Floor 2's NPC: they offer Collect · <Parcel>, handing over the parcel!
    runtime = move_runtime_to_room(runtime, Arc::clone(&dialogue), &sender_room);
    let npc_opts = runtime
        .panel_options(&PanelDataSource::ActorInteractions)
        .expect("npc interactions");
    assert!(
        npc_opts
            .iter()
            .any(|opt| opt.id == format!("{sender_id}:collect_quest_{quest_id}")),
        "floor NPC should offer Collect parcel interaction: {npc_opts:?}"
    );
    let collect_outcome = runtime
        .run_turn(&format!("do {sender_id}:collect_quest_{quest_id}"))
        .expect("collect parcel");
    assert!(
        collect_outcome
            .lines
            .iter()
            .any(|l| l.text.contains("Bram presses the wax-sealed tube"))
    );
    assert_eq!(
        runtime.export_state().expect("st").item_count(&parcel_id),
        1
    );
    let after_collect = runtime.quest_summaries().expect("after collect");
    assert!(
        after_collect
            .iter()
            .find(|q| q.quest_id == quest_id)
            .expect("delivery summary")
            .ready_to_turn_in
    );

    // Return to Guild Hall: Elda now offers Deliver · <Quest>, completing the delivery!
    runtime = move_runtime_to_room(runtime, Arc::clone(&dialogue), "guild_hall");
    let elda_opts = runtime
        .panel_options(&PanelDataSource::ActorInteractions)
        .expect("elda interactions after collect");
    assert!(
        elda_opts
            .iter()
            .any(|opt| opt.id == format!("elda:deliver_quest_{quest_id}")),
        "Elda should offer Deliver once parcel is collected: {elda_opts:?}"
    );
    let gold_before = runtime
        .export_state()
        .expect("st")
        .actor_stat("player", "gold");
    let deliver_outcome = runtime
        .run_turn(&format!("do elda:deliver_quest_{quest_id}"))
        .expect("deliver parcel to Elda");
    assert!(
        deliver_outcome
            .lines
            .iter()
            .any(|l| l.kind == NarrativeLineKind::Speech && l.speaker.as_deref() == Some("Elda")),
        "delivering parcel to Elda should trigger her grounded speech reaction"
    );
    assert!(deliver_outcome.lines.iter().any(|line| {
        line.kind == NarrativeLineKind::Note
            && line.speaker.as_deref() == Some("Guild Commission Fulfilled")
            && line.text.contains("Reward issued:")
    }));

    let after = runtime.export_state().expect("after");
    assert_eq!(after.item_count(&parcel_id), 0);
    assert!(after.actor_stat("player", "gold") > gold_before);
    assert!(
        after
            .generated_world
            .quests
            .iter()
            .find(|q| q.id == quest_id)
            .is_some_and(|q| q.status == QuestStatus::Completed)
    );
    assert!(
        after
            .generated_world
            .chronicle
            .facts
            .iter()
            .any(|f| f.id == "corin_cipher_lens" && f.visibility == WorldFactVisibility::Public)
    );
}

#[test]
fn delivery_keeps_the_parcel_separate_from_its_exchange_destination() {
    let pack = load_lyra_pack();
    let mut state = WorldState::new(&pack);
    let spec = GeneratedCommissionSpec {
        archetype: "deliver_parcel".to_string(),
        title: "A Relic for the Exchange".to_string(),
        story: "Berelith needs a relic carried up to Maren at the Provisioner's Exchange."
            .to_string(),
        target_label: "Provisioner's Exchange".to_string(),
        parcel_label: "Silver Survey Relic".to_string(),
        recipient_name: "Berelith".to_string(),
        delivery_destination_actor_id: "maren".to_string(),
        ..Default::default()
    };
    let mislabeled_spec = GeneratedCommissionSpec {
        parcel_label: "the Provisioner’s Exchange".to_string(),
        ..spec.clone()
    };
    let repaired =
        commission_from_spec(&mislabeled_spec, 7, &pack).expect("build repaired delivery");
    assert!(
        matches!(repaired.objective, QuestObjective::DeliverParcel { parcel_label, .. }
        if parcel_label == "Sealed Guild Dispatch")
    );

    let mut quest = commission_from_spec(&spec, 7, &pack).expect("build delivery");
    quest.status = QuestStatus::Active;
    let parcel_id = format!("parcel_{}", quest.id);
    let quest_id = quest.id.clone();
    state.generated_world.quests.push(quest);
    state.add_item(&parcel_id);
    state.current_room_id = "guild_hall".to_string();
    let dialogue: Arc<dyn DialogueGenerator> = Arc::new(RecordingDialogue {
        prompts: Arc::new(Mutex::new(Vec::new())),
    });
    let runtime =
        CinderRuntime::with_dialogue_generator(pack, state, Arc::clone(&dialogue)).unwrap();
    let journal = runtime.quest_summaries().unwrap();
    assert!(
        journal[0]
            .summary
            .contains("Collect Silver Survey Relic from Berelith on Floor 7")
    );
    assert!(
        journal[0]
            .summary
            .contains("deliver it to The Provisioner's Exchange")
    );
    assert_eq!(
        runtime.content().item(&parcel_id).unwrap().label,
        "Silver Survey Relic"
    );
    assert!(
        !runtime
            .panel_options(&PanelDataSource::ActorInteractions)
            .unwrap()
            .iter()
            .any(|opt| opt.id == format!("elda:deliver_quest_{quest_id}"))
    );

    let runtime = move_runtime_to_room(runtime, dialogue, "guild_exchange");
    let command = format!("maren:deliver_quest_{quest_id}");
    assert!(
        runtime
            .panel_options(&PanelDataSource::ActorInteractions)
            .unwrap()
            .iter()
            .any(|opt| opt.id == command)
    );
    runtime
        .run_turn(&format!("do {command}"))
        .expect("deliver to Maren");
    assert_eq!(runtime.quest_summaries().unwrap()[0].status, "completed");
    assert_eq!(runtime.export_state().unwrap().item_count(&parcel_id), 0);
}
