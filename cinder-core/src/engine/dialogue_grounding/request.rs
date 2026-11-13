use super::notes::{
    build_current_beat_notes, build_setting_notes, current_stage_and_objective_notes,
    viewer_participant_id,
};
use crate::content::types::ContentPack;
use crate::engine::dialogue::DialogueRequest;
use crate::engine::hooks::{actor_state_notes, pair_state_note};
use crate::engine::state::{
    ConversationMemoryKind, ConversationMemoryLine, WorldState, display_actor_name,
    resolved_actor_prompt_context,
};

const ROOM_RECENT_MEMORY_LIMIT: usize = 8;

pub(crate) fn build_grounded_dialogue_request(
    content: &ContentPack,
    state: &WorldState,
    actor_id: &str,
    current_room_id: &str,
    other_person_message: Option<String>,
) -> Result<DialogueRequest, String> {
    build_grounded_dialogue_request_for_exchange(
        content,
        state,
        actor_id,
        current_room_id,
        &viewer_participant_id(content),
        &content.opening.title,
        other_person_message,
    )
}

pub(crate) fn build_grounded_dialogue_request_for_exchange(
    content: &ContentPack,
    state: &WorldState,
    actor_id: &str,
    current_room_id: &str,
    other_person_id: &str,
    other_person_name: &str,
    other_person_message: Option<String>,
) -> Result<DialogueRequest, String> {
    let actor = content
        .actor(actor_id)
        .ok_or_else(|| format!("missing actor '{actor_id}'"))?;
    let room = content
        .room(current_room_id)
        .ok_or_else(|| format!("missing room '{current_room_id}'"))?;
    let recent_memory = recent_exchange_memory(
        state,
        actor_id,
        other_person_id,
        other_person_message.as_deref(),
    );
    let current_time_note = content.render_template(
        &content.system_text.prompt_time_note,
        &[("current_time", state.current_time_label().as_str())],
    );
    let setting_notes = build_setting_notes(content, state, actor, room, &current_time_note);
    let objective_notes = current_stage_and_objective_notes(content, state, actor_id);
    let current_beat_notes = build_current_beat_notes(
        content,
        room,
        other_person_id,
        other_person_name,
        other_person_message.as_deref(),
        &objective_notes,
    );
    let prompt_context = resolved_actor_prompt_context(content, state, actor);
    let actor_name = display_actor_name(state, actor);
    let mut response_notes = prompt_context.response_notes.clone();
    response_notes.push(content.render_template(
        &content.system_text.prompt_address_other_person_note,
        &[("other_person_name", other_person_name)],
    ));
    let actor_items: Vec<(String, u32)> = state
        .actor_inventory(actor_id)
        .into_iter()
        .filter(|(_, count)| *count > 0)
        .collect();
    if !actor_items.is_empty() {
        let items_str = actor_items
            .iter()
            .map(|(item_id, count)| {
                let label = content
                    .item(item_id)
                    .map(|i| i.label.as_str())
                    .unwrap_or(item_id.as_str());
                if *count > 1 {
                    format!("{label} (id: '{item_id}', qty: {count})")
                } else {
                    format!("{label} (id: '{item_id}')")
                }
            })
            .collect::<Vec<_>>()
            .join(", ");
        response_notes.push(format!(
            "You are carrying: {items_str}. If you choose to give an item to {other_person_name} as part of your response, append '[GIVE: <item_id>]' (e.g. '[GIVE: date-flatbread]') to your speech. Only give items you are currently carrying."
        ));
    }
    let mut subtext_notes = prompt_context.subtext_notes.clone();
    if other_person_id == viewer_participant_id(content) {
        subtext_notes.extend(content.opening.prompt_context.subtext_notes.clone());
    }
    if let Some(note) =
        pair_state_note(content, state, actor_id, other_person_id, other_person_name)
    {
        subtext_notes.push(note);
    }
    subtext_notes.extend(actor_state_notes(content, state, actor_id));
    Ok(DialogueRequest {
        actor_id: actor.id.clone(),
        actor_name,
        current_room_id: current_room_id.to_string(),
        other_person_id: other_person_id.to_string(),
        other_person_name: other_person_name.to_string(),
        locale: content.locale.clone(),
        system_text: content.system_text.clone(),
        character_notes: prompt_context.character_notes,
        setting_notes,
        current_beat_notes,
        subtext_notes,
        behavior_examples: prompt_context.behavior_examples,
        response_notes,
        other_person_message,
        recent_memory_summary: state
            .conversation_summary(actor_id, other_person_id)
            .map(str::to_string),
        recent_memory,
        include_conversation_summary_section: true,
        include_latest_line_section: true,
    })
}

