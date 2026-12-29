use super::super::context::ReduceCtx;
use super::super::handlers::{
    handle_autonomous_skill_cast, handle_autonomous_strike, handle_autonomous_use_item,
    handle_hostile_heal, handle_hostile_stat_drain, handle_hostile_strike, handle_hostile_summon,
    handle_hostile_telegraph_strike, handle_pair_stat_adjusted,
};
use super::super::movement::handle_room_hazard_triggered;
use crate::engine::events::WorldEvent;

pub(super) fn dispatch(ctx: &mut ReduceCtx<'_>, event: &WorldEvent) -> bool {
    match event {
        WorldEvent::ActorStatAdjusted {
            actor_id,
            stat,
            delta,
        } => {
            if let Err(e) = ctx
                .state
                .adjust_actor_stat(ctx.content, actor_id, stat, *delta)
            {
                eprintln!("[cinder] ActorStatAdjusted error: {e}");
            }
            true
        }
        WorldEvent::SkillSpAwarded {
            actor_id,
            skill_id,
            sp,
        } => {
            crate::engine::reducer::award_actor_skill_sp(
                ctx.state,
                ctx.content,
                actor_id,
                skill_id,
                *sp,
                ctx.lines,
            );
            true
        }
        WorldEvent::PairStatAdjusted {
            participant_a_id,
            participant_b_id,
            stat,
            delta,
        } => {
            handle_pair_stat_adjusted(ctx, participant_a_id, participant_b_id, stat, *delta);
            true
        }
        WorldEvent::SkillCast {
            actor_id,
            skill_id,
            target_actor_id,
            room_id,
        } => {
            crate::engine::reducer::combat::apply_skill_cast(
                ctx.state,
                ctx.content,
                actor_id,
                skill_id,
                target_actor_id.as_deref(),
                room_id,
                ctx.lines,
            );
            true
        }
        WorldEvent::HostileStrike { actor_id } => {
            handle_hostile_strike(ctx, actor_id);
            true
        }
        WorldEvent::HostileHeal {
            actor_id,
            target_id,
            amount,
            message,
        } => {
            handle_hostile_heal(ctx, actor_id, target_id, *amount, message);
            true
        }
        WorldEvent::HostileStatDrain {
            actor_id,
            target_id,
            stat,
            amount,
            message,
        } => {
            handle_hostile_stat_drain(ctx, actor_id, target_id, stat, *amount, message);
            true
        }
        WorldEvent::HostileTelegraphStrike {
            actor_id,
            bonus_damage,
            message,
        } => {
            handle_hostile_telegraph_strike(ctx, actor_id, *bonus_damage, message);
            true
        }
        WorldEvent::HostileSummon {
            actor_id,
            template_id,
            max_active,
            message,
        } => {
            handle_hostile_summon(ctx, actor_id, template_id, *max_active, message);
            true
        }
        WorldEvent::ActorAutonomousStrike {
            actor_id,
            target_id,
        } => {
            handle_autonomous_strike(ctx, actor_id, target_id);
            true
        }
        WorldEvent::ActorAutonomousSkillCast {
            actor_id,
            skill_id,
            target_id,
        } => {
            handle_autonomous_skill_cast(ctx, actor_id, skill_id, target_id.as_deref());
            true
        }
        WorldEvent::ActorAutonomousUseItem { actor_id, item_id } => {
            handle_autonomous_use_item(ctx, actor_id, item_id);
            true
        }
        WorldEvent::RoomHazardTriggered { actor_id, item_id } => {
            handle_room_hazard_triggered(ctx, actor_id, item_id);
            true
        }
        _ => false,
    }
}

pub(super) struct CombatDispatcher;

impl super::handler::DomainDispatcher for CombatDispatcher {
    fn dispatch(&self, ctx: &mut ReduceCtx<'_>, event: &WorldEvent) -> bool {
        dispatch(ctx, event)
    }
}
