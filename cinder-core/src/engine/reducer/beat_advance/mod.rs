#[cfg(test)]
mod advance_tests;
mod effects;
mod signals;
mod spawns;

pub(crate) use effects::{apply_stage_effect, apply_stage_effects};
pub(crate) use signals::time_reached_signals;
pub(crate) use spawns::route_stopped_spawn_schedules;

use self::signals::{advance_signal_matches, fallback_stage_to_activate};
use self::spawns::{dispatch_actor_spawns_for_stage, dispatch_due_actor_spawns};
use crate::content::types::{BeatDefinition, ContentPack};
use crate::engine::events::ObservationMode;
use crate::engine::narrative::NarrativeLine;
use crate::engine::reducer::handlers::rendered_message_line;
use crate::engine::reducer::observation::render_room_observation;
use crate::engine::state::{GamePhase, VariableScope, WorldState};
use crate::engine::turn_policies::clear_inactive_objective_state;
use std::collections::BTreeMap;

pub(crate) fn advance_objective_for_signal(
    state: &mut WorldState,
    content: &ContentPack,
    signal: &str,
) -> Vec<NarrativeLine> {
    dispatch_due_actor_spawns(state, content);
    let mut messages = crate::engine::waves::step_wave_controllers(state, content);
    let mut next_active_stage_ids = Vec::with_capacity(state.active_objective_stage_ids.len());
    let mut next_stage_started_minutes = BTreeMap::new();

    for current_stage_id in state.active_objective_stage_ids.clone() {
        advance_single_active_stage(
            state,
            content,
            signal,
            &current_stage_id,
            &mut next_active_stage_ids,
            &mut next_stage_started_minutes,
            &mut messages,
        );
    }

    commit_active_stages(
        state,
        content,
        next_active_stage_ids,
        next_stage_started_minutes,
    );
    activate_fallback_stage_if_needed(state, content, &mut messages);
    messages.extend(crate::engine::waves::step_wave_controllers(state, content));

    messages
}

fn advance_single_active_stage(
    state: &mut WorldState,
    content: &ContentPack,
    signal: &str,
    current_stage_id: &str,
    next_active_stage_ids: &mut Vec<String>,
    next_stage_started_minutes: &mut BTreeMap<String, u32>,
    messages: &mut Vec<NarrativeLine>,
) {
    let current_stage_started_minutes = state
        .stage_started_minutes
        .get(current_stage_id)
        .copied()
        .unwrap_or(state.clock.current_time_minutes);
    let Some(current_stage) = content
        .beats
        .stages
        .iter()
        .find(|stage| stage.id == current_stage_id)
    else {
        next_stage_started_minutes
            .insert(current_stage_id.to_string(), current_stage_started_minutes);
        next_active_stage_ids.push(current_stage_id.to_string());
        return;
    };

    let Some(matched_signal) = current_stage.advance_signals.iter().find(|candidate| {
        advance_signal_matches(
            content,
            state,
            current_stage_id,
            signal,
            candidate.signal(),
            candidate.conditions(),
        )
    }) else {
        next_stage_started_minutes
            .insert(current_stage_id.to_string(), current_stage_started_minutes);
        next_active_stage_ids.push(current_stage_id.to_string());
        return;
    };

    state.stages_completed += 1;
    state
        .completed_stage_ids
        .insert(current_stage_id.to_string());
    if let Some(key) = current_stage.completion_message.as_deref() {
        if let Some(line) = rendered_message_line(content, key, &[]) {
            messages.push(line);
        } else if !key.is_empty() {
            let text = super::observation::render_story_text(key, state);
            messages.push(NarrativeLine::from_authored_text(text));
        }
    }
    apply_stage_effects(state, content, &current_stage.completion_effects, messages);

    let next_stage_ids = matched_signal
        .next_stage_ids()
        .unwrap_or(&current_stage.next_stage_ids);
    for next_stage_id in next_stage_ids {
        next_active_stage_ids.push(next_stage_id.clone());
        if let Some(next_stage) = content
            .beats
            .stages
            .iter()
            .find(|stage| stage.id == *next_stage_id)
        {
            transition_to_next_stage(
                state,
                content,
                next_stage,
                next_stage_id,
                next_stage_started_minutes,
                messages,
            );
        }
    }
}

