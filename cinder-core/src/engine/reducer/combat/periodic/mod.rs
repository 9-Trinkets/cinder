mod cues;

use crate::content::types::{
    ContentPack, ItemStorageTarget, PeriodicActorEffect, PeriodicActorEffectDefinition,
};
use crate::engine::narrative::NarrativeLines;
use crate::engine::state::{GamePhase, WorldState};

use super::super::context::ReduceCtx;
use super::{actor_display_name, defeat_actor, defeat_player_if_dead};
use cues::{
    maybe_emit_ambient_cue, maybe_emit_offscreen_kill_cue, render_adjacent_depleted_cue,
    render_distant_depleted_cue,
};

pub(in crate::engine::reducer) fn handle_periodic_actor_effect_applied(
    ctx: &mut ReduceCtx<'_>,
    actor_id: &str,
    effect_id: &str,
) {
    let state = &mut *ctx.state;
    let content = ctx.content;
    let lines = &mut *ctx.lines;
    let Some(definition) = content
        .settings
        .periodic_actor_effects
        .iter()
        .find(|definition| definition.id == effect_id)
    else {
        return;
    };
    if state.phase != GamePhase::Active
        || !crate::engine::actor_tick::periodic_effect_target_matches(
            content,
            state,
            actor_id,
            definition.targets,
        )
    {
        return;
    }
    let room_id = state.actor_current_room_id(content, actor_id).to_string();
    if !state.has_item_in_storage(
        &definition.trigger.room_item,
        ItemStorageTarget::CurrentRoom,
        &room_id,
    ) {
        return;
    }
    let actual_amount = resolve_periodic_damage_amount(state, content, definition);
    if actual_amount <= 0 {
        return;
    }
    let health_stat_id = &content.settings.combat.health_stat_id;
    if let Err(error) = state.adjust_actor_stat(content, actor_id, health_stat_id, -actual_amount) {
        eprintln!("[cinder] periodic effect stat error ({effect_id}, {actor_id}): {error}");
        return;
    }
    let player_id = &content.settings.combat.player_actor_id;
    if let Some(skill_id) = definition.skill_id.as_deref()
        && definition.sp_reward > 0
        && state.actor_has_skill(player_id, skill_id)
    {
        crate::engine::reducer::award_actor_skill_sp(
            state,
            content,
            player_id,
            skill_id,
            definition.sp_reward,
            lines,
        );
    }
    let remaining = state.actor_stat(actor_id, health_stat_id);
    let actor_name = actor_display_name(state, content, actor_id);
    let is_current_room = room_id == state.current_room_id;
    let is_adjacent = !is_current_room
        && content
            .adjacent_room_ids(&state.current_room_id)
            .iter()
            .any(|r| r == &room_id);
    let room_title = content
        .room(&room_id)
        .map(|r| r.title.as_str())
        .unwrap_or(&room_id);
    let exit_direction = is_adjacent
        .then(|| resolve_exit_direction(content, &state.current_room_id, &room_id))
        .flatten();

    narrate_periodic_effect_hit(
        state,
        content,
        definition,
        PeriodicHitContext {
            actor_id,
            actor_name: &actor_name,
            effect_id,
            damage: actual_amount,
            remaining,
            room_id: &room_id,
            room_title,
            exit_direction,
            is_current_room,
            is_adjacent,
        },
        lines,
    );

    if remaining <= 0 {
        handle_periodic_actor_defeat(
            state,
            content,
            definition,
            actor_id,
            &room_id,
            room_title,
            exit_direction,
            is_current_room,
            is_adjacent,
            lines,
        );
    }

    handle_trigger_depletion(
        state,
        content,
        definition,
        &room_id,
        room_title,
        exit_direction,
        is_current_room,
        is_adjacent,
        lines,
    );
}

struct PeriodicHitContext<'a> {
    actor_id: &'a str,
    actor_name: &'a str,
    effect_id: &'a str,
    damage: i32,
    remaining: i32,
    room_id: &'a str,
    room_title: &'a str,
    exit_direction: Option<&'a str>,
    is_current_room: bool,
    is_adjacent: bool,
}

fn resolve_periodic_damage_amount(
    state: &WorldState,
    content: &ContentPack,
    definition: &PeriodicActorEffectDefinition,
) -> i32 {
    let PeriodicActorEffect::Damage { amount } = &definition.effect;
    let player_id = &content.settings.combat.player_actor_id;
    if let Some(skill_id) = definition.skill_id.as_deref()
        && state.actor_has_skill(player_id, skill_id)
    {
        let level = state.actor_skill_level(player_id, skill_id);
        let param = definition.damage_param.as_deref().unwrap_or("damage");
        if let Some(scaled) = content
            .skill(skill_id)
            .and_then(|s| s.param_value(param, level))
        {
            return scaled as i32;
        }
    }
    *amount
}

