use crate::content::types::{ActorDefinition, ContentPack, RoomDefinition};
use crate::engine::state::{WorldState, display_actor_name, render_dynamic_story_text};

pub(crate) fn viewer_participant_id(content: &ContentPack) -> String {
    format!("viewer:{}", content.opening.id)
}

pub(crate) fn natural_join(items: &[&str]) -> String {
    match items {
        [] => String::new(),
        [only] => (*only).to_string(),
        [first, second] => format!("{first} and {second}"),
        _ => {
            let mut parts = items[..items.len() - 1].join(", ");
            parts.push_str(", and ");
            parts.push_str(items[items.len() - 1]);
            parts
        }
    }
}

pub(crate) fn render_story_text(template: &str, state: &WorldState) -> String {
    render_dynamic_story_text(template, state)
}

pub(crate) fn current_objective_beat_notes(
    content: &ContentPack,
    state: &WorldState,
    actor_id: Option<&str>,
) -> Vec<String> {
    state
        .active_objective_stage_ids
        .iter()
        .filter_map(|stage_id| {
            content
                .beats
                .stages
                .iter()
                .find(|stage| stage.id == *stage_id)
        })
        .filter(|stage| {
            if stage.target_actor_story_var.is_empty() {
                return true;
            }
            let Some(actor_id) = actor_id else {
                return true;
            };
            state
                .story_vars
                .get(&stage.target_actor_story_var)
                .map(|ids| ids.split(',').any(|id| id.trim() == actor_id))
                .unwrap_or(false)
        })
        .map(|stage| render_story_text(&stage.beat_note, state))
        .filter(|note| !note.is_empty())
        .collect()
}

pub(crate) fn build_setting_notes(
    content: &ContentPack,
    state: &WorldState,
    actor: &ActorDefinition,
    room: &RoomDefinition,
    current_time_note: &str,
) -> Vec<String> {
    let mut notes = Vec::new();
    notes.push(content.render_template(
        &content.system_text.prompt_current_room_note,
        &[("room_title", room.title.as_str())],
    ));
    notes.push(current_time_note.to_string());
    notes.extend(content.opening.prompt_context.setting_notes.iter().cloned());
    notes.push(room.summary.clone());

    if !room.features.is_empty() {
        let features = room
            .features
            .iter()
            .map(|feature| feature.label.as_str())
            .collect::<Vec<_>>();
        let features = natural_join(&features);
        notes.push(content.render_template(
            &content.system_text.prompt_visible_features_note,
            &[("features", features.as_str())],
        ));
    }

    let other_people = content
        .actors
        .iter()
        .filter(|other| {
            state.actor_is_in_room(content, &other.id, &room.id) && other.id != actor.id
        })
        .map(|other| {
            if content.is_player_actor(&other.id)
                && content.settings.player_dialogue_label.is_some()
            {
                content.player_dialogue_name().to_string()
            } else {
                display_actor_name(state, other)
            }
        })
        .collect::<Vec<_>>();
    if !other_people.is_empty() {
        let people_refs = other_people.iter().map(String::as_str).collect::<Vec<_>>();
        let people = natural_join(&people_refs);
        notes.push(content.render_template(
            &content.system_text.prompt_people_here_note,
            &[("people", people.as_str())],
        ));
    }

    let exits = room
        .exits
        .iter()
        .map(|exit| exit.label.as_str())
        .collect::<Vec<_>>();
    if !exits.is_empty() {
        let exits = exits.join(", ");
        notes.push(content.render_template(
            &content.system_text.prompt_exits_note,
            &[("exits", exits.as_str())],
        ));
    }
    notes.extend(
        state
            .actor_recent_observation_notes(&actor.id)
            .iter()
            .cloned(),
    );
    notes
}

/// Builds a purely visual, first-impression appearance note for the player
/// actor from their authored `appearance` and any visibly equipped gear.
pub(crate) fn describe_player_appearance(
    content: &ContentPack,
    state: &WorldState,
) -> Option<String> {
    let player = content.actor(&content.settings.combat.player_actor_id)?;
    let base = player
        .appearance
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())?;
    let equipped_labels: Vec<&str> = content
        .settings
        .equipment_slots
        .iter()
        .filter_map(|slot| state.inventory.equipment.get(slot))
        .filter_map(|item_id| content.item(item_id).map(|item| item.label.as_str()))
        .collect();
    if equipped_labels.is_empty() {
        Some(format!(
            "What you see of {}: {base}",
            content.player_dialogue_name()
        ))
    } else {
        let gear = natural_join(&equipped_labels);
        Some(format!(
            "What you see of {}: {base} Visibly equipped with {gear}.",
            content.player_dialogue_name()
        ))
    }
}

pub(crate) fn build_current_beat_notes(
    content: &ContentPack,
    room: &RoomDefinition,
    other_person_id: &str,
    other_person_name: &str,
    player_message: Option<&str>,
    objective_notes: &[String],
) -> Vec<String> {
    let mut notes = Vec::new();
    if player_message.is_some() {
        notes.push(content.render_template(
            &content.system_text.prompt_current_speaker_note,
            &[
                ("other_person_name", other_person_name),
                ("room_title", room.title.as_str()),
            ],
        ));
    } else if other_person_id != viewer_participant_id(content) {
        notes.push(content.render_template(
            &content.system_text.prompt_shared_room_note,
            &[
                ("other_person_name", other_person_name),
                ("room_title", room.title.as_str()),
            ],
        ));
    }
    notes.extend(objective_notes.iter().cloned());
    let referenced_features = collect_referenced_features(room, player_message);
    if !referenced_features.is_empty() {
        let features = referenced_features
            .iter()
            .map(String::as_str)
            .collect::<Vec<_>>();
        let features = natural_join(&features);
        notes.push(content.render_template(
            &content.system_text.prompt_latest_words_note,
            &[("features", features.as_str())],
        ));
    }
    notes
}

fn collect_referenced_features(room: &RoomDefinition, player_message: Option<&str>) -> Vec<String> {
    let Some(message) = player_message else {
        return Vec::new();
    };
    let lower = message.to_ascii_lowercase();
    room.features
        .iter()
        .filter(|feature| {
            lower.contains(&feature.label.to_ascii_lowercase())
                || lower.contains(&feature.id.to_ascii_lowercase())
                || feature
                    .aliases
                    .iter()
                    .any(|alias| lower.contains(&alias.to_ascii_lowercase()))
        })
        .map(|feature| feature.label.clone())
        .collect()
}
