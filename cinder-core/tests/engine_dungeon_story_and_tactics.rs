//! Test tier: integration
//!
//! Integration tests for Phases 1–3 of Lyra's dynamic dungeon engine:
//! - Phase 1: `WorldChronicle` story spine, branching NPC choices, conversation
//!   distillation, and live dialogue grounding for surface hub NPCs.
//! - Phase 2: Combat telemetry, adaptive budgeted `FloorTacticalPlan`, and
//!   hydration of Layla/Soma primitives (AI bodyguard intercept, symbiotic totem
//!   backlash hooks, `on_tick` MP room hazards, safe-room-respecting hunters).
//! - Phase 3: New autonomous combat primitives (`StatDrain`, `TelegraphedStrike`,
//!   `Summon`) and HP-threshold Guardian Phase 2 transformations.

use cinder_core::content::loader::load_named_pack;
use cinder_core::engine::dialogue::ScriptedDialogueGenerator;
use cinder_core::engine::dungeon::{
    DungeonFloorRequest, FloorTacticalPlan, TacticalTag, build_floor_skeleton,
    ensure_solvable_resistance, fallback_floor_spec, floor_threat_budget,
    materialize_floor_with_context, register_generated_floor, resolve_tactical_plan,
};
use cinder_core::engine::runtime::CinderRuntime;
use cinder_core::engine::state::WorldState;
use std::sync::Arc;

