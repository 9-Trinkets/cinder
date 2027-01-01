use crate::content::types::{ContentPack, SkillCastDefinition, SkillDefinition};
use crate::engine::combat_cooldowns::{CombatCooldownKind, actor_combat_cooldown_minutes};
use crate::engine::gameplay_events::GameplayEventKind;
use crate::engine::narrative::NarrativeLines;
use crate::engine::state::{ActorStance, WorldState};

use super::{actor_display_name, adjust_actor_stat, defeat_actor, resisted_damage};

/// Executes a validated `WorldEvent::SkillCast`: spends resource cost, awards
/// skill SP, and applies healing or elemental/martial damage.
pub(in crate::engine::reducer) fn apply_skill_cast(
    state: &mut WorldState,
    content: &ContentPack,
    actor_id: &str,
    skill_id: &str,
    target_actor_id: Option<&str>,
    room_id: &str,
    lines: &mut NarrativeLines,
) {
    let Some(skill) = content.skill(skill_id).cloned() else {
        return;
    };
    let Some(cast) = skill.cast.clone() else {
        return;
    };
    let skill_level = state.actor_skill_level(actor_id, skill_id);
    let cost = skill.cast_cost(skill_level);
    if cost > 0 {
        if state.effective_actor_stat(content, actor_id, &cast.cost_stat) < cost {
            return;
        }
        adjust_actor_stat(state, content, actor_id, &cast.cost_stat, -cost);
    }
    if content.settings.dungeon.is_some() && content.is_player_actor(actor_id) {
        state.generated_world.telemetry.record_skill_cast(
            skill_id,
            skill.cast_is_self_target(),
            skill.cast_is_all_enemies(),
        );
    }

    let executed = if skill.cast_is_self_target() {
        apply_self_heal_cast(
            state,
            content,
            actor_id,
            &skill,
            &cast,
            skill_level,
            cost,
            lines,
        );
        true
    } else if skill.cast_is_all_enemies() {
        apply_all_enemies_cast(
            state,
            content,
            actor_id,
            room_id,
            &skill,
            &cast,
            skill_level,
            cost,
            lines,
        )
    } else if let Some(target_id) = target_actor_id {
        apply_offensive_cast(
            state,
            content,
            actor_id,
            target_id,
            room_id,
            &skill,
            &cast,
            skill_level,
            cost,
            lines,
        )
    } else {
        false
    };
    if executed && content.is_player_actor(actor_id) {
        state.emit_gameplay_event(GameplayEventKind::SkillUsed { skill_id: skill.id });
    }
}

#[allow(clippy::too_many_arguments)]
fn apply_self_heal_cast(
    state: &mut WorldState,
    content: &ContentPack,
    actor_id: &str,
    skill: &SkillDefinition,
    cast: &SkillCastDefinition,
    skill_level: u32,
    cost: i32,
    lines: &mut NarrativeLines,
) {
    let stat_bonus = cast
        .stat_id
        .as_deref()
        .map(|s| state.effective_actor_stat(content, actor_id, s))
        .unwrap_or(0);
    let heal_amount =
        (skill.cast_power(skill_level, cast.heal_param.as_deref()) + stat_bonus).max(1);
    let health_stat = &content.settings.combat.health_stat_id;
    let before = state.actor_stat(actor_id, health_stat);
    let after = adjust_actor_stat(state, content, actor_id, health_stat, heal_amount);
    let restored = (after - before).max(0);
    let max_hp = state.effective_actor_stat_maximum(content, actor_id, health_stat);
    let recovery = crate::engine::combat_prose::describe_heal_magnitude(content, restored, max_hp);
    let condition = crate::engine::combat_prose::describe_health_condition(content, after, max_hp);
    if cast.sp_reward > 0 {
        crate::engine::reducer::award_actor_skill_sp(
            state,
            content,
            actor_id,
            &skill.id,
            cast.sp_reward,
            lines,
        );
    }
    let actor_name = actor_display_name(state, content, actor_id);
    let key = cast.message_key.as_deref().unwrap_or("combat.skill_heal");
    let amount_str = restored.to_string();
    let remaining_str = after.to_string();
    let cost_str = cost.to_string();
    let line = content
        .render_message(
            key,
            &[
                ("actor", actor_name.as_str()),
                ("skill", skill.label.as_str()),
                ("amount", amount_str.as_str()),
                ("remaining", remaining_str.as_str()),
                ("cost", cost_str.as_str()),
                ("recovery", recovery.as_str()),
                ("condition", condition.as_str()),
            ],
        )
        .unwrap_or_else(|| format!("You cast {}, {recovery}.", skill.label));
    lines.narration(line);
}

