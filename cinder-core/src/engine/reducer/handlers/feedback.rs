use super::super::context::ReduceCtx;
use crate::content::types::{ContentPack, PackMessageVoice};
use crate::engine::commands::{player_command_help_text, player_command_suggestions};
use crate::engine::narrative::{NarrativeLine, NarrativeLines};
use crate::engine::reducer::observation::render_actor_speech_line;

pub(crate) fn handle_narrative_line(ctx: &mut ReduceCtx<'_>, text: &str) {
    let content = ctx.content;
    let lines = &mut *ctx.lines;
    if text.contains("\n\n") {
        for paragraph in text.split("\n\n") {
            let trimmed = paragraph.trim();
            if !trimmed.is_empty() {
                lines
                    .0
                    .push(NarrativeLine::from_authored_text_for_pack(content, trimmed));
            }
        }
    } else {
        lines
            .0
            .push(NarrativeLine::from_authored_text_for_pack(content, text));
    }
}

pub(crate) fn handle_action_rejected(ctx: &mut ReduceCtx<'_>, message: &str) {
    let lines = &mut *ctx.lines;
    if !message.is_empty() {
        lines.error(message.to_string());
    }
}

pub(crate) fn handle_help_shown(ctx: &mut ReduceCtx<'_>) {
    let content = ctx.content;
    let lines = &mut *ctx.lines;
    let available_commands = player_command_help_text(content);
    let help = content.render_template(
        &content.opening.help_text,
        &[("available_commands", available_commands.as_str())],
    );
    lines.narration(help);
}

pub(crate) fn handle_unknown_input(ctx: &mut ReduceCtx<'_>, raw_input: &str) {
    let content = ctx.content;
    let lines = &mut *ctx.lines;
    let available_commands = player_command_suggestions(content);
    let text = content.render_template(
        &content.presentation.error_text.unknown_input,
        &[
            ("raw_input", raw_input),
            ("available_commands", available_commands.as_str()),
        ],
    );
    lines.narration(text);
}

/// Resolve the speaker for an explicit handler takeover. The pack's
/// `feedback_channel_id` names a direct channel whose non-player participant
/// (e.g. the handler actor) delivers messages authored with `voice: handler`.
pub(crate) fn handler_speaker_name(content: &ContentPack) -> Option<String> {
    let channel = content.channel(&content.settings.feedback_channel_id)?;
    let speaker_id = channel
        .participants
        .iter()
        .find(|participant| !content.is_player_actor(participant))?;
    content.actor(speaker_id).map(|actor| actor.name.clone())
}

/// Render `text` as a handler-attributed comms line ("Handler: <text>" via the
/// pack's `actor_speech` template), when the pack fronts feedback through a
/// handler channel. `None` means the caller uses its default styling.
pub(crate) fn handler_attributed_line(content: &ContentPack, text: &str) -> Option<String> {
    let speaker_name = handler_speaker_name(content)?;
    Some(render_actor_speech_line(content, &speaker_name, None, text))
}

/// Render a pack message key into a styled line, honoring the key's declared
/// voice. Skips keys the pack does not define and empty overrides (the authored
/// suppression signal), returning `None` for both.
///
/// This is the single place that maps a message key to a line kind, so callers
/// that need the line rather than a push (the beat reducer, which collects
/// lines before placing them) stay consistent with `push_message`.
pub(crate) fn rendered_message_line(
    content: &ContentPack,
    key: &str,
    replacements: &[(&str, &str)],
) -> Option<NarrativeLine> {
    let text = content.render_message(key, replacements)?;
    if text.trim().is_empty() {
        return None;
    }
    Some(match content.message_voice(key) {
        PackMessageVoice::System => NarrativeLine::system(text),
        PackMessageVoice::Handler => match handler_speaker_name(content) {
            Some(name) => NarrativeLine::channel_with_speaker(name, None, text),
            None => NarrativeLine::channel(text),
        },
        PackMessageVoice::Speaker => {
            let speaker_id = content
                .message_speaker(key)
                .or_else(|| content.actor("loudspeaker_klaxon").map(|a| a.id.as_str()))
                .unwrap_or("speaker");
            let speaker_name = content
                .actor(speaker_id)
                .map(|a| a.name.clone())
                .unwrap_or_else(|| speaker_id.to_string());
            let target_name = content.message_target(key).map(|target_id| {
                content
                    .actor(target_id)
                    .map(|a| a.name.clone())
                    .unwrap_or_else(|| target_id.to_string())
            });
            NarrativeLine::speech(speaker_name, target_name, text)
        }
        PackMessageVoice::Narration => NarrativeLine::narration(text),
    })
}

/// Push an already-rendered pack message, honoring its per-key voice:
/// handler-voiced messages become handler-attributed comms; everything else
/// stays world narration.
pub(crate) fn push_rendered_message(
    lines: &mut NarrativeLines,
    content: &ContentPack,
    text: String,
    voice: PackMessageVoice,
) {
    match voice {
        PackMessageVoice::System => lines.system(text),
        PackMessageVoice::Handler => match handler_speaker_name(content) {
            Some(name) => lines.channel_with_speaker(name, None, text),
            None => lines.channel(text),
        },
        PackMessageVoice::Speaker => {
            let speaker_name = content
                .actor("loudspeaker_klaxon")
                .map(|a| a.name.clone())
                .unwrap_or_else(|| "Loudspeaker Klaxon".to_string());
            lines.speech(speaker_name, None, text);
        }
        PackMessageVoice::Narration => lines.narration(text),
    }
}

/// Render and push a pack-authored message, honoring its per-key voice. Skips
/// keys the pack does not define and empty overrides (the authored
/// suppression signal).
pub(crate) fn push_message(
    lines: &mut NarrativeLines,
    content: &ContentPack,
    key: &str,
    replacements: &[(&str, &str)],
) {
    if let Some(line) = rendered_message_line(content, key, replacements) {
        lines.0.push(line);
    }
}
