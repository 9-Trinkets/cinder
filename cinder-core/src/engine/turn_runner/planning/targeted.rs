use super::super::types::PlannedTurn;
use super::PlanningContext;
use super::observe::{plan_move_to_room_target, plan_observe_target};
use crate::content::types::{
    ActionDefinition, CommandEffect, ContentPack, PlayerCommandTargetMode,
};
use crate::engine::commands::{resolve_actor_reference_input, unknown_target_token};
use crate::engine::events::WorldEvent;
use crate::engine::state::{ActorStance, WorldState};

/// Attacking an ally is never allowed: emit a locale-authored rejection when
/// the pack defines one, otherwise a silent rejection (the mechanism still
/// blocks the attack and its time advance).
fn ally_attack_rejection(
    content: &ContentPack,
    state: &WorldState,
    action: &ActionDefinition,
    actor_id: &str,
    actor_name: &str,
) -> Option<WorldEvent> {
    if !action.has_effect(CommandEffect::AttackTarget) {
        return None;
    }
    if state.stance(actor_id) != ActorStance::Allied {
        return None;
    }
    Some(WorldEvent::ActionRejected {
        message: content
            .render_message("combat.cannot_attack_ally", &[("actor", actor_name)])
            .unwrap_or_default(),
    })
}

pub(super) fn plan_targeted_state_command(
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
    let metadata = action
        .player_command
        .as_ref()
        .unwrap_or_else(|| panic!("action '{}' should define player_command", action.id));
    match metadata.target_mode {
        PlayerCommandTargetMode::RoomReference => plan_move_to_room_target(
            content,
            input.unwrap_or_default().trim(),
            metadata.advances_time,
            context,
            planned,
        ),
        PlayerCommandTargetMode::ActorOrFeatureReference => {
            plan_observe_target(content, input.unwrap_or_default().trim(), context, planned)
        }
        PlayerCommandTargetMode::ActorReference => {
            let remainder = input.unwrap_or_default().trim();
            if remainder.is_empty() {
                let actors_here: Vec<_> = content
                    .actors
                    .iter()
                    .filter(|actor| {
                        context
                            .planner_state
                            .actor_room_id(&actor.id, &actor.room_id)
                            == context.current_room_id
                    })
                    .collect();
                if actors_here.len() == 1 {
                    let actor = &actors_here[0];
                    if let Some(rejection) = ally_attack_rejection(
                        content,
                        context.planner_state,
                        action,
                        &actor.id,
                        &actor.name,
                    ) {
                        planned.events.push(rejection);
                        return false;
                    }
                    let room_id = context.current_room_id.to_string();
                    let actor_name = content.opening.title.as_str();
                    planned.events.push(WorldEvent::ActorCommandUsed {
                        actor_id: content.settings.combat.player_actor_id.clone(),
                        actor_name: actor_name.to_string(),
                        room_id,
                        command_id: action.id.clone(),
                        target_room_id: None,
                        target_actor_id: Some(actor.id.clone()),
                        target_actor_name: Some(actor.name.clone()),
                        context_label: None,
                        feature_id: None,
                        consumable_id: None,
                        freeform_text: None,
                    });
                    if metadata.advances_time {
                        planned.events.push(WorldEvent::TurnStarted {
                            turn_number: context.turn_number,
                            raw_input: context.raw_input.to_string(),
                            advances_time: true,
                        });
                    }
                    true
                } else if actors_here.is_empty() {
                    planned.events.push(WorldEvent::ActionRejected {
                        message: content
                            .render_message("error.no_target", &[])
                            .unwrap_or_default(),
                    });
                    false
                } else {
                    let names: Vec<&str> = actors_here.iter().map(|a| a.name.as_str()).collect();
                    planned.events.push(WorldEvent::ActionRejected {
                        message: content
                            .render_message(
                                "error.target_required",
                                &[("actors", content.join_list(&names).as_str())],
                            )
                            .unwrap_or_default(),
                    });
                    false
                }
            } else if let Some(resolved) = resolve_actor_reference_input(
                content,
                context.planner_state,
                context.current_room_id,
                remainder,
            ) {
                if resolved.actor_in_room {
                    if let Some(rejection) = ally_attack_rejection(
                        content,
                        context.planner_state,
                        action,
                        &resolved.actor_id,
                        &resolved.actor_name,
                    ) {
                        planned.events.push(rejection);
                        return false;
                    }
                    let room_id = context.current_room_id.to_string();
                    let actor_name = content.opening.title.as_str();
                    planned.events.push(WorldEvent::ActorCommandUsed {
                        actor_id: content.settings.combat.player_actor_id.clone(),
                        actor_name: actor_name.to_string(),
                        room_id,
                        command_id: action.id.clone(),
                        target_room_id: None,
                        target_actor_id: Some(resolved.actor_id),
                        target_actor_name: Some(resolved.actor_name),
                        context_label: None,
                        feature_id: None,
                        consumable_id: None,
                        freeform_text: None,
                    });
                    if metadata.advances_time {
                        planned.events.push(WorldEvent::TurnStarted {
                            turn_number: context.turn_number,
                            raw_input: context.raw_input.to_string(),
                            advances_time: true,
                        });
                    }
                    true
                } else {
                    planned.events.push(WorldEvent::ActionRejected {
                        message: content.render_template(
                            &content.presentation.error_text.actor_not_here,
                            &[("actor_name", resolved.actor_name.as_str())],
                        ),
                    });
                    false
                }
            } else {
                planned.events.push(WorldEvent::ActionRejected {
                    message: content.render_template(
                        &content.presentation.error_text.actor_unknown,
                        &[("target", unknown_target_token(remainder).as_str())],
                    ),
                });
                false
            }
        }
        PlayerCommandTargetMode::RangedActorReference => {
            let current_map = content.map_for_room(context.current_room_id);
            let remainder = input.unwrap_or_default().trim();
            if remainder.is_empty() {
                let hostiles: Vec<_> = context
                    .planner_state
                    .actors(content)
                    .filter(|actor| {
                        if content.is_player_actor(&actor.id)
                            || context.planner_state.stance(&actor.id) != ActorStance::Hostile
                            || context.planner_state.actor_is_defeated(
                                &actor.id,
                                &content.settings.combat.health_stat_id,
                            )
                            || context.planner_state.actor_is_offstage(content, &actor.id)
                        {
                            return false;
                        }
                        if let Some(map) = current_map {
                            let room_id = context
                                .planner_state
                                .actor_room_id(&actor.id, &actor.room_id);
                            if !map.rooms.iter().any(|r| r.room_id == room_id) {
                                return false;
                            }
                        }
                        true
                    })
                    .collect();
                if hostiles.len() == 1 {
                    let actor = &hostiles[0];
                    let room_id = context.current_room_id.to_string();
                    let actor_name = content.opening.title.as_str();
                    planned.events.push(WorldEvent::ActorCommandUsed {
                        actor_id: content.settings.combat.player_actor_id.clone(),
                        actor_name: actor_name.to_string(),
                        room_id,
                        command_id: action.id.clone(),
                        target_room_id: None,
                        target_actor_id: Some(actor.id.clone()),
                        target_actor_name: Some(actor.name.clone()),
                        context_label: None,
                        feature_id: None,
                        consumable_id: None,
                        freeform_text: None,
                    });
                    if metadata.advances_time {
                        planned.events.push(WorldEvent::TurnStarted {
                            turn_number: context.turn_number,
                            raw_input: context.raw_input.to_string(),
                            advances_time: true,
                        });
                    }
                    true
                } else if hostiles.is_empty() {
                    planned.events.push(WorldEvent::ActionRejected {
                        message: content
                            .render_message("error.no_target", &[])
                            .unwrap_or_default(),
                    });
                    false
                } else {
                    let names: Vec<&str> = hostiles.iter().map(|a| a.name.as_str()).collect();
                    planned.events.push(WorldEvent::ActionRejected {
                        message: content
                            .render_message(
                                "error.target_required",
                                &[("actors", content.join_list(&names).as_str())],
                            )
                            .unwrap_or_default(),
                    });
                    false
                }
            } else if let Some(resolved) = resolve_actor_reference_input(
                content,
                context.planner_state,
                context.current_room_id,
                remainder,
            ) {
                if let Some(rejection) = ally_attack_rejection(
                    content,
                    context.planner_state,
                    action,
                    &resolved.actor_id,
                    &resolved.actor_name,
                ) {
                    planned.events.push(rejection);
                    return false;
                }
                if context
                    .planner_state
                    .actor_is_offstage(content, &resolved.actor_id)
                    || context.planner_state.actor_is_defeated(
                        &resolved.actor_id,
                        &content.settings.combat.health_stat_id,
                    )
                {
                    planned.events.push(WorldEvent::ActionRejected {
                        message: content.render_template(
                            &content.presentation.error_text.actor_not_here,
                            &[("actor_name", resolved.actor_name.as_str())],
                        ),
                    });
                    return false;
                }
                if let Some(map) = current_map {
                    let target_actor = context.planner_state.actor(content, &resolved.actor_id);
                    let static_room = target_actor.map(|a| a.room_id.as_str()).unwrap_or_default();
                    let target_room = context
                        .planner_state
                        .actor_room_id(&resolved.actor_id, static_room);
                    if !map.rooms.iter().any(|r| r.room_id == target_room) {
                        planned.events.push(WorldEvent::ActionRejected {
                            message: content
                                .render_message(
                                    "error.target_out_of_range",
                                    &[("actor", &resolved.actor_name)],
                                )
                                .unwrap_or_else(|| {
                                    format!("{} is too far away to target.", resolved.actor_name)
                                }),
                        });
                        return false;
                    }
                }
                let room_id = context.current_room_id.to_string();
                let actor_name = content.opening.title.as_str();
                planned.events.push(WorldEvent::ActorCommandUsed {
                    actor_id: content.settings.combat.player_actor_id.clone(),
                    actor_name: actor_name.to_string(),
                    room_id,
                    command_id: action.id.clone(),
                    target_room_id: None,
                    target_actor_id: Some(resolved.actor_id),
                    target_actor_name: Some(resolved.actor_name),
                    context_label: None,
                    feature_id: None,
                    consumable_id: None,
                    freeform_text: None,
                });
                if metadata.advances_time {
                    planned.events.push(WorldEvent::TurnStarted {
                        turn_number: context.turn_number,
                        raw_input: context.raw_input.to_string(),
                        advances_time: true,
                    });
                }
                true
            } else {
                planned.events.push(WorldEvent::ActionRejected {
                    message: content.render_template(
                        &content.presentation.error_text.actor_unknown,
                        &[("target", unknown_target_token(remainder).as_str())],
                    ),
                });
                false
            }
        }
        other => panic!(
            "stateful player command '{}' has unsupported target_mode '{other:?}'",
            action.id
        ),
    }
}
