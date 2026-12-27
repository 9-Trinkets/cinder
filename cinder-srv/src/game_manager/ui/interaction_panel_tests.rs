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