fn narrate_periodic_effect_hit(
    state: &mut WorldState,
    content: &ContentPack,
    definition: &PeriodicActorEffectDefinition,
    hit: PeriodicHitContext<'_>,
    lines: &mut NarrativeLines,
) {
    if hit.is_current_room {
        let damage = hit.damage.to_string();
        let remaining = hit.remaining.to_string();
        if let Some(line) = content.render_message(
            &definition.message,
            &[
                ("actor", hit.actor_name),
                ("damage", damage.as_str()),
                ("remaining", remaining.as_str()),
                ("effect_id", hit.effect_id),
                ("room", hit.room_title),
            ],
        ) {
            lines.narration(line);
        }
    } else if hit.remaining > 0 {
        maybe_emit_ambient_cue(
            state,
            content,
            definition,
            hit.actor_name,
            hit.room_id,
            hit.room_title,
            hit.exit_direction,
            hit.is_adjacent,
            is_boss_actor(content, hit.actor_id),
            lines,
        );
    }
}

#[allow(clippy::too_many_arguments)]
fn handle_periodic_actor_defeat(
    state: &mut WorldState,
    content: &ContentPack,
    definition: &PeriodicActorEffectDefinition,
    actor_id: &str,
    room_id: &str,
    room_title: &str,
    exit_direction: Option<&str>,
    is_current_room: bool,
    is_adjacent: bool,
    lines: &mut NarrativeLines,
) {
    if actor_id == content.settings.combat.player_actor_id {
        defeat_player_if_dead(state, content, lines);
    } else {
        defeat_actor(state, content, actor_id, room_id, lines);
    }
    if !is_current_room {
        maybe_emit_offscreen_kill_cue(
            state,
            content,
            definition,
            room_id,
            room_title,
            exit_direction,
            is_adjacent,
            lines,
        );
    }
}

fn is_boss_actor(content: &ContentPack, actor_id: &str) -> bool {
    content
        .actor(actor_id)
        .is_some_and(|a| a.tags.iter().any(|t| t == "boss"))
}

fn resolve_exit_direction<'a>(
    content: &'a ContentPack,
    from_room_id: &str,
    to_room_id: &str,
) -> Option<&'a str> {
    content
        .room(from_room_id)?
        .exits
        .iter()
        .find(|e| e.room_id == to_room_id)
        .map(|e| e.label.as_str())
}

#[allow(clippy::too_many_arguments)]
fn handle_trigger_depletion(
    state: &mut WorldState,
    content: &ContentPack,
    definition: &PeriodicActorEffectDefinition,
    room_id: &str,
    room_title: &str,
    exit_direction: Option<&str>,
    is_current_room: bool,
    is_adjacent: bool,
    lines: &mut NarrativeLines,
) {
    let Some(base_max) = definition.trigger.max_activations else {
        return;
    };
    let player_id = &content.settings.combat.player_actor_id;
    let max_activations = definition
        .skill_id
        .as_deref()
        .filter(|skill_id| state.actor_has_skill(player_id, skill_id))
        .and_then(|skill_id| {
            let level = state.actor_skill_level(player_id, skill_id);
            let param = definition.charges_param.as_deref().unwrap_or("charges");
            content
                .skill(skill_id)
                .and_then(|s| s.param_value(param, level))
                .map(|c| c as u32)
        })
        .unwrap_or(base_max);
    let key = format!("{room_id}::{}", definition.trigger.room_item);
    let remaining_charges = state
        .inventory
        .room_item_charges
        .get(&key)
        .copied()
        .unwrap_or(max_activations);
    if remaining_charges <= 1 {
        state.remove_items_from_room(room_id, &definition.trigger.room_item);
        if is_current_room {
            if let Some(deplete_key) = definition.trigger.deplete_message.as_deref() {
                let item_label = content.item_label(&definition.trigger.room_item);
                if let Some(line) = content.render_message(
                    deplete_key,
                    &[
                        ("item", item_label),
                        ("item_id", &definition.trigger.room_item),
                        ("room", room_title),
                    ],
                ) {
                    lines.narration(line);
                }
            }
        } else if is_adjacent {
            if let Some(line) =
                render_adjacent_depleted_cue(content, definition, exit_direction, room_title)
            {
                lines.narration(line);
            }
        } else if let Some(line) = render_distant_depleted_cue(content, definition, room_title) {
            lines.narration(line);
        }
    } else {
        state
            .inventory
            .room_item_charges
            .insert(key, remaining_charges - 1);
    }
}
