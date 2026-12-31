//! Test tier: integration

use cinder_core::content::loader::load_named_pack;
use cinder_core::content::types::ContentPack;
use cinder_core::engine::dialogue::{
    ConversationMemorySummaryRequest, DialogueGenerator, DialogueRequest, MenuIntentDecision,
    MenuIntentRequest,
};
use cinder_core::engine::dungeon::{
    DungeonFloorRequest, GeneratedCommissionSpec, GeneratedFloorSpec, QuestSiteDraft,
    build_quest_history_digest, commission_from_spec_with_history, fallback_floor_spec,
};
use cinder_core::engine::narrative::NarrativeLineKind;
use cinder_core::engine::runtime::CinderRuntime;
use cinder_core::engine::state::WorldState;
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
    let ch1 = commission_from_spec_with_history(&ch1_spec, 2, &pack, &state.generated_world.quests)
        .expect("build ch1");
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

    // Accept Chapter 1, generate Floor 2, study the site, and turn in to Elda.
    runtime
        .run_turn(&format!("do quest_board:accept_quest_{ch1_id}"))
        .expect("accept ch1");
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
    runtime = move_runtime_to_room(runtime, Arc::clone(&dialogue), "guild_hall");
    runtime
        .run_turn(&format!("do elda:complete_quest_{ch1_id}"))
        .expect("complete ch1");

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
    let ch2 =
        commission_from_spec_with_history(&ch2_spec, 3, &pack, &after_ch1.generated_world.quests)
            .expect("build ch2");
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

    // Reading Chapter 2 on the board displays its Story Arc banner.
    let read_ch2 = runtime
        .run_turn(&format!("do quest_board:read_quest_{ch2_id}"))
        .expect("read ch2");
    assert!(read_ch2.lines.iter().any(|l| {
        l.kind == NarrativeLineKind::Note
            && l.text.contains("Story Arc: The Sealed Archive (Part 2)")
    }));

    // Accepting Chapter 2 surfaces arc_title & chain_step in quest_summaries().
    runtime
        .run_turn(&format!("do quest_board:accept_quest_{ch2_id}"))
        .expect("accept ch2");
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
    let state = WorldState::new(&pack);
    let requests = Arc::new(Mutex::new(Vec::new()));
    let dialogue: Arc<dyn DialogueGenerator> = Arc::new(CapturingDialogue {
        requests: Arc::clone(&requests),
    });
    let mut runtime = CinderRuntime::with_dialogue_generator(pack, state, Arc::clone(&dialogue))
        .expect("build runtime");

    // Before accepting: Elda sees the posted commission on the board.
    runtime
        .run_turn("talk to elda What is posted on the board?")
        .expect("ask Elda before accept");
    {
        let captured = requests.lock().expect("lock");
        let elda_req = captured.last().expect("elda request");
        assert!(
            elda_req.subtext_notes.iter().any(|n| n
                .contains("Currently posted on the Guild Commission Board")
                && n.contains("Luminous Moss for the Apothecary")),
            "Elda should know posted board commissions: {:?}",
            elda_req.subtext_notes
        );
    }

    // Accept the starter commission.
    runtime
        .run_turn("do quest_board:accept_quest_starter_luminous_moss")
        .expect("accept starter");

    // Elda (QuestRegistrar) knows the adventurer holds the active commission + progress.
    runtime
        .run_turn("talk to elda How is my commission looking?")
        .expect("ask Elda after accept");
    {
        let captured = requests.lock().expect("lock");
        let elda_req = captured.last().expect("elda request");
        assert!(
            elda_req
                .subtext_notes
                .iter()
                .any(|n| n.contains("Guild commissions currently logged")
                    && n.contains("0 / 2 Luminous Moss Cap")),
            "Elda should know the adventurer's active commission progress: {:?}",
            elda_req.subtext_notes
        );
    }

    // Maren (PublicRumorListener, NOT QuestRegistrar) does NOT see the player's private active log!
    runtime = move_runtime_to_room(runtime, Arc::clone(&dialogue), "guild_exchange");
    runtime
        .run_turn("talk to maren Any news from the board?")
        .expect("ask Maren");
    {
        let captured = requests.lock().expect("lock");
        let maren_req = captured.last().expect("maren request");
        assert!(
            !maren_req
                .subtext_notes
                .iter()
                .any(|n| n.contains("Guild commissions currently logged")),
            "Maren must not automatically see private active commissions: {:?}",
            maren_req.subtext_notes
        );
    }

    // Clear Floor 1's Guardian so Maren posts a Floor 2 commission, then ask Maren:
    // she sees both the public board listing and that she personally posted it!
    {
        let mut st = runtime.export_state().expect("st");
        st.pending_floor_generation = Some(1);
        let content = (*runtime.content()).clone();
        runtime = CinderRuntime::with_dialogue_generator(content, st, Arc::clone(&dialogue))
            .expect("rebuild");
    }
    runtime.generate_pending_floor().expect("gen floor 1");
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
    runtime = move_runtime_to_room(runtime, Arc::clone(&dialogue), "guild_exchange");
    runtime
        .run_turn("talk to maren Heard of any new commissions?")
        .expect("ask Maren after f1");
    {
        let captured = requests.lock().expect("lock");
        let maren_req = captured.last().expect("maren request");
        assert!(
            maren_req.subtext_notes.iter().any(|n| n
                .contains("Currently posted on the Guild Commission Board")
                && n.contains("Floor 2")),
            "Maren (PublicRumorListener) should know publicly posted board commissions: {:?}",
            maren_req.subtext_notes
        );
        assert!(
            maren_req
                .subtext_notes
                .iter()
                .any(|n| n.contains("Guild commissions YOU personally posted on the board")),
            "Maren should know when a commission on the board was posted by her: {:?}",
            maren_req.subtext_notes
        );
    }
}

#[test]
fn dynamic_surface_patron_discovery_rotates_authored_townsfolk_and_skips_nonverbal_or_empty_packs()
{
    let pack = load_lyra_pack();
    let mut state = WorldState::new(&pack);

    // Prefers non-registrar verbal surface NPCs: Maren, then Seraphine, then Elda.
    // Never picks Lyra (player) or Tansy (nonverbal pet).
    let p1 = cinder_core::engine::dungeon::pick_surface_patron(&pack, &state).expect("p1");
    assert_eq!(p1.actor_id.as_deref(), Some("maren"));

    let mut q1 = state.generated_world.quests[0].clone();
    q1.id = "q_maren".to_string();
    q1.patron_actor_id = p1.actor_id.clone();
    q1.patron_name = p1.name.clone();
    state.generated_world.quests.push(q1);

    let p2 = cinder_core::engine::dungeon::pick_surface_patron(&pack, &state).expect("p2");
    assert_eq!(p2.actor_id.as_deref(), Some("seraphine"));

    let mut q2 = state.generated_world.quests[0].clone();
    q2.id = "q_seraphine".to_string();
    q2.patron_actor_id = p2.actor_id.clone();
    q2.patron_name = p2.name.clone();
    state.generated_world.quests.push(q2);

    let p3 = cinder_core::engine::dungeon::pick_surface_patron(&pack, &state).expect("p3");
    assert_eq!(p3.actor_id.as_deref(), Some("elda"));

    // Pack with no non-player surface NPCs gracefully returns None.
    let mut empty_pack = pack.clone();
    empty_pack.actors.retain(|a| a.id == "player");
    assert!(cinder_core::engine::dungeon::pick_surface_patron(&empty_pack, &state).is_none());
}
