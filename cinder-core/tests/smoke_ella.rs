//! Test tier: smoke
//!
//! Critical-path playthrough smoke tests for the `ella` content pack.

use cinder_core::content::loader::load_named_pack;
use cinder_core::engine::runtime::CinderRuntime;
use cinder_core::engine::state::{GamePhase, WorldState};

#[test]
fn ella_kitchen_snack_to_bedtime_ending_en() {
    let pack = load_named_pack("ella", Some("en")).expect("ella loads");
    let mut state = WorldState::new(&pack);
    state.current_room_id = "kitchen".to_string();
    state
        .story_vars
        .set_unchecked("movie_title", "Wind over the Valley");
    for completed in [
        "join-mom",
        "talk-with-mom",
        "choose-movie",
        "dad-brings-fruit",
        "movie-afterglow",
        "go-to-kitchen",
        "talk-with-dad",
    ] {
        state.completed_stage_ids.insert(completed.to_string());
    }
    state.active_objective_stage_ids = vec!["choose-snack".to_string()];
    state.active_menu_id = Some("late-night-snack".to_string());

    let runtime = CinderRuntime::from_state(pack, state, false).expect("runtime creates");

    // 1. Choose Midnight Scallion Noodles -> Dad serves it on the counter.
    let menu_out = runtime.run_turn("1").expect("choose snack");
    assert!(menu_out.text().contains("Midnight Scallion Noodles"));
    assert_eq!(
        runtime
            .feature_item_count("kitchen", "prep-counter", "midnight-scallion-noodles")
            .unwrap(),
        1
    );

    // 2. Eat snack -> counter cleaned, snack-afterglow active.
    let eat_out = runtime.run_turn("do prep-counter:eat-snack").unwrap();
    assert!(eat_out.text().contains("sharing the hot snack"));
    assert_eq!(
        runtime
            .feature_item_count("kitchen", "prep-counter", "midnight-scallion-noodles")
            .unwrap(),
        0
    );

    // 3. Hug Dad -> transitions to go-to-bed; walk to bedroom -> parents arrive & GameEnded.
    let hug_out = runtime.run_turn("hug dad").unwrap();
    assert!(hug_out.text().contains("Go get some rest now, okay?"));
    runtime.run_turn("go hallway").unwrap();
    let end_out = runtime.run_turn("go your room").unwrap();
    assert!(end_out.text().contains("Mom taps softly on the doorframe"));

    let end = runtime.export_state().unwrap();
    assert_eq!(end.actor_room_id("mom", "living-room"), "bedroom");
    assert_eq!(end.actor_room_id("dad", "kitchen"), "bedroom");
    assert_eq!(end.phase, GamePhase::GameEnded);
}

#[test]
fn ella_movie_selection_deploys_dad_toward_living_room() {
    let pack = load_named_pack("ella", Some("en")).expect("ella loads");
    let mut state = WorldState::new(&pack);
    state.current_room_id = "living-room".to_string();
    state.active_objective_stage_ids = vec!["choose-movie".to_string()];
    state.active_menu_id = Some("movie-night".to_string());

    let runtime = CinderRuntime::from_state(pack, state, false).expect("runtime creates");
    let out = runtime.run_turn("1").expect("choose movie");
    assert!(out.text().contains("slicing fruit"));

    let state = runtime.export_state().unwrap();
    assert!(
        state
            .active_objective_stage_ids
            .contains(&"dad-brings-fruit".to_string())
    );
    assert_eq!(
        state.party_order(runtime.content(), "dad").as_deref(),
        Some("deploy living-room")
    );
}

#[test]
fn ella_kitchen_snack_smoke_zh_tw() {
    let pack = load_named_pack("ella", Some("zh-TW")).expect("ella zh-TW loads");
    let mut state = WorldState::new(&pack);
    state.current_room_id = "kitchen".to_string();
    state.active_objective_stage_ids = vec!["choose-snack".to_string()];
    state.active_menu_id = Some("late-night-snack".to_string());

    let runtime = CinderRuntime::from_state(pack, state, false).expect("runtime creates");
    let menu_out = runtime.run_turn("1").unwrap();
    assert!(menu_out.text().contains("蔥油拌麵"));

    let eat_out = runtime.run_turn("do prep-counter:eat-snack").unwrap();
    assert!(eat_out.text().contains("料理檯邊"));

    let hug_out = runtime.run_turn("hug dad").unwrap();
    assert!(hug_out.text().contains("你上前給了爸爸一個溫暖的擁抱"));
    assert!(hug_out.text().contains("快去睡吧"));
}
