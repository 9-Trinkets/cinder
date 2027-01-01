//! Test tier: integration
//! Recurring generated feature identity and persistence across dungeon travel.

use cinder_core::content::{
    loader::load_named_pack,
    types::{ContentPack, PanelDataSource},
};
use cinder_core::engine::dungeon::{
    DungeonFloorRequest, GeneratedFloor, build_floor_skeleton, descend_to_floor,
    fallback_floor_spec, materialize_floor, register_generated_floor, return_to_surface_hub,
};
use cinder_core::engine::events::{TimestampedWorldEvent, WorldEvent};
use cinder_core::engine::narrative::NarrativeLineKind;
use cinder_core::engine::reducer::apply_events;
use cinder_core::engine::runtime::CinderRuntime;
use cinder_core::engine::state::{ActorStance, WorldState};
use cinder_core::engine::test_fixtures::{minimal_dungeon_fallback_theme, minimal_test_pack};

#[test]
fn looking_at_the_guild_ledger_describes_it_and_reading_shows_lyras_entry() {
    let pack = load_named_pack("lyra", Some("en")).expect("Lyra pack");
    let mut state = WorldState::new(&pack);
    state.current_room_id = "guild_hall".to_string();
    state.story_vars.set("deepest_floor", "7").expect("depth");
    let runtime = CinderRuntime::from_state(pack, state, false).expect("runtime");
    let look = runtime.run_turn("look at ledger").expect("look at ledger");
    assert!(
        look.lines
            .iter()
            .any(|line| line.text.contains("Rows of names"))
    );
    assert!(!look.lines.iter().any(|line| line.text.contains("Floor 7")));

    let read = runtime
        .run_turn("do adventurer_ledger:read_ledger")
        .expect("check Guild ledger");
    assert!(read.lines.iter().any(|line| {
        line.kind == NarrativeLineKind::Note
            && line.text.contains("Adventurer: Lyra")
            && line.text.contains("Discipline: Spellblade")
            && line.text.contains("Deepest Floor Reached: 7")
    }));
}

#[test]
fn hearth_rest_charges_once_and_refills_player_and_living_party_members_only() {
    let pack = load_named_pack("lyra", Some("en")).expect("Lyra pack");
    let mut state = WorldState::new(&pack);
    state.current_room_id = "hearth".to_string();
    state.adjust_actor_stat(&pack, "player", "gold", 5).unwrap();
    for (id, stance, hp_delta) in [
        ("player", ActorStance::Neutral, -10),
        ("elda", ActorStance::Allied, -10),
        ("maren", ActorStance::Allied, -999),
        ("seraphine", ActorStance::Neutral, -10),
    ] {
        state.set_actor_stance(&pack, id, stance, false);
        state.adjust_actor_stat(&pack, id, "hp", hp_delta).unwrap();
        state.adjust_actor_stat(&pack, id, "mp", -10).unwrap();
    }
    let bystander_hp = state.actor_stat("seraphine", "hp");
    let runtime = CinderRuntime::from_state(pack, state, false).expect("runtime");
    let options = runtime
        .panel_options(&PanelDataSource::FeatureInteractions)
        .unwrap();
    let rest = options
        .iter()
        .find(|opt| opt.id == "warm_hearth:rest_hearth")
        .unwrap();
    assert_eq!(rest.title, "Rest by the Hearth · 15 Gold");
    let result = runtime.run_turn(&rest.command).expect("rest by the Hearth");
    assert!(
        result
            .lines
            .iter()
            .any(|line| line.text.contains("You pay 15 Gold"))
    );
    let rested = runtime.export_state().expect("rested state");
    assert_eq!(rested.actor_stat("player", "gold"), 15);
    for actor in ["player", "elda"] {
        for stat in ["hp", "mp"] {
            assert_eq!(
                rested.actor_stat(actor, stat),
                rested.effective_actor_stat_maximum(runtime.content(), actor, stat),
                "{actor}'s {stat} should be restored even if they aren't following"
            );
        }
    }
    assert_eq!(rested.actor_stat("maren", "hp"), 0);
    assert_eq!(rested.actor_stat("seraphine", "hp"), bystander_hp);

    let repeat = runtime.run_turn(&rest.command).expect("try to rest again");
    assert!(
        repeat
            .lines
            .iter()
            .any(|line| line.text.contains("already at full strength"))
    );
    assert_eq!(
        runtime.export_state().unwrap().actor_stat("player", "gold"),
        15
    );
}

