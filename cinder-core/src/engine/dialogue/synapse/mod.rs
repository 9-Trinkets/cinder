pub(crate) mod errors;
pub(crate) mod transition;

use self::errors::format_role_execution_error;
use self::transition::parse_transition_commentary_response;
use crate::engine::neuron::{
    NeuronRoleService, RoleExecutionError, RoleExecutionResponse, RoleMetadata, WorkflowDefinition,
};
use serde_json::json;
use std::sync::mpsc;
use std::time::Duration;

use super::DialogueGenerator;
use super::parsing::parse_menu_intent_label;
use super::prompts::{
    build_comms_dispatch_prompt, build_transition_commentary_prompt, comms_dispatch_system_prompt,
    conversation_memory_summarizer_system_prompt, dialogue_system_prompt,
    menu_intent_system_prompt, sanitize_statement, transition_commentary_system_prompt,
};
use super::types::*;

const ACTOR_DIALOGUE_ROLE: &str = "actor_dialogue";
const MENU_INTENT_CLARIFIER_ROLE: &str = "menu_intent_clarifier";
const CONVERSATION_MEMORY_SUMMARIZER_ROLE: &str = "conversation_memory_summarizer";
const HANDLER_TRANSITION_COMMENTARY_ROLE: &str = "handler_transition_commentary";
const CONVERSATION_MEMORY_SUMMARY_TIMEOUT: Duration = Duration::from_secs(10);
const CAMPAIGN_GENERATION_TIMEOUT: Duration = Duration::from_secs(18);
const CAMPAIGN_SYSTEM_PROMPT: &str = "\
You are the Campaign Designer for a fantasy dungeon crawler. Invent the world before play begins; \
do not generate a floor, quests, game rules, or an outcome for the player. Treat the supplied Guild \
template, places, and residents as established. Create a tight set of connected conflicts, not an \
encyclopedia. Use the requested locale. Return only one JSON object.";
const DUNGEON_FLOOR_GENERATION_TIMEOUT: Duration = Duration::from_secs(45);
const VALIDATED_ROLE_MAX_ATTEMPTS: usize = 4;

pub struct SynapseDialogueGenerator {
    workflow: WorkflowDefinition,
    service: NeuronRoleService,
}

fn build_role_service() -> Result<NeuronRoleService, String> {
    crate::engine::neuron::build_role_service()
}

impl SynapseDialogueGenerator {
    pub fn new(workflow: WorkflowDefinition) -> Result<Self, String> {
        let service = build_role_service()?;
        Ok(Self { workflow, service })
    }

    fn run_text_role(
        &self,
        role_name: &str,
        prompt: String,
        fallback_system_prompt: String,
    ) -> Result<String, String> {
        self.run_text_role_detailed(role_name, prompt, fallback_system_prompt)
            .map(|response| response.text)
            .map_err(|error| error.to_string())
    }

    fn run_text_role_detailed(
        &self,
        role_name: &str,
        prompt: String,
        fallback_system_prompt: String,
    ) -> Result<RoleExecutionResponse, Box<RoleExecutionError>> {
        self.service.execute_role_detailed(
            &self.workflow,
            role_name,
            prompt,
            Some(fallback_system_prompt),
        )
    }

    fn run_validated_text_role<T, F>(
        &self,
        role_name: &'static str,
        prompt: String,
        fallback_system_prompt: String,
        parse: F,
    ) -> Result<T, String>
    where
        F: Fn(&str) -> Result<T, String>,
    {
        let mut validation_errors = Vec::new();
        for attempt in 1..=VALIDATED_ROLE_MAX_ATTEMPTS {
            let response = self
                .run_text_role_detailed(role_name, prompt.clone(), fallback_system_prompt.clone())
                .map_err(format_role_execution_error)?;
            match parse(&response.text) {
                Ok(parsed) => return Ok(parsed),
                Err(error) => validation_errors.push(format!(
                    "attempt {attempt}: {:?} ({error})",
                    response.text.trim()
                )),
            }
        }
        Err(format!(
            "role '{role_name}' returned invalid output after {VALIDATED_ROLE_MAX_ATTEMPTS} attempts:\n{}",
            validation_errors.join("\n")
        ))
    }

