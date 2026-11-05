use super::CinderRuntime;
use super::stats_trace::stats_trace_snapshot;
use crate::engine::actor_tick::{ActorTickError, run_actor_tick};
use crate::engine::conversation_memory::refresh_conversation_summaries;
use crate::engine::events::{TimestampedWorldEvent, WorldEvent};
use crate::engine::narrative::NarrativeLines;
use crate::engine::neuron::WorkflowTraceContext;
use crate::engine::reducer::apply_events;
use crate::engine::state::{GamePhase, TurnOutcome};
use std::error::Error;
use std::sync::Arc;

impl CinderRuntime {
    pub fn run_tick(&self) -> Result<TurnOutcome, Box<dyn Error>> {
        let (phase_at_entry, turn_number) = {
            let state = self
                .state
                .lock()
                .map_err(|_| "failed to lock runtime state to start npc tick")?;
            (state.phase.clone(), state.clock.turn_number)
        };
        let requires_first_action = !self.content.settings.autonomous_actor_dialogue;
        if phase_at_entry != GamePhase::Active || (requires_first_action && turn_number == 0) {
            // A session that is already over must not re-emit or re-persist
            // the act-end narration: reconnecting realtime tickers would
            // otherwise grow the transcript by one line per visit.
            // Also, a fresh session (turn_number == 0) for player-driven packs
            // must not tick until the player has taken their first action,
            // protecting the opening narrative from wandering threats.
            return Ok(TurnOutcome {
                phase: phase_at_entry,
                lines: Vec::new(),
            });
        }
        let outcome = match self.run_actor_turns() {
            Ok((phase, lines)) => TurnOutcome { phase, lines },
            Err(error) => {
                if let Some(actor_tick_error) = error.downcast_ref::<ActorTickError>() {
                    eprintln!("[cinder] actor tick error: {}", actor_tick_error.message);
                    let text = self.actor_tick_soft_error_text(actor_tick_error);
                    let lines = if text.is_empty() {
                        Vec::new()
                    } else {
                        vec![crate::engine::narrative::NarrativeLine::narration(text)]
                    };
                    TurnOutcome {
                        phase: GamePhase::Active,
                        lines,
                    }
                } else {
                    return Err(error);
                }
            }
        };
        let mut outcome = self.apply_stage_assignments(outcome)?;
        match outcome.phase {
            GamePhase::ActEnded | GamePhase::GameEnded => {
                let ended_text = &self.content.presentation.presentation_text.act_ended;
                if !ended_text.is_empty() {
                    outcome
                        .lines
                        .push(crate::engine::narrative::NarrativeLine::narration(
                            ended_text.clone(),
                        ));
                }
            }
            GamePhase::Active => {}
        };
        for line in &outcome.lines {
            if !line.text.trim().is_empty() {
                self.push_transcript_line(&line.text).ok();
            }
        }
        Ok(outcome)
    }

    pub fn peek_upcoming_conversational_speaker(&self) -> Option<String> {
        let (phase_at_entry, turn_number) = {
            let state = self.state.lock().ok()?;
            (state.phase.clone(), state.clock.turn_number)
        };
        let requires_first_action = !self.content.settings.autonomous_actor_dialogue;
        if phase_at_entry != GamePhase::Active || (requires_first_action && turn_number == 0) {
            return None;
        }
        if !self.content.settings.autonomous_actor_dialogue {
            return None;
        }

        let state = self.state.lock().ok()?;
        let mut peek_state = state.clone();
        peek_state.clock.turn_number += 1;

        let scope_room_ids =
            crate::engine::actor_tick::tick_scope_room_ids(self.content.as_ref(), &peek_state);
        let speaker_id = crate::engine::actor_tick::peek_conversational_speaker(
            self.content.as_ref(),
            &peek_state,
            &scope_room_ids,
        )?;

        let speaker_actor = self.content.actor(&speaker_id)?;
        let actor_room = peek_state.actor_room_id(&speaker_id, &speaker_actor.room_id);
        if actor_room == peek_state.current_room_id {
            Some(speaker_actor.name.clone())
        } else {
            None
        }
    }

    fn actor_tick_soft_error_text(&self, error: &ActorTickError) -> String {
        let actor_name = error
            .trace_records
            .iter()
            .find_map(|trace| {
                (trace.role_name == "npc_actor_turn" && trace.topic == "workflow.error")
                    .then(|| {
                        trace
                            .payload
                            .get("actor_name")
                            .and_then(serde_json::Value::as_str)
                    })
                    .flatten()
            })
            .unwrap_or(&self.content.ui_text.follow_unknown_actor_name);
        self.content.render_template(
            &self.content.ui_text.npc_tick_soft_error,
            &[("actor_name", actor_name)],
        )
    }

