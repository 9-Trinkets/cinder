//! Test tier: smoke
//!
//! Critical-path playthrough smoke tests for the `isla` content pack
//! (Act 1 Wren → act boundary → Act 2 Leo → GameEnded, plus `zh-TW` smoke).

use cinder_core::content::loader::load_named_pack;
use cinder_core::engine::runtime::CinderRuntime;
use cinder_core::engine::state::{GamePhase, WorldState};

fn run_steps(runtime: &CinderRuntime, steps: &[&str]) -> String {
    let mut last = String::new();
    for step in steps {
        last = runtime
            .run_turn(step)
            .unwrap_or_else(|e| panic!("turn '{step}' failed: {e}"))
            .text();
    }
    last
}

#[test]
fn isla_act1_wren_through_act2_leo_to_game_end() {
    let pack = load_named_pack("isla", Some("en")).expect("isla loads");
    let runtime = CinderRuntime::new(pack, false).expect("runtime creates");

    // Act 1 (Wren): grab fox book upstairs, greet Wren, play through to ActEnded.
    run_steps(
        &runtime,
        &[
            "go inside",
            "go hall",
            "go upstairs",
            "go upstairs",
            "go book room",
            "take fox book",
            "go landing",
            "go downstairs",
            "go downstairs",
            "go waiting room",
            "say wren:greet",
            "meet-probe",
            "go hall",
            "go playroom",
            "bins-probe",
            "snack-none-probe",
            "stories-read",
            "fox-1-probe",
            "closing-probe",
            "go hall",
            "go kitchen",
            "go back yard",
            "phone-1-open",
            "note-write",
            "look at notes from today",
        ],
    );
    assert_eq!(runtime.export_state().unwrap().phase, GamePhase::ActEnded);

    // Continue into Act 2 (Leo): starts in kitchen with Leo's journal entries.
    let cont_lines = runtime.continue_after_act().expect("continue to act 2");
    let cont_text = cinder_core::engine::narrative::NarrativeLines(cont_lines).to_text();
    assert!(cont_text.contains("== Kitchen =="), "{cont_text}");
    assert_eq!(runtime.export_state().unwrap().phase, GamePhase::Active);
    assert_eq!(runtime.current_room_id().unwrap(), "kitchen");

    // Prepare snacks + basket + owl book, greet Leo, play Owl road to GameEnded.
    run_steps(
        &runtime,
        &[
            "leo-phone-open",
            "take pretzels",
            "go hall",
            "go upstairs",
            "go quiet room",
            "take basket of stuffed animals",
            "go landing",
            "go upstairs",
            "go book room",
            "take owl book",
            "go landing",
            "go downstairs",
            "go downstairs",
            "go waiting room",
            "say leo:greet",
            "leo-meet-play",
            "go hall",
            "go playroom",
            "leo-clinic-play",
            "leo-upright-reflect",
            "leo-snack-have-play",
            "leo-signs-reflect",
            "leo-stories-read",
            "leo-owl-1-reflect",
            "leo-owl-2-follow",
            "leo-resting-reflect",
            "leo-owl-3-plain",
            "leo-light-reflect",
            "leo-closing-plain",
            "go hall",
            "go kitchen",
            "go back yard",
            "phone-1-open",
            "note-write",
            "look at leo today",
        ],
    );

    let end = runtime.export_state().unwrap();
    assert_eq!(end.phase, GamePhase::GameEnded);
    let leo_pts = end
        .combat
        .actor_stats
        .get("leo")
        .and_then(|s| s.get("points"))
        .copied()
        .unwrap_or(0);
    assert!(
        leo_pts >= 8,
        "expected strong Leo session score, got {leo_pts}"
    );
}

#[test]
fn isla_zh_tw_opening_and_playroom_smoke() {
    let pack = load_named_pack("isla", Some("zh-TW")).expect("isla zh-TW loads");
    let state = WorldState::new(&pack);
    let runtime = CinderRuntime::from_state(pack, state, false).expect("runtime creates");

    assert_eq!(runtime.current_room_id().unwrap(), "porch");
    runtime.run_turn("go 候診室").unwrap();
    assert_eq!(runtime.current_room_id().unwrap(), "waiting-room");

    let greet = runtime.run_turn("say wren:greet").unwrap().text();
    assert!(
        greet.contains("比斯吉") || greet.contains("星期四"),
        "{greet}"
    );

    runtime.run_turn("meet-reflect").unwrap();
    runtime.run_turn("go 走廊").unwrap();
    let playroom = runtime.run_turn("go 遊戲室").unwrap().text();
    assert_eq!(runtime.current_room_id().unwrap(), "playroom");
    assert!(
        playroom.contains("木小動物") || playroom.contains("住在這個家"),
        "{playroom}"
    );
}
