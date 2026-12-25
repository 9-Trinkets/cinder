use crate::content::types::ContentPack;
use crate::engine::dialogue::{
    CommsDispatchRequest, DialogueGenerator, TransitionCommentaryRequest, sanitize_comms_dispatch,
};
use crate::engine::narrative::{
    NarrativeLine, NarrativeLines, PendingCommentaryUpgrade, normalize_utterance,
};
use crate::engine::reducer::handler_speaker_name;
use crate::engine::state::{TransitionSummary, WorldState, resolved_actor_prompt_context};

pub(crate) fn run_pending_commentary_upgrades(
    content: &ContentPack,
    dialogue: &dyn DialogueGenerator,
    state: &mut WorldState,
    lines: &mut NarrativeLines,
) {
    let flagged: Vec<(usize, PendingCommentaryUpgrade)> = lines
        .0
        .iter()
        .enumerate()
        .filter_map(|(index, line)| {
            line.pending_commentary_upgrade
                .clone()
                .map(|marker| (index, marker))
        })
        .collect();
    if flagged.is_empty() {
        return;
    }

    // Cutoff from prior transitions to isolate the completed area's transcript slice
    let last_cutoff = state
        .transition_summaries
        .values()
        .map(|summary| summary.transcript_line_count)
        .max()
        .unwrap_or(0);

    let mut shift = 0usize;
    for (base_index, marker) in flagged {
        let index = base_index + shift;
        let from_room_id = &marker.from_room_id;
        let to_room_id = &marker.to_room_id;
        let fallback_text = &marker.fallback_text;

        let completed_area_map = content.map_for_room(from_room_id);
        let completed_area_name = completed_area_map
            .map(|m| m.label.clone())
            .or_else(|| content.room(from_room_id).map(|r| r.title.clone()))
            .unwrap_or_else(|| from_room_id.clone());
        let completed_area_id = completed_area_map
            .map(|m| m.id.clone())
            .unwrap_or_else(|| from_room_id.clone());

        let destination_area_name = content
            .map_for_room(to_room_id)
            .map(|m| m.label.clone())
            .or_else(|| content.room(to_room_id).map(|r| r.title.clone()))
            .unwrap_or_else(|| to_room_id.clone());

        let transcript_start = last_cutoff.min(state.transcript.len());
        let recent_transcript = state.transcript[transcript_start..]
            .iter()
            .filter(|line| !line.trim().is_empty())
            .rev()
            .take(50)
            .cloned()
            .collect::<Vec<_>>()
            .into_iter()
            .rev()
            .collect();

        // Summaries from previous transitions (chronologically)
        let mut prev_summaries_vec: Vec<_> = state.transition_summaries.values().cloned().collect();
        prev_summaries_vec.sort_by_key(|s| s.completed_turn);
        let previous_area_summaries = prev_summaries_vec
            .into_iter()
            .map(|s| {
                format!(
                    "- {} (Turn {}): {}",
                    s.area_name, s.completed_turn, s.summary_text
                )
            })
            .collect();

        // Party following the player at the transition
        let mut party_members = Vec::new();
        let player_id = &content.settings.combat.player_actor_id;
        if !player_id.is_empty()
            && let Some(player) = content.actor(player_id)
        {
            party_members.push(player.name.clone());
        }
        for (actor_id, rel) in &state.relations.relationships {
            if rel.follows_player {
                let name = content
                    .actor(actor_id)
                    .map(|a| a.name.clone())
                    .unwrap_or_else(|| actor_id.clone());
                if !party_members.contains(&name) {
                    party_members.push(name);
                }
            }
        }

        let request = TransitionCommentaryRequest {
            locale: content.locale.clone(),
            system_text: content.system_text.clone(),
            destination_area_name,
            destination_room_id: to_room_id.clone(),
            completed_area_name: completed_area_name.clone(),
            recent_transcript,
            fallback_text: fallback_text.clone(),
            previous_area_summaries,
            party_members: party_members.clone(),
        };

        let handler_name = handler_speaker_name(content);
        let commentary_summary = apply_commentary_upgrade(
            dialogue,
            &request,
            &fallback_text,
            handler_name.as_deref(),
            lines,
            index,
            &mut shift,
        );

        // Record the completed area's transition milestone if not already present
        if !state.transition_summaries.contains_key(&completed_area_id) {
            let summary_prose = commentary_summary.unwrap_or_else(|| fallback_text.clone());
            let current_turn_lines_count =
                lines.0.iter().filter(|l| !l.text.trim().is_empty()).count();
            let transcript_cutoff = state.transcript.len() + current_turn_lines_count;

            state.transition_summaries.insert(
                completed_area_id.clone(),
                TransitionSummary {
                    area_id: completed_area_id,
                    area_name: completed_area_name,
                    completed_turn: state.clock.turn_number,
                    summary_text: summary_prose,
                    party_at_transition: party_members,
                    transcript_line_count: transcript_cutoff,
                },
            );
        }
    }
}

