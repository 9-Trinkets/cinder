use super::super::context::ReduceCtx;
use super::super::equipment;
use super::super::handlers::{
    handle_item_acquired, handle_item_bought, handle_item_consumed, handle_item_sold,
    handle_item_transferred, handle_player_dropped_item, handle_player_took_all_items,
    handle_player_took_item, handle_player_used_item,
};
use crate::content::types::{ContentPack, ItemStorageTarget};
use crate::engine::events::WorldEvent;
use crate::engine::state::WorldState;

pub(super) fn dispatch(ctx: &mut ReduceCtx<'_>, event: &WorldEvent) -> bool {
    match event {
        WorldEvent::PlayerTookItem {
            item_id,
            feature_id,
        } => {
            handle_player_took_item(ctx, item_id, feature_id.as_deref());
            true
        }
        WorldEvent::PlayerTookAllItems { items } => {
            handle_player_took_all_items(ctx, items);
            true
        }
        WorldEvent::PlayerDroppedItem { item_id } => {
            handle_player_dropped_item(ctx, item_id);
            true
        }
        WorldEvent::PlayerEquippedItem { item_id } => {
            equipment::apply_equip(&mut *ctx.state, ctx.content, item_id, &mut *ctx.lines);
            true
        }
        WorldEvent::PlayerUnequippedItem { item_id } => {
            equipment::apply_unequip(&mut *ctx.state, ctx.content, item_id, &mut *ctx.lines);
            true
        }
        WorldEvent::PlayerUsedItem { item_id } => {
            handle_player_used_item(&mut *ctx.state, ctx.content, item_id, &mut *ctx.lines);
            true
        }
        WorldEvent::ItemTransferred {
            item_id,
            from_actor_id,
            to_actor_id,
            initiator_actor_id,
        } => {
            handle_item_transferred(
                &mut *ctx.state,
                ctx.content,
                item_id,
                from_actor_id,
                to_actor_id,
                initiator_actor_id.as_deref(),
                &mut *ctx.lines,
            );
            true
        }
        WorldEvent::ItemAcquired { item_id, storage } => {
            handle_item_acquired(ctx, item_id, *storage);
            true
        }
        WorldEvent::ItemConsumed {
            item_id,
            storage,
            consumer_id,
            consumer_name,
        } => {
            handle_item_consumed(
                ctx,
                item_id,
                *storage,
                consumer_id.as_deref(),
                consumer_name.as_deref(),
            );
            true
        }
        WorldEvent::ChalkAnchorConsumed { room_id } => {
            handle_chalk_anchor_consumed(&mut *ctx.state, ctx.content, room_id);
            true
        }
        WorldEvent::ItemBought {
            actor_id,
            merchant_id,
            item_id,
            price,
        } => {
            handle_item_bought(ctx, actor_id, merchant_id, item_id, *price);
            true
        }
        WorldEvent::ItemSold {
            actor_id,
            merchant_id,
            item_id,
            count,
            total_value,
        } => {
            handle_item_sold(ctx, actor_id, merchant_id, item_id, *count, *total_value);
            true
        }
        _ => false,
    }
}

fn handle_chalk_anchor_consumed(state: &mut WorldState, content: &ContentPack, room_id: &str) {
    state.remove_chalk_anchor(room_id);
    for item in content.items.iter().filter(|item| item.teleport_anchor) {
        state.remove_item_from_storage(&item.id, ItemStorageTarget::CurrentRoom, room_id);
    }
}

pub(super) struct ItemsDispatcher;

impl super::handler::DomainDispatcher for ItemsDispatcher {
    fn dispatch(&self, ctx: &mut ReduceCtx<'_>, event: &WorldEvent) -> bool {
        dispatch(ctx, event)
    }
}
