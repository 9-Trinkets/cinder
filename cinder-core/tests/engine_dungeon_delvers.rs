//! Test tier: integration
//! Slice 1 integration tests: armed wandering dungeon delvers, floor-tiered
//! loadouts, safe wandering guardrails, merchant immobility, and inspection.

mod support;

use cinder_core::content::loader::load_named_pack;
use cinder_core::content::types::{ActorCapability, ContentPack};
use cinder_core::engine::dungeon::{
    build_floor_skeleton, materialize_floor, register_generated_floor,
};
use cinder_core::engine::runtime::CinderRuntime;
use cinder_core::engine::state::WorldState;
use support::scripted_dungeon_floor;

fn load_lyra() -> ContentPack {
    load_named_pack("lyra", Some("en")).expect("load lyra pack")
}

#[test]
fn generated_floor_delver_spawns_armed_with_tiered_loadout_and_inspect_text() {
    let pack = load_lyra();
    let mut state = WorldState::new(&pack);

    // Surface NPCs are never dungeon delvers.
    for surface_id in ["elda", "maren", "seraphine", "tansy"] {
        let actor = pack.actor(surface_id).expect("surface actor");
        assert!(
            !actor.has_capability(ActorCapability::DungeonDelver),
            "{surface_id} should not have DungeonDelver capability"
        );
    }

    // Materialize Floor 1, Floor 3, and Floor 5 to verify tiered loadouts.
    for floor_num in [1u32, 3, 5] {
        let skeleton = build_floor_skeleton(floor_num, floor_num as u64 * 17);
        let spec = scripted_dungeon_floor(&pack, floor_num);
        let floor = materialize_floor(&skeleton, &spec, &pack);
        register_generated_floor(&mut state, &pack, floor);
    }

    let runtime = CinderRuntime::from_state(pack.clone(), state, false).expect("runtime");
    let hydrated = runtime.content();
    let state = runtime.export_state().expect("export state");

    let f1_npc = state.actor(hydrated, "floor_1_npc").expect("floor 1 npc");
    assert!(f1_npc.has_capability(ActorCapability::DungeonDelver));
    assert!(f1_npc.has_capability(ActorCapability::Wanderer));
    assert!(state.actor_stat("floor_1_npc", "mp") > 0);
    assert!(state.actor_stat("floor_1_npc", "strength") > 0);
    assert!(state.actor_has_skill("floor_1_npc", "strike"));
    assert!(
        !state.actor_inventory("floor_1_npc").is_empty(),
        "floor 1 delver should carry field tonics"
    );

    let f1_gear = state.actor_equipment("floor_1_npc");
    assert_eq!(
        f1_gear.get("weapon").map(String::as_str),
        Some("apprentice_spellblade")
    );
    assert_eq!(
        f1_gear.get("armor").map(String::as_str),
        Some("guild_tunic")
    );

    let f3_gear = state.actor_equipment("floor_3_npc");
    assert_eq!(
        f3_gear.get("weapon").map(String::as_str),
        Some("iron_spellblade")
    );
    assert_eq!(
        f3_gear.get("armor").map(String::as_str),
        Some("reinforced_coat")
    );

    let f5_gear = state.actor_equipment("floor_5_npc");
    assert_eq!(
        f5_gear.get("weapon").map(String::as_str),
        Some("runed_gladius")
    );
    assert_eq!(
        f5_gear.get("armor").map(String::as_str),
        Some("warden_brigandine")
    );

    // Inspecting the delver narrates their equipped gear and health condition.
    let mut inspect_state = state;
    let f1_room = inspect_state
        .actor_current_room_id(hydrated, "floor_1_npc")
        .to_string();
    inspect_state.current_room_id = f1_room;
    let inspect_runtime =
        CinderRuntime::from_state(pack, inspect_state, false).expect("inspect runtime");
    let turn = inspect_runtime
        .run_turn("look at floor_1_npc")
        .expect("inspect floor_1_npc");
    let combined = turn
        .lines
        .iter()
        .map(|l| l.text.as_str())
        .collect::<Vec<_>>()
        .join(" ");
    assert!(
        combined.contains("Apprentice Spellblade") && combined.contains("Guild Spellweaver Coat"),
        "expected equipped gear in inspect text, got: {combined}"
    );
    assert!(
        combined.contains("looks")
            || combined.contains("unscathed")
            || combined.contains("healthy"),
        "expected health condition in inspect text, got: {combined}"
    );
}

#[test]
fn generated_floor_merchant_stays_put_without_delver_profile() {
    let pack = load_lyra();
    let skeleton = build_floor_skeleton(1, 99);
    let mut spec = scripted_dungeon_floor(&pack, 1);
    spec.npc.profiles = vec!["merchant".to_string()];

    let floor = materialize_floor(&skeleton, &spec, &pack);
    let merchant = floor
        .actors
        .iter()
        .find(|a| a.id == "floor_1_npc")
        .expect("floor 1 merchant");

    assert!(merchant.has_capability(ActorCapability::Merchant));
    assert!(
        !merchant.has_capability(ActorCapability::Wanderer),
        "generated floor merchant must stay put"
    );
    assert!(
        !merchant.has_capability(ActorCapability::DungeonDelver),
        "generated floor merchant should not receive delver profile"
    );
}

#[test]
fn wandering_delver_roams_floor_but_avoids_boss_room_and_other_floors() {
    let pack = load_lyra();
    let mut state = WorldState::new(&pack);
    let skeleton = build_floor_skeleton(1, 42);
    let spec = scripted_dungeon_floor(&pack, 1);
    let floor = materialize_floor(&skeleton, &spec, &pack);
    let entrance_room = floor.entrance_room_id.clone();
    let guardian_room = floor.guardian_room_id.clone();
    register_generated_floor(&mut state, &pack, floor);
    state.current_room_id = entrance_room;

    let runtime = CinderRuntime::from_state(pack.clone(), state, false).expect("runtime");
    let adjacent_to_guardian = runtime
        .content()
        .room(&guardian_room)
        .and_then(|r| r.exits.first())
        .map(|e| e.room_id.clone())
        .expect("room adjacent to guardian");

    let mut placed_state = runtime.export_state().expect("export state");
    placed_state.set_actor_room("floor_1_npc", &adjacent_to_guardian);
    placed_state.clock.turn_number = 1;
    let runtime = CinderRuntime::from_state(pack, placed_state, false).expect("placed runtime");

    let mut visited_rooms = std::collections::BTreeSet::new();
    visited_rooms.insert(adjacent_to_guardian.clone());

    for _ in 0..24 {
        runtime.run_tick().expect("npc tick");
        let current_state = runtime.export_state().expect("export state");
        let npc_room = current_state
            .actor_current_room_id(runtime.content(), "floor_1_npc")
            .to_string();
        assert_ne!(
            npc_room, guardian_room,
            "wandering delver must not enter a room containing a living Floor Guardian"
        );
        assert_eq!(
            runtime
                .content()
                .room(&npc_room)
                .and_then(|r| r.floor.as_deref()),
            Some("F1"),
            "wandering delver must stay on Floor 1"
        );
        visited_rooms.insert(npc_room);
    }

    assert!(
        visited_rooms.len() > 1,
        "expected wandering delver to roam between floor rooms, only saw: {visited_rooms:?}"
    );
}
