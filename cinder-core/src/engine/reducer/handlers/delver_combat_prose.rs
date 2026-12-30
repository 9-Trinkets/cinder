use crate::content::types::ContentPack;
use crate::engine::narrative::NarrativeLines;
use crate::engine::reducer::combat::actor_display_name;
use crate::engine::state::WorldState;

#[allow(clippy::too_many_arguments)]
pub(super) fn narrate_npc_hit(
    content: &ContentPack,
    state: &WorldState,
    lines: &mut NarrativeLines,
    actor_name: &str,
    target_id: &str,
    target_name: &str,
    damage: i32,
    skill_label: Option<&str>,
) {
    let health_stat = &content.settings.combat.health_stat_id;
    let target_max_hp = state.effective_actor_stat_maximum(content, target_id, health_stat);
    let impact =
        crate::engine::combat_prose::describe_damage_impact(content, damage, target_max_hp);
    let line = match skill_label {
        Some(skill) => content
            .render_message(
                "combat.npc_skill_hit",
                &[
                    ("actor", actor_name),
                    ("target", target_name),
                    ("skill", skill),
                    ("impact", impact.as_str()),
                ],
            )
            .unwrap_or_else(|| {
                format!("{actor_name} unleashes {skill} on {target_name}, landing {impact}!")
            }),
        None => content
            .render_message(
                "combat.npc_attack_hit",
                &[
                    ("actor", actor_name),
                    ("target", target_name),
                    ("impact", impact.as_str()),
                ],
            )
            .unwrap_or_else(|| format!("{actor_name} strikes {target_name}, landing {impact}!")),
    };
    lines.narration(line);
}

pub(super) fn narrate_npc_no_effect(
    content: &ContentPack,
    lines: &mut NarrativeLines,
    actor_name: &str,
    target_name: &str,
    kind: &str,
) {
    let line = content
        .render_message(
            "combat.npc_no_effect",
            &[
                ("actor", actor_name),
                ("target", target_name),
                ("kind", kind),
            ],
        )
        .unwrap_or_else(|| {
            format!("{actor_name}'s {kind} strike glances harmlessly off {target_name}!")
        });
    lines.narration(line);
}

pub(super) fn narrate_npc_heal(
    content: &ContentPack,
    state: &WorldState,
    lines: &mut NarrativeLines,
    actor_id: &str,
    target_id: &str,
    skill_label: &str,
    restored: i32,
) {
    let health_stat = &content.settings.combat.health_stat_id;
    let actor_name = actor_display_name(state, content, actor_id);
    let max_hp = state.effective_actor_stat_maximum(content, target_id, health_stat);
    let recovery = crate::engine::combat_prose::describe_heal_magnitude(content, restored, max_hp);
    let line = if target_id == actor_id {
        content
            .render_message(
                "combat.npc_skill_heal",
                &[
                    ("actor", actor_name.as_str()),
                    ("skill", skill_label),
                    ("recovery", recovery.as_str()),
                ],
            )
            .unwrap_or_else(|| format!("{actor_name} weaves {skill_label}, {recovery}."))
    } else if content.is_player_actor(target_id) {
        content
            .render_message(
                "combat.npc_skill_heal_player",
                &[
                    ("actor", actor_name.as_str()),
                    ("skill", skill_label),
                    ("recovery", recovery.as_str()),
                ],
            )
            .unwrap_or_else(|| format!("{actor_name} weaves {skill_label} over you, {recovery}."))
    } else {
        let target_name = actor_display_name(state, content, target_id);
        content
            .render_message(
                "combat.npc_skill_heal_ally",
                &[
                    ("actor", actor_name.as_str()),
                    ("target", target_name.as_str()),
                    ("skill", skill_label),
                    ("recovery", recovery.as_str()),
                ],
            )
            .unwrap_or_else(|| {
                format!("{actor_name} weaves {skill_label} over {target_name}, {recovery}.")
            })
    };
    lines.narration(line);
}

pub(super) fn emit_distant_skirmish_cue(
    content: &ContentPack,
    state: &WorldState,
    skirmish_room_id: &str,
    lines: &mut NarrativeLines,
) {
    if skirmish_room_id == state.current_room_id {
        return;
    }
    let Some(player_room) = content.room(&state.current_room_id) else {
        return;
    };
    let Some(exit) = player_room.exits.iter().find(|exit| {
        exit.room_id == skirmish_room_id
            && content.exit_is_open(state, &state.current_room_id, exit)
    }) else {
        return;
    };
    let direction = exit.label.trim().to_ascii_lowercase();
    let room_title = content
        .room(skirmish_room_id)
        .map(|room| room.title.as_str())
        .unwrap_or(skirmish_room_id);
    let line = content
        .render_message(
            "combat.distant_skirmish",
            &[("direction", direction.as_str()), ("room", room_title)],
        )
        .unwrap_or_else(|| format!("The clash of steel echoes from the {direction}."));
    if !lines.0.iter().any(|existing| existing.text == line) {
        lines.narration(line);
    }
}
