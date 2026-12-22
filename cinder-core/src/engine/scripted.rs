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
mod tests {
    use super::*;
    use crate::content::types::{ChannelKind, ChannelPrivacy};
    use crate::engine::events::TimestampedWorldEvent;
    use crate::engine::reducer::apply_events;
    use crate::engine::test_fixtures::load_test_pack_with_files;

    const SETTINGS: &str = r#"{
      "combat": { "player_actor_id": "blair" },
      "channels": [{
        "id": "comms",
        "kind": "direct",
        "privacy": "private",
        "participants": ["blair", "casey"]
      }]
    }"#;

    const OPENING: &str = r#"{
      "id": "opening",
      "title": "Test Opening",
      "start_room_id": "lounge",
      "start_time_minutes": 1080,
      "intro_text": "Intro",
      "opening_sequence_id": "opening-call",
      "help_text": "Help"
    }"#;

    const SEQUENCES: &str = r#"{
      "sequences": [{
        "id": "opening-call",
        "when": ["comms_ready=true"],
        "steps": [
          {
            "voice": "channel",
            "channel_id": "comms",
            "speaker_id": "blair",
            "recipient_id": "casey",
            "line": "Who are you?"
          },
          {
            "voice": "narrate",
            "line": "Static answers before the voice does."
          },
          {
            "voice": "channel",
            "channel_id": "comms",
            "speaker_id": "casey",
            "recipient_id": "blair",
            "line": "Your assigned handler."
          }
        ],
        "completion_effects": [
          {
            "kind": "adjust_actor_stat",
            "actor_id": "blair",
            "stat": "confidence",
            "delta": 2
          },
          {
            "kind": "adjust_pair_stat",
            "participant_a_id": "blair",
            "participant_b_id": "casey",
            "stat": "connection",
            "delta": 1
          },
          {
            "kind": "set_story_var",
            "key": "opening_call_complete",
            "value": "true"
          }
        ]
      }]
    }"#;

    fn scripted_pack() -> ContentPack {
        let mut content = load_test_pack_with_files(&[
            ("settings.json", SETTINGS),
            ("locales/en/opening.json", OPENING),
            ("locales/en/sequences.json", SEQUENCES),
        ]);
        content.presentation.presentation_text.actor_speech = "{actor_name}: {text}".to_string();
        content.presentation.presentation_text.actor_targeted_speech =
            "{actor_name} (to {target_name}): {text}".to_string();
        content
    }

    fn apply_world_events(state: &mut WorldState, content: &ContentPack, events: &[WorldEvent]) {
        let timestamped = events
            .iter()
            .cloned()
            .map(|event| TimestampedWorldEvent {
                timestamp_ms: 0,
                event,
            })
            .collect::<Vec<_>>();
        apply_events(state, content, &timestamped);
    }

    #[test]
    fn gates_pause_without_consuming_the_next_step() {
        let content = scripted_pack();
        let mut state = WorldState::new(&content);

        assert!(advance_scripted_sequences(&content, &state).is_empty());
        assert_eq!(
            state
                .scripted_sequence_playhead("opening-call")
                .unwrap()
                .next_step,
            0
        );

        state.story_vars.set_unchecked("comms_ready", "true");
        let events = advance_scripted_sequences(&content, &state);
        let WorldEvent::ChannelMessage { message } = &events[0] else {
            panic!("expected the player's authored channel line");
        };
        assert_eq!(message.speaker_id, "blair");
        assert_eq!(message.delivery.recipients, ["casey"]);
        assert_eq!(message.text, "Who are you?");
    }

    #[test]
    fn playback_preserves_order_and_applies_completion_effects_once() {
        let content = scripted_pack();
        let mut state = WorldState::new(&content);
        state.story_vars.set_unchecked("comms_ready", "true");
        let initial_confidence = state.actor_stat("blair", "confidence");
        let initial_connection = state.pair_stat("blair", "casey", "connection");

        let first = advance_scripted_sequences(&content, &state);
        assert_eq!(first.len(), 2);
        apply_world_events(&mut state, &content, &first);

        let second = advance_scripted_sequences(&content, &state);
        assert!(matches!(
            &second[0],
            WorldEvent::NarrativeLine { text }
                if text == "Static answers before the voice does."
        ));
        apply_world_events(&mut state, &content, &second);

        let third = advance_scripted_sequences(&content, &state);
        let WorldEvent::ChannelMessage { message } = &third[0] else {
            panic!("expected handler channel line");
        };
        assert_eq!(message.speaker_id, "casey");
        assert_eq!(message.delivery.recipients, ["blair"]);
        assert_eq!(third.len(), 5);
        apply_world_events(&mut state, &content, &third);

        assert_eq!(
            state.actor_stat("blair", "confidence"),
            initial_confidence + 2
        );
        assert_eq!(
            state.pair_stat("blair", "casey", "connection"),
            initial_connection + 1
        );
        assert_eq!(state.story_vars.get("opening_call_complete"), Some("true"));
        assert!(advance_scripted_sequences(&content, &state).is_empty());
    }

    #[test]
    fn draining_plays_the_opening_exchange_without_advancing_time() {
        let content = scripted_pack();
        let mut state = WorldState::new(&content);
        state.story_vars.set_unchecked("comms_ready", "true");
        let starting_turn = state.clock.turn_number;
        let starting_time = state.clock.current_time_minutes;

        let lines = drain_scripted_sequences(&content, &mut state);

        assert_eq!(lines.len(), 3);
        assert_eq!(
            lines[0].kind,
            crate::engine::narrative::NarrativeLineKind::Channel
        );
        assert_eq!(lines[0].speaker.as_deref(), Some("Blair"));
        assert_eq!(lines[0].target.as_deref(), Some("Casey"));
        assert_eq!(lines[0].text, "Who are you?");
        assert_eq!(
            lines[1].kind,
            crate::engine::narrative::NarrativeLineKind::Narration
        );
        assert_eq!(lines[1].text, "Static answers before the voice does.");
        assert_eq!(
            lines[2].kind,
            crate::engine::narrative::NarrativeLineKind::Channel
        );
        assert_eq!(lines[2].speaker.as_deref(), Some("Casey"));
        assert_eq!(lines[2].target.as_deref(), Some("Blair"));
        assert_eq!(lines[2].text, "Your assigned handler.");
        assert_eq!(state.clock.turn_number, starting_turn);
        assert_eq!(state.clock.current_time_minutes, starting_time);
        assert!(
            state
                .scripted_sequence_playhead("opening-call")
                .unwrap()
                .finished
        );
    }

    #[test]
    fn unavailable_channels_pause_instead_of_losing_lines() {
        let mut content = scripted_pack();
        content.sequences.sequences[0].when.clear();
        content.settings.channels[0].when = vec![crate::content::types::Condition::StoryVarIs {
            name: "channel_open".to_string(),
            value: "true".to_string(),
        }];
        let mut state = WorldState::new(&content);

        assert!(advance_scripted_sequences(&content, &state).is_empty());
        assert_eq!(
            state
                .scripted_sequence_playhead("opening-call")
                .unwrap()
                .next_step,
            0
        );

        state.story_vars.set_unchecked("channel_open", "true");
        assert!(!advance_scripted_sequences(&content, &state).is_empty());
    }

    #[test]
    fn local_scripted_lines_require_the_recipient_to_share_the_room() {
        let mut content = scripted_pack();
        content.sequences.sequences[0].when.clear();
        content.sequences.sequences[0].steps = vec![ScriptedLine::Channel {
            channel_id: LOCAL_CHANNEL_ID.to_string(),
            speaker_id: "blair".to_string(),
            recipient_id: Some("casey".to_string()),
            line: "Stay close.".to_string(),
        }];
        content.settings.channels = vec![MessagingChannel {
            id: "unused".to_string(),
            kind: ChannelKind::Direct,
            privacy: ChannelPrivacy::Private,
            when: Vec::new(),
            participants: vec!["blair".to_string(), "casey".to_string()],
            label: None,
        }];
        let mut state = WorldState::new(&content);
        state
            .actors
            .actor_room_overrides
            .insert("casey".to_string(), "kitchen".to_string());

        assert!(advance_scripted_sequences(&content, &state).is_empty());
        state
            .actors
            .actor_room_overrides
            .insert("casey".to_string(), "lounge".to_string());
        assert!(!advance_scripted_sequences(&content, &state).is_empty());
    }
}
