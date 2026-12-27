//! Test tier: integration
//!
//! Features with a state and interactions, checked on a synthetic pack with a
//! lamp and a shelf so they do not depend on any shipped pack's story.

use cinder_core::content::types::{
    ActionDefinition, Condition, ContentPack, FeatureDescription, Interaction, ItemDefinition,
    PanelDataSource, RoomFeatureDefinition, WorldEffect,
};
use cinder_core::engine::runtime::CinderRuntime;
use cinder_core::engine::state::WorldState;
use cinder_core::engine::test_fixtures::{minimal_test_pack, rebuild_test_pack_indexes};

fn feature_is(feature: &str, state: &str) -> Condition {
    Condition::FeatureIs {
        feature: feature.to_string(),
        state: state.to_string(),
    }
}

fn set_state(state: &str) -> WorldEffect {
    WorldEffect::SetFeatureState {
        feature: String::new(),
        state: state.to_string(),
    }
}

fn lamp() -> RoomFeatureDefinition {
    RoomFeatureDefinition {
        id: "test-lamp".to_string(),
        label: "test lamp".to_string(),
        aliases: vec!["test lamp".to_string()],
        inspect_text: "A lamp.".to_string(),
        states: vec!["bright".to_string(), "dim".to_string(), "off".to_string()],
        descriptions: vec![
            FeatureDescription {
                when: vec![feature_is("test-lamp", "dim")],
                label: None,
                inspect_text: "The lamp glows low and amber.".to_string(),
            },
            FeatureDescription {
                when: vec![feature_is("test-lamp", "off")],
                label: None,
                inspect_text: "The lamp is dark.".to_string(),
            },
        ],
        interactions: vec![
            Interaction {
                id: "dim".to_string(),
                label: "Dim the lamp".to_string(),
                aliases: vec!["lights down".to_string()],
                when: vec![feature_is("test-lamp", "bright")],
                lines: vec!["You turn the dial down.".into()],
                effects: vec![set_state("dim")],
                repeatable: true,
                ..Default::default()
            },
            Interaction {
                id: "brighten".to_string(),
                label: "Brighten the lamp".to_string(),
                when: vec![feature_is("test-lamp", "dim")],
                lines: vec!["You turn the dial up.".into()],
                effects: vec![set_state("bright")],
                repeatable: true,
                ..Default::default()
            },
            Interaction {
                id: "switch-off".to_string(),
                label: "Switch the lamp off".to_string(),
                when: Vec::new(),
                lines: vec!["Click.".into()],
                effects: vec![set_state("off")],
                repeatable: false,
                ..Default::default()
            },
        ],
        ..Default::default()
    }
}

fn pack() -> ContentPack {
    let mut pack = minimal_test_pack();
    pack.actions.push(ActionDefinition {
        id: "take".to_string(),
        player_enabled: true,
        ..ActionDefinition::default()
    });
    pack.presentation.presentation_text.feature_items =
        "\n\nAvailable at the {feature_label}: {items}.".to_string();
    pack.rooms[0].features.push(lamp());
    rebuild_test_pack_indexes(&mut pack);
    pack
}

fn runtime_in_lounge() -> CinderRuntime {
    let pack = pack();
    let state = WorldState::new(&pack);
    CinderRuntime::from_state(pack, state, false).expect("runtime")
}

fn do_titles(runtime: &CinderRuntime) -> Vec<String> {
    runtime
        .panel_options(&PanelDataSource::FeatureInteractions)
        .expect("options")
        .into_iter()
        .map(|option| option.title)
        .collect()
}

fn lamp_state(runtime: &CinderRuntime) -> Option<String> {
    runtime
        .export_state()
        .expect("state")
        .feature_state(runtime.content(), "lounge", "test-lamp")
}

#[test]
fn a_feature_starts_in_its_first_state_and_offers_what_fits_it() {
    let runtime = runtime_in_lounge();
    assert_eq!(lamp_state(&runtime).as_deref(), Some("bright"));
    assert_eq!(
        do_titles(&runtime),
        vec!["Dim the lamp", "Switch the lamp off"]
    );
}

