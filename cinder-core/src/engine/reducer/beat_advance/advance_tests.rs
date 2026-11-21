use super::{advance_objective_for_signal, fallback_stage_to_activate};
use crate::content::types::{AdvanceSignal, BeatDefinition, BeatsDefinition};
use crate::engine::state::WorldState;

fn fallback_state(vars: &[(&str, &str)]) -> (crate::content::types::ContentPack, WorldState) {
    let pack = crate::engine::test_fixtures::minimal_test_pack();
    let mut state = WorldState::new(&pack);
    for (key, value) in vars {
        state.story_vars.set_unchecked(key, value);
    }
    (pack, state)
}

fn fallback_requirements() -> Vec<crate::content::types::Condition> {
    vec![
        crate::content::types::Condition::StoryVar("movie_title".to_string()),
        crate::content::types::Condition::StoryVar("snack_title".to_string()),
    ]
}

#[test]
fn fallback_stage_activates_only_when_requirements_are_met() {
    let stages = vec![BeatDefinition {
        id: "wind-down".to_string(),
        ..BeatDefinition::default()
    }];
    let (pack, state) = fallback_state(&[("movie_title", "A Film"), ("snack_title", "Toast")]);

    let stage_id = fallback_stage_to_activate(
        "wind-down",
        &fallback_requirements(),
        &stages,
        &[],
        false,
        &pack,
        &state,
    );

    assert_eq!(stage_id.as_deref(), Some("wind-down"));
}

#[test]
fn fallback_stage_does_not_activate_when_any_requirement_is_missing() {
    let stages = vec![BeatDefinition {
        id: "wind-down".to_string(),
        ..BeatDefinition::default()
    }];
    let (pack, state) = fallback_state(&[("movie_title", "A Film")]);

    let stage_id = fallback_stage_to_activate(
        "wind-down",
        &fallback_requirements(),
        &stages,
        &[],
        false,
        &pack,
        &state,
    );

    assert!(stage_id.is_none());
}

#[test]
fn stage_elapsed_signal_advances_relative_to_stage_start() {
    let mut pack = crate::engine::test_fixtures::minimal_test_pack();
    pack.beats = BeatsDefinition {
        initial_stage_ids: vec!["prep".to_string()],
        stages: vec![
            BeatDefinition {
                id: "prep".to_string(),
                advance_signals: vec![AdvanceSignal::Simple("stage_elapsed:10".to_string())],
                next_stage_ids: vec!["done".to_string()],
                ..BeatDefinition::default()
            },
            BeatDefinition {
                id: "done".to_string(),
                ..BeatDefinition::default()
            },
        ],
        ..BeatsDefinition::default()
    };
    let mut state = WorldState::new(&pack);
    state.clock.current_time_minutes = 9 * 60 + 12;
    state
        .stage_started_minutes
        .insert("prep".to_string(), 9 * 60);

    advance_objective_for_signal(&mut state, &pack, "time_reached:09:12");

    assert_eq!(state.active_objective_stage_ids, vec!["done".to_string()]);
    assert_eq!(
        state.stage_started_minutes.get("done"),
        Some(&(9 * 60 + 12))
    );
}
