//! Autonomous combat planning for non-hostile `DungeonDelver` actors—both
//! solo wandering delvers and companions who have joined the player's party.
//!
//! All decisions are driven strictly by authored skills, item hooks, stats, and
//! target resistances (no pack-specific IDs).

use crate::content::types::{
    ActorCapability, ContentPack, ItemKind, SkillCastDefinition, SkillDefinition, SkillKind,
};
use crate::engine::combat_targets::living_hostiles_in_room;
use crate::engine::events::WorldEvent;
use crate::engine::state::{ActorStance, GamePhase, WorldState};
use serde_json::Value;

const ALLY_HEAL_TRIGGER_PERCENT: i64 = 65;
const HEAL_TRIGGER_PERCENT: i64 = 45;
const RESOURCE_POTION_MIN_HP_PERCENT: i64 = 50;
const LOW_RESOURCE_RESTORE_PERCENT: i64 = 40;

pub(crate) fn plan_autonomous_delver_actions(
    content: &ContentPack,
    state: &WorldState,
) -> Vec<WorldEvent> {
    if state.phase != GamePhase::Active {
        return Vec::new();
    }
    let scope_room_ids = crate::engine::actor_tick::tick_scope_room_ids(content, state);
    let health_stat = &content.settings.combat.health_stat_id;
    let actor_ids: Vec<String> = state
        .onstage_actors(content)
        .filter(|actor| {
            !content.is_player_actor(&actor.id)
                && state.stance(&actor.id) != ActorStance::Hostile
                && actor.has_capability(ActorCapability::DungeonDelver)
                && !state.actor_is_imprisoned(content, &actor.id)
                && state.actor_stat(&actor.id, health_stat) > 0
                && crate::engine::actor_tick::room_is_in_tick_scope(
                    &scope_room_ids,
                    state.actor_room_id(&actor.id, &actor.room_id),
                )
        })
        .map(|actor| actor.id.clone())
        .collect();

    actor_ids
        .into_iter()
        .filter_map(|actor_id| plan_single_delver_action(content, state, &actor_id))
        .collect()
}

fn plan_single_delver_action(
    content: &ContentPack,
    state: &WorldState,
    actor_id: &str,
) -> Option<WorldEvent> {
    let next_action_at = state
        .combat
        .next_hostile_strike_at
        .get(actor_id)
        .copied()
        .unwrap_or(0);
    if state.clock.current_time_minutes < next_action_at {
        return None;
    }

    let room_id = state.actor_current_room_id(content, actor_id);
    let hostiles = living_hostiles_in_room(content, state, room_id);
    if hostiles.is_empty() {
        return None;
    }

    let health_stat = &content.settings.combat.health_stat_id;
    let hp = state.effective_actor_stat(content, actor_id, health_stat);
    let max_hp = state
        .effective_actor_stat_maximum(content, actor_id, health_stat)
        .max(1);

    if state.stance(actor_id) == ActorStance::Allied
        && let Some(event) = plan_ally_heal(content, state, actor_id, room_id, health_stat)
    {
        return Some(event);
    }

    if i64::from(hp) * 100 <= i64::from(max_hp) * HEAL_TRIGGER_PERCENT
        && let Some(event) = plan_self_heal(content, state, actor_id, health_stat)
    {
        return Some(event);
    }

    let target_id = select_hostile_opponent(content, state, &hostiles)?;

    if i64::from(hp) * 100 > i64::from(max_hp) * RESOURCE_POTION_MIN_HP_PERCENT
        && let Some(event) = plan_resource_potion(content, state, actor_id)
    {
        return Some(event);
    }

    if let Some(event) = plan_offensive_skill(content, state, actor_id, &target_id, hostiles.len())
    {
        return Some(event);
    }

    Some(WorldEvent::ActorAutonomousStrike {
        actor_id: actor_id.to_string(),
        target_id,
    })
}

