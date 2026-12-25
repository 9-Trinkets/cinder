use super::*;

#[test]
fn an_open_stage_menu_is_a_bar_action_and_not_repeated_in_the_overflow() {
    use cinder_core::content::types::{
        AdvanceSignal, BeatDefinition, OpeningMenuDefinition, OpeningMenuOptionDefinition,
    };
    let option = |id: &str, title: &str| OpeningMenuOptionDefinition {
        id: id.to_string(),
        title: title.to_string(),
        menu_text: String::new(),
        ..Default::default()
    };
    let mut pack = cinder_core::loader::load_named_pack("layla", Some("en")).expect("layla loads");
    pack.beats.initial_stage_ids = vec!["test-stage".to_string()];
    pack.beats.stages.push(BeatDefinition {
        id: "test-stage".to_string(),
        open_menu: "test-menu".to_string(),
        advance_signals: vec![AdvanceSignal::Simple("menu_selected:test-menu".to_string())],
        ..Default::default()
    });
    pack.menus.push(OpeningMenuDefinition {
        id: "test-menu".to_string(),
        stage_id: "test-stage".to_string(),
        options: vec![option("a", "First"), option("b", "Second")],
        ..Default::default()
    });
    let runtime = CinderRuntime::new(pack, false).expect("runtime creates");
    let snapshot = build_ui_snapshot(&runtime, "layla", &[]).expect("snapshot builds");

    let menu = snapshot
        .active_menu
        .expect("the initial stage's menu is open");
    assert_eq!(menu.options.len(), 2);
    for option in &menu.options {
        assert!(
            !snapshot
                .overflow_actions
                .iter()
                .any(|action| action.id == option.id || action.label == option.title),
            "choice '{}' must appear in the menu panel only",
            option.title
        );
    }
    let choices = snapshot
        .action_bar_actions
        .iter()
        .find(|action| action.id == "menu")
        .expect("an open menu is an action-bar action");
    assert_eq!(choices.panel.as_deref(), Some("menu"));
    let panel = &snapshot.panel_options["menu"];
    assert_eq!(panel.len(), 2);
    assert_eq!(panel[0].command.as_deref(), Some("1"));
}

#[test]
fn isla_waiting_room_offers_talk_topics_and_the_tote() {
    let pack = cinder_core::loader::load_named_pack("isla", Some("en")).expect("isla loads");
    let runtime = CinderRuntime::new(pack, false).expect("runtime creates");
    runtime.run_turn("go inside").expect("go inside");
    let snapshot = build_ui_snapshot(&runtime, "isla", &[]).expect("snapshot builds");

    let bar: Vec<_> = snapshot
        .action_bar_actions
        .iter()
        .map(|a| a.id.as_str())
        .collect();
    assert!(bar.contains(&"talk"), "{bar:?}");
    let talk = &snapshot.panel_options["talk"];
    let titles: Vec<_> = talk.iter().map(|o| o.title.as_str()).collect();
    assert_eq!(titles, vec!["Greet Wren", "Ask Gloria about Wren"]);
    assert_eq!(talk[0].command.as_deref(), Some("say wren:greet"));
    assert_eq!(snapshot.ui_text.look_group_items, "Tote bag");
    assert_eq!(snapshot.ui_text.quests_sidebar_label, "To do");
    assert_eq!(snapshot.ui_text.quests_completed_label, "Done");
    assert!(snapshot.sidebar_sections.iter().any(|id| id == "inventory"));
    assert!(snapshot.sidebar_sections.iter().any(|id| id == "quests"));
}

