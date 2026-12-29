//! Builds a [`PlannedTurn`] from parsed input. The heavy lifting is split by
//! concern: authored commands live in `super::planning`, and the fallback
//! planners (items, party orders, unknown-menu fallbacks) live beside this
//! file.

pub(crate) mod items;
pub(crate) mod menus;
mod party;
#[cfg(test)]
mod planner_tests;

use self::items::{
    plan_drop_command, plan_equip_command, plan_take_command, plan_unequip_command,
    plan_use_command,
};
use self::menus::{plan_unknown_command, try_resolve_menu_choice};
use self::party::{
    plan_follow_command, plan_give_to_party_member, plan_party_order, plan_take_from_party_member,
    plan_transfer_between_party_members,
};
use super::planning::{PlanningContext, plan_authored_command};
use super::types::{AggregatedTurn, PlannedTurn, RouteEnvelope};
use crate::content::types::ContentPack;
use crate::engine::commands::PlayerCommand;
use crate::engine::events::WorldEvent;
use crate::engine::state::WorldState;

pub(super) fn build_planned_turn(
    content: &ContentPack,
    aggregated: AggregatedTurn,
    planner_state: &WorldState,
    turn_number: u32,
) -> (PlannedTurn, bool) {
    let mut planned = PlannedTurn {
        events: vec![],
        pending_dialogue: None,
        grounded_dialogue: None,
        advance_sequences: false,
    };
    let action_advances_turn = if let Some((events, advances_time)) =
        try_resolve_menu_choice(content, planner_state, &aggregated.command.raw_input)
    {
        planned.events.extend(events);
        advances_time
    } else {
        dispatch_player_command(
            content,
            aggregated.command.command,
            &aggregated.command.raw_input,
            &aggregated.world.current_room_id,
            planner_state,
            turn_number,
            &mut planned,
        )
    };
    let advances_time = action_advances_turn && content.settings.player_actions_advance_time;
    planned.events.insert(
        0,
        WorldEvent::TurnStarted {
            turn_number,
            raw_input: aggregated.command.raw_input.clone(),
            advances_time,
        },
    );
    // Scripted sequences play one line per advancing action turn, evaluated
    // after the command's own events resolve in the reducer so sequences whose
    // gates are invalidated (or when the act/game ends) do not fire late.
    planned.advance_sequences = action_advances_turn;
    (planned, advances_time)
}

fn dispatch_player_command(
    content: &ContentPack,
    command: PlayerCommand,
    raw_input: &str,
    current_room_id: &str,
    planner_state: &WorldState,
    turn_number: u32,
    planned: &mut PlannedTurn,
) -> bool {
    match command {
        PlayerCommand::Authored { command_id, input } => plan_authored_command(
            content,
            &command_id,
            input.as_deref(),
            PlanningContext {
                raw_input,
                current_room_id,
                planner_state,
                turn_number,
            },
            planned,
        ),
        PlayerCommand::Take { target } => {
            plan_take_command(content, planner_state, current_room_id, &target, planned)
        }
        PlayerCommand::Drop { target } => {
            plan_drop_command(content, planner_state, &target, planned)
        }
        PlayerCommand::Equip { target } => {
            plan_equip_command(content, planner_state, &target, planned)
        }
        PlayerCommand::Unequip { target } => {
            plan_unequip_command(content, planner_state, &target, planned)
        }
        PlayerCommand::Use { target } => plan_use_command(content, planner_state, &target, planned),
        PlayerCommand::PartyOrder {
            actor_reference,
            order,
        } => plan_party_order(
            content,
            planner_state,
            current_room_id,
            &actor_reference,
            order,
            planned,
        ),
        PlayerCommand::GiveToPartyMember {
            item_target,
            actor_reference,
        } => plan_give_to_party_member(
            content,
            planner_state,
            current_room_id,
            &item_target,
            &actor_reference,
            planned,
        ),
        PlayerCommand::TransferBetweenPartyMembers {
            item_target,
            from_actor_reference,
            to_actor_reference,
        } => plan_transfer_between_party_members(
            content,
            planner_state,
            current_room_id,
            &item_target,
            &from_actor_reference,
            &to_actor_reference,
            planned,
        ),
        PlayerCommand::TakeFromPartyMember {
            item_target,
            actor_reference,
        } => plan_take_from_party_member(
            content,
            planner_state,
            current_room_id,
            &item_target,
            &actor_reference,
            planned,
        ),
        PlayerCommand::Follow { target } => plan_follow_command(
            content,
            planner_state,
            current_room_id,
            target.as_deref(),
            planned,
        ),
        PlayerCommand::Help => {
            planned.events.push(WorldEvent::HelpShown);
            false
        }
        PlayerCommand::Quit => {
            planned.events.push(WorldEvent::ActEnded);
            false
        }
        PlayerCommand::Unknown => plan_unknown_command(content, planner_state, raw_input, planned),
    }
}

pub(super) fn resolve_next_role(
    planned: &PlannedTurn,
    next_menu_intent: impl FnOnce() -> Result<String, String>,
    next_reducer: impl FnOnce() -> Result<String, String>,
) -> Result<RouteEnvelope, String> {
    let next = if planned.pending_dialogue.is_some() {
        next_menu_intent()?
    } else {
        next_reducer()?
    };
    Ok(RouteEnvelope {
        next,
        message: serde_json::to_string(planned).map_err(|error| error.to_string())?,
    })
}
