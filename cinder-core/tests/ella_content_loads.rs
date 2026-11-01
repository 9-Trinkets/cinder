use cinder_core::content::loader::load_named_pack;
use cinder_core::content::types::MovieStyle;

#[test]
fn ella_pack_loads_and_validates() {
    for locale in ["en", "zh-TW"] {
        let pack = load_named_pack("ella", Some(locale))
            .unwrap_or_else(|e| panic!("ella pack failed to load for {locale}: {e}"));
        assert!(!pack.rooms.is_empty(), "ella: rooms absent for {locale}");
        assert!(!pack.actors.is_empty(), "ella: actors absent for {locale}");
        assert_eq!(pack.movies.len(), 3, "ella: expected 3 movies for {locale}");
        for movie in &pack.movies {
            assert_eq!(movie.style, MovieStyle::Card, "ella: expected Card style");
            assert_eq!(movie.frames.len(), 1, "ella: expected 1 frame per movie");
            for frame in &movie.frames {
                assert!(!frame.heading.is_empty(), "ella: frame heading is empty");
            }
        }
    }
}

#[test]
fn ella_kitchen_dad_crafts_and_player_consumes_snack_en() {
    let pack = load_named_pack("ella", Some("en")).expect("ella pack loads");
    let mut state = cinder_core::engine::state::WorldState::new(&pack);
    state.current_room_id = "kitchen".to_string();
    state.active_objective_stage_ids = vec!["choose-snack".to_string()];
    state.active_menu_id = Some("late-night-snack".to_string());

    let runtime = cinder_core::engine::runtime::CinderRuntime::from_state(pack, state, false)
        .expect("runtime creates");

    // 1. Initial counter is ready with 0 noodles
    assert_eq!(
        runtime
            .export_state()
            .unwrap()
            .feature_state(runtime.content(), "kitchen", "prep-counter"),
        Some("ready".to_string())
    );
    assert_eq!(
        runtime
            .feature_item_count("kitchen", "prep-counter", "midnight-scallion-noodles")
            .unwrap(),
        0
    );

    // 2. Select Midnight Scallion Noodles from Dad's snack menu
    let menu_outcome = runtime.run_turn("1").expect("menu selection runs");
    assert!(
        menu_outcome
            .text()
            .contains("expertly preparing Midnight Scallion Noodles")
    );

    // 3. Dad crafted and served the snack on the counter
    assert_eq!(
        runtime
            .export_state()
            .unwrap()
            .feature_state(runtime.content(), "kitchen", "prep-counter"),
        Some("served".to_string())
    );
    assert_eq!(
        runtime
            .feature_item_count("kitchen", "prep-counter", "midnight-scallion-noodles")
            .unwrap(),
        1
    );

    // 4. Consume directly from counter via interaction command or alias
    let eat_outcome = runtime
        .run_turn("do prep-counter:eat-snack")
        .expect("eat turn runs");
    assert!(eat_outcome.text().contains("sharing the hot snack"));

    // 5. Item is gone from counter, and counter is wiped clean
    assert_eq!(
        runtime
            .feature_item_count("kitchen", "prep-counter", "midnight-scallion-noodles")
            .unwrap(),
        0
    );
    assert_eq!(
        runtime
            .export_state()
            .unwrap()
            .feature_state(runtime.content(), "kitchen", "prep-counter"),
        Some("clean".to_string())
    );
    assert!(
        runtime
            .export_state()
            .unwrap()
            .active_objective_stage_ids
            .contains(&"snack-afterglow".to_string())
    );

    // 6. Hug Dad goodnight to complete the scene: generic action text + specific quest completion
    let hug_outcome = runtime.run_turn("hug dad").expect("hug turn runs");
    assert!(hug_outcome.text().contains("gives Dad a warm hug"));
    assert!(
        hug_outcome
            .text()
            .contains("Dad holds you close for a long moment")
    );
    assert!(
        hug_outcome
            .text()
            .contains("Dad: Go get some rest now, okay?")
    );
    assert!(
        !runtime
            .export_state()
            .unwrap()
            .active_objective_stage_ids
            .contains(&"snack-afterglow".to_string())
    );
}

