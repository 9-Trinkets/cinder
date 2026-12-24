//! Playback of content-driven scripted conversation sequences.
//!
//! A running sequence surfaces exactly one line per advancing turn. The turn
//! planner appends the next step's events (a narration line, or a message on
//! a declared channel) plus a `ScriptedSequenceStepPlayed` commit event; the
//! reducer advances the playhead. Playback is strictly deterministic — the
//! same state always emits the same next line — so the opening exchange and
//! any beat-triggered exchange are replayable from the event log.

use crate::content::types::{
    AdvanceEffect, ContentPack, LOCAL_CHANNEL_ID, MessagingChannel, ScriptedLine, ScriptedSequence,
};
use crate::engine::events::{TimestampedWorldEvent, WorldEvent};
use crate::engine::messaging::ChannelAudience;
use crate::engine::narrative::NarrativeLines;
use crate::engine::reducer::apply_events;
use crate::engine::state::{WorldState, display_actor_name};

/// Emits the content events for the next step of every running scripted
/// sequence, followed by each sequence's playhead-commit event. Reads only; the
/// reducer commits playheads via the returned events.
pub(crate) fn advance_scripted_sequences(
    content: &ContentPack,
    state: &WorldState,
) -> Vec<WorldEvent> {
    advance_scripted_sequences_for(content, state, None)
}

/// Like [`advance_scripted_sequences`], optionally restricted to sequence IDs
/// that were already running before the current turn's command resolved.
pub(crate) fn advance_scripted_sequences_for(
    content: &ContentPack,
    state: &WorldState,
    allowed_ids: Option<&[String]>,
) -> Vec<WorldEvent> {
    let mut events = Vec::new();
    for (sequence_id, playhead) in &state.scripted_sequences {
        if let Some(allowed) = allowed_ids
            && !allowed.iter().any(|id| id == sequence_id)
        {
            continue;
        }
        if !playhead.running || playhead.finished {
            continue;
        }
        let Some(sequence) = content.sequence(sequence_id) else {
            eprintln!("[cinder] running scripted sequence '{sequence_id}' missing from content");
            events.push(progress_event(sequence_id, playhead.next_step, true));
            continue;
        };
        if !sequence_gates_hold(content, sequence, state) {
            continue;
        }
        let Some(next_step) = sequence.steps.get(playhead.next_step) else {
            events.push(progress_event(sequence_id, playhead.next_step, true));
            continue;
        };
        let delivered = match next_step {
            ScriptedLine::Narrate { line } => {
                events.push(WorldEvent::NarrativeLine { text: line.clone() });
                true
            }
            ScriptedLine::Channel {
                channel_id,
                speaker_id,
                recipient_id,
                line,
            } => deliver_channel_step(
                content,
                state,
                channel_id,
                speaker_id,
                recipient_id.as_deref(),
                line,
                &mut events,
            ),
        };
        if !delivered {
            continue;
        }
        let next_index = playhead.next_step + 1;
        let finished = next_index >= sequence.steps.len();
        if finished {
            events.extend(completion_effect_events(sequence));
        }
        events.push(progress_event(sequence_id, next_index, finished));
    }
    events
}

/// Plays every currently deliverable queued step without advancing world time.
/// This is used for session-opening exchanges, which must appear as part of
/// the introduction rather than waiting behind unrelated player commands.
pub(crate) fn drain_scripted_sequences(
    content: &ContentPack,
    state: &mut WorldState,
) -> NarrativeLines {
    let mut lines = NarrativeLines::default();
    loop {
        let events = advance_scripted_sequences(content, state);
        if events.is_empty() {
            break;
        }
        let timestamped = events
            .into_iter()
            .map(TimestampedWorldEvent::now)
            .collect::<Vec<_>>();
        lines
            .0
            .extend(apply_events(state, content, &timestamped).lines.0);
    }
    lines
}

fn sequence_gates_hold(
    content: &ContentPack,
    sequence: &ScriptedSequence,
    state: &WorldState,
) -> bool {
    crate::engine::conditions::all_hold(
        &sequence.when,
        &crate::engine::conditions::ConditionContext::new(content, state, &state.current_room_id),
    )
}