    fn preview_role(&self, role_name: &str) -> Result<RoleMetadata, String> {
        self.service.preview_role(&self.workflow, role_name)
    }

    fn run_text_role_with_timeout(
        &self,
        role_name: &'static str,
        prompt: String,
        fallback_system_prompt: String,
        timeout: Duration,
    ) -> Result<String, String> {
        let workflow = self.workflow.clone();
        let (tx, rx) = mpsc::channel();
        std::thread::spawn(move || {
            let result = build_role_service()
                .and_then(|service| {
                    service
                        .execute_role(&workflow, role_name, prompt, Some(fallback_system_prompt))
                        .map_err(|error| error.to_string())
                })
                .map(|text| text.trim().to_string());
            let _ = tx.send(result);
        });
        match rx.recv_timeout(timeout) {
            Ok(result) => result,
            Err(mpsc::RecvTimeoutError::Timeout) => Err(format!(
                "role '{role_name}' timed out after {}s",
                timeout.as_secs()
            )),
            Err(mpsc::RecvTimeoutError::Disconnected) => {
                Err(format!("role '{role_name}' worker disconnected"))
            }
        }
    }
}

impl DialogueGenerator for SynapseDialogueGenerator {
    fn build_prompt(&self, request: &DialogueRequest) -> String {
        super::prompts::build_scene_brief_dialogue_prompt(request)
    }

    fn trace_metadata(&self, role_name: &str) -> serde_json::Value {
        match self.preview_role(role_name) {
            Ok(metadata) => json!({
                "backend": metadata.backend,
                "planner_mode": metadata.planner_mode,
                "model": metadata.model,
                "agent_profile": metadata.agent_profile,
                "base_url": metadata.base_url,
            }),
            Err(error) => json!({ "error": error }),
        }
    }

    fn generate(&self, request: &DialogueRequest) -> Result<String, String> {
        use crate::engine::generation::{Failure, Operation, observe};
        observe(
            Operation::Dialogue,
            || {
                self.run_text_role(
                    ACTOR_DIALOGUE_ROLE,
                    self.build_prompt(request),
                    dialogue_system_prompt(request).to_string(),
                )
            },
            |result| match result {
                Ok(text) if text.trim().is_empty() => Some(Failure::new(
                    "invalid_response",
                    "dialogue.empty_response",
                    ACTOR_DIALOGUE_ROLE,
                )),
                Ok(_) => None,
                Err(error) if error.contains("does not define role 'actor_dialogue'") => {
                    Some(Failure::new(
                        "configuration",
                        "dialogue.missing_role",
                        ACTOR_DIALOGUE_ROLE,
                    ))
                }
                Err(error) => Some(Failure::provider(error, ACTOR_DIALOGUE_ROLE)),
            },
        )
    }

    fn clarify_menu_intent(
        &self,
        request: &MenuIntentRequest,
    ) -> Result<MenuIntentDecision, String> {
        self.run_validated_text_role(
            MENU_INTENT_CLARIFIER_ROLE,
            self.build_menu_intent_prompt(request),
            menu_intent_system_prompt(request).to_string(),
            parse_menu_intent_label,
        )
    }

    fn summarize_conversation_memory(
        &self,
        request: &ConversationMemorySummaryRequest,
    ) -> Result<String, String> {
        let key = format!("{}::{}", request.participant_a_id, request.participant_b_id);
        self.run_text_role_with_timeout(
            CONVERSATION_MEMORY_SUMMARIZER_ROLE,
            self.build_conversation_memory_summary_prompt(request),
            conversation_memory_summarizer_system_prompt(request).to_string(),
            CONVERSATION_MEMORY_SUMMARY_TIMEOUT,
        )
        .map(|text| sanitize_statement(&text))
        .map_err(|error| format!("conversation summary failed for '{key}': {error}"))
    }