#[test]
fn isla_choices_are_hidden_while_she_is_away_from_wren() {
    let pack = cinder_core::loader::load_named_pack("isla", Some("en")).expect("isla loads");
    let runtime = CinderRuntime::new(pack, false).expect("runtime creates");
    for command in ["go inside", "say wren:greet"] {
        runtime.run_turn(command).expect(command);
    }
    let here = build_ui_snapshot(&runtime, "isla", &[]).expect("snapshot builds");
    assert!(here.action_bar_actions.iter().any(|a| a.id == "menu"));

    runtime.run_turn("go hall").expect("go hall");
    let away = build_ui_snapshot(&runtime, "isla", &[]).expect("snapshot builds");
    assert!(
        !away.action_bar_actions.iter().any(|a| a.id == "menu"),
        "no Choices action out in the hall"
    );
    assert!(
        !away
            .overflow_actions
            .iter()
            .any(|a| a.label == "Usually Mom brings you on Thursdays."),
        "the answers are not offered as overflow buttons either"
    );
}

#[test]
fn a_finished_story_reports_game_over_so_a_resumed_bookmark_of_it_is_read_only() {
    use cinder_core::engine::state::GamePhase;
    let pack = cinder_core::loader::load_named_pack("isla", Some("en")).expect("isla loads");
    let runtime = CinderRuntime::new(pack.clone(), false).expect("runtime creates");
    let mut state = runtime.export_state().expect("state");
    state.phase = GamePhase::GameEnded;
    let ended = CinderRuntime::from_state(pack, state, false).expect("runtime from state");
    let snapshot = build_ui_snapshot(&ended, "isla", &[]).expect("snapshot builds");
    assert!(snapshot.game_over);
}

#[test]
fn books_on_the_shelves_are_offered_by_the_take_panel_and_the_room_items() {
    let pack = cinder_core::loader::load_named_pack("isla", Some("en")).expect("isla loads");
    let runtime = CinderRuntime::new(pack, false).expect("runtime creates");
    for command in [
        "go inside",
        "go hall",
        "go upstairs",
        "go upstairs",
        "go book room",
    ] {
        runtime.run_turn(command).expect(command);
    }
    let snapshot = build_ui_snapshot(&runtime, "isla", &[]).expect("snapshot builds");
    let titles: Vec<_> = snapshot
        .current_room_items
        .iter()
        .map(|item| item.label.as_str())
        .collect();
    assert!(
        titles.contains(&"The Bird Who Carried Her Nest"),
        "{titles:?}"
    );

    for book in [
        "Bear Counts to Ten",
        "The Bird Who Carried Her Nest",
        "Two Houses for Fox",
    ] {
        assert!(
            snapshot
                .interactable_labels
                .iter()
                .any(|label| label == book),
            "{book} is highlighted while it sits on the shelf: {:?}",
            snapshot.interactable_labels
        );
    }

    let take = &snapshot.panel_options["take"];
    let bear = take
        .iter()
        .find(|option| option.title == "Bear Counts To Ten")
        .expect("bear book offered");
    assert_eq!(bear.subtitle.as_deref(), Some("Shelves"));
    assert_eq!(bear.command.as_deref(), Some("take book-bear"));
}

#[test]
fn journal_pages_are_listed_under_a_journal_heading() {
    let pack = cinder_core::loader::load_named_pack("isla", Some("en")).expect("isla loads");
    let runtime = CinderRuntime::new(pack, false).expect("runtime creates");
    let snapshot = build_ui_snapshot(&runtime, "isla", &[]).expect("snapshot builds");

    let pages: Vec<_> = snapshot
        .look_options
        .iter()
        .filter(|option| option.group.as_deref() == Some("Journal"))
        .map(|option| option.id.as_str())
        .collect();
    assert!(pages.contains(&"item:note-session-two"), "{pages:?}");
    assert!(pages.contains(&"item:journal-index"), "{pages:?}");

    let journal = snapshot
        .inventory
        .iter()
        .filter(|item| item.group.as_deref() == Some("Journal"))
        .count();
    assert_eq!(journal, 6, "five notes and the index");
}

