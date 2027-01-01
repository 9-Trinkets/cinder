//! Test tier: integration
//! Slice 1 integration tests: armed wandering dungeon delvers, floor-tiered
//! loadouts, safe wandering guardrails, merchant immobility, and inspection.

#[path = "engine_dungeon_delvers/observability.rs"]
mod observability;
mod support;

use cinder_core::content::loader::load_named_pack;
use cinder_core::content::types::{ActorCapability, ContentPack, PanelDataSource};
use cinder_core::engine::dungeon::{
    GeneratedItemBlueprint, GeneratedItemTemplate, GeneratedStoryChoice, build_floor_skeleton,
    collect_known_dungeon_npcs, enter_existing_floor, materialize_floor, register_generated_floor,
    return_to_surface_hub,
};
use cinder_core::engine::narrative::NarrativeLineKind;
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
    let f1_weapon = f1_gear.get("weapon").expect("floor 1 weapon");
    let f1_armor = f1_gear.get("armor").expect("floor 1 armor");
    let f3_weapon = state
        .actor_equipment(f3_id)
        .get("weapon")
        .expect("f3 weapon");
    let f5_weapon = state
        .actor_equipment(f5_id)
        .get("weapon")
        .expect("f5 weapon");
    let val = |id: &str| hydrated.item(id).and_then(|i| i.value).unwrap_or(0);
    assert!(
        val(f1_weapon) < val(f3_weapon) && val(f3_weapon) < val(f5_weapon),
        "delver gear tier value must scale across Floors 1/3/5: {f1_weapon}, {f3_weapon}, {f5_weapon}"
    );

    // Inspecting the delver narrates their equipped gear and health condition.
    let f1_weapon_label = hydrated.item_label(f1_weapon).to_string();
    let f1_armor_label = hydrated.item_label(f1_armor).to_string();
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
        combined.contains(&f1_weapon_label) && combined.contains(&f1_armor_label),
        "expected equipped gear ({f1_weapon_label}, {f1_armor_label}) in inspect text, got: {combined}"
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
fn noncombat_wanderer_avoids_boss_room_and_other_floors() {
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
    placed_state.set_actor_room("tansy", &adjacent_to_guardian);
    placed_state.clock.turn_number = 1;
    let runtime = CinderRuntime::from_state(pack, placed_state, false).expect("placed runtime");

    let mut visited_rooms = std::collections::BTreeSet::new();
    visited_rooms.insert(adjacent_to_guardian.clone());

    for _ in 0..24 {
        runtime.run_tick().expect("npc tick");
        let current_state = runtime.export_state().expect("export state");
        let room = current_state
            .actor_current_room_id(runtime.content(), "tansy")
            .to_string();
        assert_ne!(
            room, guardian_room,
            "non-combatant wanderer must not enter a room containing a living Floor Guardian"
        );
        assert_eq!(
            runtime
                .content()
                .room(&room)
                .and_then(|r| r.floor.as_deref()),
            Some("F1"),
            "wanderer must stay on Floor 1"
        );
        visited_rooms.insert(room);
    }

    assert!(
        visited_rooms.len() > 1,
        "expected non-combatant wanderer to roam safe corridors, only saw: {visited_rooms:?}"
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
        Some("quartz_staff")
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
        Some("runed_staff"),
        "relocated delver should upgrade to Floor 3 gear"
    );
}

