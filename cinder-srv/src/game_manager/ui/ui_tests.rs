use super::*;
use cinder_core::content::types::{
    ActionDefinition, ActionSurface, ActionUi, ActorCapability, AdvanceSignal, BeatDefinition,
    Condition, Interaction, ItemDefinition, ItemHazardDefinition, ItemKind, MapDefinition,
    MapRoomDefinition, OpeningMenuDefinition, OpeningMenuOptionDefinition, PanelConfig,
    PanelDataSource, PanelSelectAction, RoomFeatureDefinition, SidebarSectionDefinition,
};
use cinder_core::engine::test_fixtures::{minimal_test_pack, rebuild_test_pack_indexes};
use std::collections::BTreeMap;

fn menu_option(id: &str, title: &str) -> OpeningMenuOptionDefinition {
    OpeningMenuOptionDefinition {
        id: id.to_string(),
        title: title.to_string(),
        menu_text: String::new(),
        ..Default::default()
    }
}

#[test]
fn an_open_stage_menu_is_a_bar_action_and_not_repeated_in_the_overflow() {
    let mut pack = minimal_test_pack();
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
        options: vec![menu_option("a", "First"), menu_option("b", "Second")],
        ..Default::default()
    });
    let runtime = CinderRuntime::new(pack, false).expect("runtime creates");
    let snapshot = build_ui_snapshot(&runtime, "test", &[]).expect("snapshot builds");

    let menu = snapshot.active_menu.expect("initial stage menu is open");
    assert_eq!(menu.options.len(), 2);
    for option in &menu.options {
        assert!(
            !snapshot
                .overflow_actions
                .iter()
                .any(|action| action.id == option.id || action.label == option.title)
        );
    }
    let choices = snapshot
        .action_bar_actions
        .iter()
        .find(|action| action.id == "menu")
        .expect("open menu is on the action bar");
    assert_eq!(choices.panel.as_deref(), Some("menu"));
    assert_eq!(snapshot.panel_options["menu"].len(), 2);
    assert_eq!(
        snapshot.panel_options["menu"][0].command.as_deref(),
        Some("1")
    );
}

#[test]
fn actor_bound_menu_hides_when_player_leaves_the_speakers_room() {
    let mut pack = minimal_test_pack();
    pack.beats.initial_stage_ids = vec!["chat".to_string()];
    pack.beats.stages.push(BeatDefinition {
        id: "chat".to_string(),
        open_menu: "blair-choices".to_string(),
        ..Default::default()
    });
    pack.menus.push(OpeningMenuDefinition {
        id: "blair-choices".to_string(),
        stage_id: "chat".to_string(),
        actor_id: "blair".to_string(),
        requires_actor_present: true,
        options: vec![menu_option("opt1", "Say hello")],
        ..Default::default()
    });
    rebuild_test_pack_indexes(&mut pack);

    let runtime = CinderRuntime::new(pack, false).expect("runtime");
    let here = build_ui_snapshot(&runtime, "test", &[]).expect("snapshot");
    assert!(here.action_bar_actions.iter().any(|a| a.id == "menu"));

    runtime.run_turn("go kitchen").expect("go kitchen");
    let away = build_ui_snapshot(&runtime, "test", &[]).expect("snapshot");
    assert!(!away.action_bar_actions.iter().any(|a| a.id == "menu"));
    assert!(!away.overflow_actions.iter().any(|a| a.label == "Say hello"));
}

