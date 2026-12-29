use crate::content::types::{ActorCapability, ContentPack, SkillCastDefinition, SkillDefinition};
use crate::engine::combat_cooldowns::{CombatCooldownKind, actor_combat_cooldown_minutes};
use crate::engine::combat_targets::living_hostiles_in_room;
use crate::engine::hooks::apply_world_hook_effects;
use crate::engine::narrative::NarrativeLines;
use crate::engine::reducer::combat::{
    actor_display_name, apply_leader_intercept, defeat_actor_with_xp, resisted_damage,
};
use crate::engine::state::{ActorStance, GamePhase, WorldState};
use serde_json::json;

use super::super::context::ReduceCtx;
use super::combat_abilities::actor_attack_kind;

pub(crate) fn handle_autonomous_strike(ctx: &mut ReduceCtx<'_>, actor_id: &str, target_id: &str) {
    let state = &mut *ctx.state;
    let content = ctx.content;
    let lines = &mut *ctx.lines;
    if !delver_can_act(state, content, actor_id) {
        return;
    }
    let room_id = state.actor_current_room_id(content, actor_id).to_string();
    if !target_is_valid_hostile(state, content, target_id, &room_id) {
        return;
    }
    let combat = &content.settings.combat;
    let raw_damage = (state.actor_combat_attack(content, actor_id)
        - state.actor_combat_defense(content, target_id))
    .max(combat.minimum_damage);
    let attack_kind = actor_attack_kind(state, content, actor_id);
    let actor_name = actor_display_name(state, content, actor_id);
    let target_name = actor_display_name(state, content, target_id);
    let in_player_room = room_id == state.current_room_id;

    let intercepted = apply_leader_intercept(
        state,
        content,
        actor_id,
        raw_damage,
        &attack_kind,
        target_id,
        &room_id,
        lines,
    );
    if !intercepted {
        let damage = resisted_damage(state, content, target_id, &attack_kind, raw_damage);
        if raw_damage > 0 && damage == 0 {
            if in_player_room {
                narrate_npc_no_effect(content, lines, &actor_name, &target_name, &attack_kind);
            } else {
                emit_distant_skirmish_cue(content, state, &room_id, lines);
            }
        } else {
            let _ = state.adjust_actor_stat(content, target_id, &combat.health_stat_id, -damage);
            let remaining = state.effective_actor_stat(content, target_id, &combat.health_stat_id);
            if in_player_room {
                narrate_npc_hit(
                    content,
                    state,
                    lines,
                    &actor_name,
                    target_id,
                    &target_name,
                    damage,
                    None,
                );
            } else {
                emit_distant_skirmish_cue(content, state, &room_id, lines);
            }
            if remaining <= 0 {
                let award_xp = in_player_room || state.stance(actor_id) == ActorStance::Allied;
                defeat_actor_with_xp(state, content, target_id, &room_id, award_xp, lines);
            }
        }
    }
    set_delver_cooldown(state, content, actor_id, CombatCooldownKind::Physical);
}

pub(crate) fn handle_autonomous_skill_cast(
    ctx: &mut ReduceCtx<'_>,
    actor_id: &str,
    skill_id: &str,
    target_id: Option<&str>,
) {
    let state = &mut *ctx.state;
    let content = ctx.content;
    let lines = &mut *ctx.lines;
    if !delver_can_act(state, content, actor_id) || !state.actor_has_skill(actor_id, skill_id) {
        return;
    }
    let Some(skill) = content.skill(skill_id).cloned() else {
        return;
    };
    let Some(cast) = skill.cast.clone() else {
        return;
    };
    let room_id = state.actor_current_room_id(content, actor_id).to_string();
    let skill_level = state.actor_skill_level(actor_id, skill_id);
    let cost = skill.cast_cost(skill_level);
    if cost > 0 && !cast.cost_stat.is_empty() {
        if state.effective_actor_stat(content, actor_id, &cast.cost_stat) < cost {
            return;
        }
        let _ = state.adjust_actor_stat(content, actor_id, &cast.cost_stat, -cost);
    }

    if skill.cast_is_self_target() {
        apply_npc_self_heal(
            state,
            content,
            actor_id,
            &room_id,
            &skill,
            &cast,
            skill_level,
            lines,
        );
    } else if skill.cast_is_all_enemies() {
        let targets = living_hostiles_in_room(content, state, &room_id);
        let mut restored_once = false;
        for hostile_id in targets {
            if apply_npc_offensive_skill_hit(
                state,
                content,
                actor_id,
                &hostile_id,
                &room_id,
                &skill,
                &cast,
                skill_level,
                !restored_once,
                lines,
            ) {
                restored_once = true;
            }
        }
    } else if let Some(hostile_id) = target_id
        && target_is_valid_hostile(state, content, hostile_id, &room_id)
    {
        apply_npc_offensive_skill_hit(
            state,
            content,
            actor_id,
            hostile_id,
            &room_id,
            &skill,
            &cast,
            skill_level,
            true,
            lines,
        );
    }
    set_delver_cooldown(state, content, actor_id, CombatCooldownKind::Spell);
}

