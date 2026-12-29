//! Realizes transient spontaneous NPC reactions queued by reducer effects
//! (such as a revived delver waking up on the altar stone) through the
//! grounded dialogue generator so every character speaks in their own voice
//! with full memory of prior conversations and repeat rescues.

use crate::content::types::ContentPack;
use crate::engine::dialogue::DialogueGenerator;
use crate::engine::dialogue_grounding::{build_grounded_dialogue_request, extract_gift_tags};
use crate::engine::events::{TimestampedWorldEvent, WorldEvent};
use crate::engine::messaging::ChannelMessage;
use crate::engine::narrative::NarrativeLines;
use crate::engine::reducer::apply_events;
use crate::engine::state::WorldState;

pub(super) fn run_pending_actor_reactions(
    content: &ContentPack,
    dialogue: &dyn DialogueGenerator,
    state: &mut WorldState,
    lines: &mut NarrativeLines,
) {
    let reactions = std::mem::take(&mut state.pending_actor_reactions);
    if reactions.is_empty() {
        return;
    }
    let viewer_id = format!("viewer:{}", content.opening.id);
    for reaction in reactions {
        let Ok(mut request) = build_grounded_dialogue_request(
            content,
            state,
            &reaction.actor_id,
            &reaction.room_id,
            None,
        ) else {
            continue;
        };
        request.current_beat_notes.push(reaction.situation_note);
        let Ok(raw_text) = dialogue.generate(&request) else {
            continue;
        };
        let (clean_text, _gift_tags) = extract_gift_tags(&raw_text);
        let trimmed = clean_text.trim();
        if trimmed.is_empty() {
            continue;
        }
        let event = WorldEvent::ChannelMessage {
            message: ChannelMessage::targeted(
                (&request.actor_id, &request.actor_name),
                (&viewer_id, &content.opening.title),
                trimmed,
                &reaction.room_id,
                None,
            ),
        };
        let reduced = apply_events(state, content, &[TimestampedWorldEvent::now(event)]);
        lines.extend_lines(reduced.lines.0);
    }
}
