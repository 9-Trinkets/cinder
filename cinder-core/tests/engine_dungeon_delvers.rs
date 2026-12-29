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
    let mut npc_ids = std::collections::BTreeMap::new();
    for floor_num in [1u32, 3, 5] {
        let skeleton = build_floor_skeleton(floor_num, floor_num as u64 * 17);
        let spec = scripted_dungeon_floor(&pack, floor_num);
        let floor = materialize_floor(&skeleton, &spec, &pack);
        let npc_id = floor
            .actors
            .iter()
            .find(|a| !a.attackable)
            .expect("floor npc")
            .id
            .clone();
        npc_ids.insert(floor_num, npc_id);
        register_generated_floor(&mut state, &pack, floor);
    }
    let f1_id = &npc_ids[&1];
    let f3_id = &npc_ids[&3];
    let f5_id = &npc_ids[&5];

    let runtime = CinderRuntime::from_state(pack.clone(), state, false).expect("runtime");
    let hydrated = runtime.content();
    let state = runtime.export_state().expect("export state");

    let f1_npc = state.actor(hydrated, f1_id).expect("floor 1 npc");
    assert!(f1_npc.has_capability(ActorCapability::DungeonDelver));
    assert!(f1_npc.has_capability(ActorCapability::Wanderer));
    assert!(state.actor_stat(f1_id, "mp") > 0);
    assert!(state.actor_stat(f1_id, "strength") > 0);
    assert!(state.actor_has_skill(f1_id, "strike"));
    assert!(
        !state.actor_inventory(f1_id).is_empty(),
        "floor 1 delver should carry field tonics"
    );

    let f1_gear = state.actor_equipment(f1_id);
    assert_eq!(
        f1_gear.get("weapon").map(String::as_str),
        Some("apprentice_spellblade")
    );
    assert_eq!(
        f1_gear.get("armor").map(String::as_str),
        Some("guild_tunic")
    );

    let f3_gear = state.actor_equipment(f3_id);
    assert_eq!(
        f3_gear.get("weapon").map(String::as_str),
        Some("iron_spellblade")
    );
    assert_eq!(
        f3_gear.get("armor").map(String::as_str),
        Some("reinforced_coat")
    );

    let f5_gear = state.actor_equipment(f5_id);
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
        .actor_current_room_id(hydrated, f1_id)
        .to_string();
    inspect_state.current_room_id = f1_room;
    let inspect_runtime =
        CinderRuntime::from_state(pack, inspect_state, false).expect("inspect runtime");
    let turn = inspect_runtime
        .run_turn(&format!("look at {f1_id}"))
        .expect("inspect floor 1 npc");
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
        .find(|a| !a.attackable)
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
    let npc_id = floor
        .actors
        .iter()
        .find(|a| !a.attackable)
        .expect("floor 1 npc")
        .id
        .clone();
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
    placed_state.set_actor_room(&npc_id, &adjacent_to_guardian);
    placed_state.clock.turn_number = 1;
    let runtime = CinderRuntime::from_state(pack, placed_state, false).expect("placed runtime");

    let mut visited_rooms = std::collections::BTreeSet::new();
    visited_rooms.insert(adjacent_to_guardian.clone());

    for _ in 0..24 {
        runtime.run_tick().expect("npc tick");
        let current_state = runtime.export_state().expect("export state");
        let npc_room = current_state
            .actor_current_room_id(runtime.content(), &npc_id)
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

#[test]
fn relocating_persistent_npc_preserves_profile_upgrades_gear_and_moves_actor() {
    let mut pack = load_lyra();
    let mut state = WorldState::new(&pack);

    // Floor 1: introduce a persistent delver with an explicit profile.
    let skel1 = build_floor_skeleton(1, 11);
    let mut spec1 = scripted_dungeon_floor(&pack, 1);
    spec1.npc.profiles = vec!["delver_arcanist".to_string()];
    let floor1 = materialize_floor(&skel1, &spec1, &pack);
    let f1_npc = floor1
        .actors
        .iter()
        .find(|a| !a.attackable)
        .expect("floor 1 npc")
        .clone();
    assert!(f1_npc.id.starts_with("npc_"));
    assert_eq!(f1_npc.profiles, vec!["delver_arcanist".to_string()]);
    assert_eq!(f1_npc.room_id, "floor_1_npc");
    register_generated_floor(&mut state, &pack, floor1);
    state.generated_world.apply_to(&mut pack);
    assert_eq!(
        state
            .actor_equipment(&f1_npc.id)
            .get("weapon")
            .map(String::as_str),
        Some("apprentice_spellblade")
    );

    // Floor 3: relocate the same NPC deeper, even if the writer tries to swap their profile/name.
    let skel3 = build_floor_skeleton(3, 33);
    let mut spec3 = scripted_dungeon_floor(&pack, 3);
    spec3.npc.actor_id = Some(f1_npc.id.clone());
    spec3.npc.name = "Wrong Alias".to_string();
    spec3.npc.profiles = vec!["merchant".to_string()];
    let floor3 = materialize_floor(&skel3, &spec3, &pack);
    register_generated_floor(&mut state, &pack, floor3);
    state.generated_world.apply_to(&mut pack);

    // Only one canonical actor exists, relocated to Floor 3 with original name & profile,
    // and upgraded to Floor 3 level and gear.
    assert_eq!(
        pack.actors.iter().filter(|a| a.id == f1_npc.id).count(),
        1,
        "relocated NPC must never be duplicated across floors"
    );
    let relocated = pack.actor(&f1_npc.id).expect("relocated npc");
    assert_eq!(relocated.name, f1_npc.name);
    assert_eq!(relocated.profiles, vec!["delver_arcanist".to_string()]);
    assert_eq!(relocated.level, 3);
    assert_eq!(relocated.room_id, "floor_3_npc");
    assert_eq!(
        state.actor_current_room_id(&pack, &f1_npc.id),
        "floor_3_npc"
    );
    assert_eq!(
        state
            .actor_equipment(&f1_npc.id)
            .get("weapon")
            .map(String::as_str),
        Some("iron_spellblade"),
        "relocated delver should upgrade to Floor 3 gear"
    );
}
