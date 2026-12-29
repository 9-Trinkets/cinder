use super::build_ui_snapshot;
use cinder_core::content::loader::load_named_pack;
use cinder_core::content::types::{ActionSurface, ActorDefinition};
use cinder_core::engine::runtime::CinderRuntime;
use cinder_core::engine::state::WorldState;
use cinder_core::engine::test_fixtures::rebuild_test_pack_indexes;

fn snapshot(pack_id: &str) -> super::UiSnapshot {
    let mut pack = load_named_pack(pack_id, None).expect("pack");
    let room_id = pack.opening.start_room_id.clone();
    let health_stat = pack.settings.combat.health_stat_id.clone();
    pack.actors.push(ActorDefinition {
        id: "test_enemy".to_string(),
        name: "Test Enemy".to_string(),
        room_id,
        attackable: true,
        initial_hostile: true,
        initial_stats: [(health_stat, 10)].into(),
        ..Default::default()
    });
    rebuild_test_pack_indexes(&mut pack);
    let runtime = CinderRuntime::new(pack, false).expect("runtime");
    build_ui_snapshot(&runtime, pack_id, &[]).expect("snapshot")
}

#[test]
fn skills_consolidate_pack_authored_player_abilities() {
    let lyra = snapshot("lyra");
    let lyra_bar: Vec<_> = lyra
        .action_bar_actions
        .iter()
        .map(|action| action.id.as_str())
        .collect();
    assert!(lyra_bar.contains(&"skills"));
    assert!(!lyra_bar.contains(&"attack"));
    assert!(!lyra_bar.contains(&"cast"));
    let lyra_skills: Vec<_> = lyra.panel_options["skills"]
        .iter()
        .map(|option| option.title.as_str())
        .collect();
    assert!(lyra_skills.contains(&"Blade Strike"));
    assert!(lyra_skills.contains(&"Flame Edge"));

    let layla = snapshot("layla");
    let layla_skills: Vec<_> = layla.panel_options["skills"]
        .iter()
        .map(|option| option.title.as_str())
        .collect();
    assert!(layla_skills.contains(&"Strike"));
    assert!(layla_skills.contains(&"Trace"));
    assert!(!layla_skills.contains(&"Teleport"));

    let soma = snapshot("soma");
    let soma_skills: Vec<_> = soma.panel_options["skills"]
        .iter()
        .map(|option| option.title.as_str())
        .collect();
    assert!(soma_skills.contains(&"Laser Strike"));
    assert!(
        !soma
            .action_bar_actions
            .iter()
            .any(|action| action.id == "snipe")
    );
}

#[test]
fn items_live_in_overflow_include_ground_items_and_stay_pack_configurable() {
    let pack = load_named_pack("lyra", None).expect("Lyra pack");
    assert_eq!(
        pack.action("items").expect("items action").ui.surfaces,
        vec![ActionSurface::Overflow]
    );
    let mut state = WorldState::new(&pack);
    let room_id = state.current_room_id.clone();
    state.add_item_to_storage(
        "magic_stone",
        cinder_core::content::types::ItemStorageTarget::CurrentRoom,
        &room_id,
    );
    let runtime = CinderRuntime::from_state(pack.clone(), state, false).expect("runtime");
    let snap = build_ui_snapshot(&runtime, "lyra", &[]).expect("snapshot");
    assert!(
        snap.action_bar_actions.len() <= 4,
        "bar should show at most top 4 actions: {:?}",
        snap.action_bar_actions
            .iter()
            .map(|action| action.id.as_str())
            .collect::<Vec<_>>()
    );
    assert!(
        !snap
            .action_bar_actions
            .iter()
            .any(|action| action.id == "items")
    );
    assert!(
        snap.overflow_actions
            .iter()
            .any(|action| action.id == "items")
    );
    assert!(
        !snap
            .overflow_actions
            .iter()
            .any(|action| action.id == "take"),
        "take should be integrated into Interact instead of a separate overflow button"
    );
    let items_overflow = snap
        .overflow_actions
        .iter()
        .find(|action| action.id == "items")
        .expect("items in overflow");
    assert_eq!(items_overflow.group, "support");
    assert!(
        !snap.panel_options["items"]
            .iter()
            .any(|option| option.id == "ground:magic_stone"),
        "ground items should live in Interact, not Items"
    );
    let ground_stone = snap.panel_options["interact"]
        .iter()
        .find(|option| option.id == "ground:magic_stone")
        .expect("ground item under Interact");
    assert_eq!(ground_stone.group.as_deref(), Some("ground"));
    assert_eq!(ground_stone.command.as_deref(), Some("take magic_stone"));
    let draught = snap.panel_options["items"]
        .iter()
        .find(|option| option.id == "herb_draught")
        .expect("draught");
    let draught_panel = draught.panel.as_deref().expect("item panel");
    let draught_options = &snap.panel_options[draught_panel];
    let draught_actions: Vec<_> = draught_options
        .iter()
        .map(|option| option.title.as_str())
        .collect();
    assert_eq!(draught.count, Some(2));
    assert_eq!(draught_actions, ["Use", "Drop"]);
    assert!(draught_options.iter().all(|option| option.count.is_none()));

    let mut bar_pack = pack;
    let items = bar_pack
        .actions
        .iter_mut()
        .find(|action| action.id == "items")
        .expect("items action");
    items.ui.surfaces = vec![ActionSurface::Bar];
    let runtime = CinderRuntime::new(bar_pack, false).expect("runtime");
    let bar = build_ui_snapshot(&runtime, "lyra", &[]).expect("snapshot");
    assert!(
        bar.action_bar_actions
            .iter()
            .any(|action| action.id == "items")
    );
    assert!(
        !bar.overflow_actions
            .iter()
            .any(|action| action.id == "items")
    );
}