fn plan_ally_heal(
    content: &ContentPack,
    state: &WorldState,
    actor_id: &str,
    room_id: &str,
    health_stat: &str,
) -> Option<WorldEvent> {
    let best_skill = content
        .skills
        .skills
        .iter()
        .filter(|skill| {
            state.actor_has_skill(actor_id, &skill.id)
                && skill.kind == Some(SkillKind::Heal)
                && skill.cast_is_ally_heal()
                && can_afford_skill(content, state, actor_id, skill)
        })
        .max_by_key(|skill| {
            let level = state.actor_skill_level(actor_id, &skill.id);
            let param = skill.cast.as_ref().and_then(|c| c.heal_param.as_deref());
            skill.cast_power(level, param)
        })?;

    let mut wounded: Vec<(i64, String)> = living_party_allies_in_room(content, state, room_id)
        .into_iter()
        .filter_map(|ally_id| {
            let hp = state.effective_actor_stat(content, &ally_id, health_stat);
            let max_hp = state
                .effective_actor_stat_maximum(content, &ally_id, health_stat)
                .max(1);
            let ratio = i64::from(hp) * 100 / i64::from(max_hp);
            (hp < max_hp && ratio <= ALLY_HEAL_TRIGGER_PERCENT).then_some((ratio, ally_id))
        })
        .collect();
    wounded.sort_by(|left, right| left.0.cmp(&right.0).then_with(|| left.1.cmp(&right.1)));
    let target_id = wounded.into_iter().next()?.1;
    Some(WorldEvent::ActorAutonomousSkillCast {
        actor_id: actor_id.to_string(),
        skill_id: best_skill.id.clone(),
        target_id: Some(target_id),
    })
}

fn living_party_allies_in_room(
    content: &ContentPack,
    state: &WorldState,
    room_id: &str,
) -> Vec<String> {
    let health_stat = &content.settings.combat.health_stat_id;
    let player_id = &content.settings.combat.player_actor_id;
    let mut allies = Vec::new();
    if state.current_room_id == room_id && !state.actor_is_defeated(player_id, health_stat) {
        allies.push(player_id.clone());
    }
    for actor in state.onstage_actors(content) {
        if !content.is_player_actor(&actor.id)
            && state.stance(&actor.id) == ActorStance::Allied
            && state.actor_is_in_room(content, &actor.id, room_id)
            && !state.actor_is_defeated(&actor.id, health_stat)
        {
            allies.push(actor.id.clone());
        }
    }
    allies
}

fn plan_self_heal(
    content: &ContentPack,
    state: &WorldState,
    actor_id: &str,
    health_stat: &str,
) -> Option<WorldEvent> {
    if let Some(item_id) = find_restorative_potion(content, state, actor_id, health_stat) {
        return Some(WorldEvent::ActorAutonomousUseItem {
            actor_id: actor_id.to_string(),
            item_id,
        });
    }
    let skill = content.skills.skills.iter().find(|skill| {
        state.actor_has_skill(actor_id, &skill.id)
            && skill.kind == Some(SkillKind::Heal)
            && (skill.cast_is_self_target() || skill.cast_is_ally_heal())
            && can_afford_skill(content, state, actor_id, skill)
    })?;
    let target_id = skill.cast_is_ally_heal().then(|| actor_id.to_string());
    Some(WorldEvent::ActorAutonomousSkillCast {
        actor_id: actor_id.to_string(),
        skill_id: skill.id.clone(),
        target_id,
    })
}

fn plan_resource_potion(
    content: &ContentPack,
    state: &WorldState,
    actor_id: &str,
) -> Option<WorldEvent> {
    let mut needed_stat: Option<&str> = None;
    let mut can_afford_any_costed = false;
    for skill in &content.skills.skills {
        if !state.actor_has_skill(actor_id, &skill.id) || skill.cast_is_self_target() {
            continue;
        }
        let Some(cast) = skill.cast.as_ref() else {
            continue;
        };
        let level = state.actor_skill_level(actor_id, &skill.id);
        let cost = skill.cast_cost(level);
        if cost <= 0 || cast.cost_stat.is_empty() {
            continue;
        }
        needed_stat.get_or_insert(cast.cost_stat.as_str());
        if state.effective_actor_stat(content, actor_id, &cast.cost_stat) >= cost {
            can_afford_any_costed = true;
            break;
        }
    }
    if can_afford_any_costed {
        return None;
    }
    let stat = needed_stat?;
    let item_id = find_restorative_potion(content, state, actor_id, stat)?;
    Some(WorldEvent::ActorAutonomousUseItem {
        actor_id: actor_id.to_string(),
        item_id,
    })
}

fn plan_offensive_skill(
    content: &ContentPack,
    state: &WorldState,
    actor_id: &str,
    target_id: &str,
    hostile_count: usize,
) -> Option<WorldEvent> {
    let best = content
        .skills
        .skills
        .iter()
        .filter(|skill| {
            state.actor_has_skill(actor_id, &skill.id)
                && !skill.cast_is_self_target()
                && !skill.cast_is_ally_heal()
                && matches!(skill.kind, Some(SkillKind::Attack | SkillKind::Spell))
                && can_afford_skill(content, state, actor_id, skill)
        })
        .filter_map(|skill| {
            let cast = skill.cast.as_ref()?;
            let score = score_offensive_skill(
                content,
                state,
                actor_id,
                target_id,
                hostile_count,
                skill,
                cast,
            );
            (score > 0).then_some((score, skill))
        })
        .max_by(|(left_score, left_skill), (right_score, right_skill)| {
            left_score
                .cmp(right_score)
                .then_with(|| right_skill.id.cmp(&left_skill.id))
        })?;

    let skill = best.1;
    let target = (!skill.cast_is_all_enemies()).then(|| target_id.to_string());
    Some(WorldEvent::ActorAutonomousSkillCast {
        actor_id: actor_id.to_string(),
        skill_id: skill.id.clone(),
        target_id: target,
    })
}