#[test]
fn recruited_companion_accepts_party_orders_joins_combat_and_follows_across_floors() {
    let pack = load_lyra();
    assert!(
        pack.settings.player_party().is_some(),
        "Lyra must declare a player party so companions receive directives"
    );
    assert!(
        pack.settings
            .sidebar
            .sections
            .iter()
            .any(|s| s.id == "party"),
        "Lyra sidebar must include the party section"
    );

    let mut state = WorldState::new(&pack);
    let skel1 = build_floor_skeleton(1, 21);
    let mut spec1 = scripted_dungeon_floor(&pack, 1);
    spec1.npc.choices.clear();
    let acceptance = "I'll take the rear. Call out if you see the lanterns go dark.";
    spec1.npc.recruitment_line = Some(acceptance.to_string());
    let floor1 = materialize_floor(&skel1, &spec1, &pack);
    let npc_id = floor1
        .actors
        .iter()
        .find(|a| !a.attackable)
        .expect("floor 1 npc")
        .id
        .clone();
    let mob = floor1
        .actors
        .iter()
        .find(|a| a.attackable && a.id != "floor_1_guardian")
        .expect("floor 1 monster")
        .clone();
    register_generated_floor(&mut state, &pack, floor1);

    // Floor 2 hosts a pure merchant (non-combat) who must NOT be recruitable.
    let skel2 = build_floor_skeleton(2, 22);
    let mut spec2 = scripted_dungeon_floor(&pack, 2);
    spec2.npc.profiles = vec!["merchant".to_string()];
    let floor2 = materialize_floor(&skel2, &spec2, &pack);
    let merchant_id = floor2
        .actors
        .iter()
        .find(|a| !a.attackable)
        .expect("floor 2 merchant")
        .id
        .clone();
    register_generated_floor(&mut state, &pack, floor2.clone());

    state.current_room_id = "floor_1_npc".to_string();
    let runtime = CinderRuntime::from_state(pack, state, false).expect("runtime");

    let can_recruit = |runtime: &CinderRuntime, actor_id: &str| {
        runtime
            .panel_options(&PanelDataSource::ActorInteractions)
            .expect("actor interactions")
            .iter()
            .any(|opt| opt.id == format!("{actor_id}:recruit_to_party"))
    };
    assert!(can_recruit(&runtime, &npc_id));
    let mut merchant_state = runtime.export_state().expect("state");
    merchant_state.current_room_id = "floor_2_npc".to_string();
    let merchant_rt =
        CinderRuntime::from_state(runtime.content().clone(), merchant_state, false).unwrap();
    assert!(!can_recruit(&merchant_rt, &merchant_id));
    observability::assert_invite_not_recorded(&merchant_rt, &merchant_id);

    // 1. Recruit the NPC via automatic interaction -> receives "follow" order and hides recruit option.
    let recruitment = runtime
        .run_turn(&format!("do {npc_id}:recruit_to_party"))
        .expect("recruit companion");
    assert!(recruitment.lines.iter().any(|line| {
        line.kind == NarrativeLineKind::Speech
            && line.speaker.as_deref() == runtime.content().actor(&npc_id).map(|a| a.name.as_str())
            && line.text == acceptance
    }));
    let st = runtime.export_state().expect("state after recruit");
    observability::assert_recruitment_recorded(&runtime, &st, &npc_id);
    assert!(st.follows_player(&npc_id));
    assert!(!can_recruit(&runtime, &npc_id));
    assert_eq!(
        st.party_order(runtime.content(), &npc_id).as_deref(),
        Some("follow")
    );
    assert!(
        collect_known_dungeon_npcs(runtime.content(), &st, 8)
            .iter()
            .all(|known| known.actor_id != npc_id),
        "active party companion must not be offered for NPC-camp relocation"
    );

    // 2. Party directives work (guard -> follow).
    runtime
        .run_turn(&format!("order {npc_id} guard"))
        .expect("order guard");
    assert_eq!(
        runtime
            .export_state()
            .unwrap()
            .party_order(runtime.content(), &npc_id)
            .as_deref(),
        Some("guard")
    );
    runtime
        .run_turn(&format!("order {npc_id} follow"))
        .expect("order follow");
    assert!(runtime.export_state().unwrap().follows_player(&npc_id));

    // 3. Companion joins combat when player attacks a monster in the same room.
    let mut combat_state = runtime.export_state().unwrap();
    combat_state.current_room_id = mob.room_id.clone();
    combat_state.set_actor_room(&npc_id, &mob.room_id);
    let combat_rt =
        CinderRuntime::from_state(runtime.content().clone(), combat_state, false).unwrap();
    let atk = combat_rt
        .run_turn(&format!("attack {}", mob.id))
        .expect("attack with companion");
    let atk_text = atk
        .lines
        .iter()
        .map(|l| l.text.as_str())
        .collect::<Vec<_>>()
        .join(" ");
    assert!(
        atk_text.contains("strikes alongside you"),
        "expected companion to join attack, got: {atk_text}"
    );

    // 4. Companion follows across floors (stairs -> Floor 2, waystone -> Hub, descend -> Floor 2).
    let mut travel_state = combat_rt.export_state().unwrap();
    enter_existing_floor(&mut travel_state, combat_rt.content(), &floor2, None);
    assert_eq!(
        travel_state.actor_current_room_id(combat_rt.content(), &npc_id),
        floor2.entrance_room_id,
        "companion must follow player onto Floor 2"
    );

    return_to_surface_hub(&mut travel_state, combat_rt.content(), None);
    assert_eq!(
        travel_state.actor_current_room_id(combat_rt.content(), &npc_id),
        "dungeon_gate",
        "companion must follow player back to the Surface Hub"
    );

    let gate_rt =
        CinderRuntime::from_state(combat_rt.content().clone(), travel_state, false).unwrap();
    gate_rt
        .run_turn("descend floor 2")
        .expect("descend via gate");
    assert_eq!(
        gate_rt
            .export_state()
            .unwrap()
            .actor_current_room_id(gate_rt.content(), &npc_id),
        floor2.entrance_room_id,
        "companion must follow player through Descent Gate teleport"
    );
}