fn transition_to_next_stage(
    state: &mut WorldState,
    content: &ContentPack,
    next_stage: &BeatDefinition,
    next_stage_id: &str,
    next_stage_started_minutes: &mut BTreeMap<String, u32>,
    messages: &mut Vec<NarrativeLine>,
) {
    let mut player_arrived_in = None;
    for relocation in &next_stage.actor_relocations {
        state
            .actors
            .actor_room_overrides
            .insert(relocation.actor_id.clone(), relocation.to_room_id.clone());
        if content.is_player_actor(&relocation.actor_id) {
            state.current_room_id = relocation.to_room_id.clone();
            state.mark_actor_room_visited(&relocation.actor_id, &relocation.to_room_id);
            player_arrived_in = Some(relocation.to_room_id.clone());
        }
    }

    if let Some(room_id) = player_arrived_in
        && let Some(observation) =
            render_room_observation(content, state, &room_id, ObservationMode::Summary)
    {
        messages.extend(observation.0);
    }

    dispatch_actor_spawns_for_stage(state, content, next_stage, 0);

    let movie_id = resolve_stage_movie_id(state, content, next_stage);
    state.clock.current_time_minutes += next_stage.elapsed_minutes;
    next_stage_started_minutes
        .entry(next_stage_id.to_string())
        .or_insert(state.clock.current_time_minutes);

    let rendered_lines = next_stage
        .narrative_lines
        .iter()
        .map(|line| super::observation::render_story_text(line, state))
        .collect::<Vec<_>>();

    if let Some(movie_id) = movie_id {
        state.pending_projector_sequence_id = Some(movie_id);
        if next_stage.lines_before_movie {
            for line in rendered_lines {
                messages.push(authored_beat_narrative_line(content, line));
            }
        } else {
            state.pending_projector_narrative_lines = rendered_lines;
        }
    } else {
        for line in rendered_lines {
            messages.push(authored_beat_narrative_line(content, line));
        }
    }

    if !next_stage.open_menu.is_empty() {
        state.active_menu_id = Some(next_stage.open_menu.clone());
    }
    apply_stage_effects(state, content, &next_stage.on_advance_effects, messages);
    if next_stage.end_act {
        state.stages_completed += 1;
        state.phase = GamePhase::ActEnded;
    }
    if next_stage.end_game {
        state.stages_completed += 1;
        state.phase = GamePhase::GameEnded;
    }
}

fn authored_beat_narrative_line(content: &ContentPack, line: String) -> NarrativeLine {
    let trimmed = line.trim();
    if let Some((prefix, body)) = trimmed
        .split_once(": ")
        .or_else(|| trimmed.split_once("："))
    {
        let prefix = prefix.trim();
        let body = body.trim();
        if !prefix.is_empty()
            && !body.is_empty()
            && let Some(actor) = content
                .actors
                .iter()
                .find(|a| a.name.eq_ignore_ascii_case(prefix))
        {
            return NarrativeLine::speech(actor.name.clone(), None, body.to_string());
        }
    }
    NarrativeLine::from_authored_text(line)
}

fn resolve_stage_movie_id(
    state: &WorldState,
    content: &ContentPack,
    stage: &BeatDefinition,
) -> Option<String> {
    if !stage.movie_id.is_empty() {
        Some(stage.movie_id.clone())
    } else if stage.projector_sequence_var_key.is_empty() {
        None
    } else {
        state
            .story_vars
            .get(&stage.projector_sequence_var_key)
            .and_then(|selected_value| {
                content
                    .movies
                    .iter()
                    .find(|movie| movie.match_value == selected_value)
            })
            .map(|movie| movie.id.clone())
    }
}

fn commit_active_stages(
    state: &mut WorldState,
    content: &ContentPack,
    mut next_active_stage_ids: Vec<String>,
    next_stage_started_minutes: BTreeMap<String, u32>,
) {
    next_active_stage_ids.sort();
    next_active_stage_ids.dedup();
    state.active_objective_stage_ids = next_active_stage_ids;
    state.stage_started_minutes = next_stage_started_minutes;
    state.story_vars.clear_scoped(VariableScope::Stage);
    clear_inactive_objective_state(content, state);
}

fn activate_fallback_stage_if_needed(
    state: &mut WorldState,
    content: &ContentPack,
    messages: &mut Vec<NarrativeLine>,
) {
    let Some(stage_id) = fallback_stage_to_activate(
        &content.settings.fallback_stage_id,
        &content.settings.fallback_when,
        &content.beats.stages,
        &state.active_objective_stage_ids,
        state.phase != GamePhase::Active,
        content,
        state,
    ) else {
        return;
    };

    if let Some(fallback_stage) = content.beats.stages.iter().find(|s| s.id == stage_id) {
        apply_stage_effects(state, content, &fallback_stage.on_advance_effects, messages);
        if !fallback_stage.open_menu.is_empty() {
            state.active_menu_id = Some(fallback_stage.open_menu.clone());
        }
    }
    state.active_objective_stage_ids.push(stage_id.clone());
    state
        .stage_started_minutes
        .insert(stage_id, state.clock.current_time_minutes);
}