fn deliver_channel_step(
    content: &ContentPack,
    state: &WorldState,
    channel_id: &str,
    speaker_id: &str,
    recipient_id: Option<&str>,
    line: &str,
    events: &mut Vec<WorldEvent>,
) -> bool {
    let channel = if channel_id == LOCAL_CHANNEL_ID {
        MessagingChannel::local()
    } else {
        let Some(channel) = content.channel(channel_id) else {
            eprintln!("[cinder] scripted sequence channel '{channel_id}' missing from content");
            return false;
        };
        channel.clone()
    };
    if !channel.is_available(content, state) {
        return false;
    }
    let room_id = if channel_id == LOCAL_CHANNEL_ID {
        let Some(speaker) = content.actor(speaker_id) else {
            return false;
        };
        Some(
            state
                .actor_room_id(speaker_id, &speaker.room_id)
                .to_string(),
        )
    } else {
        None
    };
    let audience = match recipient_id {
        Some(recipient_id) => {
            let Some(recipient) = content.actor(recipient_id) else {
                return false;
            };
            ChannelAudience::Targeted {
                recipient_id: recipient_id.to_string(),
                recipient_name: display_actor_name(state, recipient),
            }
        }
        None => ChannelAudience::Broadcast,
    };
    let message = channel.deliver(
        content,
        state,
        speaker_id,
        audience,
        line.to_string(),
        room_id.as_deref(),
    );
    if message.delivery.recipients.is_empty()
        || recipient_id.is_some_and(|recipient| {
            !message
                .delivery
                .recipients
                .iter()
                .any(|actor_id| actor_id == recipient)
        })
    {
        return false;
    }
    events.push(WorldEvent::ChannelMessage { message });
    true
}

fn completion_effect_events(sequence: &ScriptedSequence) -> Vec<WorldEvent> {
    sequence
        .completion_effects
        .iter()
        .flat_map(|effect| match effect {
            AdvanceEffect::AdjustActorStat {
                actor_id,
                stat,
                delta,
            } => vec![WorldEvent::ActorStatAdjusted {
                actor_id: actor_id.clone(),
                stat: stat.clone(),
                delta: *delta,
            }],
            AdvanceEffect::AdjustPairStat {
                participant_a_id,
                participant_b_id,
                stat,
                delta,
            } => vec![WorldEvent::PairStatAdjusted {
                participant_a_id: participant_a_id.clone(),
                participant_b_id: participant_b_id.clone(),
                stat: stat.clone(),
                delta: *delta,
            }],
            AdvanceEffect::SetStoryVar { key, value } => vec![WorldEvent::StoryVarSet {
                key: key.clone(),
                value: value.clone(),
            }],
            AdvanceEffect::GrantItem { .. }
            | AdvanceEffect::RemoveItem { .. }
            | AdvanceEffect::AwardXp { .. }
            | AdvanceEffect::SetFollowsPlayer { .. }
            | AdvanceEffect::SetPartyOrder { .. }
            | AdvanceEffect::QueueSequence { .. }
            | AdvanceEffect::SetFeatureState { .. }
            | AdvanceEffect::AdjustFeatureIntegrity { .. }
            | AdvanceEffect::SetFeatureItems { .. }
            | AdvanceEffect::ConsumeItem { .. }
            | AdvanceEffect::RunHook { .. }
            | AdvanceEffect::EmitSignal { .. }
            | AdvanceEffect::ActivateStage { .. }
            | AdvanceEffect::ResolveSurvivorRewards { .. } => {
                vec![WorldEvent::StageEffectApplied {
                    effect: effect.clone(),
                }]
            }
        })
        .collect()
}

fn progress_event(sequence_id: &str, next_step: usize, finished: bool) -> WorldEvent {
    WorldEvent::ScriptedSequenceStepPlayed {
        sequence_id: sequence_id.to_string(),
        next_step,
        finished,
    }
}

#[cfg(test)]
#[path = "scripted_tests.rs"]
mod tests;
