use super::PlanningContext;
use crate::content::types::{ActionDefinition, Condition, ContentPack, WorldEffect};
use crate::engine::events::{ObservationMode, WorldEvent};
use crate::engine::turn_policies::{CommandAvailabilityIssue, command_unavailable_message};
use crate::engine::turn_runner::PlannedTurn;

pub(super) fn plan_teleport_command(
    content: &ContentPack,
    action: &ActionDefinition,
    input: Option<&str>,
    context: &PlanningContext<'_>,
    planned: &mut PlannedTurn,
) -> bool {
    let state = context.planner_state;
    let player_id = &content.settings.combat.player_actor_id;

    if let Some(message) =
        check_teleport_availability(content, action, state, context.current_room_id)
    {
        planned.events.push(WorldEvent::ActionRejected { message });
        return false;
    }

    if !content.has_any_teleport_destination(state) {
        planned.events.push(WorldEvent::ActionRejected {
            message: content
                .render_message("teleport.no_anchors", &[])
                .unwrap_or_default(),
        });
        return false;
    }

    let Some(raw_target) = input.map(str::trim).filter(|s| !s.is_empty()) else {
        planned.events.push(WorldEvent::ActionRejected {
            message: content
                .render_message("teleport.specify_anchor", &[])
                .unwrap_or_default(),
        });
        return false;
    };

    let target_lower = raw_target.to_ascii_lowercase();

    let Some(target) = content.resolve_teleport_target(state, &target_lower) else {
        planned.events.push(WorldEvent::ActionRejected {
            message: content
                .render_message("teleport.unknown_anchor", &[("target", raw_target)])
                .unwrap_or_default(),
        });
        return false;
    };

    if target.room_id == context.current_room_id {
        planned.events.push(WorldEvent::ActionRejected {
            message: content
                .render_message("teleport.already_here", &[])
                .unwrap_or_default(),
        });
        return false;
    }

    if !charge_teleport_mp(content, state, player_id, planned) {
        return false;
    }

    let sp_skill = if action.skill_id.is_empty() {
        "teleport"
    } else {
        action.skill_id.as_str()
    };
    if state.actor_has_skill(player_id, sp_skill) {
        planned.events.push(WorldEvent::SkillSpAwarded {
            actor_id: player_id.to_string(),
            skill_id: sp_skill.to_string(),
            sp: 5,
        });
    }

    emit_teleport_arrival(content, context.current_room_id, target, planned);

    let metadata = action.player_command.as_ref();
    metadata.is_none_or(|m| m.advances_time)
}

fn check_teleport_availability(
    content: &ContentPack,
    action: &ActionDefinition,
    state: &crate::engine::state::WorldState,
    current_room_id: &str,
) -> Option<String> {
    let cond_ctx =
        crate::engine::conditions::ConditionContext::new(content, state, current_room_id);
    let failed = action
        .available
        .when
        .iter()
        .find(|cond| !crate::engine::conditions::holds(cond, &cond_ctx))?;
    let message = match failed {
        Condition::InRoom(room_id) => command_unavailable_message(
            content,
            action,
            &CommandAvailabilityIssue::WrongRoom(room_id.clone()),
        ),
        Condition::Carries(item_id) => command_unavailable_message(
            content,
            action,
            &CommandAvailabilityIssue::MissingItem(item_id.clone()),
        ),
        _ => content
            .render_message("teleport.not_learned", &[])
            .filter(|text| !text.trim().is_empty())
            .unwrap_or_else(|| {
                command_unavailable_message(
                    content,
                    action,
                    &CommandAvailabilityIssue::ConditionNotMet,
                )
            }),
    };
    Some(message)
}

fn charge_teleport_mp(
    content: &ContentPack,
    state: &crate::engine::state::WorldState,
    player_id: &str,
    planned: &mut PlannedTurn,
) -> bool {
    const DEFAULT_TELEPORT_MP_COST: u32 = 6;
    let base_cost = content
        .teleports
        .mp_cost
        .unwrap_or(DEFAULT_TELEPORT_MP_COST);
    let discount = crate::engine::skills::skill_mp_discount(
        content,
        state,
        player_id,
        &content.teleports.cost_skills,
    );
    let mp_cost = crate::engine::skills::discounted_mp_cost(base_cost, discount);
    if mp_cost == 0 || !content.stats.actor.contains_key("mp") {
        return true;
    }
    let current_mp = state.actor_stat_u32(player_id, "mp");
    if current_mp < mp_cost {
        planned.events.push(WorldEvent::ActionRejected {
            message: content
                .render_message(
                    "teleport.insufficient_mp",
                    &[
                        ("mp_cost", &mp_cost.to_string()),
                        ("current_mp", &current_mp.to_string()),
                    ],
                )
                .unwrap_or_default(),
        });
        return false;
    }
    planned.events.push(WorldEvent::ActorStatAdjusted {
        actor_id: player_id.to_string(),
        stat: "mp".to_string(),
        delta: -(mp_cost as i32),
    });
    true
}

fn emit_teleport_arrival(
    content: &ContentPack,
    from_room_id: &str,
    target: crate::content::types::ResolvedTeleportTarget,
    planned: &mut PlannedTurn,
) {
    let arrival_key = if target.is_permanent {
        "teleport.platform_arrival"
    } else {
        "teleport.chalk_arrival"
    };
    if let Some(text) = content
        .render_message(arrival_key, &[])
        .filter(|t| !t.trim().is_empty())
    {
        planned.events.push(WorldEvent::NarrativeLine { text });
    }
    if !target.is_permanent {
        planned.events.push(WorldEvent::ChalkAnchorConsumed {
            room_id: target.room_id.clone(),
        });
    }
    if let Some(floor_number) = target.floor_number {
        planned.events.push(WorldEvent::StageEffectApplied {
            effect: WorldEffect::DescendToFloor {
                floor_number: Some(floor_number),
            },
        });
    } else {
        planned.events.push(WorldEvent::PlayerMoved {
            from_room_id: from_room_id.to_string(),
            to_room_id: target.room_id.clone(),
        });
        planned.events.push(WorldEvent::CurrentRoomObserved {
            room_id: target.room_id,
            mode: ObservationMode::Summary,
        });
    }
}
