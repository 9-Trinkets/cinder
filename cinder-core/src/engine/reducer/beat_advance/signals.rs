use crate::content::types::{BeatDefinition, Condition, ContentPack};
use crate::engine::state::WorldState;

pub(crate) fn advance_signal_matches(
    content: &ContentPack,
    state: &WorldState,
    current_stage_id: &str,
    current_signal: &str,
    candidate_signal: &str,
    conditions: &[Condition],
) -> bool {
    if let Some(minutes) = candidate_signal.strip_prefix("stage_elapsed:") {
        let Ok(required_minutes) = minutes.parse::<u32>() else {
            return false;
        };
        let Some(started_minutes) = state.stage_started_minutes.get(current_stage_id).copied()
        else {
            return false;
        };
        return current_signal.starts_with("time_reached:")
            && state
                .clock
                .current_time_minutes
                .saturating_sub(started_minutes)
                >= required_minutes
            && conditions_hold(content, state, conditions);
    }

    candidate_signal == current_signal && conditions_hold(content, state, conditions)
}

pub(crate) fn conditions_hold(
    content: &ContentPack,
    state: &WorldState,
    conditions: &[Condition],
) -> bool {
    crate::engine::conditions::all_hold(
        conditions,
        &crate::engine::conditions::ConditionContext::new(content, state, &state.current_room_id),
    )
}

pub(crate) fn fallback_stage_to_activate(
    fallback_stage_id: &str,
    fallback_when: &[Condition],
    stages: &[BeatDefinition],
    active_stage_ids: &[String],
    game_over: bool,
    content: &ContentPack,
    state: &WorldState,
) -> Option<String> {
    if game_over || !active_stage_ids.is_empty() || fallback_stage_id.is_empty() {
        return None;
    }
    if !conditions_hold(content, state, fallback_when) {
        return None;
    }
    stages
        .iter()
        .find(|stage| stage.id == fallback_stage_id)
        .map(|stage| stage.id.clone())
}

pub(crate) fn time_reached_signal(current_time_minutes: u32) -> String {
    let hour24 = (current_time_minutes / 60) % 24;
    let minute = current_time_minutes % 60;
    format!("time_reached:{hour24:02}:{minute:02}")
}

pub(crate) fn time_reached_signals(
    previous_time_minutes: u32,
    current_time_minutes: u32,
) -> Vec<String> {
    ((previous_time_minutes + 1)..=current_time_minutes)
        .map(time_reached_signal)
        .collect()
}
