use super::super::PanelOptionGroups;
use super::super::test_pack::{ctx_of, variant_items_pack};
use super::action_bar::takeable_loose_items;
use super::options::craftable_item_panel_options;
use super::overflow::overflow_action_title;
use super::*;
use cinder_core::content::types::{
    ActionAvailability, ActionDefinition, ActionItemCreation, Condition, ItemDefinition,
    ItemStorageTarget, RoomFeatureDefinition,
};
use cinder_core::engine::runtime::CinderRuntime;
use cinder_core::engine::state::WorldState;
use cinder_core::engine::test_fixtures::{minimal_test_pack, rebuild_test_pack_indexes};
use std::collections::BTreeMap;

#[test]
fn overflow_label_uses_the_authored_action_label() {
    let action = ActionDefinition {
        id: "read_scroll".to_string(),
        label: "Read Worn Scroll".to_string(),
        ..ActionDefinition::default()
    };
    assert_eq!(overflow_action_title(&action), "Read Worn Scroll");
}

#[test]
fn takeable_items_exclude_trace_marks() {
    let mut content = minimal_test_pack();
    content.items.extend([
        ItemDefinition {
            id: "sigil".to_string(),
            label: "sigil".to_string(),
            trace_mark: true,
            ..ItemDefinition::default()
        },
        ItemDefinition {
            id: "scroll".to_string(),
            label: "scroll".to_string(),
            ..ItemDefinition::default()
        },
    ]);
    let mut state = WorldState::new(&content);
    let room_id = state.current_room_id.clone();
    state.add_item_to_storage("sigil", ItemStorageTarget::CurrentRoom, &room_id);
    assert!(takeable_loose_items(&content, &state).is_empty());

    state.add_item_to_storage("scroll", ItemStorageTarget::CurrentRoom, &room_id);
    assert_eq!(
        takeable_loose_items(&content, &state),
        vec![("scroll".to_string(), 1)]
    );
}

#[test]
fn take_panel_formats_variant_group_options_with_batch_take_all() {
    let content = variant_items_pack();
    let mut state = WorldState::new(&content);
    let room_id = state.current_room_id.clone();
    for id in ["mite_husk_a", "mite_husk_b", "stalker_husk_a"] {
        state.add_item_to_storage(id, ItemStorageTarget::CurrentRoom, &room_id);
    }

    let (_, take) = build_action_bar_and_take(&content, &state);
    assert_eq!(take[0].title, "Take All Husks (3 husks)");
    assert_eq!(take[0].command.as_deref(), Some("take all"));
    let titles: Vec<&str> = take.iter().map(|opt| opt.title.as_str()).collect();
    assert_eq!(
        titles.iter().filter(|t| **t == "Slime Mite Husk").count(),
        2
    );
    assert_eq!(
        titles
            .iter()
            .filter(|t| **t == "Slime Stalker Husk")
            .count(),
        1
    );
}

#[test]
fn take_panel_surfaces_items_stored_on_room_features_with_feature_subtitle() {
    let mut pack = minimal_test_pack();
    pack.items.push(ItemDefinition {
        id: "family_diary".to_string(),
        label: "tattered oilcloth diary".to_string(),
        ..ItemDefinition::default()
    });
    pack.rooms[0].features.push(RoomFeatureDefinition {
        id: "child_coat".to_string(),
        label: "frozen child's coat".to_string(),
        items: BTreeMap::from([("family_diary".to_string(), 1)]),
        ..RoomFeatureDefinition::default()
    });
    rebuild_test_pack_indexes(&mut pack);

    let state = WorldState::new(&pack);
    let (_, take_opts, _) = build_action_bar_items(&pack, &state, &[]);
    let diary = take_opts
        .iter()
        .find(|opt| opt.id.contains("family_diary"))
        .expect("feature item offered in take panel");
    assert_eq!(diary.title, "Tattered Oilcloth Diary");
    assert_eq!(diary.subtitle.as_deref(), Some("Frozen Child's Coat"));
    assert_eq!(diary.command.as_deref(), Some("take family_diary"));
}

#[test]
fn trace_panel_keeps_already_traced_marks_disabled_and_consolidates_erase_out_of_overflow() {
    let mut content = minimal_test_pack();
    content.ui_text.trace_mark_present_label = "Already traced here".to_string();
    content.items.extend(
        ["charm-sigil", "drain-sigil", "spawn-sigil"]
            .into_iter()
            .map(|id| ItemDefinition {
                id: id.to_string(),
                label: id.to_string(),
                trace_mark: true,
                ..ItemDefinition::default()
            }),
    );
    let trace_action = ActionDefinition {
        id: "trace".to_string(),
        player_enabled: true,
        item_creation: Some(ActionItemCreation {
            craftable_items: vec![
                "charm-sigil".to_string(),
                "drain-sigil".to_string(),
                "spawn-sigil".to_string(),
            ],
            craftable_item_gates: BTreeMap::from([
                (
                    "drain-sigil".to_string(),
                    vec![Condition::StoryVar("knows_drain".to_string())],
                ),
                (
                    "spawn-sigil".to_string(),
                    vec![Condition::StoryVar("knows_spawn".to_string())],
                ),
            ]),
            ..ActionItemCreation::default()
        }),
        ..ActionDefinition::default()
    };
    content.actions.extend([
        trace_action.clone(),
        ActionDefinition {
            id: "erase".to_string(),
            player_enabled: true,
            available: ActionAvailability {
                when: vec![Condition::TraceMarkHere],
                ..ActionAvailability::default()
            },
            ..ActionDefinition::default()
        },
    ]);
    rebuild_test_pack_indexes(&mut content);

    let mut state = WorldState::new(&content);
    state.story_vars.set_unchecked("knows_drain", "true");
    state.story_vars.set_unchecked("knows_spawn", "true");
    let runtime = CinderRuntime::new(content.clone(), false).unwrap();

    // Without marks: erase is disabled in trace panel and absent from overflow.
    let overflow_empty = build_overflow_actions(
        &ctx_of(&runtime, &content, &state),
        &["look", "move", "trace"],
        &PanelOptionGroups::default(),
    )
    .unwrap();
    assert!(!overflow_empty.iter().any(|a| a.id == "erase"));
    let opts_empty = craftable_item_panel_options(&content, &state, &trace_action, "trace");
    assert!(
        opts_empty
            .iter()
            .find(|o| o.id == "erase")
            .unwrap()
            .disabled
    );

    // Place a mark: already-traced mark is disabled, erase is enabled in trace panel, still not in overflow.
    let room_id = state.current_room_id.clone();
    state.add_item_to_storage("drain-sigil", ItemStorageTarget::CurrentRoom, &room_id);
    let overflow_marked = build_overflow_actions(
        &ctx_of(&runtime, &content, &state),
        &["look", "move", "trace"],
        &PanelOptionGroups::default(),
    )
    .unwrap();
    assert!(!overflow_marked.iter().any(|a| a.id == "erase"));

    let opts_marked = craftable_item_panel_options(&content, &state, &trace_action, "trace");
    assert_eq!(opts_marked.len(), 4);
    assert!(
        !opts_marked
            .iter()
            .find(|o| o.id == "erase")
            .unwrap()
            .disabled
    );
    let drain = opts_marked.iter().find(|o| o.id == "drain-sigil").unwrap();
    assert!(drain.disabled);
    assert_eq!(drain.subtitle.as_deref(), Some("Already traced here"));
    assert!(drain.command.is_none());
}
