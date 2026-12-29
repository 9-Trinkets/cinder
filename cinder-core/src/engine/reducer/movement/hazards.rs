use super::hazard_cues::{
    maybe_emit_ambient_cue, maybe_emit_offscreen_kill_cue, render_offscreen_depleted_cue,
};
use crate::content::types::{
    ContentPack, HazardTriggerMode, ItemDefinition, ItemHazardDefinition, ItemStorageTarget,
};
use crate::engine::narrative::NarrativeLines;
use crate::engine::reducer::beat_advance::advance_objective_for_signal;
use crate::engine::reducer::combat::{actor_display_name, defeat_actor, defeat_player_if_dead};
use crate::engine::reducer::context::ReduceCtx;
use crate::engine::reducer::perception::{RoomPerception, perceive_room};
use crate::engine::state::{GamePhase, WorldState, room_item_key};

/// Deploys a hazard item from player inventory into the current room.
pub(crate) fn deploy_hazard_item(
    state: &mut WorldState,
    content: &ContentPack,
    item: &ItemDefinition,
    hazard: &ItemHazardDefinition,
    lines: &mut NarrativeLines,
) {
    let current_room_id = state.current_room_id.clone();
    let room_title = content
        .room(&current_room_id)
        .map(|r| r.title.as_str())
        .unwrap_or(&current_room_id);

    if let Some(arm_msg) = &hazard.arm_message {
        lines.narration(content.render_message_or_template(
            arm_msg,
            &[("item", &item.label), ("room_title", room_title)],
        ));
    }

    state.add_item_to_storage(&item.id, ItemStorageTarget::CurrentRoom, &current_room_id);
    if hazard.trigger == HazardTriggerMode::OnEnter
        && !state
            .living_hostiles_in_room(content, &current_room_id)
            .is_empty()
    {
        trigger_room_defenses(state, content, None, &current_room_id, lines);
    }

    lines.extend_lines(advance_objective_for_signal(
        state,
        content,
        &format!("item_used:{}", item.id),
    ));
    lines.extend_lines(advance_objective_for_signal(
        state,
        content,
        &format!("item_used_kind:{}", item.kind.as_str()),
    ));
}

/// Triggers any `on_enter` hazard items lying in `room_id` when an actor enters
/// (or immediately after deployment when matching actors are already present).
pub(crate) fn trigger_room_defenses(
    state: &mut WorldState,
    content: &ContentPack,
    triggering_actor_id: Option<&str>,
    room_id: &str,
    lines: &mut NarrativeLines,
) {
    for (item_id, count) in state.loose_room_items(room_id) {
        if count == 0 {
            continue;
        }
        let Some(hazard) = content
            .item(&item_id)
            .and_then(|i| i.hazard.as_ref())
            .filter(|h| h.trigger == HazardTriggerMode::OnEnter)
        else {
            continue;
        };
        if let Some(actor_id) = triggering_actor_id
            && !crate::engine::actor_tick::hazard_target_matches(
                content,
                state,
                actor_id,
                hazard.targets,
            )
        {
            continue;
        }
        trigger_on_enter_hazard(
            state,
            content,
            &item_id,
            hazard,
            triggering_actor_id,
            room_id,
            lines,
        );
    }
}

/// Resolves a `WorldEvent::RoomHazardTriggered` event for an `on_tick` room
/// hazard item (such as a drain sigil) affecting `actor_id`.
pub(crate) fn handle_room_hazard_triggered(ctx: &mut ReduceCtx<'_>, actor_id: &str, item_id: &str) {
    let state = &mut *ctx.state;
    let content = ctx.content;
    let lines = &mut *ctx.lines;
    let Some(hazard) = content
        .item(item_id)
        .and_then(|item| item.hazard.as_ref())
        .filter(|h| h.trigger == HazardTriggerMode::OnTick)
    else {
        return;
    };
    if state.phase != GamePhase::Active
        || !crate::engine::actor_tick::hazard_target_matches(
            content,
            state,
            actor_id,
            hazard.targets,
        )
    {
        return;
    }
    let room_id = state.actor_current_room_id(content, actor_id).to_string();
    if !state.has_item_in_storage(item_id, ItemStorageTarget::CurrentRoom, &room_id) {
        return;
    }
    let damage = resolve_hazard_damage(state, content, hazard);
    if damage <= 0 {
        return;
    }
    let health_stat = &content.settings.combat.health_stat_id;
    let target_stat = hazard.stat.as_deref().unwrap_or(health_stat.as_str());
    if !content.stats.actor.contains_key(target_stat) {
        return;
    }
    if target_stat != health_stat && state.effective_actor_stat(content, actor_id, target_stat) <= 0
    {
        return;
    }
    if let Err(error) = state.adjust_actor_stat(content, actor_id, target_stat, -damage) {
        eprintln!("[cinder] room hazard stat error ({item_id}, {actor_id}): {error}");
        return;
    }
    award_hazard_sp(state, content, hazard, lines);

    let remaining = state.effective_actor_stat(content, actor_id, target_stat);
    let actor_name = actor_display_name(state, content, actor_id);
    let perception = perceive_room(state, content, &room_id);
    narrate_on_tick_hazard(
        state,
        content,
        actor_id,
        item_id,
        hazard,
        target_stat,
        damage,
        remaining,
        &actor_name,
        &room_id,
        &perception,
        lines,
    );
    if target_stat == health_stat && remaining <= 0 {
        handle_on_tick_hazard_defeat(
            state,
            content,
            actor_id,
            item_id,
            hazard,
            &room_id,
            &perception,
            lines,
        );
    }

    consume_hazard_charge(
        state,
        content,
        item_id,
        hazard,
        &room_id,
        &perception,
        lines,
    );
}