#[test]
fn quests_and_levels_stay_hidden_until_player_visits_qualifying_room() {
    let pack = cinder_core::loader::load_named_pack("layla", Some("en")).expect("layla loads");
    let runtime = CinderRuntime::new(pack.clone(), false).expect("runtime creates");

    // Turn 0: Layla starts on floor 1 (r1c1). Even though Floor 4 NPCs (like Sakhra)
    // are initialized in village_square, the unlock story vars are unset.
    let snapshot = build_ui_snapshot(&runtime, "layla", &[]).expect("snapshot builds");

    assert!(
        !snapshot.sidebar_sections.iter().any(|id| id == "quests"),
        "quests section must not be visible on floor 1"
    );
    assert!(
        !snapshot.sidebar_sections.iter().any(|id| id == "level"),
        "level section must not be visible on floor 1"
    );
    assert!(
        snapshot.quests.is_empty(),
        "quests list must be empty when not revealed"
    );
    assert!(
        snapshot.objectives.is_empty(),
        "objectives list must be empty when not revealed"
    );
    assert!(
        snapshot.objective_message.is_empty(),
        "objective message must be empty when not revealed"
    );

    // Descending to Floor 4 fires the board.entered hook, which sets the
    // sticky unlock vars. Simulate that here along with the room change.
    let mut state = runtime.export_state().expect("state exports");
    state.story_vars.set_unchecked("levels_revealed", "true");
    state.story_vars.set_unchecked("quests_revealed", "true");
    state.current_room_id = "village_square".to_string();
    state.mark_actor_room_visited("player", "village_square");
    let runtime_f4 = CinderRuntime::from_state(pack, state, false).expect("runtime from state");

    let snapshot_f4 = build_ui_snapshot(&runtime_f4, "layla", &[]).expect("f4 snapshot builds");
    assert!(
        snapshot_f4.sidebar_sections.iter().any(|id| id == "quests"),
        "quests section must be visible in village_square"
    );
    assert!(
        snapshot_f4.sidebar_sections.iter().any(|id| id == "level"),
        "level section must be visible in village_square"
    );
    assert!(
        !snapshot_f4.objectives.is_empty(),
        "objectives must be visible on floor 4"
    );
}

#[test]
fn ella_minimap_is_fully_revealed_and_action_bar_dynamic_label() {
    let pack = cinder_core::loader::load_named_pack("ella", Some("en")).expect("ella loads");
    let runtime = CinderRuntime::new(pack.clone(), false).expect("runtime creates");

    // 1. Verify minimap is enabled with no fog of war (7 rooms, fully revealed)
    let snapshot = build_ui_snapshot(&runtime, "ella", &[]).expect("snapshot builds");
    let minimap = snapshot.minimap.expect("minimap exists for ella");
    assert_eq!(minimap.id, "apartment");
    assert_eq!(minimap.rooms.len(), 7);
    assert!(
        minimap.fully_revealed,
        "fog of war must be cleared for ella"
    );

    // 2. Initial action bar in bedroom (alone) has 2 actions: Look, Move (Speak, Hug, Do are hidden because no targets)
    let action_labels: Vec<_> = snapshot
        .action_bar_actions
        .iter()
        .map(|a| a.label.as_str())
        .collect();
    assert_eq!(action_labels, vec!["Look", "Move"]);

    // 3. In living-room with Mom present: Look, Move, Speak, Hug
    let mut state = runtime.export_state().unwrap();
    state.current_room_id = "living-room".to_string();
    let runtime_living = CinderRuntime::from_state(pack.clone(), state, false).expect("runtime");
    let snapshot_living = build_ui_snapshot(&runtime_living, "ella", &[]).expect("snapshot");
    let action_labels_living: Vec<_> = snapshot_living
        .action_bar_actions
        .iter()
        .map(|a| a.label.as_str())
        .collect();
    assert_eq!(action_labels_living, vec!["Look", "Move", "Speak", "Hug"]);

    // 4. In kitchen with Dad present and food served on prep counter:
    // Action bar dynamically specializes the interaction button from "Interact" to "Enjoy snack with Dad"!
    let mut state = runtime.export_state().unwrap();
    state.current_room_id = "kitchen".to_string();
    state.set_feature_state(&pack, "kitchen", "prep-counter", "served");
    let runtime_served = CinderRuntime::from_state(pack, state, false).expect("runtime");

    let snapshot_served = build_ui_snapshot(&runtime_served, "ella", &[]).expect("snapshot");
    let action_labels_served: Vec<_> = snapshot_served
        .action_bar_actions
        .iter()
        .map(|a| a.label.as_str())
        .collect();
    assert_eq!(
        action_labels_served,
        vec!["Look", "Move", "Speak", "Hug", "Enjoy snack with Dad"]
    );
    let do_action = snapshot_served
        .action_bar_actions
        .iter()
        .find(|a| a.id == "do")
        .expect("do action present");
    assert_eq!(do_action.shortcut, Some(5));
    assert_eq!(
        do_action.direct_command.as_deref(),
        Some("do prep-counter:eat-snack")
    );
    assert!(
        !snapshot_served
            .sidebar_actions
            .iter()
            .any(|id| id == "take")
    );
}

