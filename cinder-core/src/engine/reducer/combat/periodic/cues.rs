use crate::content::types::{ContentPack, PeriodicActorEffectDefinition};
use crate::engine::narrative::NarrativeLines;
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

#[allow(clippy::too_many_arguments)]
pub(super) fn maybe_emit_ambient_cue(
    state: &mut WorldState,
    content: &ContentPack,
    definition: &PeriodicActorEffectDefinition,
    actor_name: &str,
    room_id: &str,
    room_title: &str,
    exit_direction: Option<&str>,
    is_adjacent: bool,
    is_boss: bool,
    lines: &mut NarrativeLines,
) {
    let kill_key = format!("{room_id}::{}::kill", definition.id);
    if state.periodic_effects_reported.get(&kill_key) == Some(&state.clock.turn_number) {
        return;
    }
    let report_key = if is_boss {
        format!("{room_id}::{}::boss", definition.id)
    } else {
        format!("{room_id}::{}", definition.id)
    };
    if state.periodic_effects_reported.get(&report_key) == Some(&state.clock.turn_number) {
        return;
    }

    let cue = if is_adjacent {
        if is_boss {
            render_adjacent_boss_cue(content, definition, actor_name, exit_direction, room_title)
        } else {
            render_adjacent_cue_with_fallback(
                content,
                definition,
                definition.adjacent_message.as_deref(),
                "adjacent",
                exit_direction,
                room_title,
            )
        }
    } else if is_boss {
        render_distant_boss_cue(content, definition, actor_name, room_title)
    } else {
        render_distant_cue_with_default(
            content,
            definition,
            definition.distant_message.as_deref(),
            "distant",
            room_title,
        )
    };

    if let Some(line) = cue {
        lines.narration(line);
        state
            .periodic_effects_reported
            .insert(report_key, state.clock.turn_number);
    }
}

#[allow(clippy::too_many_arguments)]
pub(super) fn maybe_emit_offscreen_kill_cue(
    state: &mut WorldState,
    content: &ContentPack,
    definition: &PeriodicActorEffectDefinition,
    room_id: &str,
    room_title: &str,
    exit_direction: Option<&str>,
    is_adjacent: bool,
    lines: &mut NarrativeLines,
) {
    let kill_key = format!("{room_id}::{}::kill", definition.id);
    if state.periodic_effects_reported.get(&kill_key) == Some(&state.clock.turn_number) {
        return;
    }

    let cue = if is_adjacent {
        render_adjacent_cue_with_fallback(
            content,
            definition,
            definition.adjacent_kill_message.as_deref(),
            "adjacent_kill",
            exit_direction,
            room_title,
        )
    } else {
        render_distant_cue_with_default(
            content,
            definition,
            definition.distant_kill_message.as_deref(),
            "distant_kill",
            room_title,
        )
    };

    if let Some(line) = cue {
        lines.narration(line);
        state
            .periodic_effects_reported
            .insert(kill_key, state.clock.turn_number);
        // Also suppress non-lethal trigger cue for this room this turn
        state.periodic_effects_reported.insert(
            format!("{room_id}::{}", definition.id),
            state.clock.turn_number,
        );
    }
}

pub(super) fn render_adjacent_depleted_cue(
    content: &ContentPack,
    definition: &PeriodicActorEffectDefinition,
    exit_direction: Option<&str>,
    room_title: &str,
) -> Option<String> {
    render_adjacent_cue_with_fallback(
        content,
        definition,
        definition.trigger.deplete_adjacent_message.as_deref(),
        "adjacent_depleted",
        exit_direction,
        room_title,
    )
}

pub(super) fn render_distant_depleted_cue(
    content: &ContentPack,
    definition: &PeriodicActorEffectDefinition,
    room_title: &str,
) -> Option<String> {
    render_distant_cue_with_default(
        content,
        definition,
        definition.trigger.deplete_distant_message.as_deref(),
        "distant_depleted",
        room_title,
    )
}

fn render_adjacent_cue_with_fallback(
    content: &ContentPack,
    definition: &PeriodicActorEffectDefinition,
    explicit_key: Option<&str>,
    default_suffix: &str,
    exit_direction: Option<&str>,
    room_title: &str,
) -> Option<String> {
    let item_label = content.item_label(&definition.trigger.room_item);
    if let Some(direction_raw) = exit_direction {
        let direction = format_direction_phrase(direction_raw);
        let default_key = format!("combat.{}_{default_suffix}", definition.id);
        let key = explicit_key.unwrap_or(&default_key);
        if let Some(line) = content.render_message(
            key,
            &[
                ("direction", direction.as_str()),
                ("room", room_title),
                ("item", item_label),
            ],
        ) {
            return Some(line);
        }
    }
    let fallback_key = format!("combat.{}_{default_suffix}_no_exit", definition.id);
    content.render_message(&fallback_key, &[("room", room_title), ("item", item_label)])
}

fn render_distant_cue_with_default(
    content: &ContentPack,
    definition: &PeriodicActorEffectDefinition,
    explicit_key: Option<&str>,
    default_suffix: &str,
    room_title: &str,
) -> Option<String> {
    let item_label = content.item_label(&definition.trigger.room_item);
    let default_key = format!("combat.{}_{default_suffix}", definition.id);
    let key = explicit_key.unwrap_or(&default_key);
    content.render_message(key, &[("room", room_title), ("item", item_label)])
}

fn render_adjacent_boss_cue(
    content: &ContentPack,
    definition: &PeriodicActorEffectDefinition,
    actor_name: &str,
    exit_direction: Option<&str>,
    room_title: &str,
) -> Option<String> {
    let item_label = content.item_label(&definition.trigger.room_item);
    if let Some(direction_raw) = exit_direction {
        let direction = format_direction_phrase(direction_raw);
        let default_key = format!("combat.{}_adjacent_boss", definition.id);
        let key = definition.boss_message.as_deref().unwrap_or(&default_key);
        if let Some(line) = content.render_message(
            key,
            &[
                ("actor", actor_name),
                ("direction", direction.as_str()),
                ("room", room_title),
                ("item", item_label),
            ],
        ) {
            return Some(line);
        }
    }
    let fallback_key = format!("combat.{}_adjacent_boss_no_exit", definition.id);
    content.render_message(
        &fallback_key,
        &[
            ("actor", actor_name),
            ("room", room_title),
            ("item", item_label),
        ],
    )
}

fn render_distant_boss_cue(
    content: &ContentPack,
    definition: &PeriodicActorEffectDefinition,
    actor_name: &str,
    room_title: &str,
) -> Option<String> {
    let item_label = content.item_label(&definition.trigger.room_item);
    let key = format!("combat.{}_distant_boss", definition.id);
    content.render_message(
        &key,
        &[
            ("actor", actor_name),
            ("room", room_title),
            ("item", item_label),
        ],
    )
}
