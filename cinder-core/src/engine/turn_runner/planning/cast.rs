use super::super::types::PlannedTurn;
use super::PlanningContext;
use crate::content::types::{ActionDefinition, ContentPack, SkillDefinition};
use crate::engine::commands::{resolve_actor_reference_input, unknown_target_token};
use crate::engine::events::WorldEvent;
use crate::engine::state::{ActorStance, WorldState};

/// Plans a `cast <skill> [target]` command.
pub(super) fn plan_cast_skill_command(
    content: &ContentPack,
    action: &ActionDefinition,
    input: Option<&str>,
    context: &PlanningContext<'_>,
    planned: &mut PlannedTurn,
) -> bool {
    if let Some(issue) = crate::engine::turn_policies::command_availability_issue(
        content,
        context.planner_state,
        action,
    ) {
        let message =
            crate::engine::turn_policies::command_unavailable_message(content, action, &issue);
        planned.events.push(WorldEvent::ActionRejected { message });
        return false;
    }

    let trimmed = input.unwrap_or_default().trim();
    if trimmed.is_empty() {
        return reject_cast_usage(content, context.planner_state, planned);
    }

    let player_id = &content.settings.combat.player_actor_id;
    let Some((skill, target_text)) =
        resolve_castable_skill_and_target(content, context.planner_state, player_id, trimmed)
    else {
        let message = content
            .render_message("combat.unknown_skill", &[("skill", trimmed)])
            .unwrap_or_else(|| format!("You don't know a spell or skill called '{trimmed}'."));
        planned.events.push(WorldEvent::ActionRejected { message });
        return false;
    };

    if !check_cast_resource(content, context.planner_state, player_id, skill, planned) {
        return false;
    }

    let target_actor_id = if skill.cast_is_self_target() {
        None
    } else if skill.cast_is_all_enemies() {
        if !room_has_castable_enemy(content, context) {
            let message = content
                .render_message("error.no_target", &[])
                .unwrap_or_else(|| "There is no target here.".to_string());
            planned.events.push(WorldEvent::ActionRejected { message });
            return false;
        }
        None
    } else {
        match resolve_cast_enemy_target(content, context, target_text, planned) {
            Some(actor_id) => Some(actor_id),
            None => return false,
        }
    };

    planned.events.push(WorldEvent::PlayerSkillChosen {
        skill_id: skill.id.clone(),
        decision_turn: context.planner_state.clock.turn_number,
    });
    planned.events.push(WorldEvent::SkillCast {
        actor_id: player_id.clone(),
        skill_id: skill.id.clone(),
        target_actor_id,
        room_id: context.current_room_id.to_string(),
    });
    let advances_time = action
        .player_command
        .as_ref()
        .is_none_or(|meta| meta.advances_time);
    if advances_time {
        planned.events.push(WorldEvent::TurnStarted {
            turn_number: context.turn_number,
            raw_input: context.raw_input.to_string(),
            advances_time: true,
        });
    }
    true
}

fn reject_cast_usage(content: &ContentPack, state: &WorldState, planned: &mut PlannedTurn) -> bool {
    let player_id = &content.settings.combat.player_actor_id;
    let names: Vec<&str> = content
        .skills
        .skills
        .iter()
        .filter(|s| s.is_castable() && state.actor_has_skill(player_id, &s.id))
        .map(|s| s.label.as_str())
        .collect();
    let message = if names.is_empty() {
        content
            .render_message("combat.no_castable_skills", &[])
            .unwrap_or_else(|| "You have no spells or active skills to cast.".to_string())
    } else {
        let list = content.join_list(&names);
        content
            .render_message("combat.cast_usage", &[("skills", list.as_str())])
            .unwrap_or_else(|| format!("Cast what? Known skills: {list}."))
    };
    planned.events.push(WorldEvent::ActionRejected { message });
    false
}

fn resolve_castable_skill_and_target<'a>(
    content: &'a ContentPack,
    state: &WorldState,
    player_id: &str,
    input: &'a str,
) -> Option<(&'a SkillDefinition, &'a str)> {
    let lower = input.to_ascii_lowercase();
    let mut best: Option<(&SkillDefinition, usize, &str)> = None;
    for skill in &content.skills.skills {
        if !skill.is_castable() || !state.actor_has_skill(player_id, &skill.id) {
            continue;
        }
        for candidate in [skill.id.as_str(), skill.label.as_str()] {
            if let Some((len, rest)) = match_skill_prefix(input, &lower, candidate)
                && best.as_ref().is_none_or(|(_, best_len, _)| len > *best_len)
            {
                best = Some((skill, len, rest));
            }
        }
    }
    best.map(|(skill, _, rest)| (skill, strip_target_preposition(rest)))
}

fn match_skill_prefix<'a>(raw: &'a str, lower: &str, candidate: &str) -> Option<(usize, &'a str)> {
    let cand_lower = candidate.trim().to_ascii_lowercase();
    if cand_lower.is_empty() || !lower.starts_with(&cand_lower) {
        return None;
    }
    let after = &raw[cand_lower.len()..];
    if after.is_empty() {
        return Some((cand_lower.len(), ""));
    }
    let rest = after
        .strip_prefix(':')
        .or_else(|| after.strip_prefix(' '))
        .map(str::trim)?;
    Some((cand_lower.len(), rest))
}