#[test]
fn chronicle_evolves_across_floors_tracks_choices_and_grounds_hub_npcs() {
    let pack = load_named_pack("lyra", Some("en")).expect("load lyra pack");
    let state = WorldState::new(&pack);
    let dialogue = Arc::new(ScriptedDialogueGenerator::default().with_reply(
        "elda",
        "Glad you made it back from the moss catacombs, Lyra!",
    ));
    let request_log = dialogue.request_log();
    let mut runtime =
        CinderRuntime::with_dialogue_generator(pack, state, dialogue).expect("boot runtime");

    // Descend to Floor 1 -> seeds WorldChronicle arcs, factions, cast, and rumors.
    runtime.run_turn("go dungeon_gate").unwrap();
    runtime.run_turn("do descent_gate:descend_floor_1").unwrap();
    runtime.generate_pending_floor().expect("generate floor 1");

    let after_f1 = runtime.export_state().unwrap();
    assert!(!after_f1.generated_world.chronicle.arcs.is_empty());
    assert!(!after_f1.generated_world.chronicle.factions.is_empty());
    assert!(!after_f1.generated_world.chronicle.cast.is_empty());
    let first_npc_id = after_f1.generated_world.chronicle.cast[0].id.clone();

    // Move to Floor 1 NPC camp and take the branching story choice ("share_tonic_f1").
    let gold_before = after_f1.actor_stat("player", "gold");
    let mut st = after_f1;
    st.current_room_id = "floor_1_npc".to_string();
    let hydrated_pack = runtime.content().clone();
    let dialogue2 = Arc::new(
        ScriptedDialogueGenerator::default()
            .with_reply("elda", "I heard you helped Kaelen down there!"),
    );
    let request_log_2 = dialogue2.request_log();
    let runtime = CinderRuntime::with_dialogue_generator(hydrated_pack, st, dialogue2)
        .expect("runtime at npc camp");

    runtime
        .run_turn("do floor_1_npc:share_tonic_f1")
        .expect("take branching story choice");
    let after_choice = runtime.export_state().unwrap();
    assert_eq!(after_choice.actor_stat("player", "gold"), gold_before + 20);
    assert_eq!(
        after_choice.story_vars.get("helped_npc_floor_1"),
        Some("true")
    );
    assert!(
        after_choice
            .story_vars
            .get("choice_deed:helped_npc_floor_1")
            .is_some()
    );

    // Defeat Floor 1 Guardian -> records Guardian defeat deed & lets us descend to Floor 2 and Floor 3.
    let f1 = after_choice.generated_world.floors.get(&1).unwrap().clone();
    let guardian_id = f1.guardian_actor_id.clone().unwrap();
    let mut st = after_choice;
    st.current_room_id = f1.guardian_room_id.clone();
    let g_hp = st.actor_stat(&guardian_id, "hp");
    st.adjust_actor_stat(runtime.content(), &guardian_id, "hp", -(g_hp - 1))
        .unwrap();
    let mut runtime = CinderRuntime::with_dialogue_generator(
        runtime.content().clone(),
        st,
        Arc::new(
            ScriptedDialogueGenerator::default()
                .with_reply("elda", "Welcome back from the depths!"),
        ),
    )
    .unwrap();
    runtime.run_turn(&format!("attack {guardian_id}")).unwrap();
    runtime.run_turn("do stairs_down:descend_floor_2").unwrap();
    runtime.generate_pending_floor().expect("generate floor 2");

    // Floor 2 generation distills the Floor 1 story choice deed into WorldChronicle!
    let after_f2 = runtime.export_state().unwrap();
    assert!(
        after_f2
            .generated_world
            .chronicle
            .player_ledger
            .iter()
            .any(|d| d.contains("Shared supplies")),
        "expected distilled choice deed in chronicle: {:?}",
        after_f2.generated_world.chronicle.player_ledger
    );
    assert!(
        after_f2
            .generated_world
            .chronicle
            .player_ledger
            .iter()
            .any(|d| d.contains("Defeated Floor Guardian")),
        "expected guardian defeat deed in chronicle: {:?}",
        after_f2.generated_world.chronicle.player_ledger
    );

    // Return to Guild Hall and talk to Elda -> she gets anonymous Guild rumors + visual appearance,
    // NOT raw GM-only arcs or private Floor 1 choices with Kaelen, and NOT Lyra's name before intro!
    let mut st = after_f2;
    st.current_room_id = "guild_hall".to_string();
    let probe_dialogue = Arc::new(
        ScriptedDialogueGenerator::default()
            .with_reply("elda", "Stay safe down there, adventurer!"),
    );
    let probe_log = probe_dialogue.request_log();
    let runtime =
        CinderRuntime::with_dialogue_generator(runtime.content().clone(), st, probe_dialogue)
            .unwrap();
    runtime
        .run_turn("talk to elda What did scouts find below?")
        .expect("talk to elda");

    let logged = probe_log.lock().unwrap();
    assert!(!logged.is_empty(), "expected Elda dialogue request");
    let elda_req = &logged[0];
    assert_eq!(elda_req.other_person_name, "the adventurer");
    assert!(
        elda_req
            .setting_notes
            .iter()
            .any(|n| n.contains("What you see of the adventurer:")),
        "expected purely visual player appearance in Elda setting notes: {:?}",
        elda_req.setting_notes
    );
    assert!(
        elda_req
            .subtext_notes
            .iter()
            .any(|n| n.contains("Guild rumor you overheard:")),
        "expected anonymous Guild rumor in Elda grounding: {:?}",
        elda_req.subtext_notes
    );
    assert!(
        !elda_req
            .subtext_notes
            .iter()
            .any(|n| n.contains("Shared supplies")),
        "Elda must NOT see private Floor 1 choices made with Kaelen: {:?}",
        elda_req.subtext_notes
    );
    let _ = (request_log, request_log_2);

    // Generate Floor 3 -> fallback reintroduces recurring delver from Floor 1!
    let f2 = runtime
        .export_state()
        .unwrap()
        .generated_world
        .floors
        .get(&2)
        .unwrap()
        .clone();
    let g2_id = f2.guardian_actor_id.clone().unwrap();
    let mut st = runtime.export_state().unwrap();
    st.current_room_id = f2.guardian_room_id.clone();
    st.adjust_actor_stat(runtime.content(), &g2_id, "hp", -999)
        .unwrap();
    let mut runtime = CinderRuntime::with_dialogue_generator(
        runtime.content().clone(),
        st,
        Arc::new(ScriptedDialogueGenerator::default()),
    )
    .unwrap();
    runtime.run_turn("do stairs_down:descend_floor_3").unwrap();
    runtime.generate_pending_floor().expect("generate floor 3");

    let f3_npc = runtime.content().actor("floor_3_npc").expect("floor 3 npc");
    assert!(
        f3_npc.tags.iter().any(|t| t == &first_npc_id),
        "Floor 3 NPC should continue recurring cast member '{first_npc_id}', got tags: {:?}",
        f3_npc.tags
    );
}