#[allow(clippy::too_many_arguments)]
fn narrate_on_tick_hazard(
    state: &mut WorldState,
    content: &ContentPack,
    actor_id: &str,
    item_id: &str,
    hazard: &ItemHazardDefinition,
    target_stat: &str,
    damage: i32,
    remaining: i32,
    actor_name: &str,
    room_id: &str,
    perception: &RoomPerception<'_>,
    lines: &mut NarrativeLines,
) {
    if perception.is_current_room {
        if let Some(key) = hazard.trigger_message.as_deref() {
            let dmg_str = damage.to_string();
            let rem_str = remaining.to_string();
            let item_label = content.item_label(item_id);
            let stat_upper = target_stat.to_ascii_uppercase();
            let target_max = state.effective_actor_stat_maximum(content, actor_id, target_stat);
            let impact =
                crate::engine::combat_prose::describe_damage_impact(content, damage, target_max);
            let drain =
                crate::engine::combat_prose::describe_drain_magnitude(content, damage, target_max);
            if let Some(line) = content.render_message(
                key,
                &[
                    ("actor", actor_name),
                    ("damage", dmg_str.as_str()),
                    ("remaining", rem_str.as_str()),
                    ("impact", impact.as_str()),
                    ("drain", drain.as_str()),
                    ("stat", stat_upper.as_str()),
                    ("item", item_label),
                    ("effect_id", item_id),
                    ("room", perception.room_title),
                ],
            ) {
                lines.narration(line);
            }
        }
    } else if remaining > 0 {
        let is_boss = content.actor(actor_id).is_some_and(|actor| {
            actor.has_capability(crate::content::types::ActorCapability::MajorEnemy)
        });
        maybe_emit_ambient_cue(
            state, content, item_id, hazard, actor_name, is_boss, room_id, perception, lines,
        );
    }
}

#[allow(clippy::too_many_arguments)]
fn handle_on_tick_hazard_defeat(
    state: &mut WorldState,
    content: &ContentPack,
    actor_id: &str,
    item_id: &str,
    hazard: &ItemHazardDefinition,
    room_id: &str,
    perception: &RoomPerception<'_>,
    lines: &mut NarrativeLines,
) {
    if actor_id == content.settings.combat.player_actor_id {
        defeat_player_if_dead(state, content, lines);
    } else {
        defeat_actor(state, content, actor_id, room_id, lines);
    }
    if !perception.is_current_room {
        maybe_emit_offscreen_kill_cue(state, content, item_id, hazard, room_id, perception, lines);
    }
}

fn trigger_on_enter_hazard(
    state: &mut WorldState,
    content: &ContentPack,
    item_id: &str,
    hazard: &ItemHazardDefinition,
    triggering_actor_id: Option<&str>,
    room_id: &str,
    lines: &mut NarrativeLines,
) {
    let targets = if hazard.aoe {
        state.living_hostiles_in_room(content, room_id)
    } else if let Some(actor_id) = triggering_actor_id {
        vec![actor_id.to_string()]
    } else {
        state.living_hostiles_in_room(content, room_id)
    };
    if targets.is_empty() {
        return;
    }

    let perception = perceive_room(state, content, room_id);
    narrate_on_enter_activation(
        state,
        content,
        hazard,
        triggering_actor_id,
        &perception,
        lines,
    );

    if hazard.aoe
        && targets.len() > 1
        && perception.has_sightline()
        && let Some(aoe_key) = &hazard.aoe_blast_message
    {
        lines.narration(content.render_message_or_template(
            aoe_key,
            &[
                ("count", &targets.len().to_string()),
                ("room_title", perception.room_title),
            ],
        ));
    }

    let damage = resolve_hazard_damage(state, content, hazard);
    let health_stat = &content.settings.combat.health_stat_id;
    let target_stat = hazard.stat.as_deref().unwrap_or(health_stat.as_str());
    for target_id in &targets {
        let _ = state.adjust_actor_stat(content, target_id, target_stat, -damage);
        if target_stat == health_stat
            && state.effective_actor_stat(content, target_id, health_stat) <= 0
        {
            if target_id == &content.settings.combat.player_actor_id {
                defeat_player_if_dead(state, content, lines);
            } else {
                defeat_actor(state, content, target_id, room_id, lines);
            }
        }
    }
    award_hazard_sp(state, content, hazard, lines);
    consume_hazard_charge(state, content, item_id, hazard, room_id, &perception, lines);
}

