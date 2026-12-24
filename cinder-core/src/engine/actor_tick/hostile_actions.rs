use super::HostilityStageEnvelope;
use super::workflow::{
    ActorTickRoleRunner, ActorTickWorkflowEnvelope, extract_inbound_message, route_tick_workflow,
};
use crate::engine::hostile_actions::plan_rules_hostile_actions;

impl ActorTickRoleRunner {
    pub(super) fn handle_hostility_decide(&self, prompt: &str) -> Result<String, String> {
        let inbound = extract_inbound_message(prompt)?;
        let mut envelope: ActorTickWorkflowEnvelope =
            serde_json::from_str(&inbound).map_err(|error| error.to_string())?;
        let state = self
            .state
            .lock()
            .map_err(|_| "failed to lock state for hostility decide".to_string())?;
        let events = plan_rules_hostile_actions(self.content.as_ref(), &state);
        envelope.hostility_stage = HostilityStageEnvelope::Decided { events };
        route_tick_workflow("world_hostility_apply", &envelope)
    }

    pub(super) fn handle_hostility_apply(&self, prompt: &str) -> Result<String, String> {
        let inbound = extract_inbound_message(prompt)?;
        let mut envelope: ActorTickWorkflowEnvelope =
            serde_json::from_str(&inbound).map_err(|error| error.to_string())?;
        let events =
            match std::mem::replace(&mut envelope.hostility_stage, HostilityStageEnvelope::Idle) {
                HostilityStageEnvelope::Decided { events } => events,
                _ => {
                    return Err(
                        "world_hostility_apply expected decided hostility stage envelope"
                            .to_string(),
                    );
                }
            };
        {
            let mut state = self
                .state
                .lock()
                .map_err(|_| "failed to lock state for hostility apply".to_string())?;
            self.apply_and_refresh(&mut state, &events)?;
        }
        envelope.emitted_events.extend(events);
        envelope.hostility_stage = HostilityStageEnvelope::Applied;
        route_tick_workflow("npc_tick_orchestrator", &envelope)
    }
}
