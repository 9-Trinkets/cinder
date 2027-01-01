use super::super::types::PlannedTurn;
use super::PlanningContext;
use super::cast::plan_cast_skill_command;
use super::content::plan_content_command;
use super::dialogue::plan_dialogue_command;
use super::erase::plan_erase_command;
use super::observe::{plan_observe_room, plan_observe_target};
use super::shop::{plan_buy_item_command, plan_sell_item_command};
use super::targeted::plan_targeted_state_command;
use super::targetless::plan_targetless_command;
use super::teleport::plan_teleport_command;
use crate::content::types::{
    ActionDefinition, ActionPlayerCommandKind, CommandEffect, CommandOutcomeMode, ContentPack,
};
use crate::engine::turn_runner::planner_handler::items::{
    plan_drop_command, plan_equip_command, plan_take_command, plan_unequip_command,
};

fn plan_interaction_command(
    content: &ContentPack,
    action: &ActionDefinition,
    planner_state: &crate::engine::state::WorldState,
    target: &str,
    planned: &mut PlannedTurn,
) -> bool {
    if let Some(offered) =
        crate::engine::interactions::resolve_interaction(content, planner_state, target)
    {
        let full_id = if let Some(colon_pos) = target.find(':') {
            let after_owner = &target[colon_pos + 1..];
            if after_owner.starts_with(&offered.interaction.id) {
                after_owner.to_string()
            } else {
                offered.interaction.id.clone()
            }
        } else {
            offered.interaction.id.clone()
        };
        planned
            .events
            .push(crate::engine::events::WorldEvent::InteractionUsed {
                owner: offered.owner_key(),
                interaction_id: full_id,
            });
        return true;
    }
    let message = match crate::engine::interactions::declared_elsewhere(
        content,
        &planner_state.current_room_id,
        target,
    ) {
        Some(room_title) => content.render_message(
            "error.cannot_command_here",
            &[("command", target), ("room", room_title)],
        ),
        None => None,
    }
    .unwrap_or_else(|| {
        let usage = action
            .player_command
            .as_ref()
            .map(|metadata| metadata.usage.as_str())
            .unwrap_or_default();
        content
            .presentation
            .error_text
            .unknown_input
            .replace("{raw_input}", target)
            .replace("{available_commands}", usage)
    });
    planned
        .events
        .push(crate::engine::events::WorldEvent::ActionRejected { message });
    false
}

fn plan_command_effects(
    content: &ContentPack,
    action: &ActionDefinition,
    input: Option<&str>,
    context: &PlanningContext<'_>,
    planned: &mut PlannedTurn,
) -> bool {
    if action.has_effect(CommandEffect::MoveActor) && !action.destination_room_id.is_empty() {
        // A fixed-destination move (e.g. descending a ladder) is targetless.
        return plan_targetless_command(content, action, context, planned);
    }
    if action.has_effect(CommandEffect::ObserveRoom) {
        let target = input.unwrap_or_default().trim();
        return if target.is_empty() {
            plan_observe_room(context, planned)
        } else {
            plan_observe_target(content, target, context, planned)
        };
    }
    if action.has_any_effect(&[
        CommandEffect::ObserveFeature,
        CommandEffect::ObserveActor,
        CommandEffect::MoveActor,
        CommandEffect::AttackTarget,
        CommandEffect::RememberWithTargetActor,
    ]) {
        return plan_targeted_state_command(content, action, input, context, planned);
    }
    if action.has_effect(CommandEffect::UseInteraction) {
        let target = input.unwrap_or_default().trim();
        return plan_interaction_command(content, action, context.planner_state, target, planned);
    }
    if action.has_effect(CommandEffect::CastSkill) {
        return plan_cast_skill_command(content, action, input, context, planned);
    }
    if action.has_effect(CommandEffect::BuyItem) {
        return plan_buy_item_command(content, action, input, context, planned);
    }
    if action.has_effect(CommandEffect::SellItem) {
        return plan_sell_item_command(content, action, input, context, planned);
    }
    if let Some(handled) = try_plan_targeted_item_command(content, action, input, context, planned)
    {
        return handled;
    }
    if action.has_any_effect(&[
        CommandEffect::DropItem,
        CommandEffect::PickUpItem,
        CommandEffect::EquipItem,
        CommandEffect::UnequipItem,
        CommandEffect::UseItem,
    ]) {
        return plan_targetless_command(content, action, context, planned);
    }
    panic!(
        "player command '{}' uses command effects without a supported planner effect",
        action.id
    )
}

fn try_plan_targeted_item_command(
    content: &ContentPack,
    action: &ActionDefinition,
    input: Option<&str>,
    context: &PlanningContext<'_>,
    planned: &mut PlannedTurn,
) -> Option<bool> {
    if !action.item_id.is_empty() {
        return None;
    }
    let target = input.unwrap_or_default().trim();
    if action.has_effect(CommandEffect::PickUpItem) {
        Some(plan_take_command(
            content,
            context.planner_state,
            context.current_room_id,
            target,
            planned,
        ))
    } else if action.has_effect(CommandEffect::DropItem) {
        Some(plan_drop_command(
            content,
            context.planner_state,
            target,
            planned,
        ))
    } else if action.has_effect(CommandEffect::EquipItem) {
        Some(plan_equip_command(
            content,
            context.planner_state,
            target,
            planned,
        ))
    } else if action.has_effect(CommandEffect::UnequipItem) {
        Some(plan_unequip_command(
            content,
            context.planner_state,
            target,
            planned,
        ))
    } else {
        None
    }
}

pub(crate) fn plan_authored_command(
    content: &ContentPack,
    command_id: &str,
    input: Option<&str>,
    context: PlanningContext<'_>,
    planned: &mut PlannedTurn,
) -> bool {
    let action = content
        .command(command_id)
        .unwrap_or_else(|| panic!("missing command definition '{command_id}'"));
    let start = planned.events.len();
    let accepted = plan_action(content, action, input, &context, planned);
    if accepted && !action.skill_id.is_empty() && !action.has_effect(CommandEffect::CastSkill) {
        planned.events.insert(
            start,
            crate::engine::events::WorldEvent::PlayerSkillChosen {
                skill_id: action.skill_id.clone(),
                decision_turn: context.planner_state.clock.turn_number,
            },
        );
    }
    accepted
}

fn plan_action(
    content: &ContentPack,
    action: &ActionDefinition,
    input: Option<&str>,
    context: &PlanningContext<'_>,
    planned: &mut PlannedTurn,
) -> bool {
    match action
        .player_command
        .as_ref()
        .map(|metadata| metadata.kind)
        .unwrap_or_default()
    {
        ActionPlayerCommandKind::Teleport => {
            return plan_teleport_command(content, action, input, context, planned);
        }
        ActionPlayerCommandKind::Erase => {
            return plan_erase_command(content, action, input, context, planned);
        }
        ActionPlayerCommandKind::Standard => {}
    }
    if action.outcome_mode == CommandOutcomeMode::Dialogue {
        plan_dialogue_command(content, action, input, context, planned)
    } else if !action.effects.is_empty() {
        plan_command_effects(content, action, input, context, planned)
    } else {
        plan_content_command(content, action, input, context, planned)
    }
}