#[test]
fn soma_minimap_tracks_hostiles_and_order_panels_have_no_repair() {
    let pack = cinder_core::loader::load_named_pack("soma", Some("en")).expect("soma loads");
    let runtime = CinderRuntime::new(pack.clone(), false).expect("runtime creates");

    let snapshot = build_ui_snapshot(&runtime, "soma", &[]).expect("snapshot builds");
    assert!(
        snapshot.sidebar_sections.iter().any(|id| id == "quests"),
        "quests/missions section must be present in soma sidebar"
    );
    assert_eq!(
        snapshot.ui_text.quests_sidebar_label.as_str(),
        "Missions",
        "soma sidebar missions label should be customized to 'Missions'"
    );
    assert_eq!(
        snapshot.objectives.len(),
        3,
        "soma should have 3 morning prep tutorial objectives initially"
    );
    let minimap = snapshot.minimap.expect("minimap exists for soma");
    assert!(
        minimap.entity_tracking,
        "entity tracking must be enabled on soma minimap"
    );

    // Verify exterior_mist is clear initially on watchtower minimap
    let mist = minimap
        .rooms
        .iter()
        .find(|r| r.id == "exterior_mist")
        .expect("exterior_mist in minimap");
    assert_eq!(
        mist.hostile_count, 0,
        "exterior_mist should have 0 hostiles initially"
    );

    // Verify allies tracked in gatehouse_lower
    let gatehouse = minimap
        .rooms
        .iter()
        .find(|r| r.id == "gatehouse_lower")
        .expect("gatehouse_lower in minimap");
    assert_eq!(
        gatehouse.ally_count, 2,
        "gatehouse_lower should have 2 allies"
    );
    assert_eq!(gatehouse.ally_names, vec!["Pip", "Bumble"]);

    // Verify only tower rooms have stairs on the minimap, never the wilderness!
    for room in &minimap.rooms {
        if room.id == "watchtower_top" || room.id == "gatehouse_lower" {
            assert!(
                room.has_stairs,
                "tower room '{}' should have stairs",
                room.id
            );
        } else {
            assert!(
                !room.has_stairs,
                "outdoor/wilderness room '{}' should NOT have stairs",
                room.id
            );
        }
    }

    // Verify party order panels for Pip and Bumble: only guard, follow (no repair, no standby!)
    let pip_panel = snapshot
        .panel_options
        .get("party-order:bot_pip")
        .expect("pip order panel exists");
    let pip_order_ids: Vec<_> = pip_panel.iter().map(|opt| opt.id.as_str()).collect();
    assert_eq!(pip_order_ids, vec!["guard", "follow"]);

    let bumble_panel = snapshot
        .panel_options
        .get("party-order:bot_bumble")
        .expect("bumble order panel exists");
    let bumble_order_ids: Vec<_> = bumble_panel.iter().map(|opt| opt.id.as_str()).collect();
    assert_eq!(bumble_order_ids, vec!["guard", "follow"]);

    // Verify Soma's equipped gear in initial snapshot
    let weapon_slot = snapshot
        .equipped_items
        .iter()
        .find(|item| item.slot == "weapon")
        .expect("weapon slot equipped");
    assert_eq!(weapon_slot.id.as_deref(), Some("solar_zapper"));

    let offhand_slot = snapshot
        .equipped_items
        .iter()
        .find(|item| item.slot == "off-hand")
        .expect("off-hand slot equipped");
    assert_eq!(offhand_slot.id.as_deref(), Some("force_shield"));

    // Verify interact (base `do`) action preserves layout: "list" for list-style interaction choices
    let interact_action = snapshot
        .action_bar_actions
        .iter()
        .find(|a| a.id == "do")
        .expect("do/interact action present");
    assert_eq!(
        interact_action
            .panel_config
            .as_ref()
            .and_then(|pc| pc.layout.as_deref()),
        Some("list"),
        "interact action must retain layout: list so web UI displays interaction list rather than auto-executing"
    );
    let interact_options = snapshot
        .panel_options
        .get("do")
        .expect("do/interact panel options present");
    assert_eq!(interact_options.len(), 1);
    assert_eq!(interact_options[0].title, "Water onion seedling");

    // Trigger Wave 1 by completing the morning furnace chore, close the gate, and step out to meet them
    runtime.run_turn("go downstairs").expect("downstairs");
    runtime.run_turn("open gate").expect("open gate");
    runtime.run_turn("go outside").expect("outside");
    runtime.run_turn("go into the ditch").expect("ditch");
    runtime.run_turn("take all husks").expect("take husks");
    runtime.run_turn("go south").expect("gate");
    runtime.run_turn("go inside").expect("gatehouse");
    runtime
        .run_turn("do reclamation_furnace:burn_all_husks")
        .expect("burn husks");
    // Step out, close the outer gate, and walk into the mist where Wave 1 spawned
    runtime.run_turn("go outside").expect("outside");
    runtime
        .run_turn("do gate_winch:ext_close_gate")
        .expect("close outer gate");
    runtime.run_turn("go into the ditch").expect("ditch");
    runtime.run_turn("go into the mist").expect("mist");

    let combat_snapshot = build_ui_snapshot(&runtime, "soma", &[]).expect("combat snapshot builds");
    let attack_action = combat_snapshot
        .action_bar_actions
        .iter()
        .find(|a| a.id == "attack")
        .expect("attack action should be present on action bar when enemies are in room");
    assert_eq!(attack_action.shortcut, Some(4));
    assert_eq!(attack_action.label, "Attack");

    let mist_minimap = combat_snapshot.minimap.expect("watchtower minimap exists");
    let mist_room = mist_minimap
        .rooms
        .iter()
        .find(|r| r.id == "exterior_mist")
        .expect("exterior_mist in minimap");
    assert_eq!(mist_room.hostile_count, 2);
    assert_eq!(
        mist_room.hostile_names,
        vec!["Slime Sprout", "Slime Sprout"]
    );
}