pub(crate) fn recent_room_memory(
    content: &ContentPack,
    state: &WorldState,
    actor_id: &str,
    current_room_id: &str,
) -> Vec<ConversationMemoryLine> {
    let mut room_memory_lines = content
        .actors
        .iter()
        .filter(|other_actor| {
            other_actor.id != actor_id
                && state.actor_is_in_room(content, &other_actor.id, current_room_id)
        })
        .flat_map(|other_actor| state.conversation_history(actor_id, &other_actor.id).iter())
        .cloned()
        .collect::<Vec<_>>();
    room_memory_lines.sort_by_key(|line| (line.event_sequence, line.turn_number));
    if room_memory_lines.len() > ROOM_RECENT_MEMORY_LIMIT {
        room_memory_lines.drain(..room_memory_lines.len() - ROOM_RECENT_MEMORY_LIMIT);
    }
    room_memory_lines
}

pub(crate) fn build_grounded_dialogue_request_for_room(
    content: &ContentPack,
    state: &WorldState,
    actor_id: &str,
    current_room_id: &str,
    audience_label: &str,
) -> Result<DialogueRequest, String> {
    let actor = content
        .actor(actor_id)
        .ok_or_else(|| format!("missing actor '{actor_id}'"))?;
    let room = content
        .room(current_room_id)
        .ok_or_else(|| format!("missing room '{current_room_id}'"))?;
    let current_time_note = content.render_template(
        &content.system_text.prompt_time_note,
        &[("current_time", state.current_time_label().as_str())],
    );
    let setting_notes = build_setting_notes(content, state, actor, room, &current_time_note);
    let current_beat_notes = current_stage_and_objective_notes(content, state, actor_id);
    let prompt_context = resolved_actor_prompt_context(content, state, actor);
    let actor_name = display_actor_name(state, actor);
    let mut response_notes = prompt_context.response_notes.clone();
    response_notes.push(content.render_template(
        &content.system_text.prompt_address_other_person_note,
        &[("other_person_name", audience_label)],
    ));
    let mut subtext_notes = prompt_context.subtext_notes.clone();
    subtext_notes.extend(actor_state_notes(content, state, actor_id));
    Ok(DialogueRequest {
        actor_id: actor.id.clone(),
        actor_name,
        current_room_id: current_room_id.to_string(),
        other_person_id: format!("room:{current_room_id}"),
        other_person_name: audience_label.to_string(),
        locale: content.locale.clone(),
        system_text: content.system_text.clone(),
        character_notes: prompt_context.character_notes,
        setting_notes,
        current_beat_notes,
        subtext_notes,
        behavior_examples: prompt_context.behavior_examples,
        response_notes,
        other_person_message: None,
        recent_memory_summary: None,
        recent_memory: recent_room_memory(content, state, actor_id, current_room_id),
        include_conversation_summary_section: false,
        include_latest_line_section: false,
    })
}

pub(crate) fn recent_exchange_memory(
    state: &WorldState,
    actor_id: &str,
    other_person_id: &str,
    other_person_message: Option<&str>,
) -> Vec<ConversationMemoryLine> {
    state
        .conversation_history(actor_id, other_person_id)
        .iter()
        .rev()
        .filter(|line| {
            !other_person_message
                .is_some_and(|message| line.speaker_id == other_person_id && line.text == message)
        })
        .take(6)
        .cloned()
        .collect::<Vec<_>>()
        .into_iter()
        .rev()
        .collect::<Vec<_>>()
}

pub(crate) fn latest_other_person_message(
    state: &WorldState,
    actor_id: &str,
    other_person_id: &str,
) -> Option<String> {
    state
        .conversation_history(actor_id, other_person_id)
        .iter()
        .rev()
        .find(|line| {
            line.speaker_id == other_person_id && line.kind == ConversationMemoryKind::Speech
        })
        .map(|line| line.text.clone())
}
