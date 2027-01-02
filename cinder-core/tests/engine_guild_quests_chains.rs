//! Test tier: integration

use cinder_core::content::loader::load_named_pack;
use cinder_core::content::types::ContentPack;
use cinder_core::engine::dialogue::{
    ConversationMemorySummaryRequest, DialogueGenerator, DialogueRequest, MenuIntentDecision,
    MenuIntentRequest,
};
use cinder_core::engine::dungeon::{
    DungeonFloorRequest, GeneratedCommissionSpec, GeneratedFloorSpec, QuestSiteDraft,
    build_quest_history_digest, commission_from_spec_with_history,
};
use cinder_core::engine::runtime::CinderRuntime;
use cinder_core::engine::state::WorldState;
use cinder_core::engine::test_fixtures::sample_dungeon_floor;
use std::sync::{Arc, Mutex};

struct CapturingDialogue {
    requests: Arc<Mutex<Vec<DialogueRequest>>>,
}

impl DialogueGenerator for CapturingDialogue {
    fn generate(&self, request: &DialogueRequest) -> Result<String, String> {
        self.requests.lock().expect("lock").push(request.clone());
        Ok("The Guild board has plenty of work waiting for steady blades.".to_string())
    }

    fn clarify_menu_intent(
        &self,
        _request: &MenuIntentRequest,
    ) -> Result<MenuIntentDecision, String> {
        Err("unused in chain test".to_string())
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
fn multi_stage_quest_chain_links_arc_steps_and_advances_world_chronicle() {
    let pack = load_lyra_pack();
    let mut state = WorldState::new(&pack);

    let ch1_spec = GeneratedCommissionSpec {
        archetype: "investigate_site".to_string(),
        title: "Echoes of the Sealed Archive".to_string(),
        patron_name: "Scribe Veyra".to_string(),
        story: "Scribe Veyra asks you to study twin survey markers on Floor 2.".to_string(),
        sites: vec![QuestSiteDraft {
            label: "Cracked Boundary Stele".to_string(),
            inspect_text: "A basalt stele carved with survey glyphs.".to_string(),
            clue: "The glyphs match an older Guild cipher from Floor 3.".to_string(),
        }],
        lore_fact_id: "sealed_archive_cipher".to_string(),
        lore_topics: vec!["Scribe Veyra".to_string(), "Sealed Archive".to_string()],
        lore_statement: "Twin survey steles on Floor 2 carry a cipher pointing to Floor 3."
            .to_string(),
        arc_id: "sealed_archive".to_string(),
        arc_title: "The Sealed Archive".to_string(),
        ..Default::default()
    };
    let mut ch1 =
        commission_from_spec_with_history(&ch1_spec, 2, &pack, &state.generated_world.quests)
            .expect("build ch1");
    ch1.status = cinder_core::engine::dungeon::QuestStatus::Active;
    assert_eq!(ch1.arc_title.as_deref(), Some("The Sealed Archive"));
    assert_eq!(ch1.chain_step, Some(1));
    let ch1_id = ch1.id.clone();
    state.generated_world.quests.push(ch1);

    let requests = Arc::new(Mutex::new(Vec::new()));
    let dialogue: Arc<dyn DialogueGenerator> = Arc::new(CapturingDialogue {
        requests: Arc::clone(&requests),
    });
    let mut runtime =
        CinderRuntime::with_dialogue_generator(pack.clone(), state, Arc::clone(&dialogue))
            .expect("build runtime");

    // Generate Floor 2 and study the site -> auto-completes Chapter 1!
    {
        let mut st = runtime.export_state().expect("st");
        st.pending_floor_generation = Some(2);
        let content = (*runtime.content()).clone();
        runtime = CinderRuntime::with_dialogue_generator(content, st, Arc::clone(&dialogue))
            .expect("rebuild");
    }
    runtime.generate_pending_floor().expect("gen floor 2");
    let (site_room, site_feat, site_act) = {
        let st = runtime.export_state().expect("st");
        let f2 = st.generated_world.floors.get(&2).expect("floor 2");
        f2.rooms
            .iter()
            .find_map(|room| {
                room.features
                    .iter()
                    .find(|f| f.id.starts_with(&format!("quest_site_{ch1_id}_")))
                    .map(|f| (room.id.clone(), f.id.clone(), f.interactions[0].id.clone()))
            })
            .expect("site on floor 2")
    };
    runtime = move_runtime_to_room(runtime, Arc::clone(&dialogue), &site_room);
    runtime
        .run_turn(&format!("do {site_feat}:{site_act}"))
        .expect("study site");

    // Completing Chapter 1 advances WorldChronicle.arcs with the uncovered lore clue!
    let mut after_ch1 = runtime.export_state().expect("after ch1");
    assert!(
        after_ch1
            .generated_world
            .chronicle
            .arcs
            .iter()
            .any(|arc| arc.id == "sealed_archive"
                && arc
                    .clues
                    .iter()
                    .any(|c| c.contains("cipher pointing to Floor 3"))),
        "completing an arc quest should advance WorldChronicle.arcs: {:?}",
        after_ch1.generated_world.chronicle.arcs
    );

    // History digest exposes ch1's quest_id and lore_statement for LeadDesigner/QuestDesigner.
    let history = build_quest_history_digest(&after_ch1.generated_world.quests);
    let ch1_brief = history
        .iter()
        .find(|b| b.quest_id == ch1_id)
        .expect("ch1 history brief");
    assert!(
        ch1_brief
            .lore_statement
            .as_deref()
            .is_some_and(|l| l.contains("cipher pointing to Floor 3"))
    );

    // Chapter 2 follows Chapter 1 and automatically gets Part 2 + inherited arc_title,
    // even if the LLM hallucinates a drifted arc_title!
    let ch2_spec = GeneratedCommissionSpec {
        archetype: "deliver_parcel".to_string(),
        title: "Cipher Rubbing for Floor 3".to_string(),
        patron_name: "Scribe Veyra".to_string(),
        story: "Carry the completed Floor 2 rubbing down to Scout Talia on Floor 3.".to_string(),
        target_label: "Cipher Rubbing Tube".to_string(),
        target_description: "A sealed scroll tube containing the Floor 2 cipher.".to_string(),
        recipient_name: "Scout Talia".to_string(),
        arc_title: "Secrets of the Crystal Depths".to_string(),
        follows_quest_id: ch1_id.clone(),
        ..Default::default()
    };
    let mut ch2 =
        commission_from_spec_with_history(&ch2_spec, 3, &pack, &after_ch1.generated_world.quests)
            .expect("build ch2");
    ch2.status = cinder_core::engine::dungeon::QuestStatus::Active;
    assert_eq!(ch2.arc_id.as_deref(), Some("sealed_archive"));
    assert_eq!(ch2.arc_title.as_deref(), Some("The Sealed Archive"));
    assert_eq!(ch2.follows_quest_id.as_deref(), Some(ch1_id.as_str()));
    assert_eq!(ch2.chain_step, Some(2));
    let ch2_id = ch2.id.clone();
    after_ch1.generated_world.quests.push(ch2);

    // Attempting to chain onto an UNCOMPLETED quest (ch2 is still Posted) must
    // drop the spurious sequel link and produce a clean standalone commission.
    let premature_ch3_spec = GeneratedCommissionSpec {
        archetype: "avenge_foe".to_string(),
        title: "Pursuit of the Frost Wraith".to_string(),
        patron_name: "Scout Kyra".to_string(),
        story: "A frost wraith has been stalking Floor 4 passages.".to_string(),
        quarry_name: "Frost Core Wraith".to_string(),
        quarry_inspect: "A wraith of jagged ice.".to_string(),
        target_label: "Frozen Core Shard".to_string(),
        target_description: "A crystalline core shard.".to_string(),
        arc_title: "Drifted Crystal Arc".to_string(),
        follows_quest_id: ch2_id.clone(),
        ..Default::default()
    };
    let premature_ch3 = commission_from_spec_with_history(
        &premature_ch3_spec,
        4,
        &pack,
        &after_ch1.generated_world.quests,
    )
    .expect("build standalone when parent uncompleted");
    assert_eq!(premature_ch3.arc_id, None);
    assert_eq!(premature_ch3.arc_title, None);
    assert_eq!(premature_ch3.follows_quest_id, None);
    assert_eq!(premature_ch3.chain_step, None);

    let content = (*runtime.content()).clone();
    runtime = CinderRuntime::with_dialogue_generator(content, after_ch1, Arc::clone(&dialogue))
        .expect("rebuild");

    // Active Chapter 2 surfaces arc_title & chain_step directly in quest_summaries().
    let summaries = runtime.quest_summaries().expect("summaries");
    let ch2_summary = summaries
        .iter()
        .find(|q| q.quest_id == ch2_id)
        .expect("ch2 summary");
    assert_eq!(ch2_summary.arc_title.as_deref(), Some("The Sealed Archive"));
    assert_eq!(ch2_summary.chain_step, Some(2));
}

#[test]
fn surface_npcs_are_grounded_in_guild_commissions_with_epistemic_privacy() {
    let pack = load_lyra_pack();
    let mut state = WorldState::new(&pack);
    let requests = Arc::new(Mutex::new(Vec::new()));
    let dialogue: Arc<dyn DialogueGenerator> = Arc::new(CapturingDialogue {
        requests: Arc::clone(&requests),
    });
    // Generate Floor 1 so the Storyteller activates a Floor 1 quest from Maren.
    state.pending_floor_generation = Some(1);
    let mut runtime = CinderRuntime::with_dialogue_generator(pack, state, Arc::clone(&dialogue))
        .expect("build runtime");
    runtime.generate_pending_floor().expect("generate floor 1");
    runtime = move_runtime_to_room(runtime, Arc::clone(&dialogue), "guild_hall");

    // Elda (QuestRegistrar) knows the adventurer holds the active Floor 1 quest + progress.
    runtime
        .run_turn("talk to elda How is my quest looking?")
        .expect("ask Elda");
    {
        let captured = requests.lock().expect("lock");
        let elda_req = captured.last().expect("elda request");
        assert!(
            elda_req
                .subtext_notes
                .iter()
                .any(|n| n.contains("Guild commissions currently logged")
                    && n.contains("Resonant Floor 1 Gland")),
            "Elda should know the adventurer's active quest progress: {:?}",
            elda_req.subtext_notes
        );
    }

    // Maren (patron of the Floor 1 quest, NOT QuestRegistrar) knows she posted it
    // but does NOT see Elda's private active-progress log!
    runtime = move_runtime_to_room(runtime, Arc::clone(&dialogue), "guild_exchange");
    runtime
        .run_turn("talk to maren Any news from the Guild?")
        .expect("ask Maren");
    {
        let captured = requests.lock().expect("lock");
        let maren_req = captured.last().expect("maren request");
        assert!(
            !maren_req
                .subtext_notes
                .iter()
                .any(|n| n.contains("Guild commissions currently logged")),
            "Maren must not automatically see private active quest progress: {:?}",
            maren_req.subtext_notes
        );
        assert!(
            maren_req
                .subtext_notes
                .iter()
                .any(|n| n.contains("Guild commissions YOU personally posted on the board")),
            "Maren should know about the Floor 1 quest she personally posted: {:?}",
            maren_req.subtext_notes
        );
    }
}

#[test]
fn surface_resident_discovery_lists_verbal_townsfolk_and_skips_pets_and_empty_packs() {
    let pack = load_lyra_pack();
    let state = WorldState::new(&pack);

    let residents = cinder_core::engine::dungeon::collect_surface_residents(&pack, &state);
    let ids: Vec<&str> = residents.iter().map(|r| r.actor_id.as_str()).collect();
    assert!(ids.contains(&"maren"));
    assert!(ids.contains(&"seraphine"));
    assert!(ids.contains(&"elda"));
    assert!(!ids.contains(&"player"));
    assert!(!ids.contains(&"tansy"));

    // Pack with no non-player surface NPCs returns empty cleanly.
    let mut empty_pack = pack.clone();
    empty_pack.actors.retain(|a| a.id == "player");
    assert!(
        cinder_core::engine::dungeon::collect_surface_residents(&empty_pack, &state).is_empty()
    );
}
