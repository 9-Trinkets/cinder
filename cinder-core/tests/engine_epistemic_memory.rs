//! Test tier: integration
//!
//! Integration tests for appearance-first encounters and strict separation of
//! individual NPC memory, anonymous public rumors, and GM-only world memory.

mod support;

use cinder_core::content::loader::load_named_pack;
use cinder_core::engine::dialogue::{DialogueRequest, ScriptedDialogueGenerator};
use cinder_core::engine::runtime::CinderRuntime;
use cinder_core::engine::state::WorldState;
use std::sync::Arc;
use support::scripted_dungeon_floor;

fn request_mentions_text(req: &DialogueRequest, needle: &str) -> bool {
    let lower = needle.to_ascii_lowercase();
    req.other_person_name.to_ascii_lowercase().contains(&lower)
        || req
            .character_notes
            .iter()
            .chain(req.setting_notes.iter())
            .chain(req.current_beat_notes.iter())
            .chain(req.subtext_notes.iter())
            .chain(req.response_notes.iter())
            .any(|note| note.to_ascii_lowercase().contains(&lower))
        || req
            .recent_memory_summary
            .as_deref()
            .is_some_and(|s| s.to_ascii_lowercase().contains(&lower))
        || req.recent_memory.iter().any(|line| {
            line.speaker_name.to_ascii_lowercase().contains(&lower)
                || line.text.to_ascii_lowercase().contains(&lower)
        })
}

#[test]
fn first_encounter_shows_only_appearance_and_keeps_conversations_private_per_npc() {
    let pack = load_named_pack("lyra", Some("en")).expect("load lyra pack");
    let state = WorldState::new(&pack);
    let dialogue = Arc::new(
        ScriptedDialogueGenerator::default()
            .with_reply(
                "elda",
                "Welcome to the Guild, traveler! What should I call you?",
            )
            .with_reply("maren", "Looking for supplies, stranger?"),
    );
    let log = dialogue.request_log();
    let runtime =
        CinderRuntime::with_dialogue_generator(pack, state, dialogue).expect("boot runtime");

    // Equip gear so visibly worn items appear in the visual appearance note.
    runtime.run_turn("equip apprentice_spellblade").unwrap();
    runtime.run_turn("equip guild_tunic").unwrap();

    // 1. First encounter with Elda: prompt must NEVER contain "Lyra", only appearance + gear!
    runtime
        .run_turn("talk to elda Hello, is this the Guild Hall?")
        .unwrap();
    {
        let logged = log.lock().unwrap();
        let first_elda = &logged[0];
        assert!(
            !request_mentions_text(first_elda, "Lyra"),
            "First encounter with Elda must NOT leak 'Lyra' anywhere in prompt: {first_elda:#?}"
        );
        assert!(
            first_elda.setting_notes.iter().any(|n| {
                n.contains("What you see of the adventurer:")
                    && n.contains("Apprentice Spellblade")
                    && n.contains("Guild Spellweaver Coat")
            }),
            "Expected visual appearance with equipped gear: {:?}",
            first_elda.setting_notes
        );
    }

    // 2. Introduce self to Elda -> Elda's subsequent encounter receives that conversation!
    runtime
        .run_turn("talk to elda My name is Lyra, pleased to meet you.")
        .unwrap();
    runtime
        .run_turn("talk to elda Do you remember my name?")
        .unwrap();
    {
        let logged = log.lock().unwrap();
        let third_elda = &logged[2];
        assert!(
            third_elda
                .recent_memory
                .iter()
                .any(|l| l.text.contains("My name is Lyra")),
            "Elda should derive Lyra's name from her own past conversation: {:?}",
            third_elda.recent_memory
        );
    }

    // 3. Walk west to Maren -> Maren has NEVER met the player, so she sees ZERO "Lyra"
    //    and ZERO leaked conversation from Elda!
    runtime.run_turn("go west").unwrap();
    runtime
        .run_turn("talk to maren What do you sell here?")
        .unwrap();
    {
        let logged = log.lock().unwrap();
        let first_maren = logged.last().unwrap();
        assert_eq!(first_maren.actor_id, "maren");
        assert!(
            !request_mentions_text(first_maren, "Lyra"),
            "Maren must NOT know 'Lyra' just because the player told Elda: {first_maren:#?}"
        );
        assert!(first_maren.recent_memory.is_empty());
    }
}

