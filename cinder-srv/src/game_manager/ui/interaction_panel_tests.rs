use super::build_ui_snapshot;
use cinder_core::content::loader::load_named_pack;
use cinder_core::engine::runtime::CinderRuntime;
use cinder_core::engine::state::WorldState;

#[test]
fn lyra_healer_is_a_normal_actor_interaction() {
    let pack = load_named_pack("lyra", None).expect("Lyra pack");
    let mut state = WorldState::new(&pack);
    state.current_room_id = "revival_altar".to_string();
    let player_id = pack.settings.combat.player_actor_id.clone();
    state
        .adjust_actor_stat(&pack, &player_id, "hp", -10)
        .expect("damage player");
    state
        .adjust_actor_stat(&pack, &player_id, "gold", 999)
        .expect("fund player");
    let runtime = CinderRuntime::from_state(pack, state, false).expect("runtime");

    let snapshot = build_ui_snapshot(&runtime, "lyra", &[]).expect("snapshot");
    assert!(
        !snapshot
            .action_bar_actions
            .iter()
            .any(|action| action.id == "services")
    );
    assert!(
        !snapshot
            .overflow_actions
            .iter()
            .any(|action| action.id == "services")
    );
    let seraphine = snapshot.panel_options["interact"]
        .iter()
        .find(|option| option.id == "actor:seraphine")
        .expect("Seraphine target");
    let panel = seraphine.panel.as_deref().expect("Seraphine panel");
    let treatment = snapshot.panel_options[panel]
        .iter()
        .find(|option| option.title == "Restore all health · 10 Gold")
        .expect("paid healing");
    assert_eq!(
        treatment.command.as_deref(),
        Some("do seraphine:receive_paid_healing")
    );
    assert!(
        !snapshot.panel_options[panel]
            .iter()
            .any(|option| option.title.contains("Rite of Return"))
    );

    let altar = snapshot.panel_options["interact"]
        .iter()
        .find(|option| option.id == "feature:ashen_altar")
        .expect("Ashen Altar target");
    let altar_panel = altar.panel.as_deref().expect("altar panel");
    let kneel = snapshot.panel_options[altar_panel]
        .iter()
        .find(|option| option.title == "Kneel in silence before the Pale Flame")
        .expect("kneel interaction");
    assert_eq!(kneel.command.as_deref(), Some("do ashen_altar:kneel_altar"));
}

#[test]
fn lyra_quest_board_lists_each_commission_with_read_and_accept_submenu() {
    let pack = load_named_pack("lyra", Some("en")).expect("Lyra pack");
    let state = WorldState::new(&pack);
    let runtime = CinderRuntime::from_state(pack, state, false).expect("runtime");

    let snapshot = build_ui_snapshot(&runtime, "lyra", &[]).expect("snapshot");
    let board = snapshot.panel_options["interact"]
        .iter()
        .find(|option| option.id == "feature:quest_board")
        .expect("Commission Board target");
    let board_panel = board.panel.as_deref().expect("board panel");
    let quest_entry = snapshot.panel_options[board_panel]
        .iter()
        .find(|option| option.title == "Luminous Moss for the Apothecary")
        .expect("starter commission option");
    assert_eq!(quest_entry.subtitle.as_deref(), Some("Floor 1 · Gathering"));

    let quest_submenu = quest_entry.panel.as_deref().expect("per-quest submenu");
    let submenu_options = &snapshot.panel_options[quest_submenu];
    assert_eq!(submenu_options.len(), 2);
    assert_eq!(submenu_options[0].title, "Read Notice");
    assert_eq!(
        submenu_options[0].command.as_deref(),
        Some("do quest_board:read_quest_starter_luminous_moss")
    );
    assert_eq!(submenu_options[1].title, "Accept Commission");
    assert_eq!(
        submenu_options[1].command.as_deref(),
        Some("do quest_board:accept_quest_starter_luminous_moss")
    );
}

#[test]
fn interact_panel_organizes_people_companions_foes_features_and_ground_items_into_sections() {
    use cinder_core::content::types::{ActorDefinition, ItemStorageTarget};

    let mut pack = load_named_pack("lyra", Some("en")).expect("Lyra pack");
    pack.actors.push(ActorDefinition {
        id: "test_foe".to_string(),
        name: "Cave Rat".to_string(),
        room_id: "guild_hall".to_string(),
        attackable: true,
        ..ActorDefinition::default()
    });
    pack.actor_index
        .insert("test_foe".to_string(), pack.actors.len() - 1);

    let mut state = WorldState::new(&pack);
    state.set_follows_player("seraphine", true);
    state.set_actor_room("seraphine", "guild_hall");
    state.add_item_to_storage("magic_stone", ItemStorageTarget::CurrentRoom, "guild_hall");

    let runtime = CinderRuntime::from_state(pack, state, false).expect("runtime");
    let snapshot = build_ui_snapshot(&runtime, "lyra", &[]).expect("snapshot");
    let interact = &snapshot.panel_options["interact"];

    let group_of = |id: &str| {
        interact
            .iter()
            .find(|o| o.id == id)
            .and_then(|o| o.group.as_deref())
    };
    assert_eq!(group_of("actor:elda"), Some("people"));
    assert_eq!(group_of("actor:seraphine"), Some("party"));
    assert_eq!(group_of("actor:test_foe"), Some("foes"));
    assert_eq!(group_of("feature:quest_board"), Some("features"));
    assert_eq!(group_of("ground:magic_stone"), Some("ground"));

    let mut group_order: Vec<&str> = interact.iter().filter_map(|o| o.group.as_deref()).collect();
    group_order.dedup();
    assert_eq!(
        group_order,
        vec!["people", "party", "foes", "features", "ground"]
    );
}
