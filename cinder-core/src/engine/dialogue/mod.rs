mod parsing;
mod prompts;
pub mod scripted;
mod synapse;
pub mod types;

pub use types::*;

pub use self::synapse::SynapseDialogueGenerator;

pub use scripted::ScriptedDialogueGenerator;

use self::prompts::{
    build_conversation_memory_summary_prompt, build_menu_intent_prompt,
    build_scene_brief_dialogue_prompt,
};

pub trait DialogueGenerator: Send + Sync {
    fn build_prompt(&self, request: &DialogueRequest) -> String {
        build_scene_brief_dialogue_prompt(request)
    }

    fn build_menu_intent_prompt(&self, request: &MenuIntentRequest) -> String {
        build_menu_intent_prompt(request)
    }

    fn build_conversation_memory_summary_prompt(
        &self,
        request: &ConversationMemorySummaryRequest,
    ) -> String {
        build_conversation_memory_summary_prompt(request)
    }

    fn trace_metadata(&self, _role_name: &str) -> serde_json::Value {
        serde_json::Value::Null
    }

    fn generate(&self, request: &DialogueRequest) -> Result<String, String>;

    fn clarify_menu_intent(
        &self,
        request: &MenuIntentRequest,
    ) -> Result<MenuIntentDecision, String>;

    fn summarize_conversation_memory(
        &self,
        request: &ConversationMemorySummaryRequest,
    ) -> Result<String, String>;

    fn generate_transition_commentary(
        &self,
        request: &TransitionCommentaryRequest,
    ) -> Result<Vec<String>, String> {
        Ok(vec![request.fallback_text.clone()])
    }

    fn generate_comms_dispatch(&self, request: &CommsDispatchRequest) -> Result<String, String> {
        Ok(request.fallback_text.clone())
    }

    fn generate_campaign(
        &self,
        _request: &crate::engine::campaign::CampaignRequest,
        _feedback: Option<&str>,
    ) -> Result<
        crate::engine::campaign::CampaignCharter,
        crate::engine::generation::structured::DraftError,
    > {
        Err(crate::engine::generation::structured::DraftError::Provider(
            "no Campaign Designer is configured".into(),
        ))
    }

    fn plan_quest_arc(
        &self,
        _request: &crate::engine::dungeon::arc::ArcPlanningRequest,
        _feedback: Option<&str>,
    ) -> Result<
        crate::engine::dungeon::arc::ArcPlan,
        crate::engine::generation::structured::DraftError,
    > {
        Err(crate::engine::generation::structured::DraftError::Provider(
            "no Quest Arc Planner is configured".into(),
        ))
    }

    fn generate_dungeon_floor(
        &self,
        request: &crate::engine::dungeon::DungeonFloorRequest,
    ) -> Result<crate::engine::dungeon::GeneratedFloorSpec, String> {
        Err(format!(
            "no dungeon floor generator is configured for Floor {}",
            request.floor_number
        ))
    }
}

/// Sanitizes generated comms dispatch text by:
/// 1. Stripping speaker prefixes (e.g. "Siraj: ")
/// 2. Removing markdown italic stage directions/sound effects (*mechanical rumble...*)
/// 3. Removing parenthetical sound effects or stage directions ((hisses), (grunts))
/// 4. Removing bracketed meta tags ([GIVE: ...])
/// 5. Trimming stray leading/trailing quotes, dashes, punctuation, and whitespace
pub fn sanitize_comms_dispatch(raw: &str, reporter_name: &str) -> String {
    let mut text = crate::engine::narrative::normalize_utterance(raw, Some(reporter_name));

    strip_enclosed_spans(&mut text, '[', ']');
    strip_enclosed_spans(&mut text, '*', '*');
    strip_enclosed_spans(&mut text, '(', ')');

    let trimmed = strip_bounding_punctuation(&text);
    crate::engine::narrative::normalize_utterance(trimmed, Some(reporter_name))
}

fn strip_enclosed_spans(text: &mut String, open: char, close: char) {
    while let Some(start) = text.find(open) {
        if let Some(end) = text[start + 1..].find(close) {
            text.replace_range(start..=start + 1 + end, "");
        } else {
            break;
        }
    }
}

fn strip_bounding_punctuation(text: &str) -> &str {
    text.trim()
        .trim_start_matches(|c: char| {
            matches!(c, '—' | '-' | ':' | '：' | ';' | ',' | '.' | '"' | '\'')
        })
        .trim_end_matches(|c: char| matches!(c, '"' | '\''))
        .trim()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_sanitize_comms_dispatch_strips_stage_directions_and_rumble() {
        let raw = "*Low mechanical rumble, the sound of stone grinding against stone, and a sharp brass hiss*—Heavy wounds weaken us at Frost-Leopard. Three foes remain; stand firm, shield the fragile.";
        let cleaned = sanitize_comms_dispatch(raw, "Siraj");
        assert_eq!(
            cleaned,
            "Heavy wounds weaken us at Frost-Leopard. Three foes remain; stand firm, shield the fragile."
        );
    }

    #[test]
    fn test_sanitize_comms_dispatch_strips_name_prefix() {
        let raw = "Einar: Engagement continues at The Iron-Ram Approach; we hold firm with 2 hostiles remaining.";
        let cleaned = sanitize_comms_dispatch(raw, "Einar");
        assert_eq!(
            cleaned,
            "Engagement continues at The Iron-Ram Approach; we hold firm with 2 hostiles remaining."
        );
    }

    #[test]
    fn test_sanitize_comms_dispatch_strips_bracketed_tags() {
        let raw = "All hostiles down at courtyard! [GIVE: key]";
        let cleaned = sanitize_comms_dispatch(raw, "Astrid");
        assert_eq!(cleaned, "All hostiles down at courtyard!");
    }

    #[test]
    fn test_sanitize_comms_dispatch_returns_empty_when_pure_stage_direction() {
        let raw = "*loud metallic clang and groaning*";
        let cleaned = sanitize_comms_dispatch(raw, "Sakhra");
        assert!(cleaned.is_empty());
    }
}
