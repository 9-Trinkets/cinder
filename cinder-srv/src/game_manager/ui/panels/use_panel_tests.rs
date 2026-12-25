use super::*;
use cinder_core::content::types::{
    Condition, Interaction, ItemDefinition, ItemHazardDefinition, ItemKind, RoomFeatureDefinition,
};
use cinder_core::engine::state::WorldState;
use cinder_core::engine::test_fixtures::{minimal_test_pack, rebuild_test_pack_indexes};

#[test]
fn use_panel_formats_consumables_stack_counts_and_custom_labels_or_commands() {
    let mut pack = minimal_test_pack();
    pack.items.extend([
        ItemDefinition {
            id: "leaf-paste".to_string(),
            label: "leaf paste".to_string(),
            kind: ItemKind::Potion,
            use_hook: "item.leaf_paste".to_string(),
            ..ItemDefinition::default()
        },
        ItemDefinition {
            id: "worn-scroll".to_string(),
            label: "worn scroll".to_string(),
            kind: ItemKind::Misc,
            use_hook: "item.worn_scroll".to_string(),
            use_label: Some("Read Worn Scroll".to_string()),
            ..ItemDefinition::default()
        },
        ItemDefinition {
            id: "spark-mine".to_string(),
            label: "spark mine".to_string(),
            kind: ItemKind::Misc,
            use_hook: "item.spark_mine".to_string(),
            use_label: Some("Arm Spark Mine".to_string()),
            hazard: Some(ItemHazardDefinition {
                verb: Some("arm".to_string()),
                ..ItemHazardDefinition::default()
            }),
            ..ItemDefinition::default()
        },
    ]);
    rebuild_test_pack_indexes(&mut pack);

    let mut state = WorldState::new(&pack);
    state.add_item("leaf-paste");
    state.add_item("leaf-paste");
    state.add_item("leaf-paste");
    state.add_item("worn-scroll");
    state.add_item("spark-mine");

    let use_opts = build_use_panel_options(&pack, &state);
    assert_eq!(use_opts.len(), 3);

    let paste = use_opts.iter().find(|o| o.id == "leaf-paste").unwrap();
    assert_eq!(paste.title, "Leaf Paste ×3");
    assert_eq!(paste.command.as_deref(), Some("use leaf-paste"));

    let scroll = use_opts.iter().find(|o| o.id == "worn-scroll").unwrap();
    assert_eq!(scroll.title, "Read Worn Scroll");
    assert_eq!(scroll.command.as_deref(), Some("use worn-scroll"));

    let mine = use_opts.iter().find(|o| o.id == "spark-mine").unwrap();
    assert_eq!(mine.title, "Arm Spark Mine");
    assert_eq!(mine.command.as_deref(), Some("arm spark-mine"));
}

#[test]
fn use_panel_surfaces_keys_only_in_their_lock_room_while_condition_holds() {
    let mut pack = minimal_test_pack();
    pack.items.push(ItemDefinition {
        id: "cage-key".to_string(),
        label: "cage key".to_string(),
        kind: ItemKind::Key,
        ..ItemDefinition::default()
    });
    pack.rooms[1].features.push(RoomFeatureDefinition {
        id: "iron-cages".to_string(),
        label: "iron cages".to_string(),
        interactions: vec![Interaction {
            id: "unlock".to_string(),
            label: "Unlock the cages".to_string(),
            when: vec![
                Condition::parse("item:cage-key").unwrap(),
                Condition::parse("!cages_opened").unwrap(),
            ],
            ..Interaction::default()
        }],
        ..RoomFeatureDefinition::default()
    });
    rebuild_test_pack_indexes(&mut pack);

    let mut state = WorldState::new(&pack);
    state.add_item("cage-key");

    // In lounge (wrong room): key is hidden from use panel.
    state.current_room_id = "lounge".to_string();
    assert!(build_use_panel_options(&pack, &state).is_empty());

    // In kitchen (lock room): key surfaces the feature interaction command.
    state.current_room_id = "kitchen".to_string();
    let opts = build_use_panel_options(&pack, &state);
    assert_eq!(opts.len(), 1);
    assert_eq!(opts[0].id, "cage-key");
    assert_eq!(opts[0].title, "Unlock the cages");
    assert_eq!(opts[0].subtitle.as_deref(), Some("Cage Key"));
    assert_eq!(opts[0].command.as_deref(), Some("do iron-cages:unlock"));

    // Once unlocked: key no longer appears.
    state.story_vars.set_unchecked("cages_opened", "true");
    assert!(build_use_panel_options(&pack, &state).is_empty());
}