pub(crate) fn handle_autonomous_use_item(ctx: &mut ReduceCtx<'_>, actor_id: &str, item_id: &str) {
    let state = &mut *ctx.state;
    let content = ctx.content;
    let lines = &mut *ctx.lines;
    if !delver_can_act(state, content, actor_id) {
        return;
    }
    let Some(item) = content.item(item_id) else {
        return;
    };
    if item.use_hook.is_empty() {
        return;
    }
    let hook_name = item.use_hook.as_str();
    if !consume_actor_inventory_item(state, actor_id, item_id) {
        return;
    }
    let room_id = state.actor_current_room_id(content, actor_id).to_string();
    let health_stat = &content.settings.combat.health_stat_id;
    let hp_before = state.effective_actor_stat(content, actor_id, health_stat);
    apply_world_hook_effects(
        state,
        content,
        hook_name,
        json!({
            "actor_id": actor_id,
            "item_id": item_id,
            "room_id": room_id,
            "story_vars": state.story_vars.to_map(),
        }),
    )
    .unwrap_or_else(|error| eprintln!("[cinder] hook warning ({hook_name}): {error}"));
    let hp_after = state.effective_actor_stat(content, actor_id, health_stat);
    let hp_restored = (hp_after - hp_before).max(0);

    if room_id == state.current_room_id {
        let actor_name = actor_display_name(state, content, actor_id);
        let item_label = content.item_label(item_id);
        if hp_restored > 0 {
            let max_hp = state.effective_actor_stat_maximum(content, actor_id, health_stat);
            let recovery =
                crate::engine::combat_prose::describe_heal_magnitude(content, hp_restored, max_hp);
            let line = content
                .render_message(
                    "combat.npc_use_item",
                    &[
                        ("actor", actor_name.as_str()),
                        ("item", item_label),
                        ("recovery", recovery.as_str()),
                    ],
                )
                .unwrap_or_else(|| format!("{actor_name} drinks {item_label}, {recovery}."));
            lines.narration(line);
        } else {
            let line = content
                .render_message(
                    "combat.npc_use_resource_item",
                    &[("actor", actor_name.as_str()), ("item", item_label)],
                )
                .unwrap_or_else(|| format!("{actor_name} uses {item_label}, restoring focus."));
            lines.narration(line);
        }
    } else {
        emit_distant_skirmish_cue(content, state, &room_id, lines);
    }
    set_delver_cooldown(state, content, actor_id, CombatCooldownKind::Physical);
}

#[allow(clippy::too_many_arguments)]
fn apply_npc_self_heal(
    state: &mut WorldState,
    content: &ContentPack,
    actor_id: &str,
    room_id: &str,
    skill: &SkillDefinition,
    cast: &SkillCastDefinition,
    skill_level: u32,
    lines: &mut NarrativeLines,
) {
    let stat_bonus = cast
        .stat_id
        .as_deref()
        .map(|stat| state.effective_actor_stat(content, actor_id, stat))
        .unwrap_or(0);
    let heal_amount =
        (skill.cast_power(skill_level, cast.heal_param.as_deref()) + stat_bonus).max(1);
    let health_stat = &content.settings.combat.health_stat_id;
    let before = state.actor_stat(actor_id, health_stat);
    let _ = state.adjust_actor_stat(content, actor_id, health_stat, heal_amount);
    let after = state.actor_stat(actor_id, health_stat);
    let restored = (after - before).max(0);
    if room_id == state.current_room_id {
        let actor_name = actor_display_name(state, content, actor_id);
        let max_hp = state.effective_actor_stat_maximum(content, actor_id, health_stat);
        let recovery =
            crate::engine::combat_prose::describe_heal_magnitude(content, restored, max_hp);
        let line = content
            .render_message(
                "combat.npc_skill_heal",
                &[
                    ("actor", actor_name.as_str()),
                    ("skill", skill.label.as_str()),
                    ("recovery", recovery.as_str()),
                ],
            )
            .unwrap_or_else(|| format!("{actor_name} casts {}, {recovery}.", skill.label));
        lines.narration(line);
    } else {
        emit_distant_skirmish_cue(content, state, room_id, lines);
    }
}