#[test]
fn interact_panel_groups_actor_interactions_under_their_target() {
    let mut pack = minimal_test_pack();
    pack.ui_text.look_group_items = "Tote bag".to_string();
    pack.ui_text.quests_sidebar_label = "To do".to_string();
    pack.ui_text.quests_completed_label = "Done".to_string();
    pack.actors[0].interactions.push(Interaction {
        id: "greet".to_string(),
        label: "Greet Blair".to_string(),
        ..Default::default()
    });
    pack.actions.push(ActionDefinition {
        id: "hug".to_string(),
        label: "Hug".to_string(),
        phrases: vec!["hug".to_string()],
        player_enabled: true,
        ui: ActionUi {
            surfaces: vec![],
            tone: cinder_core::content::types::ActionTone::Social,
            panel_config: Some(PanelConfig {
                title: "Hug".to_string(),
                data_source: PanelDataSource::ActorsInRoom,
                on_select: PanelSelectAction::ExecuteCommand,
                ..Default::default()
            }),
            ..Default::default()
        },
        ..Default::default()
    });
    rebuild_test_pack_indexes(&mut pack);

    let runtime = CinderRuntime::new(pack, false).expect("runtime");
    let snapshot = build_ui_snapshot(&runtime, "test", &[]).expect("snapshot");
    let interact = snapshot
        .action_bar_actions
        .iter()
        .find(|action| action.id == "do")
        .expect("interact action");
    assert_eq!(interact.label, "Interact");
    assert_eq!(interact.panel.as_deref(), Some("interact"));
    let target = snapshot.panel_options["interact"]
        .iter()
        .find(|option| option.id == "actor:blair")
        .expect("Blair target");
    let actor_panel = target.panel.as_deref().expect("actor subpanel");
    let options = &snapshot.panel_options[actor_panel];
    assert_eq!(options[0].title, "Talk");
    assert_eq!(options[0].prefill.as_deref(), Some("@Blair "));
    let hug = options
        .iter()
        .find(|option| option.title == "Hug")
        .expect("hug action");
    assert_eq!(hug.command.as_deref(), Some("hug blair"));
    let greet = options
        .iter()
        .find(|option| option.title == "Greet Blair")
        .expect("greet interaction");
    assert_eq!(greet.command.as_deref(), Some("do blair:greet"));
    assert_eq!(snapshot.ui_text.look_group_items, "Tote bag");
    assert_eq!(snapshot.ui_text.quests_sidebar_label, "To do");
    assert_eq!(snapshot.ui_text.quests_completed_label, "Done");
}

#[test]
fn nonverbal_actor_interactions_do_not_offer_talk() {
    let mut pack = minimal_test_pack();
    pack.actors[0].add_capability(ActorCapability::Nonverbal);
    pack.actors[0].interactions.push(Interaction {
        id: "pet".to_string(),
        label: "Pet Blair".to_string(),
        repeatable: true,
        ..Default::default()
    });
    rebuild_test_pack_indexes(&mut pack);

    let runtime = CinderRuntime::new(pack, false).expect("runtime");
    let snapshot = build_ui_snapshot(&runtime, "test", &[]).expect("snapshot");
    let target = snapshot.panel_options["interact"]
        .iter()
        .find(|option| option.id == "actor:blair")
        .expect("Blair target");
    let options = &snapshot.panel_options[target.panel.as_deref().expect("actor subpanel")];

    assert!(!options.iter().any(|option| option.title == "Talk"));
    assert!(options.iter().any(|option| option.title == "Pet Blair"));
}

#[test]
fn a_finished_story_reports_game_over() {
    let pack = minimal_test_pack();
    let runtime = CinderRuntime::new(pack.clone(), false).expect("runtime");
    let mut state = runtime.export_state().expect("state");
    state.phase = GamePhase::GameEnded;
    let ended = CinderRuntime::from_state(pack, state, false).expect("from_state");
    let snapshot = build_ui_snapshot(&ended, "test", &[]).expect("snapshot");
    assert!(snapshot.game_over);
}

#[test]
fn feature_contained_items_surface_in_room_items_highlights_and_take_panel() {
    let mut pack = minimal_test_pack();
    pack.items.push(ItemDefinition {
        id: "book-bear".to_string(),
        label: "Bear Counts to Ten".to_string(),
        ..Default::default()
    });
    pack.rooms[0].features.push(RoomFeatureDefinition {
        id: "shelves".to_string(),
        label: "shelves".to_string(),
        items: BTreeMap::from([("book-bear".to_string(), 1)]),
        ..Default::default()
    });
    rebuild_test_pack_indexes(&mut pack);

    let runtime = CinderRuntime::new(pack, false).expect("runtime");
    let snapshot = build_ui_snapshot(&runtime, "test", &[]).expect("snapshot");

    assert!(
        snapshot
            .current_room_items
            .iter()
            .any(|i| i.label == "Bear Counts to Ten")
    );
    assert!(
        snapshot
            .interactable_labels
            .iter()
            .any(|l| l == "Bear Counts to Ten")
    );
    let bear = snapshot.panel_options["take"]
        .iter()
        .find(|o| o.command.as_deref() == Some("take book-bear"))
        .expect("book offered in take panel");
    assert_eq!(bear.subtitle.as_deref(), Some("Shelves"));
}

