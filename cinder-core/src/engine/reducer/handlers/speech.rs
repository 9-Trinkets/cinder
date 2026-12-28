use crate::content::types::ContentPack;
use crate::engine::hook_ids;
use crate::engine::hooks::apply_world_hook_effects;
use crate::engine::messaging::{ChannelAudience, ChannelKind, ChannelMessage};
use crate::engine::narrative::NarrativeLines;
use crate::engine::reducer::beat_advance::advance_objective_for_signal;
use crate::engine::reducer::context::ReduceCtx;
use crate::engine::state::{ConversationMemoryKind, ConversationMemoryLine, WorldState};
use serde_json::json;

/// Applies a channel message: updates the conversation memories that the
/// message actually reached, tracks the awaited reply for targeted speech,
/// triggers speech hooks, and narrates the line when the player can hear it.
/// Local channels only deliver to actors sharing the speaker's room; direct
/// channels always deliver.
pub(crate) fn handle_channel_message(ctx: &mut ReduceCtx<'_>, message: &ChannelMessage) {
    let state = &mut *ctx.state;
    let content = ctx.content;
    let lines = &mut *ctx.lines;
    match &message.audience {
        ChannelAudience::Targeted {
            recipient_id,
            recipient_name,
        } => handle_targeted_message(state, content, lines, message, recipient_id, recipient_name),
        ChannelAudience::Broadcast => handle_broadcast_message(state, content, lines, message),
    }
}

fn handle_targeted_message(
    state: &mut WorldState,
    content: &ContentPack,
    lines: &mut NarrativeLines,
    message: &ChannelMessage,
    recipient_id: &str,
    recipient_name: &str,
) {
    if !recipient_is_co_present_if_local(state, content, message, recipient_id) {
        return;
    }

    let actor_id = message.speaker_id.as_str();
    let actor_name = message.speaker_name.as_str();
    engage_player_conversation(state, content, message, recipient_id);
    record_targeted_speech_memory(state, content, message, recipient_id, recipient_name);
    apply_world_hook_effects(
        state,
        content,
        hook_ids::SPEECH,
        json!({
            "event_kind": "speech",
            "actor_id": actor_id,
            "participant_a_id": actor_id,
            "participant_b_id": recipient_id,
        }),
    )
    .unwrap_or_else(|error| eprintln!("[cinder] hook warning (speech): {error}"));
    if state
        .pending_reply(actor_id, recipient_id)
        .is_some_and(|pending| {
            pending.speaker_id == recipient_id && pending.listener_id == actor_id
        })
    {
        state.clear_pending_reply(actor_id, recipient_id);
    }
    state.set_pending_reply(
        actor_id,
        recipient_id,
        message.delivery.room_id.as_deref().unwrap_or(""),
        state.clock.turn_number,
    );
    if message_hearable(state, message) {
        if message.delivery.kind == ChannelKind::Direct {
            lines.channel_with_speaker(actor_name, Some(recipient_name.to_string()), &message.text);
        } else {
            lines.speech(actor_name, Some(recipient_name.to_string()), &message.text);
        }
    }
    emit_targeted_speech_signals(state, content, message, recipient_id, lines);
}

fn engage_player_conversation(
    state: &mut WorldState,
    content: &ContentPack,
    message: &ChannelMessage,
    recipient_id: &str,
) {
    if message.delivery.kind != ChannelKind::Local {
        return;
    }
    let viewer_id = format!("viewer:{}", content.opening.id);
    let speaker_is_player =
        content.is_player_actor(&message.speaker_id) || message.speaker_id == viewer_id;
    let recipient_is_player = content.is_player_actor(recipient_id) || recipient_id == viewer_id;
    let actor_id = match (speaker_is_player, recipient_is_player) {
        (true, false) => recipient_id,
        (false, true) => message.speaker_id.as_str(),
        _ => return,
    };
    let Some(actor) = state.actor(content, actor_id) else {
        return;
    };
    let pause_ticks = content
        .movement_rules_for_actor(actor)
        .engagement_pause_ticks;
    state.engage_actor(
        actor_id,
        pause_ticks.saturating_mul(content.settings.tick_minutes_per_turn.max(1)),
    );
}

fn recipient_is_co_present_if_local(
    state: &WorldState,
    content: &ContentPack,
    message: &ChannelMessage,
    recipient_id: &str,
) -> bool {
    // Local channels require shared-room presence; direct channels always
    // deliver regardless of space.
    if message.delivery.kind != ChannelKind::Local {
        return true;
    }
    let Some(room_id) = message.delivery.room_id.as_deref() else {
        return true;
    };
    content
        .actor(recipient_id)
        .map(|_| state.actor_is_in_room(content, recipient_id, room_id))
        // An unresolvable recipient is not gated (never over-restrict).
        .unwrap_or(true)
}