#[allow(clippy::too_many_arguments)]
fn apply_all_enemies_cast(
    state: &mut WorldState,
    content: &ContentPack,
    actor_id: &str,
    room_id: &str,
    skill: &SkillDefinition,
    cast: &SkillCastDefinition,
    skill_level: u32,
    cost: i32,
    lines: &mut NarrativeLines,
) -> bool {
    let health_stat = &content.settings.combat.health_stat_id;
    let target_ids: Vec<String> = state
        .actors(content)
        .filter(|actor| {
            !content.is_player_actor(&actor.id)
                && actor.attackable
                && state.actor_is_in_room(content, &actor.id, room_id)
                && !state.actor_is_defeated(&actor.id, health_stat)
                && !state.actor_is_offstage(content, &actor.id)
                && state.stance(&actor.id) != ActorStance::Allied
                && !state.follows_player(&actor.id)
        })
        .map(|actor| actor.id.clone())
        .collect();
    if target_ids.is_empty() {
        return false;
    }
    break_cast_invisibility(state, content, actor_id, lines);
    if cast.sp_reward > 0 {
        crate::engine::reducer::award_actor_skill_sp(
            state,
            content,
            actor_id,
            &skill.id,
            cast.sp_reward,
            lines,
        );
    }
    let mut restored_once = false;
    for target_id in &target_ids {
        let hit = strike_cast_target(
            state,
            content,
            actor_id,
            target_id,
            room_id,
            skill,
            cast,
            skill_level,
            cost,
            !restored_once,
            lines,
        );
        if hit {
            restored_once = true;
        }
    }
    true
}

#[allow(clippy::too_many_arguments)]
fn apply_offensive_cast(
    state: &mut WorldState,
    content: &ContentPack,
    actor_id: &str,
    target_id: &str,
    room_id: &str,
    skill: &SkillDefinition,
    cast: &SkillCastDefinition,
    skill_level: u32,
    cost: i32,
    lines: &mut NarrativeLines,
) -> bool {
    if state.stance(target_id) == ActorStance::Allied
        || !state
            .actor(content, target_id)
            .is_some_and(|actor| actor.attackable)
    {
        return false;
    }
    break_cast_invisibility(state, content, actor_id, lines);
    if cast.sp_reward > 0 {
        crate::engine::reducer::award_actor_skill_sp(
            state,
            content,
            actor_id,
            &skill.id,
            cast.sp_reward,
            lines,
        );
    }
    strike_cast_target(
        state,
        content,
        actor_id,
        target_id,
        room_id,
        skill,
        cast,
        skill_level,
        cost,
        true,
        lines,
    );
    true
}

fn break_cast_invisibility(
    state: &mut WorldState,
    content: &ContentPack,
    actor_id: &str,
    lines: &mut NarrativeLines,
) {
    if actor_id == content.settings.combat.player_actor_id && state.is_player_invisible() {
        state.combat.invisible_until_minute = None;
        state.story_vars.set_unchecked("is_invisible", "false");
        lines.narration("Casting breaks your invisibility! You appear in plain sight.");
    }
}