#[test]
fn grouped_items_are_listed_under_their_group_heading() {
    let mut pack = minimal_test_pack();
    pack.ui_text
        .item_groups
        .insert("journal".to_string(), "Journal".to_string());
    pack.items.extend([
        ItemDefinition {
            id: "note-1".to_string(),
            label: "Session One".to_string(),
            group: "journal".to_string(),
            ..Default::default()
        },
        ItemDefinition {
            id: "note-2".to_string(),
            label: "Session Two".to_string(),
            group: "journal".to_string(),
            ..Default::default()
        },
    ]);
    rebuild_test_pack_indexes(&mut pack);

    let mut state = WorldState::new(&pack);
    state.add_item("note-1");
    state.add_item("note-2");
    let runtime = CinderRuntime::from_state(pack, state, false).expect("runtime");
    let snapshot = build_ui_snapshot(&runtime, "test", &[]).expect("snapshot");

    let look_journal = snapshot
        .look_options
        .iter()
        .filter(|o| o.group.as_deref() == Some("Journal"))
        .count();
    let inv_journal = snapshot
        .inventory
        .iter()
        .filter(|i| i.group.as_deref() == Some("Journal"))
        .count();
    assert_eq!(look_journal, 2);
    assert_eq!(inv_journal, 2);
}

#[test]
fn gated_sidebar_sections_and_quests_stay_hidden_until_unlocked() {
    let mut pack = minimal_test_pack();
    pack.settings.sidebar.sections = vec![
        SidebarSectionDefinition {
            id: "location".to_string(),
            when: vec![],
        },
        SidebarSectionDefinition {
            id: "quests".to_string(),
            when: vec![Condition::StoryVar("quests_revealed".to_string())],
        },
        SidebarSectionDefinition {
            id: "level".to_string(),
            when: vec![Condition::StoryVar("levels_revealed".to_string())],
        },
    ];
    pack.beats.initial_stage_ids = vec!["goal".to_string()];
    pack.beats.stages.push(BeatDefinition {
        id: "goal".to_string(),
        summary: "Explore the house.".to_string(),
        ..Default::default()
    });
    rebuild_test_pack_indexes(&mut pack);

    let runtime = CinderRuntime::new(pack.clone(), false).expect("runtime");
    let hidden = build_ui_snapshot(&runtime, "test", &[]).expect("snapshot");
    assert!(!hidden.sidebar_sections.iter().any(|id| id == "quests"));
    assert!(!hidden.sidebar_sections.iter().any(|id| id == "level"));
    assert!(hidden.objectives.is_empty());
    assert!(hidden.objective_message.is_empty());

    let mut state = runtime.export_state().expect("state");
    state.story_vars.set_unchecked("quests_revealed", "true");
    state.story_vars.set_unchecked("levels_revealed", "true");
    let unlocked_rt = CinderRuntime::from_state(pack, state, false).expect("from_state");
    let revealed = build_ui_snapshot(&unlocked_rt, "test", &[]).expect("snapshot");
    assert!(revealed.sidebar_sections.iter().any(|id| id == "quests"));
    assert!(revealed.sidebar_sections.iter().any(|id| id == "level"));
    assert!(!revealed.objectives.is_empty());
}

#[test]
fn single_target_feature_interaction_specializes_bar_label_unless_list_layout() {
    let mut pack = minimal_test_pack();
    pack.settings.sidebar.sections = vec![SidebarSectionDefinition {
        id: "map".to_string(),
        when: vec![],
    }];
    pack.maps.push(MapDefinition {
        id: "house".to_string(),
        fog: false,
        rooms: vec![
            MapRoomDefinition {
                room_id: "lounge".to_string(),
                x: 0.0,
                y: 0.0,
                has_stairs: None,
            },
            MapRoomDefinition {
                room_id: "kitchen".to_string(),
                x: 1.0,
                y: 0.0,
                has_stairs: None,
            },
        ],
        ..Default::default()
    });
    pack.rooms[0].features.push(RoomFeatureDefinition {
        id: "counter".to_string(),
        label: "prep counter".to_string(),
        interactions: vec![Interaction {
            id: "eat-snack".to_string(),
            label: "Enjoy snack".to_string(),
            ..Default::default()
        }],
        ..Default::default()
    });
    let make_do = |layout: Option<&str>| ActionDefinition {
        id: "do".to_string(),
        label: "Interact".to_string(),
        player_enabled: true,
        ui: ActionUi {
            surfaces: vec![ActionSurface::Bar],
            panel_config: Some(PanelConfig {
                title: "Interact".to_string(),
                data_source: PanelDataSource::FeatureInteractions,
                on_select: PanelSelectAction::ExecuteCommand,
                layout: layout.map(str::to_string),
                ..Default::default()
            }),
            ..Default::default()
        },
        ..Default::default()
    };

    // Default layout: specializes button label AND sets direct_command.
    pack.actions = vec![make_do(None)];
    rebuild_test_pack_indexes(&mut pack);
    let rt = CinderRuntime::new(pack.clone(), false).expect("runtime");
    let snap = build_ui_snapshot(&rt, "test", &[]).expect("snapshot");
    let minimap = snap.minimap.expect("minimap enabled");
    assert!(minimap.fully_revealed);
    assert_eq!(minimap.rooms.len(), 2);
    let do_btn = snap
        .action_bar_actions
        .iter()
        .find(|a| a.id == "do")
        .unwrap();
    assert_eq!(do_btn.label, "Enjoy snack");
    assert_eq!(
        do_btn.direct_command.as_deref(),
        Some("do counter:eat-snack")
    );

    // List layout: keeps direct_command None so UI shows the list panel.
    pack.actions = vec![make_do(Some("list"))];
    rebuild_test_pack_indexes(&mut pack);
    let rt_list = CinderRuntime::new(pack, false).expect("runtime");
    let snap_list = build_ui_snapshot(&rt_list, "test", &[]).expect("snapshot");
    let do_list = snap_list
        .action_bar_actions
        .iter()
        .find(|a| a.id == "do")
        .unwrap();
    assert_eq!(do_list.direct_command, None);
    assert_eq!(
        do_list
            .panel_config
            .as_ref()
            .and_then(|c| c.layout.as_deref()),
        Some("list")
    );
}

