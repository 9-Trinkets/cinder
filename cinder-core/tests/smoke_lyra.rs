//! Test tier: smoke
//!
//! Tier 3 smoke playthrough for the `lyra` vertical dungeon JRPG pack.

mod support;

use cinder_core::content::loader::load_named_pack;
use cinder_core::engine::dialogue::ScriptedDialogueGenerator;
use cinder_core::engine::runtime::CinderRuntime;
use cinder_core::engine::state::WorldState;
use std::sync::Arc;
use support::scripted_dungeon_floor;

#[test]
fn lyra_hub_floor_generation_spellblade_combat_and_respawn_smoke() {
    let pack = load_named_pack("lyra", Some("en")).expect("load lyra pack");
    assert!(
        pack.settings.npc_tick_interval_ms > 0,
        "lyra should enable automatic background NPC ticks"
    );
    let floor1 = scripted_dungeon_floor(&pack, 1);
    let state = WorldState::new(&pack);
    let mut runtime = CinderRuntime::with_dialogue_generator(
        pack,
        state,
        Arc::new(ScriptedDialogueGenerator::default().with_dungeon_floor(1, floor1)),
    )
    .expect("boot lyra runtime");

    // 1. Start in Guild Hall at Lv 1 with only Blade Strike + Flame Edge unlocked.
    // Elda is a non-attackable NPC, so Attack and offensive-only Cast stay hidden while Talk is available.
    assert_eq!(runtime.current_room_id().unwrap(), "guild_hall");
    let start_state = runtime.export_state().unwrap();
    let attack_action = runtime.content().action("attack").expect("attack action");
    let cast_action = runtime.content().action("cast").expect("cast action");
    let speak_action = runtime.content().action("speak").expect("speak action");
    assert!(
        !cinder_core::engine::turn_policies::action_is_available(
            runtime.content(),
            &start_state,
            attack_action,
            "guild_hall",
        ),
        "Attack should be hidden in Guild Hall with only non-attackable NPC Elda"
    );
    assert!(
        !cinder_core::engine::turn_policies::action_is_available(
            runtime.content(),
            &start_state,
            cast_action,
            "guild_hall",
        ),
        "Cast should be hidden in Guild Hall at Lv 1 with no self-target skills or attackable foes"
    );
    assert!(cinder_core::engine::turn_policies::action_is_available(
        runtime.content(),
        &start_state,
        speak_action,
        "guild_hall",
    ));
    let elda_look = runtime.run_turn("look elda").unwrap().text();
    assert!(
        !elda_look.contains("unscathed") && !elda_look.contains("HP"),
        "looking at non-attackable NPC Elda should not append combat health prose: {elda_look}"
    );
    assert!(start_state.actor_has_skill("player", "strike"));
    assert!(start_state.actor_has_skill("player", "flame_edge"));
    assert!(!start_state.actor_has_skill("player", "mend"));
    assert!(!start_state.actor_has_skill("player", "frost_crescent"));
    assert!(!start_state.actor_has_skill("player", "siphon_slash"));
    assert!(!start_state.actor_has_skill("player", "tempest_arc"));
    assert!(!start_state.actor_has_skill("player", "starfall_slash"));
    assert_eq!(start_state.actor_stat("player", "gold"), 25);

    // Visit Provisioner's Exchange west of Guild Hall and buy an extra Herb Draught from Maren
    runtime.run_turn("go west").unwrap();
    assert_eq!(runtime.current_room_id().unwrap(), "guild_exchange");
    let buy_out = runtime.run_turn("buy herb_draught").unwrap();
    assert!(
        buy_out.lines.iter().any(|l| l.text.contains("15 Gold")),
        "expected buy confirmation: {:?}",
        buy_out.lines
    );
    assert_eq!(
        runtime.export_state().unwrap().actor_stat("player", "gold"),
        10
    );
    runtime.run_turn("go east").unwrap();
    assert_eq!(runtime.current_room_id().unwrap(), "guild_hall");
    // Visit the Sanctum of Return and read the authored covenant.
    runtime.run_turn("go north").unwrap();
    assert_eq!(runtime.current_room_id().unwrap(), "revival_altar");
    let rite_out = runtime.run_turn("do ashen_altar:read_covenant").unwrap();
    assert!(
        rite_out.lines.iter().any(|l| l.text.contains("20 Gold")),
        "expected the covenant to explain the 20 Gold Rite of Return: {:?}",
        rite_out.lines
    );
    runtime.run_turn("go south").unwrap();
    assert_eq!(runtime.current_room_id().unwrap(), "guild_hall");
    runtime.run_turn("equip apprentice_spellblade").unwrap();
    runtime.run_turn("equip guild_tunic").unwrap();
    runtime.run_turn("go hearth").unwrap();
    runtime.run_turn("do warm_hearth:rest_hearth").unwrap();
    runtime.run_turn("go guild_hall").unwrap();

    // 2. Move to Descent Gate and initiate uncharted Floor 1 descent
    runtime.run_turn("go dungeon_gate").unwrap();
    runtime.run_turn("do descent_gate:descend_floor_1").unwrap();
    assert_eq!(
        runtime
            .pending_transition_info()
            .unwrap()
            .map(|t| t.floor_number),
        Some(1)
    );

    // 3. Generate Floor 1 behind the transition window
    let arrival = runtime.generate_pending_floor().expect("generate floor 1");
    assert!(arrival.lines.len() >= 2);
    assert_eq!(
        arrival.lines[0].kind,
        cinder_core::engine::narrative::NarrativeLineKind::Heading
    );
    assert!(!arrival.lines[0].text.contains("==="));
    assert!(arrival.lines[1].text.contains("Exits:"));
    assert!(arrival.lines[1].text.contains("Return Waystone"));
    assert_eq!(runtime.current_room_id().unwrap(), "floor_1_entrance");

    let f1 = runtime
        .export_state()
        .unwrap()
        .generated_world
        .floors
        .get(&1)
        .cloned()
        .expect("floor 1 persisted");
    assert_eq!(f1.rooms.len(), 7);

    // 4. Cast Spellblade arts (Flame Edge on a Floor 1 monster, Mend on self)
    let mob_id = f1.respawnable_actor_ids[0].clone();
    let mob_room = f1
        .actors
        .iter()
        .find(|a| a.id == mob_id)
        .expect("mob def")
        .room_id
        .clone();

    let mut st = runtime.export_state().unwrap();
    let hydrated_pack = runtime.content().clone();
    st.current_room_id = mob_room;
    st.adjust_actor_stat(&hydrated_pack, "player", "hp", -10)
        .unwrap();
    let runtime = CinderRuntime::with_dialogue_generator(
        hydrated_pack,
        st,
        Arc::new(ScriptedDialogueGenerator::default()),
    )
    .expect("runtime in encounter room");

    let mob_look_full = runtime.run_turn(&format!("look {mob_id}")).unwrap().text();
    assert!(
        mob_look_full.contains("looks unscathed") && !mob_look_full.contains("HP"),
        "looking at a full-health mob should describe it as unscathed without numeric HP: {mob_look_full}"
    );

    let mob_hp_before = runtime.export_state().unwrap().actor_stat(&mob_id, "hp");
    let atk_out = runtime.run_turn(&format!("attack {mob_id}")).unwrap();
    assert!(
        !atk_out
            .lines
            .iter()
            .any(|l| l.text.contains("Lyra slashes")),
        "redundant attack preamble should be suppressed: {:?}",
        atk_out.lines
    );
    assert!(atk_out.lines.iter().any(|l| l.text.contains("You slash")));
    assert!(
        !atk_out
            .lines
            .iter()
            .any(|l| l.text.contains("HP remaining") || l.text.contains("damage")),
        "combat narration should use literary impact instead of numeric damage/HP: {:?}",
        atk_out.lines
    );

    // Monster fights back repeatedly across consecutive combat ticks!
    let hp_before_tick_1 = runtime.export_state().unwrap().actor_stat("player", "hp");
    let tick_1 = runtime.run_tick().unwrap();
    let hp_after_tick_1 = runtime.export_state().unwrap().actor_stat("player", "hp");
    assert!(
        hp_after_tick_1 < hp_before_tick_1,
        "hostile Floor 1 monster should fight back on first tick (lines: {:?})",
        tick_1.lines
    );
    assert!(
        !tick_1
            .lines
            .iter()
            .any(|l| l.text.contains("HP remaining") || l.text.contains("damage")),
        "hostile strike narration should avoid numeric HP/damage: {:?}",
        tick_1.lines
    );
    let tick_2 = runtime.run_tick().unwrap();
    let hp_after_tick_2 = runtime.export_state().unwrap().actor_stat("player", "hp");
    assert!(
        hp_after_tick_2 < hp_after_tick_1,
        "hostile Floor 1 monster should keep attacking on subsequent ticks (lines: {:?})",
        tick_2.lines
    );

    let flame_out = runtime
        .run_turn(&format!("cast flame_edge {mob_id}"))
        .unwrap();
    assert!(
        !flame_out
            .lines
            .iter()
            .any(|l| l.text.contains("HP remaining") || l.text.contains("damage")),
        "spell narration should avoid numeric HP/damage: {:?}",
        flame_out.lines
    );
    let after_flame = runtime.export_state().unwrap();
    assert!(after_flame.actor_stat(&mob_id, "hp") < mob_hp_before);
    assert!(after_flame.actor_skill_sp("player", "flame_edge") > 0);
    if after_flame.actor_stat(&mob_id, "hp") > 0 {
        let mob_look_hurt = runtime.run_turn(&format!("look {mob_id}")).unwrap().text();
        assert!(
            !mob_look_hurt.contains("looks unscathed") && !mob_look_hurt.contains("HP"),
            "looking at a damaged mob should reflect its wounded condition descriptively: {mob_look_hurt}"
        );
    }

    // 5. Defeat Floor 1 Guardian -> levels Lyra up to Lv 2+, unlocking Mend, then descend to Floor 2
    let guardian_id = f1.guardian_actor_id.clone().expect("guardian");
    let mut st = runtime.export_state().unwrap();
    let hydrated_pack = runtime.content().clone();
    st.current_room_id = f1.guardian_room_id.clone();
    st.adjust_actor_stat(&hydrated_pack, &mob_id, "hp", -999)
        .unwrap();
    // Leave Guardian at 1 HP so finishing it awards XP and triggers Lv 2 Mend unlock.
    let guardian_hp = st.actor_stat(&guardian_id, "hp");
    st.adjust_actor_stat(&hydrated_pack, &guardian_id, "hp", -(guardian_hp - 1))
        .unwrap();
    let floor2 = scripted_dungeon_floor(&hydrated_pack, 2);
    let mut runtime = CinderRuntime::with_dialogue_generator(
        hydrated_pack,
        st,
        Arc::new(ScriptedDialogueGenerator::default().with_dungeon_floor(2, floor2)),
    )
    .expect("runtime in guardian room");

    let finish_out = runtime.run_turn(&format!("attack {guardian_id}")).unwrap();
    assert!(
        finish_out
            .lines
            .iter()
            .any(|l| l.text.contains("New Spellblade art mastered: Mend")),
        "defeating Floor 1 Guardian should unlock Mend at Lv 2: {:?}",
        finish_out.lines
    );
    let after_level_up = runtime.export_state().unwrap();
    assert!(after_level_up.actor_level("player") >= 2);
    assert!(after_level_up.actor_has_skill("player", "mend"));
    // Cast newly unlocked Mend after taking a scratch
    let hp_before_mend = {
        let mut st = runtime.export_state().unwrap();
        let pack = runtime.content().clone();
        st.adjust_actor_stat(&pack, "player", "hp", -10).unwrap();
        let hp = st.actor_stat("player", "hp");
        let floor2 = scripted_dungeon_floor(&pack, 2);
        runtime = CinderRuntime::with_dialogue_generator(
            pack,
            st,
            Arc::new(ScriptedDialogueGenerator::default().with_dungeon_floor(2, floor2)),
        )
        .unwrap();
        hp
    };
    runtime.run_turn("cast mend").unwrap();
    assert!(runtime.export_state().unwrap().actor_stat("player", "hp") > hp_before_mend);

    runtime
        .run_turn("do stairs_down:descend_floor_2")
        .expect("descend floor 2");
    assert_eq!(
        runtime
            .pending_transition_info()
            .unwrap()
            .map(|t| t.floor_number),
        Some(2)
    );
    runtime.generate_pending_floor().expect("generate floor 2");
    assert_eq!(runtime.current_room_id().unwrap(), "floor_2_entrance");
    let f2 = runtime
        .export_state()
        .unwrap()
        .generated_world
        .floors
        .get(&2)
        .cloned()
        .expect("floor 2 persisted");
    assert_eq!(f2.rooms.len(), 9);
    assert!(
        f2.actors
            .iter()
            .any(|a| a.tags.iter().any(|t| t == "roamer")),
        "Floor 2 should include a roaming monster"
    );
    // Floor 2 rooms are isolated from Surface and Floor 1 under CurrentBoard tick scope.
    let floor_2_board = runtime.content().reachable_room_ids("floor_2_entrance");
    assert!(floor_2_board.contains("floor_2_entrance"));
    assert!(!floor_2_board.contains("floor_1_entrance"));
    assert!(!floor_2_board.contains("guild_hall"));

    // 6. Touch Floor 2 Return Waystone -> returns to Surface with RoomCard & respawns mobs only
    let return_out = runtime
        .run_turn("do return_waystone:return_surface")
        .expect("return to surface");
    assert!(
        return_out
            .lines
            .iter()
            .any(|l| l.kind == cinder_core::engine::narrative::NarrativeLineKind::Heading)
    );
    assert!(return_out.lines.iter().any(|l| l.text.contains("Exits:")));
    assert_eq!(runtime.current_room_id().unwrap(), "dungeon_gate");
    let final_state = runtime.export_state().unwrap();
    assert!(final_state.actor_stat(&mob_id, "hp") > 0);
    assert_eq!(final_state.actor_stat(&guardian_id, "hp"), 0);
    assert_eq!(final_state.generated_world.floors.len(), 2);

    // 6b. At the Descent Gate, discovered floors use the generic Descend travel panel (deepest first, 0 MP)
    // instead of repetitive gate interactions.
    let descend_action = runtime.content().action("descend").expect("descend action");
    assert!(cinder_core::engine::turn_policies::action_is_available(
        runtime.content(),
        &final_state,
        descend_action,
        "dungeon_gate",
    ));
    assert!(
        !cinder_core::engine::turn_policies::action_is_available(
            runtime.content(),
            &final_state,
            descend_action,
            "guild_hall",
        ),
        "Descend should only be available at the Descent Gate"
    );
    let gate_opts = runtime
        .panel_options(&cinder_core::content::types::PanelDataSource::TeleportAnchors)
        .expect("descend options");
    assert_eq!(gate_opts.len(), 2);
    assert_eq!(gate_opts[0].title, "Floor 2");
    assert_eq!(gate_opts[0].menu_text, f2.title);
    assert_eq!(gate_opts[0].group, None);
    assert_eq!(gate_opts[1].title, "Floor 1");
    assert_eq!(gate_opts[1].menu_text, f1.title);
    assert!(
        runtime
            .panel_options(&cinder_core::content::types::PanelDataSource::FeatureInteractions)
            .expect("feature interactions")
            .is_empty(),
        "Descent Gate should not accumulate repetitive enter_floor_* interactions once Floor 1 is discovered"
    );

    let mp_before_descend = final_state.actor_stat("player", "mp");
    let descend_out = runtime.run_turn("descend floor 1").expect("descend f1");
    assert_eq!(runtime.current_room_id().unwrap(), "floor_1_entrance");
    assert!(
        descend_out.lines.iter().any(|l| {
            l.kind == cinder_core::engine::narrative::NarrativeLineKind::Heading
                && l.text.contains("Floor 1")
        }),
        "expected Floor 1 heading on descend: {:?}",
        descend_out.lines
    );
    let after_descend = runtime.export_state().unwrap();
    assert_eq!(after_descend.actor_stat("player", "mp"), mp_before_descend);
    assert_eq!(after_descend.story_vars.get("current_floor"), Some("1"));

    // 7. Wearing +HP armor (guild_tunic) must still allow lethal mob strikes to trigger
    //    death narration + Altar revival at Sanctum of Return for 20 Gold with gear intact.
    let f1_mob_room = f1
        .actors
        .iter()
        .find(|a| a.id == mob_id)
        .expect("mob")
        .room_id
        .clone();
    let mut st = runtime.export_state().unwrap();
    let hydrated_pack = runtime.content().clone();
    // Ensure Lyra carries enough Gold (35 Gold) to afford Seraphine's 20 Gold revival fee.
    st.adjust_actor_stat(&hydrated_pack, "player", "gold", 25)
        .unwrap();
    let gold_before_death = st.actor_stat("player", "gold");
    assert!(gold_before_death >= 20);
    st.current_room_id = f1_mob_room.clone();
    let cur_hp = st.actor_stat("player", "hp");
    st.adjust_actor_stat(&hydrated_pack, "player", "hp", -(cur_hp - 1))
        .unwrap();
    assert_eq!(st.effective_actor_stat(&hydrated_pack, "player", "hp"), 1);
    let runtime = CinderRuntime::with_dialogue_generator(
        hydrated_pack,
        st,
        Arc::new(ScriptedDialogueGenerator::default()),
    )
    .expect("runtime at 1 HP");
    let rescue_tick = runtime.run_tick().expect("lethal mob tick");
    assert!(runtime.consume_pending_paced_reveal().unwrap());
    assert_eq!(runtime.current_room_id().unwrap(), "revival_altar");
    assert!(
        rescue_tick
            .lines
            .iter()
            .any(|l| l.text.contains("river of pale ash"))
    );
    assert!(rescue_tick.lines.iter().any(|l| {
        l.kind == cinder_core::engine::narrative::NarrativeLineKind::Speech
            && l.speaker.as_deref() == Some("Seraphine")
    }));
    let after_rescue = runtime.export_state().unwrap();
    assert_eq!(
        after_rescue.phase,
        cinder_core::engine::state::GamePhase::Active
    );
    assert_eq!(
        after_rescue.actor_stat("player", "gold"),
        gold_before_death - 20,
        "revival must deduct 20 Gold fee"
    );
    assert!(
        after_rescue.has_item_equipped("apprentice_spellblade")
            && after_rescue.has_item_equipped("guild_tunic"),
        "Guild scouts must retrieve the corpse with all gear intact"
    );
    assert_eq!(
        after_rescue.effective_actor_stat(runtime.content(), "player", "hp"),
        after_rescue.effective_actor_stat_maximum(runtime.content(), "player", "hp")
    );
    // 8. Collect a Magic Stone & sell it to Maren at the Provisioner's Exchange for full Gold value
    let mut st = runtime.export_state().unwrap();
    st.add_item("magic_stone");
    st.current_room_id = "guild_exchange".to_string();
    let gold_before_sell = st.actor_stat("player", "gold");
    let runtime = CinderRuntime::with_dialogue_generator(
        runtime.content().clone(),
        st,
        Arc::new(ScriptedDialogueGenerator::default()),
    )
    .expect("runtime at exchange");
    let sell_out = runtime.run_turn("sell magic_stone").unwrap();
    assert!(
        sell_out.lines.iter().any(|l| l.text.contains("15 Gold")),
        "expected Maren appraisal line: {:?}",
        sell_out.lines
    );
    assert_eq!(
        runtime.export_state().unwrap().actor_stat("player", "gold"),
        gold_before_sell + 15
    );

    // 9. Dying with less than 20 Gold triggers death experience + permanent Game Over!
    let mut st = runtime.export_state().unwrap();
    let hydrated_pack = runtime.content().clone();
    let current_gold = st.actor_stat("player", "gold");
    st.adjust_actor_stat(&hydrated_pack, "player", "gold", -(current_gold - 5))
        .unwrap();
    assert_eq!(st.actor_stat("player", "gold"), 5);
    st.current_room_id = f1_mob_room;
    let cur_hp = st.actor_stat("player", "hp");
    st.adjust_actor_stat(&hydrated_pack, "player", "hp", -(cur_hp - 1))
        .unwrap();
    let runtime = CinderRuntime::with_dialogue_generator(
        hydrated_pack,
        st,
        Arc::new(ScriptedDialogueGenerator::default()),
    )
    .expect("runtime with 5 gold and 1 hp");
    let fatal_tick = runtime.run_tick().expect("fatal mob tick without fee");
    assert!(runtime.consume_pending_paced_reveal().unwrap());
    assert!(
        fatal_tick
            .lines
            .iter()
            .any(|l| l.text.contains("river of pale ash"))
    );
    assert!(
        fatal_tick
            .lines
            .iter()
            .any(|l| l.text.contains("short of the 20 Gold"))
    );
    assert_eq!(
        runtime.export_state().unwrap().phase,
        cinder_core::engine::state::GamePhase::GameEnded
    );
}