#[test]
fn dynamic_tactical_director_enforces_budgets_solvability_and_layla_reused_mechanics() {
    let mut pack = load_named_pack("lyra", Some("en")).expect("load lyra pack");

    // 1. Solvability invariant: never resist the player's only unlocked damage kind.
    assert_eq!(
        ensure_solvable_resistance("fire", Some("physical"), &["physical".to_string()]),
        None
    );
    assert_eq!(
        ensure_solvable_resistance(
            "fire",
            Some("ice"),
            &["physical".to_string(), "fire".to_string()]
        ),
        Some("ice".to_string())
    );

    // 2. Budget clamping: oversized GM motif request gets clamped to budget_cap.
    let requested = FloorTacticalPlan {
        doctrine_name: "Overstuffed".to_string(),
        summary: String::new(),
        counterplay_hint: String::new(),
        motifs: vec![
            "bodyguard_court".to_string(),
            "symbiotic_totem".to_string(),
            "room_hazard_mp".to_string(),
            "guardian_phase_shift".to_string(),
            "reinforcement_wave".to_string(),
        ],
    };
    let resolved = resolve_tactical_plan(4, Some(&requested), None, 9);
    assert!(resolved.spent_budget <= 9);
    assert!(resolved.spent_budget >= 6);

    // 3. Materialize Floor 4 with BodyguardCourt + SymbioticTotem + RoomHazardMp + GuardianPhaseShift.
    let skel = build_floor_skeleton(4, 17);
    let req = DungeonFloorRequest::from_skeleton(&skel, 5, "en", "Lyra", Vec::new())
        .with_fallback_themes(
            pack.settings
                .dungeon
                .as_ref()
                .expect("dungeon settings")
                .fallback_themes
                .clone(),
        );
    let mut spec = fallback_floor_spec(&req).expect("fallback spec");
    spec.tactical_plan = Some(FloorTacticalPlan {
        doctrine_name: "Sanctum Phalanx".to_string(),
        summary: "Bodyguard + Totem + Null Rift + Boss Phase 2".to_string(),
        counterplay_hint: "Break the totem first!".to_string(),
        motifs: vec![
            "bodyguard_court".to_string(),
            "symbiotic_totem".to_string(),
            "room_hazard_mp".to_string(),
            "guardian_phase_shift".to_string(),
        ],
    });
    let floor = materialize_floor_with_context(&skel, &spec, &pack, None, 15);
    assert!(
        floor
            .tactical_motifs
            .contains(&"bodyguard_court".to_string())
    );
    assert!(
        floor
            .tactical_motifs
            .contains(&"symbiotic_totem".to_string())
    );
    assert!(
        floor
            .tactical_motifs
            .contains(&"room_hazard_mp".to_string())
    );
    assert!(
        floor
            .tactical_motifs
            .contains(&"guardian_phase_shift".to_string())
    );
    assert!(
        floor
            .parties
            .iter()
            .any(|p| p.id == "floor_4_guardian_court")
    );
    assert!(floor.hooks.contains_key("actor.defeated"));

    // Register & hydrate onto runtime.
    let mut state = WorldState::new(&pack);
    state.clock.turn_number = 1;
    register_generated_floor(&mut state, &pack, floor.clone());
    state.generated_world.apply_to(&mut pack);

    // 3a. BodyguardCourt (reused Layla AI party intercept!): attacking Guardian is intercepted by Vanguard!
    state.current_room_id = floor.guardian_room_id.clone();
    let guardian_hp_start = state.actor_stat("floor_4_guardian", "hp");
    let guard_hp_start = state.actor_stat("floor_4_guardian_guard", "hp");
    let runtime = CinderRuntime::with_dialogue_generator(
        pack.clone(),
        state,
        Arc::new(ScriptedDialogueGenerator::default()),
    )
    .unwrap();
    let intercept_out = runtime.run_turn("attack floor_4_guardian").unwrap();
    let after_intercept = runtime.export_state().unwrap();
    assert_eq!(
        after_intercept.actor_stat("floor_4_guardian", "hp"),
        guardian_hp_start,
        "Bodyguard should intercept physical strike on Guardian: {:?}",
        intercept_out.lines
    );
    assert!(
        after_intercept.actor_stat("floor_4_guardian_guard", "hp") < guard_hp_start,
        "Bodyguard should absorb the intercepted strike"
    );

    // 3b. SymbioticTotem (reused Layla `actor.defeated` backlash hook!) + GuardianPhaseShift (Phase 3)!
    let mut st = after_intercept;
    let totem_hp = st.actor_stat("floor_4_totem", "hp");
    st.adjust_actor_stat(&pack, "floor_4_totem", "hp", -(totem_hp - 1))
        .unwrap();
    // Put Guardian just above 50% HP so totem backlash pushes it below 50% and triggers Phase 2!
    let g_max = st.effective_actor_stat_maximum(&pack, "floor_4_guardian", "hp");
    let g_cur = st.actor_stat("floor_4_guardian", "hp");
    let target_hp = (g_max * 55) / 100;
    st.adjust_actor_stat(&pack, "floor_4_guardian", "hp", target_hp - g_cur)
        .unwrap();
    let guardian_before_totem = st.actor_stat("floor_4_guardian", "hp");
    let runtime = CinderRuntime::with_dialogue_generator(
        pack.clone(),
        st,
        Arc::new(ScriptedDialogueGenerator::default()),
    )
    .unwrap();
    let totem_out = runtime.run_turn("attack floor_4_totem").unwrap();
    let after_totem = runtime.export_state().unwrap();
    assert!(
        after_totem.actor_stat("floor_4_guardian", "hp") < guardian_before_totem,
        "Shattering Symbiotic Totem must deal backlash damage to Guardian: {:?}",
        totem_out.lines
    );
    assert!(
        after_totem.is_actor_transformed("floor_4_guardian", "phase_2"),
        "Dropping Guardian below 50% HP must trigger Phase 2 transformation: {:?}",
        totem_out.lines
    );
    assert!(
        after_totem
            .combat
            .actor_resistance_overrides
            .contains_key("floor_4_guardian"),
        "Phase 2 transformation must shift Guardian resistances"
    );

    // 3c. RoomHazardMp (`on_tick` MP-draining room hazard on the player!).
    let hazard_room = floor
        .rooms
        .iter()
        .find(|r| r.items.contains_key("floor_4_hazard_mp"))
        .expect("hazard room")
        .id
        .clone();
    let mut st = after_totem;
    st.current_room_id = hazard_room;
    let mp_before = st.effective_actor_stat(&pack, "player", "mp");
    let runtime = CinderRuntime::with_dialogue_generator(
        pack,
        st,
        Arc::new(ScriptedDialogueGenerator::default()),
    )
    .unwrap();
    let hazard_tick = runtime.run_tick().expect("tick MP hazard");
    let mp_after =
        runtime
            .export_state()
            .unwrap()
            .effective_actor_stat(runtime.content(), "player", "mp");
    assert!(
        mp_after < mp_before,
        "MP room hazard should drain player MP on tick (lines: {:?})",
        hazard_tick.lines
    );
}

