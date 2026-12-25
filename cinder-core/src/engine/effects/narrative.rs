use crate::content::types::{ActorSpeechEffect, ContentPack};
use crate::engine::narrative::{NarrativeLines, PendingCommentaryUpgrade};
use crate::engine::reducer::handlers::rendered_message_line;
use crate::engine::state::{
    ConversationMemoryKind, ConversationMemoryLine, WorldState, display_actor_name,
};
use serde_json::Value;

pub(super) fn push_effect_message(
    content: &ContentPack,
    message: &str,
    lines: Option<&mut NarrativeLines>,
) {
    if !message.is_empty()
        && let Some(lines) = lines
        && let Some(line) = rendered_message_line(content, message, &[])
    {
        lines.0.push(line);
    }
}

pub(super) fn apply_narrate_message(
    content: &ContentPack,
    input: Option<&Value>,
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
    if generate_commentary && let Some(input) = input {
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
        .map(|actor| display_actor_name(state, actor))
        .unwrap_or_else(|| actor_id.to_string());
    let target_name = target_id.and_then(|target| {
        content
            .actor(target)
            .map(|actor| display_actor_name(state, actor))
    });
    if let Some(lines) = lines {
        lines.speech(&actor_name, target_name, &spoken_text);
    }
    let target_recipient_id = target_id.unwrap_or(&content.settings.combat.player_actor_id);
    let target_recipient_name = content
        .actor(target_recipient_id)
        .map(|actor| display_actor_name(state, actor))
        .unwrap_or_else(|| target_recipient_id.to_string());
    state.push_conversation_line(
        actor_id,
        target_recipient_id,
        ConversationMemoryLine {
            turn_number: state.clock.turn_number,
            event_sequence: 0,
            speaker_id: actor_id.to_string(),
            speaker_name: actor_name,
            kind: ConversationMemoryKind::Speech,
            target_label: Some(target_recipient_name),
            text: spoken_text,
        },
    );
}