#[allow(clippy::too_many_arguments)]
fn strike_cast_target(
    state: &mut WorldState,
    content: &ContentPack,
    actor_id: &str,
    target_id: &str,
    room_id: &str,
    skill: &SkillDefinition,
    cast: &SkillCastDefinition,
    skill_level: u32,
    cost: i32,
    allow_restore: bool,
    lines: &mut NarrativeLines,
) -> bool {
    let combat = &content.settings.combat;
    let stat_power = cast
        .stat_id
        .as_deref()
        .map(|s| state.effective_actor_stat(content, actor_id, s))
        .unwrap_or_else(|| state.actor_combat_attack(content, actor_id));
    let skill_power = skill.cast_power(skill_level, cast.damage_param.as_deref());
    let target_defense = if cast.armor_pierce {
        0
    } else {
        state.actor_combat_defense(content, target_id)
    };
    let raw_damage = (stat_power + skill_power - target_defense).max(combat.minimum_damage);
    let damage_kind = cast.damage_kind.as_deref().unwrap_or("arcane");
    let total_damage = resisted_damage(state, content, target_id, damage_kind, raw_damage);
    let target_name = actor_display_name(state, content, target_id);

    if raw_damage > 0 && total_damage == 0 {
        if let Some(line) = content.render_message(
            "combat.no_effect",
            &[("actor", target_name.as_str()), ("kind", damage_kind)],
        ) {
            lines.narration(line);
        }
        wake_neutral_target(state, content, target_id, &target_name, lines);
        return false;
    }

    let remaining = adjust_actor_stat(
        state,
        content,
        target_id,
        &combat.health_stat_id,
        -total_damage,
    );
    let target_max_hp =
        state.effective_actor_stat_maximum(content, target_id, &combat.health_stat_id);
    let impact =
        crate::engine::combat_prose::describe_damage_impact(content, total_damage, target_max_hp);
    let condition =
        crate::engine::combat_prose::describe_health_condition(content, remaining, target_max_hp);
    let restored = if allow_restore {
        apply_cast_restore(state, content, actor_id, skill, cast, skill_level)
    } else {
        0
    };
    let key = cast.message_key.as_deref().unwrap_or("combat.skill_hit");
    let dmg_str = total_damage.to_string();
    let rem_str = remaining.to_string();
    let cost_str = cost.to_string();
    let restored_str = restored.to_string();
    let line = content
        .render_message(
            key,
            &[
                ("skill", skill.label.as_str()),
                ("actor", target_name.as_str()),
                ("damage", dmg_str.as_str()),
                ("remaining", rem_str.as_str()),
                ("kind", damage_kind),
                ("cost", cost_str.as_str()),
                ("restored", restored_str.as_str()),
                ("impact", impact.as_str()),
                ("condition", condition.as_str()),
            ],
        )
        .unwrap_or_else(|| {
            format!(
                "You unleash {} on {target_name}, landing {impact}.",
                skill.label
            )
        });
    lines.narration(line);
    if remaining <= 0 {
        defeat_actor(state, content, target_id, room_id, lines);
        return true;
    }
    wake_neutral_target(state, content, target_id, &target_name, lines);
    true
}

fn apply_cast_restore(
    state: &mut WorldState,
    content: &ContentPack,
    actor_id: &str,
    skill: &SkillDefinition,
    cast: &SkillCastDefinition,
    skill_level: u32,
) -> i32 {
    let Some(restore_stat) = cast.restore_stat.as_deref() else {
        return 0;
    };
    let gain = cast
        .restore_param
        .as_deref()
        .and_then(|param| skill.param_value(param, skill_level))
        .unwrap_or(0)
        .max(0) as i32;
    if gain <= 0 {
        return 0;
    }
    let before = state.actor_stat(actor_id, restore_stat);
    let after = adjust_actor_stat(state, content, actor_id, restore_stat, gain);
    (after - before).max(0)
}

fn wake_neutral_target(
    state: &mut WorldState,
    content: &ContentPack,
    target_id: &str,
    target_name: &str,
    lines: &mut NarrativeLines,
) {
    let mut relationship = state.relationship(target_id);
    if relationship.stance != ActorStance::Allied && relationship.stance != ActorStance::Hostile {
        relationship.stance = ActorStance::Hostile;
        state.set_relationship(target_id, relationship);
        let interval =
            actor_combat_cooldown_minutes(content, state, target_id, CombatCooldownKind::Physical);
        state.combat.next_hostile_strike_at.insert(
            target_id.to_string(),
            state.clock.current_time_minutes + interval,
        );
        if let Some(line) =
            content.render_message("combat.actor_wakes_hostile", &[("actor", target_name)])
        {
            lines.narration(line);
        }
    }
}