#[test]
fn hearth_rest_leaves_resources_unchanged_without_enough_gold() {
    let pack = load_named_pack("lyra", Some("en")).expect("Lyra pack");
    let mut state = WorldState::new(&pack);
    state.current_room_id = "hearth".to_string();
    state.set_actor_stance(&pack, "elda", ActorStance::Allied, false);
    state
        .adjust_actor_stat(&pack, "player", "gold", -11)
        .unwrap();
    state.adjust_actor_stat(&pack, "elda", "mp", -10).unwrap();
    let companion_mana = state.actor_stat("elda", "mp");
    let runtime = CinderRuntime::from_state(pack, state, false).expect("runtime");
    let result = runtime
        .run_turn("do warm_hearth:rest_hearth")
        .expect("try lodging");
    assert!(
        result
            .lines
            .iter()
            .any(|line| line.text.contains("Lodging costs 15 Gold"))
    );
    let after = runtime.export_state().unwrap();
    assert_eq!(after.actor_stat("player", "gold"), 14);
    assert_eq!(after.actor_stat("elda", "mp"), companion_mana);
}

fn materialized_fallback_floor(pack: &ContentPack, floor_number: u32) -> GeneratedFloor {
    let skeleton = build_floor_skeleton(floor_number, u64::from(floor_number));
    let request =
        DungeonFloorRequest::from_skeleton(&skeleton, floor_number, "en", "Test World", Vec::new())
            .with_fallback_themes(vec![minimal_dungeon_fallback_theme()]);
    let spec = fallback_floor_spec(&request).expect("fallback floor spec");
    materialize_floor(&skeleton, &spec, pack)
}

fn feature_label(floor: &GeneratedFloor, feature_id: &str) -> String {
    floor
        .rooms
        .iter()
        .flat_map(|room| &room.features)
        .find(|feature| feature.id == feature_id)
        .map(|feature| feature.label.clone())
        .expect("recurring feature")
}

fn interaction_label(floor: &GeneratedFloor, feature_id: &str, interaction_id: &str) -> String {
    floor
        .rooms
        .iter()
        .flat_map(|room| &room.features)
        .find(|feature| feature.id == feature_id)
        .and_then(|feature| {
            feature
                .interactions
                .iter()
                .find(|interaction| interaction.id == interaction_id)
        })
        .map(|interaction| interaction.label.clone())
        .expect("feature interaction")
}

#[test]
fn opened_generated_chest_stays_open_after_surface_return_and_floor_reentry() {
    let mut pack = minimal_test_pack();
    let mut state = WorldState::new(&pack);
    let floor = materialized_fallback_floor(&pack, 1);
    let vault_room_id = floor
        .rooms
        .iter()
        .find(|room| {
            room.features
                .iter()
                .any(|feature| feature.id == "vault_chest")
        })
        .map(|room| room.id.clone())
        .expect("vault room");
    register_generated_floor(&mut state, &pack, floor);
    state.generated_world.apply_to(&mut pack);
    state.current_room_id = vault_room_id.clone();
    state.add_item("floor_1_vault_key");

    apply_events(
        &mut state,
        &pack,
        &[TimestampedWorldEvent::now(WorldEvent::InteractionUsed {
            owner: format!("feature:{vault_room_id}/vault_chest"),
            interaction_id: "unlock_vault".to_string(),
        })],
    );

    assert_eq!(state.item_count("floor_1_vault_key"), 0);
    return_to_surface_hub(&mut state, &pack, None);
    descend_to_floor(&mut state, &pack, Some(1), None);

    let chest = pack
        .feature(&vault_room_id, "vault_chest")
        .expect("generated chest");
    assert_eq!(
        state
            .feature_state(&pack, &vault_room_id, "vault_chest")
            .as_deref(),
        Some("opened")
    );
    assert_eq!(
        pack.feature_label(&state, &vault_room_id, chest),
        "Opened Treasure Chest"
    );
}

#[test]
fn recurring_generated_features_keep_recognizable_names_across_floors() {
    let pack = minimal_test_pack();
    let floor_1 = materialized_fallback_floor(&pack, 1);
    let floor_2 = materialized_fallback_floor(&pack, 2);

    assert_eq!(feature_label(&floor_1, "vault_chest"), "Treasure Chest");
    assert_eq!(feature_label(&floor_2, "vault_chest"), "Treasure Chest");
    assert_eq!(feature_label(&floor_1, "healing_spring"), "Magic Spring");
    assert_eq!(feature_label(&floor_2, "healing_spring"), "Magic Spring");
    assert_eq!(
        interaction_label(&floor_1, "healing_spring", "drink_spring"),
        "Drink from Magic Spring"
    );
}