#[test]
fn soma_frozen_field_minimap_has_fog_of_war() {
    let pack = cinder_core::loader::load_named_pack("soma", Some("en")).expect("soma loads");
    let runtime = CinderRuntime::new(pack, false).expect("runtime creates");

    // 1. Initial snapshot on watchtower: watchtower map has fog=false (all 5 rooms visible)
    let snapshot = build_ui_snapshot(&runtime, "soma", &[]).expect("snapshot builds");
    let minimap = snapshot.minimap.expect("minimap exists");
    assert_eq!(minimap.id, "watchtower");
    assert!(minimap.fully_revealed);
    assert_eq!(minimap.rooms.len(), 5);

    // 2. Walk outside past the mist west into the Makeshift Shelter
    runtime.run_turn("go downstairs").expect("downstairs");
    runtime.run_turn("open gate").expect("open gate");
    runtime.run_turn("go outside").expect("outside");
    runtime.run_turn("go into the ditch").expect("ditch");
    runtime.run_turn("go into the mist").expect("mist");
    runtime.run_turn("go west").expect("into makeshift shelter");

    let wastes_snapshot = build_ui_snapshot(&runtime, "soma", &[]).expect("wastes snapshot");
    let wastes_map = wastes_snapshot.minimap.expect("wastes minimap exists");
    assert_eq!(wastes_map.id, "frozen_wastes");
    assert!(
        !wastes_map.fully_revealed,
        "fog of war must be active in the frozen wastes"
    );
    // Only makeshift_shelter has been visited, so only 1 room is visible!
    assert_eq!(wastes_map.rooms.len(), 1);
    assert_eq!(wastes_map.rooms[0].id, "makeshift_shelter");
}