#[test]
fn ella_kitchen_dad_crafts_and_player_consumes_snack_zh_tw() {
    let pack = load_named_pack("ella", Some("zh-TW")).expect("ella pack loads");
    let mut state = cinder_core::engine::state::WorldState::new(&pack);
    state.current_room_id = "kitchen".to_string();
    state.active_objective_stage_ids = vec!["choose-snack".to_string()];
    state.active_menu_id = Some("late-night-snack".to_string());

    let runtime = cinder_core::engine::runtime::CinderRuntime::from_state(pack, state, false)
        .expect("runtime creates");

    // 1. Initial counter is ready with 0 noodles
    assert_eq!(
        runtime
            .export_state()
            .unwrap()
            .feature_state(runtime.content(), "kitchen", "prep-counter"),
        Some("ready".to_string())
    );
    assert_eq!(
        runtime
            .feature_item_count("kitchen", "prep-counter", "midnight-scallion-noodles")
            .unwrap(),
        0
    );

    // 2. Select 蔥油拌麵 from Dad's snack menu
    let menu_outcome = runtime.run_turn("1").expect("menu selection runs");
    assert!(menu_outcome.text().contains("熟練俐落地做起蔥油拌麵"));

    // 3. Dad crafted and served the snack on the counter
    assert_eq!(
        runtime
            .export_state()
            .unwrap()
            .feature_state(runtime.content(), "kitchen", "prep-counter"),
        Some("served".to_string())
    );
    assert_eq!(
        runtime
            .feature_item_count("kitchen", "prep-counter", "midnight-scallion-noodles")
            .unwrap(),
        1
    );

    // 4. Consume directly from counter via interaction command
    let eat_outcome = runtime
        .run_turn("do prep-counter:eat-snack")
        .expect("eat turn runs");
    assert!(eat_outcome.text().contains("和爸爸一起靠在料理檯邊"));

    // 5. Item is gone from counter, and counter is wiped clean
    assert_eq!(
        runtime
            .feature_item_count("kitchen", "prep-counter", "midnight-scallion-noodles")
            .unwrap(),
        0
    );
    assert_eq!(
        runtime
            .export_state()
            .unwrap()
            .feature_state(runtime.content(), "kitchen", "prep-counter"),
        Some("clean".to_string())
    );
    assert!(
        runtime
            .export_state()
            .unwrap()
            .active_objective_stage_ids
            .contains(&"snack-afterglow".to_string())
    );

    // 6. Hug Dad goodnight to complete the scene in zh-TW: generic action text + specific quest completion
    let hug_outcome = runtime.run_turn("hug dad").expect("hug turn runs");
    assert!(
        hug_outcome.text().contains("一個溫暖的擁抱") || hug_outcome.text().contains("上前給了")
    );
    assert!(hug_outcome.text().contains("拍了拍你的背"));
    assert!(hug_outcome.text().contains("快去睡吧，明天還要趕路呢。"));
    assert!(
        !runtime
            .export_state()
            .unwrap()
            .active_objective_stage_ids
            .contains(&"snack-afterglow".to_string())
    );
}