#[test]
fn choosing_an_interaction_plays_its_lines_and_changes_the_state() {
    let runtime = runtime_in_lounge();
    let text = runtime.run_turn("do test-lamp:dim").expect("do").text();
    assert!(text.contains("You turn the dial down."), "{text}");
    assert_eq!(lamp_state(&runtime).as_deref(), Some("dim"));
    assert_eq!(
        do_titles(&runtime),
        vec!["Brighten the lamp", "Switch the lamp off"],
        "the offers follow the state"
    );
}

#[test]
fn a_feature_reads_differently_in_each_state() {
    let runtime = runtime_in_lounge();
    let bright = runtime.run_turn("look at test lamp").expect("look").text();
    assert!(bright.contains("A lamp."), "{bright}");
    runtime.run_turn("do test-lamp:dim").expect("dim");
    let dim = runtime.run_turn("look at test lamp").expect("look").text();
    assert!(dim.contains("glows low and amber"), "{dim}");
}

#[test]
fn an_interaction_can_be_typed_by_its_label() {
    let runtime = runtime_in_lounge();
    let text = runtime
        .run_turn("do Dim the lamp")
        .expect("do by label")
        .text();
    assert!(text.contains("You turn the dial down."), "{text}");
}

#[test]
fn a_one_time_interaction_is_not_offered_again() {
    let runtime = runtime_in_lounge();
    runtime.run_turn("do test-lamp:switch-off").expect("off");
    assert_eq!(lamp_state(&runtime).as_deref(), Some("off"));
    assert!(
        !do_titles(&runtime).contains(&"Switch the lamp off".to_string()),
        "{:?}",
        do_titles(&runtime)
    );
}

#[test]
fn an_interaction_that_is_not_on_offer_cannot_be_used() {
    let runtime = runtime_in_lounge();
    let text = runtime
        .run_turn("do test-lamp:brighten")
        .expect("do")
        .text();
    assert!(!text.contains("You turn the dial up."), "{text}");
    assert_eq!(lamp_state(&runtime).as_deref(), Some("bright"));
}

#[test]
fn a_feature_state_gates_an_exit() {
    let mut pack = pack();
    pack.rooms[0].exits[0].when = vec![feature_is("test-lamp", "dim")];
    let state = WorldState::new(&pack);
    let runtime = CinderRuntime::from_state(pack, state, false).expect("runtime");
    let blocked = runtime.run_turn("go kitchen").expect("go").text();
    assert!(!blocked.contains("== Kitchen =="), "{blocked}");
    runtime.run_turn("do test-lamp:dim").expect("dim");
    let open = runtime.run_turn("go kitchen").expect("go").text();
    assert!(open.contains("== Kitchen =="), "{open}");
}

#[test]
fn feature_state_is_saved_with_the_game() {
    let runtime = runtime_in_lounge();
    runtime.run_turn("do test-lamp:dim").expect("dim");
    let state = runtime.export_state().expect("state");
    let json = serde_json::to_string(&state).expect("serializes");
    let loaded: WorldState = serde_json::from_str(&json).expect("loads");
    assert_eq!(
        loaded
            .feature_state(runtime.content(), "lounge", "test-lamp")
            .as_deref(),
        Some("dim")
    );
}

#[test]
fn an_older_save_has_every_feature_in_its_starting_state() {
    let pack = pack();
    let state = WorldState::new(&pack);
    let mut json: serde_json::Value = serde_json::to_value(&state).expect("serializes");
    json.as_object_mut()
        .expect("object")
        .remove("feature_states");
    let loaded: WorldState = serde_json::from_value(json).expect("an old save still loads");
    assert_eq!(
        loaded
            .feature_state(&pack, "lounge", "test-lamp")
            .as_deref(),
        Some("bright")
    );
}

