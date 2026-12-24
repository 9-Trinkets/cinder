use crate::content::types::{ContentPack, ItemHazardDefinition};
use crate::engine::narrative::NarrativeLines;
use crate::engine::reducer::perception::RoomPerception;
use crate::engine::state::WorldState;

fn format_direction_phrase(raw: &str) -> String {
    let lower = raw.trim().to_ascii_lowercase();
    match lower.as_str() {
        "up" => "above".to_string(),
        "down" => "below".to_string(),
        _ if lower.starts_with("the ") => lower,
        _ => format!("the {lower}"),
    }
}

pub(super) fn maybe_emit_ambient_cue(
    state: &mut WorldState,
    content: &ContentPack,
    item_id: &str,
    hazard: &ItemHazardDefinition,
    actor_name: &str,
    is_boss: bool,
    room_id: &str,
    perception: &RoomPerception<'_>,
    lines: &mut NarrativeLines,
) {
    let Some(prefix) = hazard.cue_prefix.as_deref() else {
        return;
    };
    let kill_key = format!("{room_id}::{item_id}::kill");
    if state.hazard_cues_reported.get(&kill_key) == Some(&state.clock.turn_number) {
        return;
    }
    let report_key = if is_boss {
        format!("{room_id}::{item_id}::boss")
    } else {
        format!("{room_id}::{item_id}")
    };
    if state.hazard_cues_reported.get(&report_key) == Some(&state.clock.turn_number) {
        return;
    }

    let suffix = match (perception.is_adjacent, is_boss) {
        (true, true) => "adjacent_boss",
        (true, false) => "adjacent",
        (false, true) => "distant_boss",
        (false, false) => "distant",
    };
    let cue = render_spatial_cue(
        content,
        prefix,
        suffix,
        item_id,
        Some(actor_name),
        perception,
    );
    if let Some(line) = cue {
        lines.narration(line);
        state
            .hazard_cues_reported
            .insert(report_key, state.clock.turn_number);
    }
}

pub(super) fn maybe_emit_offscreen_kill_cue(
    state: &mut WorldState,
    content: &ContentPack,
    item_id: &str,
    hazard: &ItemHazardDefinition,
    room_id: &str,
    perception: &RoomPerception<'_>,
    lines: &mut NarrativeLines,
) {
    let Some(prefix) = hazard.cue_prefix.as_deref() else {
        return;
    };
    let kill_key = format!("{room_id}::{item_id}::kill");
    if state.hazard_cues_reported.get(&kill_key) == Some(&state.clock.turn_number) {
        return;
    }

    let suffix = if perception.is_adjacent {
        "adjacent_kill"
    } else {
        "distant_kill"
    };
    if let Some(line) = render_spatial_cue(content, prefix, suffix, item_id, None, perception) {
        lines.narration(line);
        state
            .hazard_cues_reported
            .insert(kill_key, state.clock.turn_number);
        state
            .hazard_cues_reported
            .insert(format!("{room_id}::{item_id}"), state.clock.turn_number);
    }
}

pub(super) fn render_offscreen_depleted_cue(
    content: &ContentPack,
    item_id: &str,
    hazard: &ItemHazardDefinition,
    perception: &RoomPerception<'_>,
) -> Option<String> {
    let prefix = hazard.cue_prefix.as_deref()?;
    let suffix = if perception.is_adjacent {
        "adjacent_depleted"
    } else {
        "distant_depleted"
    };
    render_spatial_cue(content, prefix, suffix, item_id, None, perception)
}

fn render_spatial_cue(
    content: &ContentPack,
    prefix: &str,
    suffix: &str,
    item_id: &str,
    actor_name: Option<&str>,
    perception: &RoomPerception<'_>,
) -> Option<String> {
    let item_label = content.item_label(item_id);
    if perception.is_adjacent {
        if let Some(direction_raw) = perception.exit_direction {
            let direction = format_direction_phrase(direction_raw);
            let mut vars = vec![
                ("direction", direction.as_str()),
                ("room", perception.room_title),
                ("item", item_label),
            ];
            if let Some(actor) = actor_name {
                vars.push(("actor", actor));
            }
            if let Some(line) = content.render_message(&format!("{prefix}_{suffix}"), &vars) {
                return Some(line);
            }
        }
        let mut vars = vec![("room", perception.room_title), ("item", item_label)];
        if let Some(actor) = actor_name {
            vars.push(("actor", actor));
        }
        return content.render_message(&format!("{prefix}_{suffix}_no_exit"), &vars);
    }

    let mut vars = vec![("room", perception.room_title), ("item", item_label)];
    if let Some(actor) = actor_name {
        vars.push(("actor", actor));
    }
    content.render_message(&format!("{prefix}_{suffix}"), &vars)
}
