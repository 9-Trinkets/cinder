//! Content-driven merchant shop helpers (listings, currency balance, and
//! appraisal prices).

use crate::content::types::{
    ActorDefinition, ContentPack, CurrencySettingsDefinition, ItemDefinition, ShopListing,
};
use crate::engine::conditions::{ConditionContext, all_hold};
use crate::engine::state::{ActorStance, WorldState};

/// Returns the first living, non-hostile, onstage merchant in `room_id`.
pub fn room_merchant<'a>(
    content: &'a ContentPack,
    state: &'a WorldState,
    room_id: &str,
) -> Option<&'a ActorDefinition> {
    let health_stat = &content.settings.combat.health_stat_id;
    state.actors(content).find(|actor| {
        actor.has_capability(crate::content::types::ActorCapability::Merchant)
            && !actor.shop_inventory.is_empty()
            && !content.is_player_actor(&actor.id)
            && state.actor_is_in_room(content, &actor.id, room_id)
            && !state.actor_is_offstage(content, &actor.id)
            && !state.actor_is_defeated(&actor.id, health_stat)
            && state.stance(&actor.id) != ActorStance::Hostile
    })
}

/// Returns the pack's currency configuration if declared.
pub fn currency_settings(content: &ContentPack) -> Option<&CurrencySettingsDefinition> {
    content.settings.currency.as_ref()
}

/// Returns the player's current currency balance (0 if currency is not configured).
pub fn player_currency(content: &ContentPack, state: &WorldState) -> u32 {
    let Some(currency) = currency_settings(content) else {
        return 0;
    };
    let player_id = &content.settings.combat.player_actor_id;
    state
        .effective_actor_stat(content, player_id, &currency.stat_id)
        .max(0) as u32
}

/// Returns every currently unlocked listing sold by `merchant` along with its
/// resolved item definition and buy price.
pub fn available_shop_listings<'a>(
    content: &'a ContentPack,
    state: &WorldState,
    merchant: &'a ActorDefinition,
) -> Vec<(&'a ShopListing, &'a ItemDefinition, u32)> {
    let ctx = ConditionContext::new(content, state, &state.current_room_id);
    merchant
        .shop_inventory
        .iter()
        .filter(|listing| listing.when.is_empty() || all_hold(&listing.when, &ctx))
        .filter_map(|listing| {
            let item = content.item(&listing.item_id)?;
            let price = listing.price.or(item.value)?;
            Some((listing, item, price))
        })
        .collect()
}

/// Appraisal sell value of a single unit of `item`.
/// - Trade goods (`"trade_good"` tag, e.g. dungeon Magic Stones) appraise at 100% of `value`.
/// - Other valued items (gear, consumables) sell at `currency.sell_rate_percent` (default 50%).
/// - Items without a `value` (such as keys) cannot be sold (`None`).
pub fn item_sell_price(content: &ContentPack, item: &ItemDefinition) -> Option<u32> {
    let value = item.value?;
    if value == 0 {
        return None;
    }
    if item.tags.iter().any(|tag| tag == "trade_good") {
        return Some(value);
    }
    let rate = currency_settings(content).map_or(50, |c| c.sell_rate_percent);
    Some(((u64::from(value) * u64::from(rate)) / 100).max(1) as u32)
}

/// Returns every sellable, unequipped item in the player's inventory as
/// `(item_def, count, unit_sell_price)` sorted by label.
pub fn sellable_inventory_items<'a>(
    content: &'a ContentPack,
    state: &WorldState,
) -> Vec<(&'a ItemDefinition, u32, u32)> {
    let mut items: Vec<(&ItemDefinition, u32, u32)> = state
        .inventory
        .player_inventory
        .iter()
        .filter(|(_, count)| **count > 0)
        .filter_map(|(item_id, count)| {
            let item = content.item(item_id)?;
            let unit_price = item_sell_price(content, item)?;
            Some((item, *count, unit_price))
        })
        .collect();
    items.sort_by(|a, b| a.0.label.cmp(&b.0.label));
    items
}
