//! Merging and normalization helpers for applying [`ChronicleDelta`] updates
//! to [`WorldChronicle`] arcs, factions, and cast.

use super::chronicle::{
    CastUpdate, FactionUpdate, RecurringCharacter, StoryArc, StoryArcUpdate, WorldFaction,
};

pub(super) fn merge_arc(existing: &mut StoryArc, update: &StoryArcUpdate) {
    overwrite_if_non_empty(&mut existing.title, &update.title);
    overwrite_if_non_empty(&mut existing.premise, &update.premise);
    if !existing.is_resolved() {
        if let Some(stage) = trimmed_non_empty(update.stage.as_deref()) {
            existing.stage = normalize_arc_stage(stage).to_string();
        }
        if let Some(tension) = trimmed_non_empty(update.tension.as_deref()) {
            existing.tension = tension.to_string();
        }
    }
    for actor in &update.involved_actors {
        push_unique_bounded(&mut existing.involved_actors, actor, 6, true);
    }
    if let Some(clue) = trimmed_non_empty(update.new_clue.as_deref()) {
        push_unique_bounded(&mut existing.clues, clue, 6, false);
    }
    if let Some(resolution) = trimmed_non_empty(update.resolution.as_deref()) {
        existing.resolution = Some(resolution.to_string());
        existing.stage = "resolved".to_string();
        existing.tension.clear();
    }
}

pub(super) fn new_arc(id: String, update: &StoryArcUpdate) -> StoryArc {
    let clues = trimmed_non_empty(update.new_clue.as_deref())
        .map(|s| vec![s.to_string()])
        .unwrap_or_default();
    let involved_actors = update
        .involved_actors
        .iter()
        .map(|s| s.trim())
        .filter(|s| !s.is_empty())
        .take(6)
        .map(str::to_string)
        .collect();
    let resolution = trimmed_non_empty(update.resolution.as_deref()).map(str::to_string);
    let stage = if resolution.is_some() {
        "resolved".to_string()
    } else {
        update
            .stage
            .as_deref()
            .map(normalize_arc_stage)
            .unwrap_or("foreshadowed")
            .to_string()
    };
    let tension = if stage == "resolved" {
        String::new()
    } else {
        update
            .tension
            .as_deref()
            .map(str::trim)
            .unwrap_or_default()
            .to_string()
    };
    StoryArc {
        title: non_empty(&update.title, &id),
        id,
        premise: update.premise.trim().to_string(),
        stage,
        tension,
        involved_actors,
        clues,
        resolution,
    }
}

pub(super) fn merge_faction(existing: &mut WorldFaction, update: &FactionUpdate) {
    overwrite_if_non_empty(&mut existing.name, &update.name);
    overwrite_if_non_empty(&mut existing.agenda, &update.agenda);
    existing.disposition = (existing.disposition + update.disposition_delta).clamp(-5, 5);
    overwrite_if_non_empty(&mut existing.notes, &update.notes);
}

pub(super) fn merge_cast_member(
    existing: &mut RecurringCharacter,
    floor_number: u32,
    update: &CastUpdate,
) {
    overwrite_if_non_empty(&mut existing.name, &update.name);
    overwrite_if_non_empty(&mut existing.role, &update.role);
    overwrite_if_non_empty(&mut existing.goal, &update.goal);
    if let Some(status) = trimmed_non_empty(update.status.as_deref())
        && !matches!(existing.status.as_str(), "in_party" | "fallen")
    {
        existing.status = status.to_ascii_lowercase();
    }
    if let Some(rel) = trimmed_non_empty(update.relationship.as_deref()) {
        existing.relationship = rel.to_string();
    }
    if let Some(note) = trimmed_non_empty(update.note.as_deref()) {
        push_unique_bounded(&mut existing.persona_notes, note, 4, false);
    }
    existing.last_floor = floor_number;
}

pub(super) fn new_cast_member(
    id: String,
    floor_number: u32,
    update: &CastUpdate,
) -> RecurringCharacter {
    let persona_notes = trimmed_non_empty(update.note.as_deref())
        .map(|s| vec![s.to_string()])
        .unwrap_or_default();
    RecurringCharacter {
        name: non_empty(&update.name, &id),
        id,
        role: non_empty(&update.role, "delver"),
        goal: update.goal.trim().to_string(),
        status: trimmed_non_empty(update.status.as_deref())
            .unwrap_or("delving")
            .to_ascii_lowercase(),
        last_floor: floor_number,
        relationship: trimmed_non_empty(update.relationship.as_deref())
            .unwrap_or("neutral")
            .to_string(),
        profiles: Vec::new(),
        persona_notes,
    }
}

pub(super) fn normalize_id(raw: &str) -> String {
    raw.trim()
        .to_ascii_lowercase()
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '_' })
        .collect::<String>()
        .trim_matches('_')
        .to_string()
}

pub(super) fn non_empty(value: &str, fallback: &str) -> String {
    let trimmed = value.trim();
    if trimmed.is_empty() {
        fallback.to_string()
    } else {
        trimmed.to_string()
    }
}

fn overwrite_if_non_empty(slot: &mut String, incoming: &str) {
    let trimmed = incoming.trim();
    if !trimmed.is_empty() {
        *slot = trimmed.to_string();
    }
}

fn trimmed_non_empty(value: Option<&str>) -> Option<&str> {
    value.map(str::trim).filter(|s| !s.is_empty())
}

fn push_unique_bounded(list: &mut Vec<String>, item: &str, cap: usize, case_insensitive: bool) {
    let trimmed = item.trim();
    if trimmed.is_empty() {
        return;
    }
    let exists = if case_insensitive {
        list.iter().any(|x| x.eq_ignore_ascii_case(trimmed))
    } else {
        list.iter().any(|x| x == trimmed)
    };
    if !exists {
        list.push(trimmed.to_string());
        if list.len() > cap {
            list.remove(0);
        }
    }
}

fn normalize_arc_stage(raw: &str) -> &'static str {
    match raw.trim().to_ascii_lowercase().as_str() {
        "investigated" => "investigated",
        "escalated" => "escalated",
        "climax" => "climax",
        "resolved" => "resolved",
        _ => "foreshadowed",
    }
}