fn score_offensive_skill(
    content: &ContentPack,
    state: &WorldState,
    actor_id: &str,
    target_id: &str,
    hostile_count: usize,
    skill: &SkillDefinition,
    cast: &SkillCastDefinition,
) -> i32 {
    let damage_kind = cast.damage_kind.as_deref().unwrap_or("physical");
    let resistance = target_resistance(content, state, target_id, damage_kind);
    let mut score = if resistance < 0 {
        35
    } else if resistance == 0 {
        15
    } else {
        -15
    };
    if skill.cast_is_all_enemies() && hostile_count >= 2 {
        score += 20;
    }
    if let Some(restore_stat) = cast.restore_stat.as_deref() {
        let current = state.effective_actor_stat(content, actor_id, restore_stat);
        let max_val = state
            .effective_actor_stat_maximum(content, actor_id, restore_stat)
            .max(1);
        if i64::from(current) * 100 <= i64::from(max_val) * LOW_RESOURCE_RESTORE_PERCENT {
            score += 25;
        }
    }
    score
}

fn select_hostile_opponent(
    content: &ContentPack,
    state: &WorldState,
    hostiles: &[String],
) -> Option<String> {
    let health_stat = &content.settings.combat.health_stat_id;
    hostiles
        .iter()
        .min_by(|left, right| {
            state
                .actor_stat(left, health_stat)
                .cmp(&state.actor_stat(right, health_stat))
                .then_with(|| left.cmp(right))
        })
        .cloned()
}

fn can_afford_skill(
    content: &ContentPack,
    state: &WorldState,
    actor_id: &str,
    skill: &SkillDefinition,
) -> bool {
    let Some(cast) = skill.cast.as_ref() else {
        return false;
    };
    let level = state.actor_skill_level(actor_id, &skill.id);
    let cost = skill.cast_cost(level);
    cost <= 0
        || cast.cost_stat.is_empty()
        || state.effective_actor_stat(content, actor_id, &cast.cost_stat) >= cost
}

fn target_resistance(
    content: &ContentPack,
    state: &WorldState,
    target_id: &str,
    damage_kind: &str,
) -> i32 {
    state
        .combat
        .actor_resistance_overrides
        .get(target_id)
        .and_then(|overrides| overrides.get(damage_kind).copied())
        .unwrap_or_else(|| {
            state
                .actor(content, target_id)
                .map(|actor| actor.resistances.get(damage_kind).copied().unwrap_or(0))
                .unwrap_or(0)
        })
}

pub(crate) fn find_restorative_potion(
    content: &ContentPack,
    state: &WorldState,
    actor_id: &str,
    stat_id: &str,
) -> Option<String> {
    let mut candidates: Vec<(i32, String)> = state
        .actor_inventory(actor_id)
        .into_iter()
        .filter(|(_, count)| *count > 0)
        .filter_map(|(item_id, _)| {
            let item = content.item(&item_id)?;
            if item.kind != ItemKind::Potion || item.use_hook.is_empty() {
                return None;
            }
            let delta = potion_hook_stat_delta(content, &item.use_hook, stat_id)?;
            (delta > 0).then_some((delta, item_id))
        })
        .collect();
    candidates.sort_by(|left, right| right.0.cmp(&left.0).then_with(|| left.1.cmp(&right.1)));
    candidates.into_iter().next().map(|(_, item_id)| item_id)
}

pub(crate) fn potion_hook_stat_delta(
    content: &ContentPack,
    hook_name: &str,
    stat_id: &str,
) -> Option<i32> {
    let rules = content
        .hooks
        .get(hook_name)?
        .pointer("/input_overlay/rules")?
        .as_array()?;
    rules.iter().find_map(|rule| {
        let payload = rule.get("payload_template")?;
        let kind = payload.get("kind").and_then(Value::as_str)?;
        let stat = payload.get("stat").and_then(Value::as_str)?;
        if kind == "adjust_actor_stat" && stat == stat_id {
            payload
                .get("delta")
                .and_then(Value::as_i64)
                .map(|delta| delta as i32)
        } else {
            None
        }
    })
}
