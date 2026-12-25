use crate::content::types::{CommandEffect, Condition};

use super::{AvailabilityContext, AvailabilityRule, CommandAvailabilityIssue, CommandItemState};

struct SkillGate;

impl AvailabilityRule for SkillGate {
    fn check(&self, ctx: &AvailabilityContext<'_>) -> Result<(), CommandAvailabilityIssue> {
        if !ctx.action.skill_id.is_empty()
            && !ctx
                .state
                .actor_has_skill(ctx.actor_id, &ctx.action.skill_id)
        {
            return Err(CommandAvailabilityIssue::MissingSkill);
        }
        Ok(())
    }
}

struct ConditionGate;

impl AvailabilityRule for ConditionGate {
    fn check(&self, ctx: &AvailabilityContext<'_>) -> Result<(), CommandAvailabilityIssue> {
        let cond_ctx =
            crate::engine::conditions::ConditionContext::new(ctx.content, ctx.state, ctx.room_id);
        for condition in &ctx.action.available.when {
            if !crate::engine::conditions::holds(condition, &cond_ctx) {
                return Err(match condition {
                    Condition::Carries(item_id) => {
                        CommandAvailabilityIssue::MissingItem(item_id.clone())
                    }
                    Condition::InRoom(room_id) => {
                        CommandAvailabilityIssue::WrongRoom(room_id.clone())
                    }
                    _ => CommandAvailabilityIssue::ConditionNotMet,
                });
            }
        }
        Ok(())
    }
}

struct CooldownGate;

impl AvailabilityRule for CooldownGate {
    fn check(&self, ctx: &AvailabilityContext<'_>) -> Result<(), CommandAvailabilityIssue> {
        let remaining = ctx.state.action_cooldown_remaining(&ctx.action.id);
        if remaining > 0 {
            return Err(CommandAvailabilityIssue::OnCooldown {
                remaining_turns: remaining,
            });
        }
        Ok(())
    }
}

/// Item-state gating derived from the effect, so content never has to restate
/// the obvious: equipping/using needs the item in the inventory, unequipping
/// needs it worn, dropping needs it held.
struct EffectStateGate;

impl AvailabilityRule for EffectStateGate {
    fn check(&self, ctx: &AvailabilityContext<'_>) -> Result<(), CommandAvailabilityIssue> {
        let action = ctx.action;
        if action.has_effect(CommandEffect::DropItem)
            && !action.item_id.is_empty()
            && !ctx.state.has_item(&action.item_id)
        {
            return Err(CommandAvailabilityIssue::ItemState(
                CommandItemState::NoneHeld(action.item_id.clone()),
            ));
        }
        if action.has_effect(CommandEffect::EquipItem) && !action.item_id.is_empty() {
            let equipped = ctx
                .content
                .item(&action.item_id)
                .is_some_and(|item| ctx.state.item_is_equipped(item));
            if equipped {
                return Err(CommandAvailabilityIssue::ItemState(
                    CommandItemState::AlreadyEquipped(action.item_id.clone()),
                ));
            }
            if !ctx.state.has_item(&action.item_id) {
                return Err(CommandAvailabilityIssue::ItemState(
                    CommandItemState::NoneHeld(action.item_id.clone()),
                ));
            }
        }
        if action.has_effect(CommandEffect::UnequipItem) && !action.item_id.is_empty() {
            let equipped = ctx
                .content
                .item(&action.item_id)
                .is_some_and(|item| ctx.state.item_is_equipped(item));
            if !equipped {
                return Err(CommandAvailabilityIssue::ItemState(
                    CommandItemState::NotEquipped(action.item_id.clone()),
                ));
            }
        }
        if action.has_effect(CommandEffect::UseItem)
            && !action.item_id.is_empty()
            && !ctx.state.has_item(&action.item_id)
        {
            return Err(CommandAvailabilityIssue::ItemState(
                CommandItemState::NoneHeld(action.item_id.clone()),
            ));
        }
        Ok(())
    }
}

/// The ordered rule chain shared by every availability query. Later entries only
/// run when earlier ones pass, so the first failure is the most fundamental
/// blocker and its message is the most useful one.
pub(super) fn availability_rules() -> [&'static dyn AvailabilityRule; 4] {
    [&SkillGate, &ConditionGate, &CooldownGate, &EffectStateGate]
}
