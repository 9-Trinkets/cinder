use super::super::context::ReduceCtx;
use crate::content::types::{ContentPack, PackMessage};
use crate::engine::commands::{player_command_help_text, player_command_suggestions};
use crate::engine::narrative::{
    NarrativeLine, NarrativeLineKind, NarrativeLines, normalize_utterance,
};
use crate::engine::reducer::observation::render_story_text;
use crate::engine::state::{WorldState, display_actor_name};

pub(crate) fn handle_narrative_line(ctx: &mut ReduceCtx<'_>, text: &str) {
    ctx.lines.narration(text);
}

pub(crate) fn handle_authored_message(ctx: &mut ReduceCtx<'_>, message: &PackMessage) {
    let rendered = render_story_text(message.text(), ctx.state);
    push_pack_message(ctx.lines, ctx.content, Some(ctx.state), message, rendered);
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

/// Resolve the speaker for a pack's default comms channel (`feedback_channel_id`),
/// used when a `channel` `PackMessage` does not specify an explicit `speaker`.
pub(crate) fn handler_speaker_name(content: &ContentPack) -> Option<String> {
    let channel = content.channel(&content.settings.feedback_channel_id)?;
    let speaker_id = channel
        .participants
        .iter()
        .find(|participant| !content.is_player_actor(participant))?;
    content.actor(speaker_id).map(|actor| actor.name.clone())
}

fn resolve_actor_label(
    content: &ContentPack,
    state: Option<&WorldState>,
    actor_ref: &str,
) -> String {
    if let Some(actor) = content.actor(actor_ref) {
        return match state {
            Some(state) => display_actor_name(state, actor),
            None => actor.name.clone(),
        };
    }
    actor_ref.to_string()
}

/// Single universal renderer from a pack-authored [`PackMessage`] (with its
/// already template-expanded `rendered_text`) into typed [`NarrativeLine`]s.
///
/// Honors runtime actor renames when `state` is provided, normalizes outer
/// quotes and accidental speaker prefixes on speech/channel/note lines, and
/// splits plain narration on `\n\n` without heuristic speaker guessing.
pub(crate) fn render_pack_message(
    content: &ContentPack,
    state: Option<&WorldState>,
    message: &PackMessage,
    rendered_text: String,
) -> Vec<NarrativeLine> {
    if rendered_text.trim().is_empty() {
        return Vec::new();
    }
    match message.kind() {
        NarrativeLineKind::Narration => {
            let mut out = NarrativeLines::default();
            out.narration(rendered_text);
            out.0
        }
        NarrativeLineKind::System => vec![NarrativeLine::system(rendered_text)],
        NarrativeLineKind::Heading => vec![NarrativeLine::heading(rendered_text)],
        NarrativeLineKind::Error => vec![NarrativeLine::error(rendered_text)],
        NarrativeLineKind::Player => vec![NarrativeLine::player(rendered_text)],
        NarrativeLineKind::Note => {
            let header = message.speaker().map(str::to_string);
            let cleaned = normalize_utterance(&rendered_text, None);
            vec![NarrativeLine::note(header, cleaned)]
        }
        NarrativeLineKind::Channel => {
            let speaker_name = message
                .speaker()
                .map(|id| resolve_actor_label(content, state, id))
                .or_else(|| handler_speaker_name(content));
            let target_name = message
                .target()
                .map(|id| resolve_actor_label(content, state, id));
            let cleaned = normalize_utterance(&rendered_text, speaker_name.as_deref());
            match speaker_name {
                Some(name) => vec![NarrativeLine::channel_with_speaker(
                    name,
                    target_name,
                    cleaned,
                )],
                None => vec![NarrativeLine::channel(cleaned)],
            }
        }
        NarrativeLineKind::Speech => {
            let speaker_name = message
                .speaker()
                .map(|id| resolve_actor_label(content, state, id))
                .unwrap_or_else(|| "Speaker".to_string());
            let target_name = message
                .target()
                .map(|id| resolve_actor_label(content, state, id));
            let cleaned = normalize_utterance(&rendered_text, Some(&speaker_name));
            vec![NarrativeLine::speech(speaker_name, target_name, cleaned)]
        }
    }
}

/// Renders and appends a [`PackMessage`] into `lines`.
pub(crate) fn push_pack_message(
    lines: &mut NarrativeLines,
    content: &ContentPack,
    state: Option<&WorldState>,
    message: &PackMessage,
    rendered_text: String,
) {
    lines.extend_lines(render_pack_message(content, state, message, rendered_text));
}

/// Render a pack message key into styled lines, honoring the key's declared
/// [`PackMessage`] kind, speaker, and target. Skips unknown keys and empty
/// overrides (the authored suppression signal).
pub(crate) fn rendered_message_lines(
    content: &ContentPack,
    state: Option<&WorldState>,
    key: &str,
    replacements: &[(&str, &str)],
) -> Vec<NarrativeLine> {
    let Some(message) = content.pack_message(key) else {
        return Vec::new();
    };
    let rendered = content.render_template(message.text(), replacements);
    render_pack_message(content, state, message, rendered)
}

/// Convenience wrapper for callers that expect a single rendered line from a
/// message key (returns the first rendered line, if any).
pub(crate) fn rendered_message_line(
    content: &ContentPack,
    key: &str,
    replacements: &[(&str, &str)],
) -> Option<NarrativeLine> {
    rendered_message_lines(content, None, key, replacements)
        .into_iter()
        .next()
}

/// Push an already-rendered message string using the styling metadata of `key`
/// (if present in `content.messages`) or plain narration otherwise.
pub(crate) fn push_rendered_key_text(
    lines: &mut NarrativeLines,
    content: &ContentPack,
    state: Option<&WorldState>,
    key: &str,
    rendered_text: String,
) {
    if let Some(message) = content.pack_message(key) {
        push_pack_message(lines, content, state, message, rendered_text);
    } else if !rendered_text.trim().is_empty() {
        lines.narration(rendered_text);
    }
}

/// Render and push a pack-authored message, honoring its declared `PackMessage`
/// styling. Skips unknown keys and empty overrides.
pub(crate) fn push_message(
    lines: &mut NarrativeLines,
    content: &ContentPack,
    key: &str,
    replacements: &[(&str, &str)],
) {
    lines.extend_lines(rendered_message_lines(content, None, key, replacements));
}