#[test]
fn npc_choice_materializes_blueprint_reward_and_rejects_nonexistent_item_ids() {
    let pack = load_lyra();
    let skel = build_floor_skeleton(1, 77);
    let mut spec = scripted_dungeon_floor(&pack, 1);
    spec.npc.choices = vec![
        GeneratedStoryChoice {
            id: "fake_gift".to_string(),
            label: "Accept nonexistent relic".to_string(),
            response_line: "Here, take this imaginary amulet.".to_string(),
            reward_item: Some("nonexistent_moss_amulet".to_string()),
            ..Default::default()
        },
        GeneratedStoryChoice {
            id: "fake_cost".to_string(),
            label: "Trade nonexistent token".to_string(),
            response_line: "Thanks for the imaginary token.".to_string(),
            cost_item: Some("nonexistent_token".to_string()),
            reward_gold: Some(30),
            ..Default::default()
        },
        GeneratedStoryChoice {
            id: "real_gift".to_string(),
            label: "Accept Kaelen's Mossfang Charm".to_string(),
            response_line: "Kaelen presses the carved charm into your palm.".to_string(),
            reward_blueprint: Some(GeneratedItemBlueprint {
                name: "Mossfang Charm".to_string(),
                description: "A pale jade charm strung on braided cord.".to_string(),
                template: GeneratedItemTemplate::Accessory,
            }),
            ..Default::default()
        },
    ];

    let floor = materialize_floor(&skel, &spec, &pack);
    let npc = floor
        .actors
        .iter()
        .find(|a| !a.attackable)
        .expect("floor npc")
        .clone();
    assert_eq!(
        npc.interactions.len(),
        1,
        "choices referencing unknown item ids must be rejected, leaving only the real blueprint gift"
    );
    assert_eq!(npc.interactions[0].id, "real_gift");

    let mut state = WorldState::new(&pack);
    register_generated_floor(&mut state, &pack, floor);
    state.current_room_id = "floor_1_npc".to_string();
    let runtime = CinderRuntime::from_state(pack, state, false).expect("runtime");
    let turn = runtime
        .run_turn(&format!("do {}:real_gift", npc.id))
        .expect("accept blueprint gift");
    let after = runtime.export_state().expect("state after gift");
    assert!(
        after.has_item("floor_1_npc_reward_3"),
        "player must actually receive the materialized reward item"
    );
    let text = turn
        .lines
        .iter()
        .map(|l| l.text.as_str())
        .collect::<Vec<_>>()
        .join(" ");
    assert!(
        text.contains("Mossfang Charm"),
        "expected acquired item narration, got: {text}"
    );
}