#[test]
fn the_do_action_is_hidden_where_nothing_can_be_done() {
    let pack = pack();
    let mut state = WorldState::new(&pack);
    state.current_room_id = "kitchen".to_string();
    let runtime = CinderRuntime::from_state(pack, state, false).expect("runtime");
    assert!(
        runtime
            .panel_options(&PanelDataSource::FeatureInteractions)
            .expect("options")
            .is_empty(),
        "the kitchen has no operable features"
    );
}

#[test]
fn an_interaction_can_be_typed_as_one_of_its_aliases() {
    let runtime = runtime_in_lounge();
    let text = runtime.run_turn("lights down").expect("alias").text();
    assert!(text.contains("You turn the dial down."), "{text}");
    assert_eq!(lamp_state(&runtime).as_deref(), Some("dim"));
}

#[test]
fn an_interaction_that_needs_an_item_is_offered_for_that_item() {
    let mut pack = pack();
    let lamp = pack.rooms[0]
        .features
        .iter_mut()
        .find(|feature| feature.id == "test-lamp")
        .expect("lamp");
    lamp.interactions.push(Interaction {
        id: "repair".to_string(),
        label: "Mend the lamp".to_string(),
        when: vec![Condition::Carries("test-bulb".to_string())],
        effects: vec![
            WorldEffect::EmitSignal {
                signal: "lamp_mended".to_string(),
            },
            WorldEffect::ConsumeItem {
                item_id: "test-bulb".to_string(),
            },
        ],
        ..Default::default()
    });
    let mut state = WorldState::new(&pack);
    assert!(
        cinder_core::engine::interactions::item_interactions(&pack, &state, "test-bulb").is_empty(),
        "not offered until the item is carried"
    );
    state.add_item("test-bulb");
    let offered = cinder_core::engine::interactions::item_interactions(&pack, &state, "test-bulb");
    assert_eq!(offered.len(), 1);
    assert_eq!(offered[0].label, "Mend the lamp");
    assert_eq!(offered[0].command, "do test-lamp:repair");
}

#[test]
fn an_interaction_can_restock_a_shelf() {
    let mut pack = pack();
    pack.items.extend([
        ItemDefinition {
            id: "snack".to_string(),
            label: "clementine and crackers".to_string(),
            aliases: vec!["snack".to_string()],
            ..Default::default()
        },
        ItemDefinition {
            id: "book-owl".to_string(),
            label: "The Little Owl Who Kept Watch".to_string(),
            aliases: vec!["owl book".to_string()],
            ..Default::default()
        },
    ]);
    pack.rooms[0].features.push(RoomFeatureDefinition {
        id: "test-shelf".to_string(),
        label: "test shelf".to_string(),
        aliases: vec!["test shelf".to_string()],
        inspect_text: "A shelf.".to_string(),
        items: [("snack".to_string(), 1)].into_iter().collect(),
        interactions: vec![Interaction {
            id: "restock".to_string(),
            label: "Restock the shelf".to_string(),
            effects: vec![WorldEffect::SetFeatureItems {
                feature: "lounge/test-shelf".to_string(),
                items: [("book-owl".to_string(), 1)].into_iter().collect(),
            }],
            ..Default::default()
        }],
        ..Default::default()
    });
    rebuild_test_pack_indexes(&mut pack);
    let state = WorldState::new(&pack);
    let runtime = CinderRuntime::from_state(pack, state, false).expect("runtime");

    let before = runtime.run_turn("look at test shelf").expect("look").text();
    assert!(before.contains("clementine and crackers"), "{before}");

    runtime.run_turn("do test-shelf:restock").expect("restock");
    let after = runtime.run_turn("look at test shelf").expect("look").text();
    assert!(after.contains("The Little Owl Who Kept Watch"), "{after}");
    assert!(
        !after.contains("clementine"),
        "the shelf holds exactly what the effect says: {after}"
    );

    runtime.run_turn("take owl book").expect("take");
    runtime.run_turn("take snack").expect("take");
    let carried = runtime.inventory_items().expect("inventory");
    assert_eq!(carried.get("book-owl"), Some(&1));
    assert_eq!(carried.get("snack"), None, "the old stock is gone");
}
