use super::build_ui_snapshot;
use cinder_core::content::loader::load_named_pack;
use cinder_core::content::types::{ActionSurface, ActorDefinition};
use cinder_core::engine::runtime::CinderRuntime;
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
fn items_are_item_first_and_pack_configurable() {
    let pack = load_named_pack("lyra", None).expect("Lyra pack");
    let runtime = CinderRuntime::new(pack.clone(), false).expect("runtime");
    let overflow = build_ui_snapshot(&runtime, "lyra", &[]).expect("snapshot");
    assert!(
        overflow
            .overflow_actions
            .iter()
            .any(|action| action.id == "items")
    );
    assert!(
        !overflow
            .action_bar_actions
            .iter()
            .any(|action| action.id == "items")
    );
    let draught = overflow.panel_options["items"]
        .iter()
        .find(|option| option.id == "herb_draught")
        .expect("draught");
    let draught_panel = draught.panel.as_deref().expect("item panel");
    let draught_options = &overflow.panel_options[draught_panel];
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
    items.ui.shortcut = Some(4);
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
