//! Hostile-action policy: decides *which* actors declare hostile strikes on a
//! background tick. The reducer resolves the mechanics of each declared
//! [`WorldEvent::HostileStrike`] generically; this module only selects.
//!
//! The selection policy is content-driven: each pack's `skills.json` authors
//! the autonomous uses that decide per actor (see [`crate::engine::behavior`]).
//! Rust retains reducer eligibility backstops, cooldown scheduling, and damage
//! mechanics, but does not add another selection policy here.

use crate::content::types::{
    ContentPack, SkillAutonomousAction, SkillAutonomousTarget, SkillAutonomousUse, SkillKind,
};
use crate::engine::behavior;
use crate::engine::combat_targets::select_hostile_target;
use crate::engine::events::WorldEvent;
use crate::engine::state::{ActorStance, WorldState};

/// Rules mode: an actor declares a strike or heal when ready.
/// If an actor has healing capability and any wounded hostile ally (or self)
/// is present in the room, it prioritizes healing.
/// Otherwise, it declares a strike against the player.
pub(crate) fn plan_rules_hostile_actions(
    content: &ContentPack,
    state: &WorldState,
) -> Vec<WorldEvent> {
    if state.phase != crate::engine::state::GamePhase::Active {
        return Vec::new();
    }
    let scope_room_ids = crate::engine::actor_tick::tick_scope_room_ids(content, state);
    let actor_ids = state
        .onstage_actors(content)
        .filter(|actor| {
            let room_id = state.actor_room_id(&actor.id, &actor.room_id);
            crate::engine::actor_tick::room_is_in_tick_scope(&scope_room_ids, room_id)
        })
        .map(|actor| actor.id.clone())
        .collect::<Vec<_>>();
    let mut events: Vec<WorldEvent> = actor_ids
        .into_iter()
        .filter_map(|actor_id| centralized_skill_event(content, state, &actor_id))
        .collect();
    events.extend(crate::engine::delver_actions::plan_autonomous_delver_actions(content, state));
    events
}

fn centralized_skill_event(
    content: &ContentPack,
    state: &WorldState,
    actor_id: &str,
) -> Option<WorldEvent> {
    let mut uses = content
        .skills
        .skills
        .iter()
        .enumerate()
        .filter(|(_, skill)| state.actor_has_skill(actor_id, &skill.id))
        .flat_map(|(skill_index, skill)| {
            skill
                .autonomous
                .iter()
                .enumerate()
                .map(move |(use_index, use_)| (use_.priority, skill_index, use_index, skill, use_))
        })
        .collect::<Vec<_>>();
    uses.sort_by_key(|(priority, skill_index, use_index, _, _)| {
        (*priority, *skill_index, *use_index)
    });

    uses.into_iter().find_map(|(_, _, _, skill, use_)| {
        if !behavior::skill_rule_emits(
            &use_.rule,
            use_.action.effect_kind(),
            content,
            state,
            actor_id,
        ) {
            return None;
        }
        match use_.action {
            SkillAutonomousAction::Strike => {
                select_hostile_target(content, state, actor_id)?;
                Some(WorldEvent::HostileStrike {
                    actor_id: actor_id.to_string(),
                })
            }
            SkillAutonomousAction::Heal => {
                let (amount, message) = hostile_healing_spec(content, state, actor_id, &skill.id)?;
                let target_id = select_autonomous_target(content, state, actor_id, use_)?;
                Some(WorldEvent::HostileHeal {
                    actor_id: actor_id.to_string(),
                    target_id,
                    amount,
                    message,
                })
            }
            SkillAutonomousAction::StatDrain => {
                let target_id = select_player_target_in_room(content, state, actor_id)?;
                let (stat, amount, message) =
                    hostile_stat_drain_spec(content, state, actor_id, &skill.id)?;
                if !content.stats.actor.contains_key(&stat)
                    || state.effective_actor_stat(content, &target_id, &stat) <= 0
                {
                    return None;
                }
                Some(WorldEvent::HostileStatDrain {
                    actor_id: actor_id.to_string(),
                    target_id,
                    stat,
                    amount,
                    message,
                })
            }
            SkillAutonomousAction::TelegraphedStrike => {
                select_player_target_in_room(content, state, actor_id)?;
                let (bonus_damage, message) =
                    hostile_telegraph_spec(content, state, actor_id, &skill.id)?;
                Some(WorldEvent::HostileTelegraphStrike {
                    actor_id: actor_id.to_string(),
                    bonus_damage,
                    message,
                })
            }
            SkillAutonomousAction::Summon => {
                select_hostile_target(content, state, actor_id)?;
                let (template_id, max_active, message) =
                    hostile_summon_spec(content, state, actor_id, &skill.id)?;
                if active_summon_count(content, state, &template_id) >= max_active {
                    return None;
                }
                Some(WorldEvent::HostileSummon {
                    actor_id: actor_id.to_string(),
                    template_id,
                    max_active,
                    message,
                })
            }
        }
    })
}

/// Healing available to a hostile through its assigned heal skill.
fn hostile_healing_spec(
    content: &ContentPack,
    state: &WorldState,
    actor_id: &str,
    skill_id: &str,
) -> Option<(i32, String)> {
    let skill = content.skill(skill_id)?;
    if skill.kind != Some(SkillKind::Heal) {
        return None;
    }
    let assignment = state
        .actor(content, actor_id)
        .and_then(|actor| actor.skill(skill_id));
    let amount = assignment.and_then(|assignment| assignment.power())?;
    let message = assignment
        .and_then(|assignment| assignment.narration_key())
        .map(str::to_string)
        .unwrap_or_default();
    Some((amount, message))
}