fn narrate_on_enter_activation(
    state: &WorldState,
    content: &ContentPack,
    hazard: &ItemHazardDefinition,
    triggering_actor_id: Option<&str>,
    perception: &RoomPerception<'_>,
    lines: &mut NarrativeLines,
) {
    let actor_name = triggering_actor_id
        .map(|id| actor_display_name(state, content, id))
        .unwrap_or_default();
    let params = [
        ("actor_name", actor_name.as_str()),
        ("room_title", perception.room_title),
    ];

    let msg_key = if perception.is_current_room {
        if triggering_actor_id.is_some() {
            hazard.trigger_message.as_deref()
        } else {
            hazard
                .ambient_trigger_message
                .as_deref()
                .or(hazard.trigger_message.as_deref())
        }
    } else if perception.is_overlook && hazard.overlook_message.is_some() {
        hazard.overlook_message.as_deref()
    } else {
        hazard.distant_message.as_deref()
    };

    if let Some(key) = msg_key {
        lines.narration(content.render_message_or_template(key, &params));
    }
}

fn resolve_hazard_damage(
    state: &WorldState,
    content: &ContentPack,
    hazard: &ItemHazardDefinition,
) -> i32 {
    let player_id = &content.settings.combat.player_actor_id;
    if let Some(skill_id) = hazard.skill_id.as_deref()
        && state.actor_has_skill(player_id, skill_id)
    {
        let level = state.actor_skill_level(player_id, skill_id);
        let param = hazard.damage_param.as_deref().unwrap_or("damage");
        if let Some(scaled) = content
            .skill(skill_id)
            .and_then(|s| s.param_value(param, level))
        {
            return scaled as i32;
        }
    }
    hazard.damage
}

fn resolve_hazard_charges(
    state: &WorldState,
    content: &ContentPack,
    hazard: &ItemHazardDefinition,
) -> Option<u32> {
    let base_charges = hazard.charges?;
    let player_id = &content.settings.combat.player_actor_id;
    let scaled = hazard
        .skill_id
        .as_deref()
        .filter(|skill_id| state.actor_has_skill(player_id, skill_id))
        .and_then(|skill_id| {
            let level = state.actor_skill_level(player_id, skill_id);
            let param = hazard.charges_param.as_deref().unwrap_or("charges");
            content
                .skill(skill_id)
                .and_then(|s| s.param_value(param, level))
                .map(|c| c as u32)
        });
    Some(scaled.unwrap_or(base_charges))
}

fn award_hazard_sp(
    state: &mut WorldState,
    content: &ContentPack,
    hazard: &ItemHazardDefinition,
    lines: &mut NarrativeLines,
) {
    let player_id = &content.settings.combat.player_actor_id;
    if let Some(skill_id) = hazard.skill_id.as_deref()
        && hazard.sp_reward > 0
        && state.actor_has_skill(player_id, skill_id)
    {
        crate::engine::reducer::award_actor_skill_sp(
            state,
            content,
            player_id,
            skill_id,
            hazard.sp_reward,
            lines,
        );
    }
}

fn consume_hazard_charge(
    state: &mut WorldState,
    content: &ContentPack,
    item_id: &str,
    hazard: &ItemHazardDefinition,
    room_id: &str,
    perception: &RoomPerception<'_>,
    lines: &mut NarrativeLines,
) {
    let Some(max_charges) = resolve_hazard_charges(state, content, hazard) else {
        return;
    };
    let key = room_item_key(room_id, item_id);
    let remaining = state
        .inventory
        .room_item_charges
        .get(&key)
        .copied()
        .unwrap_or(max_charges);

    if remaining <= 1 {
        state.inventory.room_item_charges.remove(&key);
        if hazard.trigger == HazardTriggerMode::OnTick {
            state.remove_items_from_room(room_id, item_id);
        } else {
            state.remove_item_from_storage(item_id, ItemStorageTarget::CurrentRoom, room_id);
        }
        if perception.is_current_room
            || (perception.is_overlook && hazard.trigger == HazardTriggerMode::OnEnter)
        {
            if let Some(depleted_key) = hazard.depleted_message.as_deref() {
                let item_label = content.item_label(item_id);
                lines.narration(content.render_message_or_template(
                    depleted_key,
                    &[
                        ("item", item_label),
                        ("item_id", item_id),
                        ("room", perception.room_title),
                        ("room_title", perception.room_title),
                    ],
                ));
            }
        } else if let Some(line) =
            render_offscreen_depleted_cue(content, item_id, hazard, perception)
        {
            lines.narration(line);
        }
    } else {
        state.inventory.room_item_charges.insert(key, remaining - 1);
    }
}
