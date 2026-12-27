//! Test tier: integration
//! Recurring generated feature identity and persistence across dungeon travel.

use cinder_core::content::types::ContentPack;
use cinder_core::engine::dungeon::{
    DungeonFloorRequest, GeneratedFloor, build_floor_skeleton, descend_to_floor,
    fallback_floor_spec, materialize_floor, register_generated_floor, return_to_surface_hub,
};
use cinder_core::engine::events::{TimestampedWorldEvent, WorldEvent};
use cinder_core::engine::reducer::apply_events;
use cinder_core::engine::state::WorldState;
use cinder_core::engine::test_fixtures::{minimal_dungeon_fallback_theme, minimal_test_pack};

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
