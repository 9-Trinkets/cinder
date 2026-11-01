use cinder_core::content::loader::load_named_pack;
use cinder_core::engine::runtime::CinderRuntime;
use cinder_core::engine::state::WorldState;

#[test]
fn soma_pack_loads_and_validates_en() {
    let pack = load_named_pack("soma", Some("en"))
        .unwrap_or_else(|e| panic!("soma pack failed to load for en: {e}"));
    assert_eq!(pack.rooms.len(), 5, "soma: expected 5 rooms");
    assert!(!pack.actors.is_empty(), "soma: expected player actor");
    assert_eq!(pack.opening.start_room_id, "watchtower_top");
}

#[test]
fn soma_tour_around_all_rooms() {
    let pack = load_named_pack("soma", Some("en")).expect("soma loads");
    let state = WorldState::new(&pack);
    let runtime = CinderRuntime::from_state(pack, state, false).expect("runtime initializes");

    // 1. Initial room is watchtower_top
    assert_eq!(runtime.current_room_id().unwrap(), "watchtower_top");

    // 2. Look around
    let outcome = runtime.run_turn("look").expect("look succeeds");
    assert!(outcome.text().contains("Watchtower 7"));

    // 3. Inspect radar console via "x radar" and "look at radar"
    let outcome = runtime.run_turn("x radar").expect("x radar succeeds");
    assert!(outcome.text().contains("cathode"));

    let outcome = runtime
        .run_turn("look at radar")
        .expect("look at radar succeeds");
    assert!(outcome.text().contains("cathode"));

    // 4. Go downstairs to gatehouse_lower
    let outcome = runtime
        .run_turn("go downstairs")
        .expect("go downstairs succeeds");
    assert_eq!(runtime.current_room_id().unwrap(), "gatehouse_lower");
    assert!(outcome.text().contains("Gatehouse & Staging Bay"));

    // 5. Inspect bot stalls via "x stalls"
    let outcome = runtime.run_turn("x stalls").expect("x stalls succeeds");
    assert!(outcome.text().contains("galvanized sheet metal"));

    // 6. Go outside to exterior_gate
    let outcome = runtime.run_turn("go outside").expect("go outside succeeds");
    assert_eq!(runtime.current_room_id().unwrap(), "exterior_gate");
    assert!(outcome.text().contains("The Gate Threshold"));

    // 7. Go into the ditch
    let outcome = runtime
        .run_turn("go into the ditch")
        .expect("go ditch succeeds");
    assert_eq!(runtime.current_room_id().unwrap(), "exterior_ditch");
    assert!(outcome.text().contains("The Sunken Ditch"));

    // 8. Go into the mist
    let outcome = runtime
        .run_turn("go into the mist")
        .expect("go mist succeeds");
    assert_eq!(runtime.current_room_id().unwrap(), "exterior_mist");
    assert!(outcome.text().contains("The Perimeter Mist"));

    // 9. Inspect permafrost via "x permafrost"
    let outcome = runtime
        .run_turn("x permafrost")
        .expect("x permafrost succeeds");
    assert!(outcome.text().contains("frozen ground"));

    // 10. Walk all the way back to the battlement
    runtime
        .run_turn("go back to the ditch")
        .expect("go back ditch");
    assert_eq!(runtime.current_room_id().unwrap(), "exterior_ditch");

    runtime
        .run_turn("go toward the wall")
        .expect("go back gate");
    assert_eq!(runtime.current_room_id().unwrap(), "exterior_gate");

    runtime.run_turn("go inside").expect("go back inside");
    assert_eq!(runtime.current_room_id().unwrap(), "gatehouse_lower");

    runtime.run_turn("go upstairs").expect("go upstairs");
    assert_eq!(runtime.current_room_id().unwrap(), "watchtower_top");
}