fn strip_target_preposition(rest: &str) -> &str {
    let trimmed = rest.trim();
    for prefix in ["on ", "at "] {
        if trimmed.len() >= prefix.len() && trimmed[..prefix.len()].eq_ignore_ascii_case(prefix) {
            return trimmed[prefix.len()..].trim();
        }
    }
    trimmed
}

fn check_cast_resource(
    content: &ContentPack,
    state: &WorldState,
    player_id: &str,
    skill: &SkillDefinition,
    planned: &mut PlannedTurn,
) -> bool {
    let Some(cast) = skill.cast.as_ref() else {
        return false;
    };
    let skill_level = state.actor_skill_level(player_id, &skill.id);
    let cost = skill.cast_cost(skill_level);
    if cost <= 0 {
        return true;
    }
    let current = state.effective_actor_stat(content, player_id, &cast.cost_stat);
    if current >= cost {
        return true;
    }
    let stat_label = cast.cost_stat.to_ascii_uppercase();
    let cost_str = cost.to_string();
    let message = content
        .render_message(
            "combat.insufficient_resource",
            &[
                ("skill", skill.label.as_str()),
                ("stat", stat_label.as_str()),
                ("cost", cost_str.as_str()),
            ],
        )
        .unwrap_or_else(|| {
            format!(
                "Not enough {stat_label} to cast {} (needs {cost} {stat_label}).",
                skill.label
            )
        });
    planned.events.push(WorldEvent::ActionRejected { message });
    false
}

fn resolve_cast_enemy_target(
    content: &ContentPack,
    context: &PlanningContext<'_>,
    target_text: &str,
    planned: &mut PlannedTurn,
) -> Option<String> {
    if target_text.is_empty() {
        return resolve_single_room_enemy(content, context, planned);
    }
    let Some(resolved) = resolve_actor_reference_input(
        content,
        context.planner_state,
        context.current_room_id,
        target_text,
    ) else {
        planned.events.push(WorldEvent::ActionRejected {
            message: content.render_template(
                &content.presentation.error_text.actor_unknown,
                &[("target", unknown_target_token(target_text).as_str())],
            ),
        });
        return None;
    };
    if !resolved.actor_in_room {
        planned.events.push(WorldEvent::ActionRejected {
            message: content.render_template(
                &content.presentation.error_text.actor_not_here,
                &[("actor_name", resolved.actor_name.as_str())],
            ),
        });
        return None;
    }
    if context.planner_state.stance(&resolved.actor_id) == ActorStance::Allied {
        planned.events.push(WorldEvent::ActionRejected {
            message: content
                .render_message(
                    "combat.cannot_attack_ally",
                    &[("actor", resolved.actor_name.as_str())],
                )
                .unwrap_or_else(|| format!("You won't target your ally {}.", resolved.actor_name)),
        });
        return None;
    }
    if !context
        .planner_state
        .actor(content, &resolved.actor_id)
        .is_some_and(|actor| actor.attackable)
    {
        planned.events.push(WorldEvent::ActionRejected {
            message: content
                .render_message("error.no_target", &[])
                .unwrap_or_else(|| "There is no target here.".to_string()),
        });
        return None;
    }
    Some(resolved.actor_id)
}

fn room_has_castable_enemy(content: &ContentPack, context: &PlanningContext<'_>) -> bool {
    let health_stat = &content.settings.combat.health_stat_id;
    context.planner_state.actors(content).any(|actor| {
        !content.is_player_actor(&actor.id)
            && actor.attackable
            && context
                .planner_state
                .actor_is_in_room(content, &actor.id, context.current_room_id)
            && !context
                .planner_state
                .actor_is_defeated(&actor.id, health_stat)
            && !context.planner_state.actor_is_offstage(content, &actor.id)
            && context.planner_state.stance(&actor.id) != ActorStance::Allied
            && !context.planner_state.follows_player(&actor.id)
    })
}

fn resolve_single_room_enemy(
    content: &ContentPack,
    context: &PlanningContext<'_>,
    planned: &mut PlannedTurn,
) -> Option<String> {
    let health_stat = &content.settings.combat.health_stat_id;
    let enemies: Vec<_> = context
        .planner_state
        .actors(content)
        .filter(|actor| {
            !content.is_player_actor(&actor.id)
                && actor.attackable
                && context.planner_state.actor_is_in_room(
                    content,
                    &actor.id,
                    context.current_room_id,
                )
                && !context
                    .planner_state
                    .actor_is_defeated(&actor.id, health_stat)
                && !context.planner_state.actor_is_offstage(content, &actor.id)
                && context.planner_state.stance(&actor.id) != ActorStance::Allied
                && !context.planner_state.follows_player(&actor.id)
        })
        .collect();
    if enemies.len() == 1 {
        return Some(enemies[0].id.clone());
    }
    let message = if enemies.is_empty() {
        content
            .render_message("error.no_target", &[])
            .unwrap_or_else(|| "There is no target here.".to_string())
    } else {
        let names: Vec<&str> = enemies.iter().map(|a| a.name.as_str()).collect();
        content
            .render_message(
                "error.target_required",
                &[("actors", content.join_list(&names).as_str())],
            )
            .unwrap_or_else(|| format!("Specify a target: {}.", content.join_list(&names)))
    };
    planned.events.push(WorldEvent::ActionRejected { message });
    None
}
