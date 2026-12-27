use super::super::combat::actor_display_name;
use super::super::context::ReduceCtx;
use crate::engine::shop::currency_settings;

pub(crate) fn handle_item_bought(
    ctx: &mut ReduceCtx<'_>,
    actor_id: &str,
    merchant_id: &str,
    item_id: &str,
    price: u32,
) {
    let state = &mut *ctx.state;
    let content = ctx.content;
    let lines = &mut *ctx.lines;
    let Some(currency) = currency_settings(content) else {
        return;
    };
    let balance = state
        .effective_actor_stat(content, actor_id, &currency.stat_id)
        .max(0) as u32;
    if balance < price {
        return;
    }
    let _ = state.adjust_actor_stat(content, actor_id, &currency.stat_id, -(price as i32));
    state.add_item(item_id);

    let new_balance = state
        .effective_actor_stat(content, actor_id, &currency.stat_id)
        .max(0);
    let merchant_name = actor_display_name(state, content, merchant_id);
    let item_label = content.item_label(item_id);
    let price_str = price.to_string();
    let balance_str = new_balance.to_string();
    let line = content
        .render_message(
            "shop.bought",
            &[
                ("merchant", merchant_name.as_str()),
                ("item", item_label),
                ("price", price_str.as_str()),
                ("balance", balance_str.as_str()),
                ("currency", currency.label.as_str()),
            ],
        )
        .unwrap_or_else(|| {
            format!(
                "You buy {item_label} from {merchant_name} for {price} {}. ({new_balance} {} remaining)",
                currency.label, currency.label
            )
        });
    lines.narration(line);
}

pub(crate) fn handle_item_sold(
    ctx: &mut ReduceCtx<'_>,
    actor_id: &str,
    merchant_id: &str,
    item_id: &str,
    count: u32,
    total_value: u32,
) {
    let state = &mut *ctx.state;
    let content = ctx.content;
    let lines = &mut *ctx.lines;
    let Some(currency) = currency_settings(content) else {
        return;
    };
    let mut sold = 0u32;
    for _ in 0..count {
        if state.remove_item(item_id) {
            sold += 1;
        } else {
            break;
        }
    }
    if sold == 0 {
        return;
    }
    let payout = if sold == count {
        total_value
    } else {
        (u64::from(total_value) * u64::from(sold) / u64::from(count.max(1))) as u32
    };
    let _ = state.adjust_actor_stat(content, actor_id, &currency.stat_id, payout as i32);
    if content.settings.dungeon.is_some() && payout >= 40 {
        let label = content.item_label(item_id);
        state.generated_world.chronicle.record_deed(format!(
            "Appraised and sold {label} for {payout} {}.",
            currency.label
        ));
        let merchant_mem_id = content.actor_memory_id(merchant_id);
        state.generated_world.chronicle.record_personal_memory(
            merchant_mem_id,
            format!(
                "This adventurer brought you {label} and you paid {payout} {}.",
                currency.label
            ),
        );
    }

    let new_balance = state
        .effective_actor_stat(content, actor_id, &currency.stat_id)
        .max(0);
    let merchant_name = actor_display_name(state, content, merchant_id);
    let item_label = content.item_label(item_id);
    let item_text = if sold > 1 {
        format!("{item_label} ×{sold}")
    } else {
        item_label.to_string()
    };
    let value_str = payout.to_string();
    let balance_str = new_balance.to_string();
    let line = content
        .render_message(
            "shop.sold",
            &[
                ("merchant", merchant_name.as_str()),
                ("item", item_text.as_str()),
                ("value", value_str.as_str()),
                ("balance", balance_str.as_str()),
                ("currency", currency.label.as_str()),
            ],
        )
        .unwrap_or_else(|| {
            format!(
                "You sell {item_text} to {merchant_name} for {payout} {}. ({new_balance} {} total)",
                currency.label, currency.label
            )
        });
    lines.narration(line);
}
