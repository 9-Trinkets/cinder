//! Tier 3 smoke playthrough for the `lyra` vertical dungeon JRPG pack.

use cinder_core::content::loader::load_named_pack;
use cinder_core::engine::dialogue::ScriptedDialogueGenerator;
use cinder_core::engine::runtime::CinderRuntime;
use cinder_core::engine::state::WorldState;
use std::sync::Arc;

#[test]
fn lyra_hub_floor_generation_spellblade_combat_and_respawn_smoke() {
    let pack = load_named_pack("lyra", Some("en")).expect("load lyra pack");
    assert!(
        pack.settings.npc_tick_interval_ms > 0,
        "lyra should enable automatic background NPC ticks"
    );
    let state = WorldState::new(&pack);
    let mut runtime = CinderRuntime::with_dialogue_generator(
        pack,
        state,
        Arc::new(ScriptedDialogueGenerator::default()),
    )
    .expect("boot lyra runtime");

    // 1. Start in Guild Hall, equip starter Spellblade gear, rest at The Hearth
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

    // Monster fights back repeatedly across consecutive combat ticks!
    let hp_before_tick_1 = runtime.export_state().unwrap().actor_stat("player", "hp");
    let tick_1 = runtime.run_tick().unwrap();
    let hp_after_tick_1 = runtime.export_state().unwrap().actor_stat("player", "hp");
    assert!(
        hp_after_tick_1 < hp_before_tick_1,
        "hostile Floor 1 monster should fight back on first tick (lines: {:?})",
        tick_1.lines
    );
    let tick_2 = runtime.run_tick().unwrap();
    let hp_after_tick_2 = runtime.export_state().unwrap().actor_stat("player", "hp");
    assert!(
        hp_after_tick_2 < hp_after_tick_1,
        "hostile Floor 1 monster should keep attacking on subsequent ticks (lines: {:?})",
        tick_2.lines
    );

    runtime
        .run_turn(&format!("cast flame_edge {mob_id}"))
        .unwrap();
    let after_flame = runtime.export_state().unwrap();
    assert!(after_flame.actor_stat(&mob_id, "hp") < mob_hp_before);
    assert!(after_flame.actor_skill_sp("player", "flame_edge") > 0);

    let hp_before_mend = after_flame.actor_stat("player", "hp");
    runtime.run_turn("cast mend").unwrap();
    let after_mend = runtime.export_state().unwrap();
    assert!(after_mend.actor_stat("player", "hp") > hp_before_mend);

    // 5. Defeat Floor 1 Guardian and descend to generate Floor 2
    let guardian_id = f1.guardian_actor_id.clone().expect("guardian");
    let mut st = runtime.export_state().unwrap();
    let hydrated_pack = runtime.content().clone();
    st.current_room_id = f1.guardian_room_id.clone();
    st.adjust_actor_stat(&hydrated_pack, &mob_id, "hp", -999)
        .unwrap();
    st.adjust_actor_stat(&hydrated_pack, &guardian_id, "hp", -999)
        .unwrap();
    let mut runtime = CinderRuntime::with_dialogue_generator(
        hydrated_pack,
        st,
        Arc::new(ScriptedDialogueGenerator::default()),
    )
    .expect("runtime in guardian room");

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
}