fn select_player_target_in_room(
    content: &ContentPack,
    state: &WorldState,
    actor_id: &str,
) -> Option<String> {
    match select_hostile_target(content, state, actor_id)? {
        crate::engine::combat_targets::HostileCombatTarget::Actor(target_id) => Some(target_id),
        crate::engine::combat_targets::HostileCombatTarget::Feature { .. } => None,
    }
}

fn hostile_stat_drain_spec(
    content: &ContentPack,
    state: &WorldState,
    actor_id: &str,
    skill_id: &str,
) -> Option<(String, i32, String)> {
    let assignment = state.actor(content, actor_id)?.skill(skill_id)?;
    let stat = assignment.stat().unwrap_or("mp").to_string();
    let amount = assignment.power().unwrap_or(4).max(1);
    let message = assignment
        .narration_key()
        .map(str::to_string)
        .unwrap_or_default();
    Some((stat, amount, message))
}

fn hostile_telegraph_spec(
    content: &ContentPack,
    state: &WorldState,
    actor_id: &str,
    skill_id: &str,
) -> Option<(i32, String)> {
    let assignment = state.actor(content, actor_id)?.skill(skill_id)?;
    let bonus = assignment.power().unwrap_or(5).max(1);
    let message = assignment
        .narration_key()
        .map(str::to_string)
        .unwrap_or_default();
    Some((bonus, message))
}

fn hostile_summon_spec(
    content: &ContentPack,
    state: &WorldState,
    actor_id: &str,
    skill_id: &str,
) -> Option<(String, usize, String)> {
    let assignment = state.actor(content, actor_id)?.skill(skill_id)?;
    let template_id = assignment.template_id()?.trim();
    if template_id.is_empty() {
        return None;
    }
    let max_active = assignment.max_active().unwrap_or(2).max(1);
    let message = assignment
        .narration_key()
        .map(str::to_string)
        .unwrap_or_default();
    Some((template_id.to_string(), max_active, message))
}

fn active_summon_count(content: &ContentPack, state: &WorldState, template_id: &str) -> usize {
    let health_stat = &content.settings.combat.health_stat_id;
    let template_tag = format!("template:{template_id}");
    let prefix = format!("{template_id}-");
    state
        .actors
        .spawned_actors
        .values()
        .filter(|actor| {
            !state.actor_is_defeated(&actor.id, health_stat)
                && (actor.id.starts_with(&prefix) || actor.tags.iter().any(|t| t == &template_tag))
        })
        .count()
}

fn select_autonomous_target(
    content: &ContentPack,
    state: &WorldState,
    actor_id: &str,
    use_: &SkillAutonomousUse,
) -> Option<String> {
    match use_.target {
        SkillAutonomousTarget::Player => {
            return Some(content.settings.combat.player_actor_id.clone());
        }
        SkillAutonomousTarget::LowestHealthHostileAlly => {}
        SkillAutonomousTarget::Room => return None,
    }
    let health_stat = &content.settings.combat.health_stat_id;
    let default_room = content
        .actor(actor_id)
        .map(|a| a.room_id.as_str())
        .unwrap_or_default();
    let room_id = state.actor_room_id(actor_id, default_room);

    // Optional self-preservation threshold is authored with the skill use.
    let self_hp = state.actor_stat(actor_id, health_stat);
    let self_max = state
        .actor_stat_maximum(content, actor_id, health_stat)
        .max(1);
    if let Some(percent) = use_.prefer_self_below_percent
        && i64::from(self_hp) * 100 < i64::from(self_max) * i64::from(percent)
    {
        return Some(actor_id.to_string());
    }

    // Otherwise, collect all wounded living hostile allies in the same room (including self if below max).
    let mut wounded_allies = state
        .onstage_actors(content)
        .map(|actor| actor.id.clone())
        .filter(|other_id| {
            state.actor_is_in_room(content, other_id, &room_id)
                && state.stance(other_id) == ActorStance::Hostile
                && state.actor_stat(other_id, health_stat) > 0
                && state.actor_stat(other_id, health_stat)
                    < state.actor_stat_maximum(content, other_id, health_stat)
        })
        .collect::<Vec<_>>();

    if wounded_allies.is_empty() {
        return None;
    }

    // Select the wounded ally with the lowest health percentage.
    // If self is equally low, prioritize self.
    wounded_allies.sort_by(|left, right| {
        let (left_hp, left_max) = (
            state.actor_stat(left, health_stat),
            state.actor_stat_maximum(content, left, health_stat).max(1),
        );
        let (right_hp, right_max) = (
            state.actor_stat(right, health_stat),
            state.actor_stat_maximum(content, right, health_stat).max(1),
        );
        (i64::from(left_hp) * i64::from(right_max))
            .cmp(&(i64::from(right_hp) * i64::from(left_max)))
            .then_with(|| {
                if left == actor_id {
                    std::cmp::Ordering::Less
                } else if right == actor_id {
                    std::cmp::Ordering::Greater
                } else {
                    left.cmp(right)
                }
            })
    });

    wounded_allies.into_iter().next()
}

#[cfg(test)]
#[path = "hostile_actions_tests.rs"]
mod tests;