#[test]
fn stacked_inventory_items_surface_custom_use_commands_and_panel_counts() {
    let mut pack = minimal_test_pack();
    pack.actions.extend(
        ["take", "use", "equipment"]
            .into_iter()
            .map(|id| ActionDefinition {
                id: id.to_string(),
                player_enabled: true,
                ui: ActionUi {
                    surfaces: vec![ActionSurface::Sidebar],
                    ..Default::default()
                },
                ..Default::default()
            }),
    );
    pack.items.extend([
        ItemDefinition {
            id: "spark_mine".to_string(),
            label: "solar spark mine".to_string(),
            kind: ItemKind::Misc,
            use_hook: "item.spark_mine".to_string(),
            use_label: Some("Arm Solar Spark Mine".to_string()),
            hazard: Some(ItemHazardDefinition {
                verb: Some("arm".to_string()),
                ui_subtitle: Some("Deploy perimeter trap".to_string()),
                ..ItemHazardDefinition::default()
            }),
            ..Default::default()
        },
        ItemDefinition {
            id: "repair_kit".to_string(),
            label: "bot maintenance kit".to_string(),
            kind: ItemKind::Potion,
            use_hook: "item.repair".to_string(),
            use_subtitle: Some("Restore 25 HP".to_string()),
            ..Default::default()
        },
    ]);
    rebuild_test_pack_indexes(&mut pack);

    let mut state = WorldState::new(&pack);
    state
        .inventory
        .player_inventory
        .insert("spark_mine".to_string(), 3);
    state
        .inventory
        .player_inventory
        .insert("repair_kit".to_string(), 2);
    let runtime = CinderRuntime::from_state(pack, state, false).expect("from_state");
    let snapshot = build_ui_snapshot(&runtime, "test", &[]).expect("snapshot");

    assert!(snapshot.sidebar_actions.iter().any(|id| id == "take"));
    assert!(snapshot.sidebar_actions.iter().any(|id| id == "use"));
    assert!(snapshot.sidebar_actions.iter().any(|id| id == "equipment"));

    let mine = snapshot
        .inventory
        .iter()
        .find(|i| i.id.as_deref() == Some("spark_mine"))
        .unwrap();
    assert_eq!(mine.count, 3);
    assert_eq!(mine.use_command.as_deref(), Some("arm spark_mine"));

    let drop_mine = snapshot.panel_options["drop"]
        .iter()
        .find(|o| o.id == "spark_mine")
        .unwrap();
    assert_eq!(drop_mine.count, Some(3));

    let use_mine = snapshot.panel_options["use"]
        .iter()
        .find(|o| o.id == "spark_mine")
        .unwrap();
    assert_eq!(use_mine.subtitle.as_deref(), Some("Deploy perimeter trap"));
    assert_eq!(use_mine.count, Some(3));

    let use_kit = snapshot.panel_options["use"]
        .iter()
        .find(|o| o.id == "repair_kit")
        .unwrap();
    assert_eq!(use_kit.subtitle.as_deref(), Some("Restore 25 HP"));
}
