use super::ActorTurnStageEnvelope;
use super::workflow::{
    ActorTickRoleRunner, ActorTickWorkflowEnvelope, extract_inbound_message, route_tick_workflow,
};
use crate::engine::actor_turn::run_actor_turn;

impl ActorTickRoleRunner {
    pub(super) fn handle_actor_turn_build_actions(&self, prompt: &str) -> Result<String, String> {
        let inbound = extract_inbound_message(prompt)?;
        let mut envelope: ActorTickWorkflowEnvelope =
            serde_json::from_str(&inbound).map_err(|error| error.to_string())?;
        let actor_id = envelope.current_actor_id.clone().ok_or_else(|| {
            "npc_actor_turn_build_actions is missing current_actor_id".to_string()
        })?;
        let state = self
            .state
            .lock()
            .map_err(|_| "failed to lock state for actor turn build actions".to_string())?;
        let actor = state
            .actor(&self.content, &actor_id)
            .cloned()
            .ok_or_else(|| format!("missing actor '{actor_id}'"))?;
        let rules = self.content.movement_rules_for_actor(&actor);
        let events =
            run_actor_turn(self.content.clone(), &state, &actor, &rules).map_err(|error| {
                let current_room_id = state.actor_room_id(&actor.id, &actor.room_id);
                let _ = self.emit_trace(
                    "npc_actor_turn",
                    "workflow.error",
                    serde_json::json!({
                        "actor_id": actor.id,
                        "actor_name": actor.name,
                        "current_room_id": current_room_id,
                        "message": error.to_string(),
                    }),
                );
                error.to_string()
            })?;
        drop(state);
        envelope.actor_turn_stage = ActorTurnStageEnvelope::Realized { actor_id, events };
        route_tick_workflow("npc_actor_turn_apply", &envelope)
    }

    pub(super) fn handle_actor_turn_apply(&self, prompt: &str) -> Result<String, String> {
        let inbound = extract_inbound_message(prompt)?;
        let mut envelope: ActorTickWorkflowEnvelope =
            serde_json::from_str(&inbound).map_err(|error| error.to_string())?;
        let actor_id = envelope
            .current_actor_id
            .clone()
            .ok_or_else(|| "npc_actor_turn_apply is missing current_actor_id".to_string())?;
        let (stage_actor_id, events) =
            match std::mem::replace(&mut envelope.actor_turn_stage, ActorTurnStageEnvelope::Idle) {
                ActorTurnStageEnvelope::Realized { actor_id, events } => (actor_id, events),
                _ => {
                    return Err(
                        "npc_actor_turn_apply expected realized actor turn stage envelope"
                            .to_string(),
                    );
                }
            };
        if stage_actor_id != actor_id {
            return Err(format!(
                "npc_actor_turn_apply stage actor mismatch '{stage_actor_id}' != '{actor_id}'"
            ));
        }
        {
            let mut state = self
                .state
                .lock()
                .map_err(|_| "failed to lock state for actor turn apply".to_string())?;
            self.apply_and_refresh(&mut state, &events)?;
        }
        envelope.emitted_events.extend(events);
        envelope.current_actor_id = None;
        envelope.actor_turn_stage = ActorTurnStageEnvelope::Idle;
        route_tick_workflow("npc_tick_orchestrator", &envelope)
    }
}