    fn generate_transition_commentary(
        &self,
        request: &TransitionCommentaryRequest,
    ) -> Result<Vec<String>, String> {
        let prompt = build_transition_commentary_prompt(request);
        let system_prompt = transition_commentary_system_prompt(request).to_string();
        match self.run_text_role_with_timeout(
            HANDLER_TRANSITION_COMMENTARY_ROLE,
            prompt,
            system_prompt,
            Duration::from_secs(8),
        ) {
            Ok(response) => {
                let messages = parse_transition_commentary_response(&response);
                if messages.is_empty() {
                    Ok(vec![request.fallback_text.clone()])
                } else {
                    Ok(messages)
                }
            }
            Err(e) => {
                eprintln!("[cinder] generate_transition_commentary failed: {e}");
                Ok(vec![request.fallback_text.clone()])
            }
        }
    }

    fn generate_comms_dispatch(&self, request: &CommsDispatchRequest) -> Result<String, String> {
        let prompt = build_comms_dispatch_prompt(request);
        let system_prompt = comms_dispatch_system_prompt(request).to_string();
        match self.run_text_role_with_timeout(
            ACTOR_DIALOGUE_ROLE,
            prompt,
            system_prompt,
            Duration::from_secs(6),
        ) {
            Ok(response) => {
                let cleaned = crate::engine::dialogue::sanitize_comms_dispatch(
                    &response,
                    &request.reporter_name,
                );
                if cleaned.is_empty() {
                    Ok(request.fallback_text.clone())
                } else {
                    Ok(cleaned)
                }
            }
            Err(e) => {
                eprintln!("[cinder] generate_comms_dispatch failed: {e}");
                Ok(request.fallback_text.clone())
            }
        }
    }

    fn generate_campaign(
        &self,
        request: &crate::engine::campaign::CampaignRequest,
    ) -> Result<crate::engine::campaign::CampaignCharter, String> {
        use crate::engine::campaign::{build_prompt, parse_draft};
        let response = self.run_text_role_with_timeout(
            "campaign_designer",
            build_prompt(request),
            CAMPAIGN_SYSTEM_PROMPT.into(),
            CAMPAIGN_GENERATION_TIMEOUT,
        )?;
        parse_draft(&response)
    }

    fn plan_quest_arc(
        &self,
        request: &crate::engine::dungeon::arc::ArcPlanningRequest,
    ) -> Result<crate::engine::dungeon::arc::ArcPlan, String> {
        let response = self.run_text_role_with_timeout(
            "dungeon_arc_planner",
            request.prompt(),
            "You design dramatic, playable quest arcs grounded in established dungeon lore.".into(),
            CAMPAIGN_GENERATION_TIMEOUT,
        )?;
        crate::engine::dungeon::arc::ArcPlanningRequest::parse_plan(&response)
    }

    fn generate_dungeon_floor(
        &self,
        request: &crate::engine::dungeon::DungeonFloorRequest,
    ) -> Result<crate::engine::dungeon::GeneratedFloorSpec, String> {
        validate_design_desk_roles(&self.workflow)?;
        crate::engine::dungeon::run_design_desk_pipeline(request, &|role, prompt, system_prompt| {
            self.run_text_role_with_timeout(
                role.role_name(),
                prompt,
                system_prompt,
                DUNGEON_FLOOR_GENERATION_TIMEOUT,
            )
        })
    }
}