#[test]
fn phase_3_autonomous_combat_primitives_drain_telegraph_and_summon() {
    let mut pack = load_named_pack("lyra", Some("en")).expect("load lyra pack");
    let skel = build_floor_skeleton(4, 99);
    let req = DungeonFloorRequest::from_skeleton(&skel, 6, "en", "Lyra", Vec::new())
        .with_fallback_themes(
            pack.settings
                .dungeon
                .as_ref()
                .expect("dungeon settings")
                .fallback_themes
                .clone(),
        );
    let mut spec = fallback_floor_spec(&req).expect("fallback spec");
    spec.tactical_plan = Some(FloorTacticalPlan {
        doctrine_name: "Abyssal Ritual".to_string(),
        summary: "Mana siphon + Telegraphed cleave + Summoner".to_string(),
        counterplay_hint: "Burst the summoner before minions flood the room.".to_string(),
        motifs: vec![
            "mana_siphon_foes".to_string(),
            "telegraphed_heavy".to_string(),
            "battlefield_summoner".to_string(),
        ],
    });
    let floor = materialize_floor_with_context(&skel, &spec, &pack, None, 8);
    let mut state = WorldState::new(&pack);
    state.clock.turn_number = 1;
    register_generated_floor(&mut state, &pack, floor.clone());
    state.generated_world.apply_to(&mut pack);

    // 1. ManaSiphonFoes: monster with `mana_siphon` drains player MP on tick.
    let siphon_mob = floor
        .actors
        .iter()
        .find(|a| a.skill("mana_siphon").is_some())
        .expect("siphon mob")
        .clone();
    state.current_room_id = siphon_mob.room_id.clone();
    let mp_before = state.effective_actor_stat(&pack, "player", "mp");
    let runtime = CinderRuntime::with_dialogue_generator(
        pack.clone(),
        state,
        Arc::new(ScriptedDialogueGenerator::default()),
    )
    .unwrap();
    let drain_tick = runtime.run_tick().expect("siphon tick");
    let after_drain = runtime.export_state().unwrap();
    assert!(
        after_drain.effective_actor_stat(&pack, "player", "mp") < mp_before,
        "Mana siphon mob must drain player MP on tick (lines: {:?})",
        drain_tick.lines
    );

    // 2. Guardian has both `call_minion` (priority 11) and `telegraphed_cleave` (priority 12).
    //    Tick 1 & 2 summon up to max_active (2); Tick 3 winds up telegraph; Tick 4 unleashes heavy cleave!
    let mut st = after_drain;
    st.current_room_id = floor.guardian_room_id.clone();
    // Give Lyra Level 6 max HP so she survives the 4-tick Floor 4 Guardian sequence.
    st.combat.actor_level.insert("player".to_string(), 6);
    st.combat
        .actor_stats
        .entry("player".to_string())
        .or_default()
        .insert("hp".to_string(), 120);
    let runtime = CinderRuntime::with_dialogue_generator(
        pack.clone(),
        st,
        Arc::new(ScriptedDialogueGenerator::default()),
    )
    .unwrap();

    let t1 = runtime.run_tick().expect("summon tick 1");
    assert_eq!(
        runtime.export_state().unwrap().actors.spawned_actors.len(),
        1,
        "Guardian should summon first minion on tick 1 (lines: {:?})",
        t1.lines
    );
    let _t2 = runtime.run_tick().expect("summon tick 2");
    assert_eq!(
        runtime.export_state().unwrap().actors.spawned_actors.len(),
        2,
        "Guardian should summon up to max_active=2 minions"
    );

    // Once summon cap is reached, Guardian falls through to `telegraphed_cleave`!
    let t3 = runtime.run_tick().expect("telegraph wind-up tick");
    let after_windup = runtime.export_state().unwrap();
    assert!(
        after_windup
            .combat
            .telegraphed_attacks
            .contains_key("floor_4_guardian"),
        "Guardian should wind up telegraphed cleave once summon cap is hit (lines: {:?})",
        t3.lines
    );

    let hp_before_cleave = after_windup.effective_actor_stat(&pack, "player", "hp");
    let t4 = runtime.run_tick().expect("telegraph strike tick");
    let after_cleave = runtime.export_state().unwrap();
    assert!(
        !after_cleave
            .combat
            .telegraphed_attacks
            .contains_key("floor_4_guardian"),
        "Telegraphed cleave should clear after firing"
    );
    assert!(
        after_cleave.effective_actor_stat(&pack, "player", "hp") < hp_before_cleave,
        "Telegraphed cleave should deal damage on tick 2 (lines: {:?})",
        t4.lines
    );

    // Threat budget scales smoothly past Floor 5!
    assert!(floor_threat_budget(6, None) > floor_threat_budget(4, None));
    assert!(TacticalTag::ALL.len() >= 15);
}