#[test]
fn recurring_floor_npc_preserves_individual_memory_across_floors_while_strangers_do_not() {
    let pack = load_named_pack("lyra", Some("en")).expect("load lyra pack");
    let floor1 = scripted_dungeon_floor(&pack, 1);
    let state = WorldState::new(&pack);
    let mut runtime = CinderRuntime::with_dialogue_generator(
        pack,
        state,
        Arc::new(ScriptedDialogueGenerator::default().with_dungeon_floor(1, floor1)),
    )
    .expect("boot runtime");

    // Generate Floor 1 -> meet Kaelen as a persistent dungeon NPC (npc_kaelen).
    runtime.run_turn("go dungeon_gate").unwrap();
    runtime.run_turn("do descent_gate:descend_floor_1").unwrap();
    runtime.generate_pending_floor().unwrap();

    let f1_npc_id = runtime
        .export_state()
        .unwrap()
        .generated_world
        .floors
        .get(&1)
        .unwrap()
        .actors
        .iter()
        .find(|a| !a.attackable)
        .expect("floor 1 npc")
        .id
        .clone();

    let mut st = runtime.export_state().unwrap();
    st.current_room_id = "floor_1_npc".to_string();
    let f1_dialogue = Arc::new(
        ScriptedDialogueGenerator::default().with_reply(&f1_npc_id, "Nice to meet you, Lyra!"),
    );
    let f1_log = f1_dialogue.request_log();
    let runtime =
        CinderRuntime::with_dialogue_generator(runtime.content().clone(), st, f1_dialogue).unwrap();
    runtime
        .run_turn(&format!(
            "talk to {f1_npc_id} I'm Lyra, good luck mapping this floor!"
        ))
        .unwrap();
    assert!(
        !request_mentions_text(&f1_log.lock().unwrap()[0], "Lyra"),
        "Kaelen should not know Lyra's name before she introduces herself"
    );
    runtime
        .run_turn(&format!("do {f1_npc_id}:share_tonic_f1"))
        .unwrap();

    // Defeat Floor 1 Guardian and generate Floor 2 -> brand-new NPC Bram (memory_id = "bram").
    let f1 = runtime
        .export_state()
        .unwrap()
        .generated_world
        .floors
        .get(&1)
        .unwrap()
        .clone();
    let g1 = f1.guardian_actor_id.unwrap();
    let mut st = runtime.export_state().unwrap();
    st.current_room_id = f1.guardian_room_id;
    st.adjust_actor_stat(runtime.content(), &g1, "hp", -999)
        .unwrap();
    let floor2 = scripted_dungeon_floor(runtime.content(), 2);
    let mut runtime = CinderRuntime::with_dialogue_generator(
        runtime.content().clone(),
        st,
        Arc::new(ScriptedDialogueGenerator::default().with_dungeon_floor(2, floor2)),
    )
    .unwrap();
    runtime.run_turn("do stairs_down:descend_floor_2").unwrap();
    runtime.generate_pending_floor().unwrap();

    // Talk to Floor 2's Bram -> must NOT know "Lyra" OR Kaelen's private tonic!
    let f2_npc_id = runtime
        .export_state()
        .unwrap()
        .generated_world
        .floors
        .get(&2)
        .unwrap()
        .actors
        .iter()
        .find(|a| !a.attackable)
        .expect("floor 2 npc")
        .id
        .clone();
    assert_ne!(f2_npc_id, f1_npc_id);
    let mut st = runtime.export_state().unwrap();
    st.current_room_id = "floor_2_npc".to_string();
    let f2_dialogue = Arc::new(
        ScriptedDialogueGenerator::default().with_reply(&f2_npc_id, "Watch the embers, stranger."),
    );
    let f2_log = f2_dialogue.request_log();
    let runtime =
        CinderRuntime::with_dialogue_generator(runtime.content().clone(), st, f2_dialogue).unwrap();
    runtime
        .run_turn(&format!("talk to {f2_npc_id} Any tips for this floor?"))
        .unwrap();
    {
        let logged = f2_log.lock().unwrap();
        let bram_req = &logged[0];
        assert!(
            !request_mentions_text(bram_req, "Lyra"),
            "Floor 2 stranger Bram must NOT know 'Lyra': {bram_req:#?}"
        );
        assert!(
            !request_mentions_text(bram_req, "Shared supplies"),
            "Floor 2 stranger Bram must NOT know Kaelen's Floor 1 choice: {bram_req:#?}"
        );
    }

    // Defeat Floor 2 Guardian and generate Floor 3 -> Kaelen relocates to Floor 3 with the same actor_id!
    let f2 = runtime
        .export_state()
        .unwrap()
        .generated_world
        .floors
        .get(&2)
        .unwrap()
        .clone();
    let g2 = f2.guardian_actor_id.unwrap();
    let mut st = runtime.export_state().unwrap();
    st.current_room_id = f2.guardian_room_id;
    st.adjust_actor_stat(runtime.content(), &g2, "hp", -999)
        .unwrap();
    let mut floor3 = scripted_dungeon_floor(runtime.content(), 3);
    floor3.npc.actor_id = Some(f1_npc_id.clone());
    let mut runtime = CinderRuntime::with_dialogue_generator(
        runtime.content().clone(),
        st,
        Arc::new(ScriptedDialogueGenerator::default().with_dungeon_floor(3, floor3)),
    )
    .unwrap();
    runtime.run_turn("do stairs_down:descend_floor_3").unwrap();
    runtime.generate_pending_floor().unwrap();

    // Verify Kaelen relocated onto Floor 3 (single persistent actor, no longer on Floor 1).
    let relocated_state = runtime.export_state().unwrap();
    assert_eq!(
        relocated_state.actor_current_room_id(runtime.content(), &f1_npc_id),
        "floor_3_npc"
    );
    assert_eq!(
        runtime
            .content()
            .actors
            .iter()
            .filter(|a| a.id == f1_npc_id)
            .count(),
        1
    );

    // Talk to Kaelen on Floor 3 -> remembers BOTH his Floor 1 chat ("I'm Lyra") AND the shared tonic!
    let mut st = relocated_state;
    st.current_room_id = "floor_3_npc".to_string();
    let f3_dialogue = Arc::new(
        ScriptedDialogueGenerator::default()
            .with_reply(&f1_npc_id, "Lyra! Fancy running into you again down here!"),
    );
    let f3_log = f3_dialogue.request_log();
    let runtime =
        CinderRuntime::with_dialogue_generator(runtime.content().clone(), st, f3_dialogue).unwrap();
    runtime
        .run_turn(&format!("talk to {f1_npc_id} Fancy seeing you again!"))
        .unwrap();
    {
        let logged = f3_log.lock().unwrap();
        let kaelen_f3_req = &logged[0];
        assert!(
            kaelen_f3_req
                .recent_memory
                .iter()
                .any(|l| l.text.contains("I'm Lyra")),
            "Recurring NPC Kaelen on Floor 3 must remember his Floor 1 conversation: {:?}",
            kaelen_f3_req.recent_memory
        );
        assert!(
            kaelen_f3_req
                .subtext_notes
                .iter()
                .any(|n| n.contains("Direct memory with this adventurer:")
                    && n.contains("Shared supplies")),
            "Recurring NPC Kaelen on Floor 3 must remember his private Floor 1 choice: {:?}",
            kaelen_f3_req.subtext_notes
        );
    }
}