/// Validates that every Design Desk specialist role is explicitly registered in
/// the active workflow without a static `system_prompt` that would silently
/// override the specialist's Rust system prompt.
pub(crate) fn validate_design_desk_roles(workflow: &WorkflowDefinition) -> Result<(), String> {
    for role in crate::engine::dungeon::DesignDeskRole::ALL {
        let name = role.role_name();
        let Some(cfg) = workflow.roles.get(name) else {
            return Err(format!(
                "missing required Design Desk workflow role '{name}' in workflow '{}'",
                workflow.name
            ));
        };
        if cfg
            .system_prompt
            .as_deref()
            .is_some_and(|prompt| !prompt.trim().is_empty())
        {
            return Err(format!(
                "Design Desk workflow role '{name}' must not define a static system_prompt in workflow TOML (Rust specialist prompt owns it)"
            ));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::transition::parse_transition_commentary_response;

    #[test]
    fn parse_transition_commentary_valid_json_object() {
        let raw = r#"{
            "summary": "You barely survived the goblin shamans and took their ring.",
            "introduction": "Welcome to the deep wood. Watch your step around the glowing mushrooms."
        }"#;
        let messages = parse_transition_commentary_response(raw);
        assert_eq!(messages.len(), 2);
        assert_eq!(
            messages[0],
            "You barely survived the goblin shamans and took their ring."
        );
        assert_eq!(
            messages[1],
            "Welcome to the deep wood. Watch your step around the glowing mushrooms."
        );
    }

    #[test]
    fn parse_transition_commentary_accepts_arbitrary_shaped_json() {
        let raw = r#"{ "setup": "The board. The actual board.", "payoff": "Mind the ember." }"#;
        let messages = parse_transition_commentary_response(raw);
        assert_eq!(messages.len(), 2);
        assert_eq!(messages[0], "Mind the ember.");
        assert_eq!(messages[1], "The board. The actual board.");
    }

    #[test]
    fn parse_transition_commentary_accepts_json_array() {
        let raw = r#"["Line one.", "Line two."]"#;
        let messages = parse_transition_commentary_response(raw);
        assert_eq!(messages.len(), 2);
        assert_eq!(messages[0], "Line one.");
        assert_eq!(messages[1], "Line two.");
    }

    #[test]
    fn parse_transition_commentary_json_in_markdown_block() {
        let raw = "```json\n{\n  \"summary\": \"Surface cleared.\",\n  \"introduction\": \"The depth begins.\"\n}\n```";
        let messages = parse_transition_commentary_response(raw);
        assert_eq!(messages.len(), 2);
        assert_eq!(messages[0], "Surface cleared.");
        assert_eq!(messages[1], "The depth begins.");
    }

    #[test]
    fn parse_transition_commentary_plaintext_split_fallback() {
        let raw = "You survived the mines somehow.\n\nNow step into the swamp.";
        let messages = parse_transition_commentary_response(raw);
        assert_eq!(messages.len(), 2);
        assert_eq!(messages[0], "You survived the mines somehow.");
        assert_eq!(messages[1], "Now step into the swamp.");
    }

    #[test]
    fn parse_transition_commentary_single_line_fallback() {
        let raw = "Just a single snarky sentence.";
        let messages = parse_transition_commentary_response(raw);
        assert_eq!(messages.len(), 1);
        assert_eq!(messages[0], "Just a single snarky sentence.");
    }

    #[test]
    fn cinder_turn_workflow_registers_all_design_desk_roles_without_static_prompt() {
        let path = crate::project_dir().join("config/workflows/cinder_turn.toml");
        let mut workflow =
            crate::engine::neuron::load_workflow(&path).expect("load cinder_turn.toml");
        super::validate_design_desk_roles(&workflow)
            .expect("all Design Desk roles must be registered without static system_prompt");

        // Removing any specialist role must fail loudly rather than silently falling back.
        workflow.roles.remove("dungeon_quest_designer");
        let missing_err = super::validate_design_desk_roles(&workflow)
            .expect_err("missing role must return an error");
        assert!(missing_err.contains("dungeon_quest_designer"));

        // Adding a static system_prompt override to a specialist role must fail loudly.
        let mut workflow =
            crate::engine::neuron::load_workflow(&path).expect("reload cinder_turn.toml");
        workflow
            .roles
            .get_mut("dungeon_character_writer")
            .expect("character writer role")
            .system_prompt = Some("Conflicting static prompt".to_string());
        let override_err = super::validate_design_desk_roles(&workflow)
            .expect_err("static system_prompt override must fail loudly");
        assert!(override_err.contains("dungeon_character_writer"));
    }
}