#[test]
fn ella_movie_dad_deploys_to_living_room_and_returns_to_kitchen() {
    let pack = load_named_pack("ella", Some("en")).expect("ella pack loads");
    let mut state = cinder_core::engine::state::WorldState::new(&pack);
    state.current_room_id = "living-room".to_string();
    state.active_objective_stage_ids = vec!["choose-movie".to_string()];
    state.active_menu_id = Some("movie-night".to_string());

    let runtime = cinder_core::engine::runtime::CinderRuntime::from_state(pack, state, false)
        .expect("runtime creates");

    assert_eq!(
        runtime
            .export_state()
            .unwrap()
            .actor_room_id("dad", "kitchen"),
        "kitchen"
    );

    // 1. Player chooses movie
    let outcome = runtime.run_turn("1").expect("movie selection runs");
    assert!(outcome.text().contains("slicing fruit"));

    let state = runtime.export_state().unwrap();
    assert!(
        state
            .active_objective_stage_ids
            .contains(&"dad-brings-fruit".to_string())
    );
    assert_eq!(
        state.party_order(runtime.content(), "dad"),
        Some("deploy living-room".to_string())
    );

    // 2. Dad steps toward living-room: kitchen -> hallway -> foyer -> living-room
    let dad = runtime.content().actor("dad").unwrap().clone();
    let rules = runtime.content().movement_rules("dad");

    // Step 1: kitchen -> hallway
    let events = cinder_core::engine::actor_turn::run_actor_turn(
        std::sync::Arc::new(runtime.content().clone()),
        &state,
        &dad,
        &rules,
    )
    .expect("dad moves step 1");
    assert_eq!(events.len(), 1);
    let cinder_core::engine::events::WorldEvent::ActorMoved { to_room_id, .. } = &events[0] else {
        panic!("expected ActorMoved");
    };
    assert_eq!(to_room_id, "hallway");

    let mut state = state;
    cinder_core::engine::reducer::apply_events(
        &mut state,
        runtime.content(),
        &[cinder_core::engine::events::TimestampedWorldEvent::now(
            events[0].clone(),
        )],
    );

    // Step 2: hallway -> foyer
    let events = cinder_core::engine::actor_turn::run_actor_turn(
        std::sync::Arc::new(runtime.content().clone()),
        &state,
        &dad,
        &rules,
    )
    .expect("dad moves step 2");
    assert_eq!(events.len(), 1);
    let cinder_core::engine::events::WorldEvent::ActorMoved { to_room_id, .. } = &events[0] else {
        panic!("expected ActorMoved");
    };
    assert_eq!(to_room_id, "foyer");

    cinder_core::engine::reducer::apply_events(
        &mut state,
        runtime.content(),
        &[cinder_core::engine::events::TimestampedWorldEvent::now(
            events[0].clone(),
        )],
    );

    // Step 3: foyer -> living-room (Dad arrives! actor_entered:dad:living-room advances to movie-afterglow)
    let events = cinder_core::engine::actor_turn::run_actor_turn(
        std::sync::Arc::new(runtime.content().clone()),
        &state,
        &dad,
        &rules,
    )
    .expect("dad moves step 3");
    assert_eq!(events.len(), 1);
    let cinder_core::engine::events::WorldEvent::ActorMoved { to_room_id, .. } = &events[0] else {
        panic!("expected ActorMoved");
    };
    assert_eq!(to_room_id, "living-room");

    let _reduced = cinder_core::engine::reducer::apply_events(
        &mut state,
        runtime.content(),
        &[cinder_core::engine::events::TimestampedWorldEvent::now(
            events[0].clone(),
        )],
    );

    // Arrival triggers movie-afterglow and gives Dad the order to return to kitchen
    assert!(
        state
            .active_objective_stage_ids
            .contains(&"movie-afterglow".to_string())
    );
    assert_eq!(
        state.party_order(runtime.content(), "dad"),
        Some("deploy kitchen".to_string())
    );
    assert!(
        state
            .pending_projector_narrative_lines
            .iter()
            .any(|line| line.contains("Dad: Give me a minute"))
    );
}

#[test]
fn ella_bedtime_parents_deploy_to_bedroom() {
    let pack = load_named_pack("ella", Some("en")).expect("ella pack loads");
    let mut state = cinder_core::engine::state::WorldState::new(&pack);
    state.current_room_id = "kitchen".to_string();
    state
        .story_vars
        .set_unchecked("movie_title", "Wind over the Valley");
    state
        .story_vars
        .set_unchecked("snack_title", "Crispy Egg Toast");
    for completed in [
        "join-mom",
        "talk-with-mom",
        "choose-movie",
        "dad-brings-fruit",
        "movie-afterglow",
        "go-to-kitchen",
        "talk-with-dad",
        "choose-snack",
        "cook-snack",
    ] {
        state.completed_stage_ids.insert(completed.to_string());
    }
    state.active_objective_stage_ids = vec!["snack-afterglow".to_string()];

    let runtime = cinder_core::engine::runtime::CinderRuntime::from_state(pack, state, false)
        .expect("runtime creates");

    // Completing snack-afterglow with movie_title already set triggers fallback to go-to-bed
    let outcome = runtime.run_turn("hug dad").expect("hug turn runs");
    assert!(outcome.text().contains("Go get some rest now, okay?"));

    let state = runtime.export_state().unwrap();
    assert!(
        state
            .active_objective_stage_ids
            .contains(&"go-to-bed".to_string())
    );
    assert_eq!(
        state.party_order(runtime.content(), "mom"),
        Some("deploy bedroom".to_string())
    );
    assert_eq!(
        state.party_order(runtime.content(), "dad"),
        Some("deploy bedroom".to_string())
    );
}
