mod actor_command_realization;
mod actor_commands;
pub(crate) mod beat_advance;
pub mod combat;
mod command_effects;
mod context;
mod dispatch;
mod equipment;
pub(crate) mod handlers;
mod movement;
mod observation;
mod perception;
mod protection;
pub mod skills;
mod summaries;
mod surround;
mod tick;
pub mod transformations;

pub(crate) use self::handlers::handler_speaker_name;
pub(crate) use self::observation::{
    render_actor_speech_line, render_room_observation, render_story_text,
};
pub use self::skills::{award_actor_capability_sp, award_actor_skill_sp};

use self::context::ReduceCtx;
use crate::content::types::ContentPack;
use crate::engine::events::{TimestampedWorldEvent, WorldEvent};
use crate::engine::narrative::NarrativeLines;
use crate::engine::state::{GamePhase, WorldState};
use serde::{Deserialize, Serialize};
use std::collections::VecDeque;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ReducerOutput {
    pub lines: NarrativeLines,
    pub phase: GamePhase,
}

fn collect_suppressed_actor_stats(events: &[TimestampedWorldEvent]) -> Vec<(&str, &str)> {
    events
        .iter()
        .filter_map(|e| match &e.event {
            WorldEvent::ActorStatAdjusted {
                actor_id,
                stat,
                delta,
            } if *delta < 0 => Some((actor_id.as_str(), stat.as_str())),
            _ => None,
        })
        .collect()
}

pub fn apply_events(
    state: &mut WorldState,
    content: &ContentPack,
    events: &[TimestampedWorldEvent],
) -> ReducerOutput {
    let mut lines = NarrativeLines::default();
    let suppressed_actor_stats = collect_suppressed_actor_stats(events);
    // Queue-based so handlers can spawn follow-up events (e.g. relationship
    // updates triggered by command effects) that are applied in the same pass.
    let mut pending: VecDeque<TimestampedWorldEvent> = events.iter().cloned().collect();
    let mut spawned_events: Vec<WorldEvent> = Vec::new();
    let mut room_entry_line_start: Option<usize> = None;
    while let Some(entry) = pending.pop_front() {
        spawned_events.clear();
        {
            let mut ctx = ReduceCtx {
                state: &mut *state,
                content,
                lines: &mut lines,
                suppressed_actor_stats: &suppressed_actor_stats,
                outbox: &mut spawned_events,
                room_entry_line_start: &mut room_entry_line_start,
            };
            dispatch::dispatch(&mut ctx, &entry.event);
        }
        for event in spawned_events.drain(..) {
            pending.push_back(TimestampedWorldEvent::now(event));
        }
    }
    if !events.is_empty()
        && !events
            .iter()
            .all(|e| matches!(e.event, WorldEvent::TurnStarted { .. }))
    {
        combat::evaluate_offscreen_combat_dispatches(state, content, &mut lines);
    }
    fire_turn_settled_hook(state, content, &mut lines);
    // Transformation triggers are evaluated once the whole batch has settled, so
    // a stage keyed on a story variable or stat applies in the same turn the
    // condition became true, whether or not the actor auto-equipped anything.
    transformations::apply_pending_transformations(state, content, &mut lines);
    lines.extend_lines(crate::engine::waves::step_wave_controllers(state, content));
    lines.extend_lines(tick::advance_story_var_objectives(state, content));
    crate::engine::dungeon::quests::auto_complete_satisfied_quests(state, content, &mut lines);
    combat::defeat_player_if_dead(state, content, &mut lines);
    ReducerOutput {
        lines,
        phase: state.phase.clone(),
    }
}

fn fire_turn_settled_hook(
    state: &mut WorldState,
    content: &ContentPack,
    lines: &mut NarrativeLines,
) {
    if state.phase != GamePhase::Active
        || content
            .hook(crate::engine::hook_ids::TURN_SETTLED)
            .is_none()
    {
        return;
    }
    let room_id = state.current_room_id.clone();
    let health_stat = &content.settings.combat.health_stat_id;
    let no_hostiles_in_room = state.living_hostiles_in_room(content, &room_id).is_empty();
    let mut actors_in_room = Vec::new();
    let mut actor_hp_percent = serde_json::Map::new();
    for actor in &content.actors {
        let hp = state.actor_stat(&actor.id, health_stat);
        if hp > 0
            && !state.actor_is_offstage(content, &actor.id)
            && state.actor_current_room_id(content, &actor.id) == room_id
        {
            actors_in_room.push(actor.id.clone());
            let max_hp = actor.initial_stats.get(health_stat).copied().unwrap_or(25);
            let pct = if max_hp > 0 {
                (hp as u64 * 100) / (max_hp as u64)
            } else {
                100
            };
            actor_hp_percent.insert(actor.id.clone(), serde_json::json!(pct));
        }
    }
    if let Err(error) = crate::engine::hooks::apply_narrating_world_hook_effects(
        state,
        content,
        crate::engine::hook_ids::TURN_SETTLED,
        serde_json::json!({
            "current_room_id": room_id,
            "story_vars": state.story_vars.values(),
            "no_hostiles_in_room": no_hostiles_in_room,
            "actors_in_room": actors_in_room,
            "actor_hp_percent": actor_hp_percent,
        }),
        lines,
    ) {
        eprintln!("[cinder] hook warning (turn.settled): {error}");
    }
}