#[allow(clippy::too_many_arguments)]
fn apply_npc_offensive_skill_hit(
    state: &mut WorldState,
    content: &ContentPack,
    actor_id: &str,
    target_id: &str,
    room_id: &str,
    skill: &SkillDefinition,
    cast: &SkillCastDefinition,
    skill_level: u32,
    allow_restore: bool,
    lines: &mut NarrativeLines,
) -> bool {
    let combat = &content.settings.combat;
    let stat_bonus = cast
        .stat_id
        .as_deref()
        .map(|stat| state.effective_actor_stat(content, actor_id, stat))
        .unwrap_or(0);
    let skill_power = skill.cast_power(skill_level, cast.damage_param.as_deref());
    let target_defense = state.actor_combat_defense(content, target_id);
    let raw_damage =
        (cast.base_power + skill_power + stat_bonus - target_defense).max(combat.minimum_damage);
    let damage_kind = cast.damage_kind.as_deref().unwrap_or("physical");
    let damage = resisted_damage(state, content, target_id, damage_kind, raw_damage);
    let actor_name = actor_display_name(state, content, actor_id);
    let target_name = actor_display_name(state, content, target_id);
    let in_player_room = room_id == state.current_room_id;

    if raw_damage > 0 && damage == 0 {
        if in_player_room {
            narrate_npc_no_effect(content, lines, &actor_name, &target_name, damage_kind);
        } else {
            emit_distant_skirmish_cue(content, state, room_id, lines);
        }
        return false;
    }

    let _ = state.adjust_actor_stat(content, target_id, &combat.health_stat_id, -damage);
    let remaining = state.effective_actor_stat(content, target_id, &combat.health_stat_id);
    if allow_restore && let Some(restore_stat) = cast.restore_stat.as_deref() {
        let restore_amount = skill.cast_power(skill_level, cast.restore_param.as_deref());
        if restore_amount > 0 {
            let _ = state.adjust_actor_stat(content, actor_id, restore_stat, restore_amount);
        }
    }
    if in_player_room {
        narrate_npc_hit(
            content,
            state,
            lines,
            &actor_name,
            target_id,
            &target_name,
            damage,
            Some(skill.label.as_str()),
        );
    } else {
        emit_distant_skirmish_cue(content, state, room_id, lines);
    }
    if remaining <= 0 {
        let award_xp = in_player_room || state.stance(actor_id) == ActorStance::Allied;
        defeat_actor_with_xp(state, content, target_id, room_id, award_xp, lines);
    }
    true
}

#[allow(clippy::too_many_arguments)]
fn narrate_npc_hit(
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

fn narrate_npc_no_effect(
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

fn delver_can_act(state: &WorldState, content: &ContentPack, actor_id: &str) -> bool {
    let health_stat = &content.settings.combat.health_stat_id;
    if state.phase != GamePhase::Active
        || state.stance(actor_id) == ActorStance::Hostile
        || state.actor_stat(actor_id, health_stat) <= 0
    {
        return false;
    }
    let is_delver = state
        .actor(content, actor_id)
        .is_some_and(|actor| actor.has_capability(ActorCapability::DungeonDelver));
    if !is_delver {
        return false;
    }
    let next_at = state
        .combat
        .next_hostile_strike_at
        .get(actor_id)
        .copied()
        .unwrap_or(0);
    state.clock.current_time_minutes >= next_at
}

fn target_is_valid_hostile(
    state: &WorldState,
    content: &ContentPack,
    target_id: &str,
    room_id: &str,
) -> bool {
    let health_stat = &content.settings.combat.health_stat_id;
    state.stance(target_id) == ActorStance::Hostile
        && state.actor_is_in_room(content, target_id, room_id)
        && !state.actor_is_defeated(target_id, health_stat)
        && state
            .actor(content, target_id)
            .is_some_and(|actor| actor.attackable)
}

fn consume_actor_inventory_item(state: &mut WorldState, actor_id: &str, item_id: &str) -> bool {
    let Some(inventory) = state.inventory.actor_inventories.get_mut(actor_id) else {
        return false;
    };
    let Some(count) = inventory.get_mut(item_id) else {
        return false;
    };
    if *count == 0 {
        return false;
    }
    *count -= 1;
    if *count == 0 {
        inventory.remove(item_id);
    }
    true
}

fn set_delver_cooldown(
    state: &mut WorldState,
    content: &ContentPack,
    actor_id: &str,
    kind: CombatCooldownKind,
) {
    let interval = actor_combat_cooldown_minutes(content, state, actor_id, kind);
    state.combat.next_hostile_strike_at.insert(
        actor_id.to_string(),
        state.clock.current_time_minutes + interval,
    );
}