fn record_targeted_speech_memory(
    state: &mut WorldState,
    content: &ContentPack,
    message: &ChannelMessage,
    recipient_id: &str,
    recipient_name: &str,
) {
    let viewer_id = format!("viewer:{}", content.opening.id);
    let actor_mem_id = content.actor_memory_id(message.speaker_id.as_str());
    let recipient_mem_id = content.actor_memory_id(recipient_id);
    let actor_name = if message.speaker_id == viewer_id {
        content.player_dialogue_name()
    } else {
        message.speaker_name.as_str()
    };
    let stored_recipient_name = if recipient_id == viewer_id {
        content.player_dialogue_name()
    } else {
        recipient_name
    };
    let history = state.conversation_history(actor_mem_id, recipient_mem_id);
    let needs_other_person_line = message.in_reply_to.as_deref().is_some_and(|reply_to| {
        history
            .last()
            .is_none_or(|line| line.speaker_id != recipient_mem_id || line.text != reply_to)
    });
    if needs_other_person_line && let Some(reply_to) = &message.in_reply_to {
        state.push_conversation_line(
            actor_mem_id,
            recipient_mem_id,
            ConversationMemoryLine {
                turn_number: state.clock.turn_number,
                event_sequence: 0,
                speaker_id: recipient_mem_id.to_string(),
                speaker_name: stored_recipient_name.to_string(),
                kind: ConversationMemoryKind::Speech,
                target_label: Some(actor_name.to_string()),
                text: reply_to.clone(),
            },
        );
    }
    state.push_conversation_line(
        actor_mem_id,
        recipient_mem_id,
        ConversationMemoryLine {
            turn_number: state.clock.turn_number,
            event_sequence: 0,
            speaker_id: actor_mem_id.to_string(),
            speaker_name: actor_name.to_string(),
            kind: ConversationMemoryKind::Speech,
            target_label: Some(stored_recipient_name.to_string()),
            text: message.text.clone(),
        },
    );
}

fn emit_targeted_speech_signals(
    state: &mut WorldState,
    content: &ContentPack,
    message: &ChannelMessage,
    recipient_id: &str,
    lines: &mut NarrativeLines,
) {
    let actor_id = message.speaker_id.as_str();
    if content.is_player_actor(recipient_id) {
        lines.extend_lines(advance_objective_for_signal(
            state,
            content,
            &format!("spoken_to:{actor_id}"),
        ));
        lines.extend_lines(advance_objective_for_signal(
            state,
            content,
            &format!("speech_from:{actor_id}"),
        ));
    } else if content.is_player_actor(actor_id) {
        lines.extend_lines(advance_objective_for_signal(
            state,
            content,
            &format!("spoken_to:{recipient_id}"),
        ));
        lines.extend_lines(advance_objective_for_signal(
            state,
            content,
            &format!("speech_to:{recipient_id}"),
        ));
    }

    lines.extend_lines(advance_objective_for_signal(
        state,
        content,
        &format!("speech_between:{actor_id}:{recipient_id}"),
    ));
    lines.extend_lines(advance_objective_for_signal(
        state,
        content,
        &format!("speech_between:{recipient_id}:{actor_id}"),
    ));
    lines.extend_lines(advance_objective_for_signal(
        state,
        content,
        &format!("actor_spoken:{actor_id}:{recipient_id}"),
    ));

    if content.is_player_actor(recipient_id) || content.is_player_actor(actor_id) {
        emit_topic_signals(state, content, message, lines);
    }
}

fn emit_topic_signals(
    state: &mut WorldState,
    content: &ContentPack,
    message: &ChannelMessage,
    lines: &mut NarrativeLines,
) {
    let text_lower = message.text.to_lowercase();
    let reply_lower = message.in_reply_to.as_deref().unwrap_or("").to_lowercase();

    for topic in &content.beats.topic_signals {
        let mentioned = topic
            .keywords
            .iter()
            .any(|keyword| text_lower.contains(keyword.as_str()))
            || topic
                .reply_keywords
                .iter()
                .any(|keyword| reply_lower.contains(keyword.as_str()));
        if mentioned {
            for signal in &topic.signals {
                lines.extend_lines(advance_objective_for_signal(state, content, signal));
            }
        }
    }
}

fn handle_broadcast_message(
    state: &mut WorldState,
    content: &ContentPack,
    lines: &mut NarrativeLines,
    message: &ChannelMessage,
) {
    let actor_id = message.speaker_id.as_str();
    let actor_name = message.speaker_name.as_str();
    for recipient_id in &message.delivery.recipients {
        state.push_conversation_line(
            actor_id,
            recipient_id,
            ConversationMemoryLine {
                turn_number: state.clock.turn_number,
                event_sequence: 0,
                speaker_id: actor_id.to_string(),
                speaker_name: actor_name.to_string(),
                kind: ConversationMemoryKind::Speech,
                target_label: Some("room".to_string()),
                text: message.text.clone(),
            },
        );
        apply_world_hook_effects(
            state,
            content,
            hook_ids::SPEECH,
            json!({
                "event_kind": "speech",
                "actor_id": actor_id,
                "participant_a_id": actor_id,
                "participant_b_id": recipient_id,
            }),
        )
        .unwrap_or_else(|error| eprintln!("[cinder] hook warning (speech): {error}"));
    }
    if message_hearable(state, message) {
        if message.delivery.kind == ChannelKind::Direct {
            lines.channel_with_speaker(actor_name, None, &message.text);
        } else {
            lines.speech(actor_name, None, &message.text);
        }
    }
    lines.extend_lines(advance_objective_for_signal(
        state,
        content,
        &format!("speech_broadcast:{actor_id}"),
    ));
}

/// Whether the player can hear a message: direct comms always, local speech
/// only when it happens in the player's current room.
fn message_hearable(state: &WorldState, message: &ChannelMessage) -> bool {
    match message.delivery.kind {
        ChannelKind::Direct => true,
        ChannelKind::Local => message.delivery.room_id.as_deref() == Some(&state.current_room_id),
    }
}
