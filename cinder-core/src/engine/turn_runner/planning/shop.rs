use super::super::types::PlannedTurn;
use super::PlanningContext;
use crate::content::types::{ActionDefinition, ContentPack, ItemDefinition};
use crate::engine::events::WorldEvent;
use crate::engine::shop::{
    available_shop_listings, currency_settings, item_sell_price, player_currency, room_merchant,
    sellable_inventory_items,
};

/// Plans a `buy <item>` command against a merchant in the current room.
pub(super) fn plan_buy_item_command(
    content: &ContentPack,
    action: &ActionDefinition,
    input: Option<&str>,
    context: &PlanningContext<'_>,
    planned: &mut PlannedTurn,
) -> bool {
    let Some((merchant, currency)) = resolve_merchant_and_currency(content, context, planned)
    else {
        return false;
    };
    let query = input.unwrap_or_default().trim();
    if query.is_empty() {
        let message = content
            .render_message("shop.buy_usage", &[("merchant", merchant.name.as_str())])
            .unwrap_or_else(|| format!("Buy what from {}?", merchant.name));
        planned.events.push(WorldEvent::ActionRejected { message });
        return false;
    }

    let listings = available_shop_listings(content, context.planner_state, merchant);
    let Some((_, item, price)) = listings
        .into_iter()
        .find(|(_, item, _)| item_matches_query(item, query))
    else {
        let message = content
            .render_message(
                "shop.unknown_item",
                &[("merchant", merchant.name.as_str()), ("item", query)],
            )
            .unwrap_or_else(|| format!("{} does not sell '{query}'.", merchant.name));
        planned.events.push(WorldEvent::ActionRejected { message });
        return false;
    };

    let balance = player_currency(content, context.planner_state);
    if balance < price {
        let price_str = price.to_string();
        let balance_str = balance.to_string();
        let message = content
            .render_message(
                "shop.insufficient_funds",
                &[
                    ("item", item.label.as_str()),
                    ("price", price_str.as_str()),
                    ("balance", balance_str.as_str()),
                    ("currency", currency.label.as_str()),
                ],
            )
            .unwrap_or_else(|| {
                format!(
                    "You need {price} {} to buy {} (you have {balance}).",
                    currency.label, item.label
                )
            });
        planned.events.push(WorldEvent::ActionRejected { message });
        return false;
    }

    planned.events.push(WorldEvent::ItemBought {
        actor_id: content.settings.combat.player_actor_id.clone(),
        merchant_id: merchant.id.clone(),
        item_id: item.id.clone(),
        price,
    });
    maybe_advance_turn(action, context, planned);
    true
}

/// Plans a `sell [all] <item>` command against a merchant in the current room.
pub(super) fn plan_sell_item_command(
    content: &ContentPack,
    action: &ActionDefinition,
    input: Option<&str>,
    context: &PlanningContext<'_>,
    planned: &mut PlannedTurn,
) -> bool {
    let Some((merchant, _currency)) = resolve_merchant_and_currency(content, context, planned)
    else {
        return false;
    };
    let raw = input.unwrap_or_default().trim();
    if raw.is_empty() {
        let message = content
            .render_message("shop.sell_usage", &[("merchant", merchant.name.as_str())])
            .unwrap_or_else(|| format!("Sell what to {}?", merchant.name));
        planned.events.push(WorldEvent::ActionRejected { message });
        return false;
    }

    let (sell_all, query) = split_sell_all(raw);
    let carried: Vec<(&ItemDefinition, u32)> = context
        .planner_state
        .inventory
        .player_inventory
        .iter()
        .filter(|(_, count)| **count > 0)
        .filter_map(|(id, count)| content.item(id).map(|item| (item, *count)))
        .collect();

    let Some((item, owned_count)) = carried
        .into_iter()
        .find(|(item, _)| item_matches_query(item, query))
    else {
        // Also check sellable list fallback for pluralized trade good queries
        let sellable = sellable_inventory_items(content, context.planner_state);
        if let Some((item, owned_count, unit_price)) = sellable
            .into_iter()
            .find(|(item, _, _)| item_matches_query(item, query))
        {
            return emit_sell_event(
                content,
                action,
                context,
                merchant.id.as_str(),
                item,
                if sell_all { owned_count } else { 1 },
                unit_price,
                planned,
            );
        }
        let message = content
            .render_message("shop.not_carrying", &[("item", query)])
            .unwrap_or_else(|| format!("You aren't carrying '{query}' to sell."));
        planned.events.push(WorldEvent::ActionRejected { message });
        return false;
    };

    let Some(unit_price) = item_sell_price(content, item) else {
        let message = content
            .render_message(
                "shop.cannot_sell",
                &[
                    ("merchant", merchant.name.as_str()),
                    ("item", item.label.as_str()),
                ],
            )
            .unwrap_or_else(|| format!("{} won't buy {}.", merchant.name, item.label));
        planned.events.push(WorldEvent::ActionRejected { message });
        return false;
    };

    let count = if sell_all { owned_count } else { 1 };
    emit_sell_event(
        content,
        action,
        context,
        &merchant.id,
        item,
        count,
        unit_price,
        planned,
    )
}

