use super::{ActorSpeechEffect, WorldHookEffect};
use crate::content::types::ContentPack;
use crate::engine::narrative::{NarrativeLines, PendingCommentaryUpgrade};
use crate::engine::reducer::handlers::{push_rendered_message, rendered_message_line};
use crate::engine::state::{ConversationMemoryKind, ConversationMemoryLine, WorldState};
use serde_json::Value;

impl WorldHookEffect {
    pub(super) fn apply_set_story_var(
        &self,
        state: &mut WorldState,
        content: &ContentPack,
        key: &str,
        value: &str,
        messages: &[String],
        lines: Option<&mut NarrativeLines>,
    ) {
        state.story_vars.set_unchecked(key, value);
        if let Some(lines) = lines {
            lines.extend_lines(
                crate::engine::reducer::beat_advance::advance_objective_for_signal(
                    state, content, key,
                ),
            );
            for msg_key in messages {
                crate::engine::reducer::handlers::push_message(lines, content, msg_key, &[]);
            }
        }
    }

    pub(super) fn apply_acquire_item(
        &self,
        state: &mut WorldState,
        content: &ContentPack,
        item_id: &str,
        from_actor_id: Option<&str>,
        lines: Option<&mut NarrativeLines>,
    ) {
        if let Some(actor_id) = from_actor_id {
            state.actor_remove_item(actor_id, item_id);
        }
        state.acquire_player_item(content, item_id);
        if let Some(lines) = lines {
            let label = content.item_label(item_id);
            let line = content
                .render_message(
                    "item.acquired_inventory",
                    &[("label", label), ("item", label)],
                )
                .unwrap_or_else(|| format!("You received the {label}."));
            push_rendered_message(
                lines,
                content,
                line,
                content.message_voice("item.acquired_inventory"),
            );
            lines.extend_lines(
                crate::engine::reducer::beat_advance::advance_objective_for_signal(
                    state,
                    content,
                    &format!("item_acquired:{item_id}"),
                ),
            );
            lines.extend_lines(
                crate::engine::reducer::beat_advance::advance_objective_for_signal(
                    state,
                    content,
                    "item_acquired",
                ),
            );
        }
    }

    pub(super) fn apply_narrate_message(
        &self,
        content: &ContentPack,
        input: &Value,
        key: &str,
        vars: &[(String, String)],
        generate_commentary: bool,
        lines: Option<&mut NarrativeLines>,
    ) {
        let Some(lines) = lines else {
            return;
        };
        let replacements: Vec<(&str, &str)> =
            vars.iter().map(|(k, v)| (k.as_str(), v.as_str())).collect();
        let Some(rendered) = rendered_message_line(content, key, &replacements) else {
            return;
        };
        let line = rendered.text.clone();
        lines.0.push(rendered);
        if generate_commentary {
            let from_room_id = input
                .get("from_room_id")
                .and_then(Value::as_str)
                .map(str::to_string);
            let to_room_id = input
                .get("to_room_id")
                .and_then(Value::as_str)
                .map(str::to_string);
            if let (Some(from_room_id), Some(to_room_id)) = (from_room_id, to_room_id)
                && let Some(last) = lines.0.last_mut()
            {
                last.pending_commentary_upgrade = Some(PendingCommentaryUpgrade {
                    from_room_id,
                    to_room_id,
                    fallback_text: line,
                });
            }
        }
    }

    pub(super) fn apply_actor_speech(
        &self,
        state: &mut WorldState,
        content: &ContentPack,
        effect: &ActorSpeechEffect,
        lines: Option<&mut NarrativeLines>,
    ) {
        let ActorSpeechEffect {
            actor_id,
            target_id,
            text,
            key,
            vars,
        } = effect;
        let spoken_text = if let Some(key) = key.as_deref() {
            let replacements: Vec<(&str, &str)> =
                vars.iter().map(|(k, v)| (k.as_str(), v.as_str())).collect();
            content
                .render_message(key, &replacements)
                .unwrap_or_default()
        } else if let Some(text) = text.as_deref() {
            text.to_string()
        } else {
            String::new()
        };
        if spoken_text.is_empty() {
            return;
        }

        let target_id = target_id.as_deref();
        let actor_name = content
            .actor(actor_id)
            .map(|actor| actor.name.as_str())
            .unwrap_or(actor_id);
        let target_name =
            target_id.and_then(|target| content.actor(target).map(|actor| actor.name.as_str()));
        if let Some(lines) = lines {
            lines.speech(actor_name, target_name.map(|s| s.to_string()), &spoken_text);
        }
        let target_recipient_id = target_id.unwrap_or(&content.settings.combat.player_actor_id);
        let target_recipient_name = content
            .actor(target_recipient_id)
            .map(|actor| actor.name.as_str())
            .unwrap_or(target_recipient_id);
        state.push_conversation_line(
            actor_id,
            target_recipient_id,
            ConversationMemoryLine {
                turn_number: state.clock.turn_number,
                event_sequence: 0,
                speaker_id: actor_id.to_string(),
                speaker_name: actor_name.to_string(),
                kind: ConversationMemoryKind::Speech,
                target_label: Some(target_recipient_name.to_string()),
                text: spoken_text,
            },
        );
    }
}
