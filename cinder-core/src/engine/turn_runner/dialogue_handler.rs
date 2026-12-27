use super::types::{PlannedTurn, RouteEnvelope};
use crate::content::types::ContentPack;
use crate::engine::dialogue::DialogueGenerator;
use crate::engine::events::WorldEvent;
use crate::engine::messaging::ChannelMessage;
use crate::engine::state::WorldState;

pub(super) fn handle_actor_dialogue(
    dialogue: &dyn DialogueGenerator,
    content: &ContentPack,
    state: &WorldState,
    role_name: &str,
    next_role: String,
    inbound: &str,
    emit_trace: impl Fn(&str, &str, serde_json::Value) -> Result<(), String>,
) -> Result<RouteEnvelope, String> {
    let mut planned: PlannedTurn =
        serde_json::from_str(inbound).map_err(|error| error.to_string())?;
    let request = planned
        .grounded_dialogue
        .take()
        .ok_or_else(|| "actor_dialogue missing grounded dialogue".to_string())?;
    let prompt = dialogue.build_prompt(&request);
    let trace_backend = dialogue.trace_metadata(role_name);
    emit_trace(
        "actor_dialogue",
        "model.request",
        serde_json::json!({
            "role": role_name,
            "actor_id": request.actor_id.clone(),
            "actor_name": request.actor_name.clone(),
            "other_person_name": request.other_person_name.clone(),
            "dialogue_request": request.clone(),
            "prompt": prompt,
            "backend": trace_backend.clone(),
        }),
    )?;
    match dialogue.generate(&request) {
        Ok(text) => {
            emit_trace(
                "actor_dialogue",
                "model.response",
                serde_json::json!({
                    "role": role_name,
                    "actor_id": request.actor_id.clone(),
                    "actor_name": request.actor_name.clone(),
                    "response_text": text.clone(),
                    "backend": trace_backend.clone(),
                }),
            )?;
            let (clean_text, gift_tags) =
                crate::engine::dialogue_grounding::extract_gift_tags(&text);
            let display_target_name = if request.other_person_id.starts_with("viewer:") {
                content.opening.title.as_str()
            } else {
                request.other_person_name.as_str()
            };
            planned.events.push(WorldEvent::ChannelMessage {
                message: ChannelMessage::targeted(
                    (&request.actor_id, &request.actor_name),
                    (&request.other_person_id, display_target_name),
                    &clean_text,
                    &request.current_room_id,
                    request.other_person_message.as_deref(),
                ),
            });
            for raw_item_id in gift_tags {
                if let Some(item_id) = crate::engine::dialogue_grounding::resolve_gift_item_id(
                    content,
                    state,
                    &request.actor_id,
                    &raw_item_id,
                ) {
                    planned.events.push(WorldEvent::ItemTransferred {
                        item_id: item_id.clone(),
                        from_actor_id: request.actor_id.clone(),
                        to_actor_id: request.other_person_id.clone(),
                        initiator_actor_id: Some(request.actor_id.clone()),
                    });
                    emit_trace(
                        "actor_dialogue",
                        "action.gift",
                        serde_json::json!({
                            "role": role_name,
                            "actor_id": request.actor_id.clone(),
                            "recipient_id": request.other_person_id.clone(),
                            "item_id": item_id,
                        }),
                    )?;
                }
            }
        }
        Err(error) => {
            eprintln!(
                "[cinder] actor dialogue failed for '{}': {error}",
                request.actor_name
            );
            planned.events.push(WorldEvent::ActionRejected {
                message: {
                    emit_trace(
                        "actor_dialogue",
                        "model.response",
                        serde_json::json!({
                            "role": role_name,
                            "actor_id": request.actor_id.clone(),
                            "actor_name": request.actor_name.clone(),
                            "error": error.clone(),
                            "backend": trace_backend,
                        }),
                    )?;
                    content.render_template(
                        &content.presentation.error_text.dialogue_unavailable,
                        &[
                            ("actor_name", request.actor_name.as_str()),
                            ("error", error.as_str()),
                        ],
                    )
                },
            });
        }
    }
    Ok(RouteEnvelope {
        next: next_role,
        message: serde_json::to_string(&planned).map_err(|error| error.to_string())?,
    })
}