#[allow(clippy::too_many_arguments)]
fn emit_sell_event(
    content: &ContentPack,
    action: &ActionDefinition,
    context: &PlanningContext<'_>,
    merchant_id: &str,
    item: &ItemDefinition,
    count: u32,
    unit_price: u32,
    planned: &mut PlannedTurn,
) -> bool {
    planned.events.push(WorldEvent::ItemSold {
        actor_id: content.settings.combat.player_actor_id.clone(),
        merchant_id: merchant_id.to_string(),
        item_id: item.id.clone(),
        count,
        total_value: unit_price.saturating_mul(count),
    });
    maybe_advance_turn(action, context, planned);
    true
}

fn resolve_merchant_and_currency<'a>(
    content: &'a ContentPack,
    context: &'a PlanningContext<'a>,
    planned: &mut PlannedTurn,
) -> Option<(
    &'a crate::content::types::ActorDefinition,
    &'a crate::content::types::CurrencySettingsDefinition,
)> {
    let Some(currency) = currency_settings(content) else {
        planned.events.push(WorldEvent::ActionRejected {
            message: "There is no merchant trading here.".to_string(),
        });
        return None;
    };
    let Some(merchant) = room_merchant(content, context.planner_state, context.current_room_id)
    else {
        let message = content
            .render_message("shop.no_merchant", &[])
            .unwrap_or_else(|| "There is no merchant here to trade with.".to_string());
        planned.events.push(WorldEvent::ActionRejected { message });
        return None;
    };
    Some((merchant, currency))
}

fn split_sell_all(raw: &str) -> (bool, &str) {
    let lower = raw.to_ascii_lowercase();
    if let Some(rest) = lower.strip_prefix("all ") {
        let offset = raw.len() - rest.len();
        (true, raw[offset..].trim())
    } else {
        (false, raw)
    }
}

fn item_matches_query(item: &ItemDefinition, query: &str) -> bool {
    let q = query.trim().to_ascii_lowercase();
    if q.is_empty() {
        return false;
    }
    item.id.eq_ignore_ascii_case(&q)
        || item.label.eq_ignore_ascii_case(&q)
        || item.aliases.iter().any(|a| a.eq_ignore_ascii_case(&q))
        || item.label.to_ascii_lowercase().contains(&q)
}

fn maybe_advance_turn(
    action: &ActionDefinition,
    context: &PlanningContext<'_>,
    planned: &mut PlannedTurn,
) {
    let advances_time = action
        .player_command
        .as_ref()
        .is_some_and(|meta| meta.advances_time);
    if advances_time {
        planned.events.push(WorldEvent::TurnStarted {
            turn_number: context.turn_number,
            raw_input: context.raw_input.to_string(),
            advances_time: true,
        });
    }
}