#[test]
fn soma_inventory_multiple_items_snapshot_and_panels() {
    let pack = cinder_core::loader::load_named_pack("soma", Some("en")).expect("soma loads");
    let runtime = CinderRuntime::new(pack.clone(), false).expect("runtime creates");
    let mut state = runtime.export_state().expect("state");
    state
        .inventory
        .player_inventory
        .insert("solar_spark_mine".to_string(), 3);
    state
        .inventory
        .player_inventory
        .insert("bot_repair_kit".to_string(), 2);
    let runtime = CinderRuntime::from_state(pack, state, false).expect("runtime from state");
    let snapshot = build_ui_snapshot(&runtime, "soma", &[]).expect("snapshot builds");
    let mine = snapshot
        .inventory
        .iter()
        .find(|i| i.id.as_deref() == Some("solar_spark_mine"))
        .expect("solar spark mine in inventory");
    assert_eq!(mine.count, 3);
    assert_eq!(mine.use_command.as_deref(), Some("arm solar_spark_mine"));
    assert!(snapshot.sidebar_actions.iter().any(|id| id == "take"));
    assert!(snapshot.sidebar_actions.iter().any(|id| id == "use"));
    assert!(snapshot.sidebar_actions.iter().any(|id| id == "equipment"));

    let kit = snapshot
        .inventory
        .iter()
        .find(|i| i.id.as_deref() == Some("bot_repair_kit"))
        .expect("bot repair kit in inventory");
    assert_eq!(kit.count, 2);

    let drop_options = snapshot
        .panel_options
        .get("drop")
        .expect("drop panel options exist");
    let drop_mine = drop_options
        .iter()
        .find(|o| o.id == "solar_spark_mine")
        .expect("mine drop option");
    assert_eq!(drop_mine.count, Some(3));

    let drop_kit = drop_options
        .iter()
        .find(|o| o.id == "bot_repair_kit")
        .expect("kit drop option");
    assert_eq!(drop_kit.count, Some(2));

    let use_options = snapshot
        .panel_options
        .get("use")
        .expect("use panel options exist");
    let use_mine = use_options
        .iter()
        .find(|o| o.id == "solar_spark_mine")
        .expect("mine use option");
    assert_eq!(use_mine.title, "Arm Solar Spark Mine ×3");
    assert_eq!(use_mine.command.as_deref(), Some("arm solar_spark_mine"));
    assert_eq!(use_mine.subtitle.as_deref(), Some("Deploy perimeter trap"));
    assert_eq!(use_mine.count, Some(3));

    let use_kit = use_options
        .iter()
        .find(|o| o.id == "bot_repair_kit")
        .expect("kit use option");
    assert_eq!(use_kit.title, "Bot Maintenance Kit ×2");
    assert_eq!(use_kit.command.as_deref(), Some("use bot_repair_kit"));
    assert_eq!(use_kit.subtitle.as_deref(), Some("Restore 25 HP"));
    assert_eq!(use_kit.count, Some(2));
}