#[test]
fn movement_classification_prefers_skill_ownership() {
    let lyra_pack = load_named_pack("lyra", None).expect("Lyra pack");
    let mut lyra_state = WorldState::new(&lyra_pack);
    lyra_state.current_room_id = "dungeon_gate".to_string();
    let lyra_runtime =
        CinderRuntime::from_state(lyra_pack, lyra_state, false).expect("Lyra runtime");
    let lyra = build_ui_snapshot(&lyra_runtime, "lyra", &[]).expect("Lyra snapshot");

    assert!(
        lyra.panel_options["move"]
            .iter()
            .any(|option| option.id == "descent_gate:descend_floor_1")
    );
    assert!(
        lyra.panel_options["move"]
            .iter()
            .any(|option| option.title == "Begin Your First Descent")
    );
    assert!(
        !lyra.panel_options["interact"]
            .iter()
            .any(|option| option.id == "feature:descent_gate")
    );
    assert!(
        !lyra
            .action_bar_actions
            .iter()
            .any(|action| action.id == "do")
    );
    assert!(
        !lyra
            .action_bar_actions
            .iter()
            .any(|action| action.id == "descend")
    );

    let layla_pack = load_named_pack("layla", None).expect("Layla pack");
    let mut layla_state = WorldState::new(&layla_pack);
    layla_state
        .story_vars
        .set_unchecked("knows_teleport", "true");
    let anchor_room = layla_pack
        .rooms
        .iter()
        .find(|room| room.id != layla_state.current_room_id)
        .expect("anchor room")
        .id
        .clone();
    layla_state.chalk_anchors.push(anchor_room);
    let layla_runtime =
        CinderRuntime::from_state(layla_pack, layla_state, false).expect("Layla runtime");
    let layla = build_ui_snapshot(&layla_runtime, "layla", &[]).expect("Layla snapshot");

    assert!(
        layla.panel_options["skills"]
            .iter()
            .any(|option| option.title == "Teleport")
    );
    assert!(
        !layla.panel_options["move"]
            .iter()
            .any(|option| option.title == "Teleport")
    );
    assert!(
        !layla
            .action_bar_actions
            .iter()
            .any(|action| action.id == "teleport")
    );
}

#[test]
fn items_group_by_role_and_mark_equipped_gear() {
    let pack = load_named_pack("lyra", None).expect("Lyra pack");
    let mut state = WorldState::new(&pack);
    state
        .inventory
        .player_inventory
        .remove("apprentice_spellblade");
    state
        .inventory
        .equipment
        .insert("weapon".to_string(), "apprentice_spellblade".to_string());
    let runtime = CinderRuntime::from_state(pack, state, false).expect("runtime");
    let snapshot = build_ui_snapshot(&runtime, "lyra", &[]).expect("snapshot");
    let items = &snapshot.panel_options["items"];

    let weapon = items
        .iter()
        .find(|option| option.id == "apprentice_spellblade")
        .expect("equipped weapon");
    assert_eq!(weapon.group.as_deref(), Some("equipment"));
    assert!(weapon.selected);

    let draught = items
        .iter()
        .find(|option| option.id == "herb_draught")
        .expect("consumable");
    assert_eq!(draught.group.as_deref(), Some("consumables"));
    assert!(!draught.selected);
}
