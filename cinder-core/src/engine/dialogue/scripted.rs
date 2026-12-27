use super::DialogueGenerator;
use super::types::{
    ConversationMemorySummaryRequest, DialogueRequest, MenuIntentDecision, MenuIntentRequest,
    TransitionCommentaryRequest,
};
use std::collections::BTreeMap;

#[derive(Debug, Default)]
pub struct ScriptedDialogueGenerator {
    replies: BTreeMap<String, String>,
    menu_intents: BTreeMap<String, MenuIntentDecision>,
    memory_summaries: BTreeMap<String, String>,
    transition_commentaries: BTreeMap<String, Vec<String>>,
    comms_dispatches: BTreeMap<String, String>,
    dungeon_floors: BTreeMap<u32, crate::engine::dungeon::GeneratedFloorSpec>,
    requests: std::sync::Arc<std::sync::Mutex<Vec<DialogueRequest>>>,
    transition_requests: std::sync::Arc<std::sync::Mutex<Vec<TransitionCommentaryRequest>>>,
}

impl ScriptedDialogueGenerator {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn with_reply(mut self, actor_id: &str, reply: &str) -> Self {
        self.replies.insert(actor_id.to_string(), reply.to_string());
        self
    }

    pub fn with_transition_commentary(mut self, room_id: &str, commentary: &str) -> Self {
        self.transition_commentaries
            .insert(room_id.to_string(), vec![commentary.to_string()]);
        self
    }

    pub fn with_transition_commentary_lines(mut self, room_id: &str, lines: Vec<String>) -> Self {
        self.transition_commentaries
            .insert(room_id.to_string(), lines);
        self
    }

    pub fn with_comms_dispatch(mut self, reporter_id: &str, message: &str) -> Self {
        self.comms_dispatches
            .insert(reporter_id.to_string(), message.to_string());
        self
    }

    pub fn with_dungeon_floor(
        mut self,
        floor_number: u32,
        spec: crate::engine::dungeon::GeneratedFloorSpec,
    ) -> Self {
        self.dungeon_floors.insert(floor_number, spec);
        self
    }

    pub fn request_log(&self) -> std::sync::Arc<std::sync::Mutex<Vec<DialogueRequest>>> {
        self.requests.clone()
    }

    pub fn captured_transition_requests(&self) -> Vec<TransitionCommentaryRequest> {
        self.transition_requests
            .lock()
            .map(|r| r.clone())
            .unwrap_or_default()
    }
}

impl DialogueGenerator for ScriptedDialogueGenerator {
    fn generate(&self, request: &DialogueRequest) -> Result<String, String> {
        self.requests
            .lock()
            .expect("lock scripted requests")
            .push(request.clone());
        self.replies
            .get(&request.actor_id)
            .cloned()
            .ok_or_else(|| format!("missing scripted reply for '{}'", request.actor_id))
    }

    fn clarify_menu_intent(
        &self,
        request: &MenuIntentRequest,
    ) -> Result<MenuIntentDecision, String> {
        Ok(self
            .menu_intents
            .get(&request.menu_id)
            .cloned()
            .unwrap_or(MenuIntentDecision {
                should_open: false,
                label: "PASS".to_string(),
            }))
    }

    fn summarize_conversation_memory(
        &self,
        request: &ConversationMemorySummaryRequest,
    ) -> Result<String, String> {
        let key = if request.participant_a_id <= request.participant_b_id {
            format!("{}::{}", request.participant_a_id, request.participant_b_id)
        } else {
            format!("{}::{}", request.participant_b_id, request.participant_a_id)
        };
        Ok(self
            .memory_summaries
            .get(&key)
            .cloned()
            .unwrap_or_else(|| "They are still figuring each other out.".to_string()))
    }

    fn generate_transition_commentary(
        &self,
        request: &super::types::TransitionCommentaryRequest,
    ) -> Result<Vec<String>, String> {
        if let Ok(mut reqs) = self.transition_requests.lock() {
            reqs.push(request.clone());
        }
        if let Some(reply) = self
            .transition_commentaries
            .get(&request.destination_room_id)
        {
            Ok(reply.clone())
        } else {
            Ok(vec![request.fallback_text.clone()])
        }
    }

    fn generate_comms_dispatch(
        &self,
        request: &super::types::CommsDispatchRequest,
    ) -> Result<String, String> {
        if let Some(reply) = self.comms_dispatches.get(&request.reporter_id) {
            Ok(reply.clone())
        } else {
            Ok(request.fallback_text.clone())
        }
    }

    fn generate_dungeon_floor(
        &self,
        request: &crate::engine::dungeon::DungeonFloorRequest,
    ) -> Result<crate::engine::dungeon::GeneratedFloorSpec, String> {
        if let Some(spec) = self.dungeon_floors.get(&request.floor_number) {
            Ok(spec.clone())
        } else {
            Err(format!(
                "no scripted dungeon floor is configured for Floor {}",
                request.floor_number
            ))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::dialogue::DialogueGenerator;
    use crate::engine::dungeon::{DungeonFloorRequest, build_floor_skeleton};

    #[test]
    fn missing_scripted_floor_returns_an_error() {
        let skeleton = build_floor_skeleton(1, 7);
        let request = DungeonFloorRequest::from_skeleton(&skeleton, 1, "en", "Test", Vec::new());

        let error = ScriptedDialogueGenerator::default()
            .generate_dungeon_floor(&request)
            .expect_err("missing floor must fail");

        assert!(error.contains("no scripted dungeon floor"));
    }
}
