use super::collect_canonical_facts;
use super::notes::{
    build_current_beat_notes, build_setting_notes, current_objective_beat_notes,
    describe_player_appearance, viewer_participant_id,
};
use crate::content::types::{ActorCapability, ActorDefinition, ContentPack};
use crate::engine::dialogue::DialogueRequest;
use crate::engine::hooks::{actor_state_notes, pair_state_note};
use crate::engine::shop::{available_shop_listings, currency_settings};
use crate::engine::state::{
    ConversationMemoryLine, WorldState, display_actor_name, resolved_actor_prompt_context,
};

pub(crate) fn build_grounded_dialogue_request(
    content: &ContentPack,
    state: &WorldState,
    actor_id: &str,
    current_room_id: &str,
    other_person_message: Option<String>,
) -> Result<DialogueRequest, String> {
    let other_person_id = viewer_participant_id(content);
    let other_person_name = content.player_dialogue_name();
    let actor = content
        .actor(actor_id)
        .ok_or_else(|| format!("missing actor '{actor_id}'"))?;
    let memory_actor_id = content.actor_memory_id(actor_id);
    let room = content
        .room(current_room_id)
        .ok_or_else(|| format!("missing room '{current_room_id}'"))?;
    let recent_memory = recent_exchange_memory(
        state,
        memory_actor_id,
        &other_person_id,
        other_person_message.as_deref(),
    );
    let current_time_note = content.render_template(
        &content.system_text.prompt_time_note,
        &[("current_time", state.current_time_label().as_str())],
    );
    let mut setting_notes = build_setting_notes(content, state, actor, room, &current_time_note);
    if let Some(appearance_note) = describe_player_appearance(content, state) {
        setting_notes.push(appearance_note);
    }
    let objective_notes = current_objective_beat_notes(content, state, Some(actor_id));
    let current_beat_notes = build_current_beat_notes(
        content,
        room,
        &other_person_id,
        other_person_name,
        other_person_message.as_deref(),
        &objective_notes,
    );
    let canonical_facts = collect_canonical_facts(content, state, other_person_message.as_deref());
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
    if let Some(note) = merchant_inventory_note(content, state, actor) {
        response_notes.push(note);
    }
    let mut subtext_notes = prompt_context.subtext_notes.clone();
    subtext_notes.extend(content.opening.prompt_context.subtext_notes.clone());
    if let Some(note) = pair_state_note(
        content,
        state,
        actor_id,
        &other_person_id,
        other_person_name,
    ) {
        subtext_notes.push(note);
    }
    subtext_notes.extend(actor_state_notes(content, state, actor_id));
    subtext_notes.extend(
        state
            .generated_world
            .chronicle
            .grounding_notes_for_actor(memory_actor_id, &actor.capabilities),
    );
    subtext_notes
        .extend(crate::engine::dungeon::quests::quest_grounding_notes_for_actor(state, actor));
    Ok(DialogueRequest {
        actor_id: actor.id.clone(),
        actor_name,
        current_room_id: current_room_id.to_string(),
        other_person_id: other_person_id.clone(),
        other_person_name: other_person_name.to_string(),
        locale: content.locale.clone(),
        system_text: content.system_text.clone(),
        character_notes: prompt_context.character_notes,
        setting_notes,
        canonical_facts,
        current_beat_notes,
        subtext_notes,
        behavior_examples: prompt_context.behavior_examples,
        response_notes,
        other_person_message,
        recent_memory_summary: state
            .conversation_summary(memory_actor_id, &other_person_id)
            .map(str::to_string),
        recent_memory,
        include_conversation_summary_section: true,
        include_latest_line_section: true,
    })
}

fn merchant_inventory_note(
    content: &ContentPack,
    state: &WorldState,
    actor: &ActorDefinition,
) -> Option<String> {
    if !actor.has_capability(ActorCapability::Merchant) {
        return None;
    }
    let listings = available_shop_listings(content, state, actor);
    if listings.is_empty() {
        return None;
    }
    let currency_label = currency_settings(content).map(|currency| currency.label.as_str());
    let inventory = listings
        .into_iter()
        .map(|(_, item, price)| {
            let price = currency_label.map_or_else(
                || price.to_string(),
                |currency| format!("{price} {currency}"),
            );
            format!(
                "{}: {} Asking price: {price}.",
                item.label, item.description
            )
        })
        .collect::<Vec<_>>()
        .join(" ");
    Some(format!(
        "Your current shop inventory is exactly: {inventory} Treat this list as authoritative and current. You may describe, recommend, compare, and quote these wares in conversation, but do not claim that other items are currently for sale."
    ))
}

fn recent_exchange_memory(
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
