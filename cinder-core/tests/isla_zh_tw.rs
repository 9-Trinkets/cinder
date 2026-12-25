use cinder_core::content::loader::load_named_pack;
use cinder_core::engine::runtime::CinderRuntime;
use cinder_core::engine::state::WorldState;

#[test]
fn isla_zh_tw_boots_and_runs_first_turn() {
    let pack = load_named_pack("isla", Some("zh-TW")).expect("isla zh-TW loads");
    let state = WorldState::new(&pack);
    let runtime = CinderRuntime::from_state(pack, state, false).expect("runtime creates");

    assert_eq!(runtime.current_room_id().expect("room_id"), "porch");

    // Look at note
    let output = runtime
        .run_turn("look at note-intake")
        .expect("look turn")
        .text();
    assert!(
        output.contains("初談紀錄表") || output.contains("分居"),
        "expected zh-TW intake description, got: {output}"
    );

    // Enter waiting room and greet Wren
    runtime.run_turn("go 候診室").expect("go waiting room");
    assert_eq!(runtime.current_room_id().expect("room_id"), "waiting-room");
    let greet_turn = runtime
        .run_turn("say wren:greet")
        .expect("greet turn")
        .text();
    assert!(
        greet_turn.contains("比斯吉") || greet_turn.contains("星期四"),
        "expected zh-TW greet response, got: {greet_turn}"
    );

    // Choose meet-reflect in Chinese
    let reflect_turn = runtime
        .run_turn("meet-reflect")
        .expect("choose reflect")
        .text();
    assert!(
        reflect_turn.contains("爸爸城西那頭有木工活") || reflect_turn.contains("比斯吉"),
        "expected zh-TW reflect lines, got: {reflect_turn}"
    );

    // Follow through hall to playroom
    let _hall_turn = runtime.run_turn("go 走廊").expect("go hall").text();
    assert_eq!(runtime.current_room_id().expect("room_id"), "hall");

    let follow_turn = runtime.run_turn("go 遊戲室").expect("go playroom").text();
    assert_eq!(runtime.current_room_id().expect("room_id"), "playroom");
    assert!(
        follow_turn.contains("這些住在這個家，那些住在那個家") || follow_turn.contains("木小動物"),
        "expected zh-TW bins intro, got: {follow_turn}"
    );
}

#[test]
fn isla_zh_tw_leo_content_integrity() {
    let pack = load_named_pack("isla", Some("zh-TW")).expect("isla zh-TW loads");

    // Leo actor
    let leo = pack
        .actors
        .iter()
        .find(|a| a.id == "leo")
        .expect("leo actor exists");
    assert_eq!(leo.name, "里歐");

    // Leo intake item
    let intake = pack
        .items
        .iter()
        .find(|i| i.id == "leo-intake")
        .expect("leo-intake exists");
    assert!(intake.label.contains("里歐") && intake.label.contains("初談紀錄表"));
    assert!(intake.description.contains("亞瑟外公") || intake.description.contains("外公"));

    // Book owl
    let book = pack
        .items
        .iter()
        .find(|i| i.id == "book-owl")
        .expect("book-owl exists");
    assert_eq!(book.label, "《守夜的小貓頭鷹》");

    // Menus
    let menu = pack
        .menus
        .iter()
        .find(|m| m.id == "leo-meet")
        .expect("leo-meet exists");
    assert!(menu.options.iter().any(|o| o.title.contains("艾拉護理師")));

    // Beats
    let stage = pack
        .beats
        .stages
        .iter()
        .find(|s| s.id == "stage-leo-clinic")
        .expect("stage-leo-clinic exists");
    assert!(
        stage.summary.contains("里歐")
            || stage
                .narrative_lines
                .iter()
                .any(|l| l.text().contains("聽診器"))
    );
}