fn apply_commentary_upgrade(
    dialogue: &dyn DialogueGenerator,
    request: &TransitionCommentaryRequest,
    fallback_text: &str,
    handler_name: Option<&str>,
    lines: &mut NarrativeLines,
    index: usize,
    shift: &mut usize,
) -> Option<String> {
    let commentary_lines = dialogue.generate_transition_commentary(request).ok()?;
    let valid_lines: Vec<String> = commentary_lines
        .into_iter()
        .map(|l| normalize_utterance(&l, handler_name))
        .filter(|l| !l.is_empty())
        .collect();
    if valid_lines.is_empty() || (valid_lines.len() == 1 && valid_lines[0] == fallback_text.trim())
    {
        return None;
    }

    lines.0[index].text = valid_lines[0].clone();
    if let Some(name) = handler_name {
        lines.0[index].speaker = Some(name.to_string());
    }

    let mut insert_at = index + 1;
    for extra_line in valid_lines.iter().skip(1) {
        let extra = match handler_name {
            Some(name) => NarrativeLine::channel_with_speaker(name, None, extra_line),
            None => NarrativeLine::channel(extra_line),
        };
        lines.0.insert(insert_at, extra);
        insert_at += 1;
    }
    *shift += valid_lines.len().saturating_sub(1);
    Some(valid_lines[0].clone())
}

pub(crate) fn run_pending_comms_upgrades(
    content: &ContentPack,
    dialogue: &dyn DialogueGenerator,
    state: &WorldState,
    lines: &mut NarrativeLines,
) {
    for line in &mut lines.0 {
        if let Some(upgrade) = line.pending_comms_upgrade.take() {
            let prompt_ctx = content
                .actor(&upgrade.reporter_id)
                .map(|actor| resolved_actor_prompt_context(content, state, actor));
            let character_notes = prompt_ctx
                .as_ref()
                .map(|p| p.character_notes.clone())
                .unwrap_or_else(|| {
                    vec![format!(
                        "You are {}, an allied companion reporting from {}.",
                        upgrade.reporter_name, upgrade.room_name
                    )]
                });
            let response_notes = vec![
                "Speak succinctly and tactically over the comms radio. Keep your report to 1-2 short sentences in your character's voice.".to_string(),
            ];
            let subtext_notes = prompt_ctx
                .as_ref()
                .map(|p| p.subtext_notes.clone())
                .unwrap_or_default();

            let request = CommsDispatchRequest {
                locale: content.locale.clone(),
                system_text: content.system_text.clone(),
                reporter_id: upgrade.reporter_id.clone(),
                reporter_name: upgrade.reporter_name.clone(),
                room_id: upgrade.room_id.clone(),
                room_name: upgrade.room_name.clone(),
                milestone: upgrade.milestone,
                fallback_text: upgrade.fallback_text.clone(),
                enemies_remaining: upgrade.enemies_remaining,
                ally_names: upgrade.ally_names.clone(),
                character_notes,
                response_notes,
                subtext_notes,
            };

            if let Ok(generated) = dialogue.generate_comms_dispatch(&request) {
                let sanitized = sanitize_comms_dispatch(&generated, &upgrade.reporter_name);
                let content_text = if sanitized.is_empty() {
                    upgrade.fallback_text.as_str()
                } else {
                    sanitized.as_str()
                };
                line.speaker = Some(upgrade.reporter_name);
                line.text = content_text.to_string();
            }
        }
    }
}