    fn run_actor_turns(
        &self,
    ) -> Result<(GamePhase, Vec<crate::engine::narrative::NarrativeLine>), Box<dyn Error>> {
        let mut lines = NarrativeLines::default();
        let tracer = WorkflowTraceContext::new(self.trace_events, &self.trace_dir)?;
        tracer
            .emit(
                "npc_tick",
                "workflow.start",
                serde_json::json!({
                    "entry_role": "npc_tick",
                    "instruction": "tick",
                    "workflow": "cinder_npc_tick",
                }),
            )
            .map_err(std::io::Error::other)?;
        {
            let mut state = self
                .state
                .lock()
                .map_err(|_| "failed to lock runtime state to start npc tick")?;
            if state.phase != GamePhase::Active {
                let phase = state.phase.clone();
                return Ok((phase, Vec::new()));
            }
            let tick_start = [TimestampedWorldEvent::now(WorldEvent::TurnStarted {
                turn_number: state.clock.turn_number + 1,
                raw_input: "tick".to_string(),
                advances_time: true,
            })];
            let reduced = apply_events(&mut state, self.content.as_ref(), &tick_start);
            refresh_conversation_summaries(
                self.content.as_ref(),
                self.dialogue.as_ref(),
                &mut state,
            )
            .map_err(std::io::Error::other)?;
            lines.extend(reduced.lines.0);
        }
        let state_snapshot = {
            let state = self
                .state
                .lock()
                .map_err(|_| "failed to lock runtime state for npc turns")?;
            if state.phase != GamePhase::Active {
                let phase = state.phase.clone();
                return Ok((phase, lines.0));
            }
            state.clone()
        };
        tracer
            .emit(
                "npc_tick",
                "stats.state",
                serde_json::json!({
                    "phase": "before_tick",
                    "snapshot": stats_trace_snapshot(&state_snapshot),
                }),
            )
            .map_err(std::io::Error::other)?;
        let tick = match run_actor_tick(
            Arc::clone(&self.content),
            Arc::clone(&self.dialogue),
            &self.actor_tick_workflow,
            &state_snapshot,
        ) {
            Ok(tick) => tick,
            Err(error) => {
                for trace in &error.trace_records {
                    tracer
                        .emit(&trace.role_name, &trace.topic, trace.payload.clone())
                        .map_err(std::io::Error::other)?;
                }
                tracer
                    .emit(
                        "npc_tick",
                        "workflow.error",
                        serde_json::json!({
                            "workflow": "cinder_npc_tick",
                            "message": error.to_string(),
                            "stats": stats_trace_snapshot(&state_snapshot),
                        }),
                    )
                    .map_err(std::io::Error::other)?;
                return Err(Box::new(error));
            }
        };
        for trace in tick.trace_records {
            tracer
                .emit(&trace.role_name, &trace.topic, trace.payload)
                .map_err(std::io::Error::other)?;
        }
        let mut state = self
            .state
            .lock()
            .map_err(|_| "failed to lock runtime state to apply npc events")?;
        if state.phase != GamePhase::Active {
            let phase = state.phase.clone();
            return Ok((phase, lines.0));
        }
        let moved_actor_ids: std::collections::BTreeSet<String> = tick
            .events
            .iter()
            .filter_map(|event| match event {
                WorldEvent::ActorMoved { actor_id, .. } => Some(actor_id.clone()),
                _ => None,
            })
            .collect();
        let mut logged_events = tick
            .events
            .into_iter()
            .map(TimestampedWorldEvent::now)
            .collect::<Vec<_>>();
        logged_events.extend(
            crate::engine::actor_tick::plan_wander_moves(self.content.as_ref(), &state)
                .into_iter()
                .filter(|event| match event {
                    WorldEvent::ActorMoved { actor_id, .. } => !moved_actor_ids.contains(actor_id),
                    _ => true,
                })
                .map(TimestampedWorldEvent::now),
        );
        logged_events.extend(
            crate::engine::actor_tick::plan_periodic_effect_events(self.content.as_ref(), &state)
                .into_iter()
                .map(TimestampedWorldEvent::now),
        );
        if !logged_events.is_empty() {
            let mut reduced = apply_events(&mut state, self.content.as_ref(), &logged_events);
            refresh_conversation_summaries(
                self.content.as_ref(),
                self.dialogue.as_ref(),
                &mut state,
            )
            .map_err(std::io::Error::other)?;
            crate::engine::turn_runner::run_pending_comms_upgrades(
                self.content.as_ref(),
                self.dialogue.as_ref(),
                &state,
                &mut reduced.lines,
            );
            lines.extend(reduced.lines.0);
        }
        drop(state);
        let final_state = self
            .state
            .lock()
            .map_err(|_| "failed to lock runtime state after npc turns")?
            .clone();
        let phase = final_state.phase.clone();
        let final_stats = stats_trace_snapshot(&final_state);
        tracer
            .emit(
                "npc_tick",
                "stats.state",
                serde_json::json!({
                    "phase": "after_tick",
                    "snapshot": final_stats.clone(),
                }),
            )
            .map_err(std::io::Error::other)?;
        tracer
            .emit(
                "npc_tick",
                "workflow.complete",
                serde_json::json!({
                    "phase": format!("{:?}", phase),
                    "text": lines.to_text(),
                    "stats": final_stats,
                }),
            )
            .map_err(std::io::Error::other)?;
        Ok((phase, lines.0))
    }
}
