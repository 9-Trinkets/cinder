use super::super::PanelOptionData;
use super::{item_group, item_group_order};
use cinder_core::content::types::{ContentPack, ItemDefinition};
use cinder_core::engine::shop::{
    available_shop_listings, currency_settings, player_currency, room_merchant,
    sellable_inventory_items,
};
use cinder_core::engine::state::WorldState;
use std::collections::BTreeMap;

/// Builds the two-step merchant panel (`shop` -> `shop-buy` / `shop-sell`).
pub(super) fn build_shop_panels(
    content: &ContentPack,
    state: &WorldState,
    panel_options: &mut BTreeMap<String, Vec<PanelOptionData>>,
) -> Vec<PanelOptionData> {
    let Some(currency) = currency_settings(content) else {
        return Vec::new();
    };
    let Some(merchant) = room_merchant(content, state, &state.current_room_id) else {
        return Vec::new();
    };
    let balance = player_currency(content, state);
    let listings = available_shop_listings(content, state, merchant);
    let sellable = sellable_inventory_items(content, state);

    let mut buy_options: Vec<PanelOptionData> = listings
        .iter()
        .map(|(_, item, price)| {
            let affordable = balance >= *price;
            let subtitle = if !affordable {
                Some(format!(
                    "Requires {price} {} · {balance} available",
                    currency.label
                ))
            } else {
                let summary = item_shop_summary(content, item);
                Some(if summary.is_empty() {
                    format!("{price} {}", currency.label)
                } else {
                    format!("{price} {} · {summary}", currency.label)
                })
            };
            PanelOptionData {
                id: item.id.clone(),
                title: item.label.clone(),
                subtitle,
                command: affordable.then(|| format!("buy {}", item.id)),
                disabled: !affordable,
                selected: false,
                group: Some(item_group(Some(item)).to_string()),
                panel: None,
                prefill: None,
                count: None,
            }
        })
        .collect();
    buy_options.sort_by_key(|option| item_group_order(option.group.as_deref()));

    let mut sell_options = Vec::new();
    for (item, count, unit_price) in &sellable {
        let group = Some(item_group(Some(item)).to_string());
        let is_trade_good = item.tags.iter().any(|t| t == "trade_good");
        if *count > 1 && is_trade_good {
            let total = unit_price.saturating_mul(*count);
            sell_options.push(PanelOptionData {
                id: format!("all:{}", item.id),
                title: format!("Sell All {}", item.label),
                subtitle: Some(format!(
                    "{count} × {unit_price} {} · {total} {} total",
                    currency.label, currency.label
                )),
                command: Some(format!("sell all {}", item.id)),
                disabled: false,
                selected: false,
                group: group.clone(),
                panel: None,
                prefill: None,
                count: Some(*count),
            });
        }
        sell_options.push(PanelOptionData {
            id: item.id.clone(),
            title: item.label.clone(),
            subtitle: Some(format!("Sell one · {unit_price} {}", currency.label)),
            command: Some(format!("sell {}", item.id)),
            disabled: false,
            selected: false,
            group,
            panel: None,
            prefill: None,
            count: (*count > 1).then_some(*count),
        });
    }
    sell_options.sort_by_key(|option| item_group_order(option.group.as_deref()));

    let buy_count = buy_options.len();
    let sell_count: u32 = sellable.iter().map(|(_, count, _)| *count).sum();
    panel_options.insert("shop-buy".to_string(), buy_options);
    panel_options.insert("shop-sell".to_string(), sell_options);

    vec![
        PanelOptionData {
            id: "buy".to_string(),
            title: "Buy".to_string(),
            subtitle: Some(format!(
                "{buy_count} items available · {balance} {}",
                currency.label
            )),
            command: None,
            disabled: buy_count == 0,
            selected: false,
            group: None,
            panel: (buy_count > 0).then(|| "shop-buy".to_string()),
            prefill: None,
            count: None,
        },
        PanelOptionData {
            id: "sell".to_string(),
            title: "Sell".to_string(),
            subtitle: if sell_count == 0 {
                Some("No sellable items in pack".to_string())
            } else {
                Some(format!("{sell_count} sellable in pack"))
            },
            command: None,
            disabled: sell_count == 0,
            selected: false,
            group: None,
            panel: (sell_count > 0).then(|| "shop-sell".to_string()),
            prefill: None,
            count: None,
        },
    ]
}

fn item_shop_summary(content: &ContentPack, item: &ItemDefinition) -> String {
    if !item.stat_bonuses.is_empty() {
        let mut parts: Vec<String> = item
            .stat_bonuses
            .iter()
            .map(|(stat, bonus)| format!("{} {:+}", content.stat_label(stat), bonus))
            .collect();
        parts.sort();
        return parts.join(", ");
    }
    if let Some(sub) = item
        .use_subtitle
        .as_deref()
        .filter(|s| !s.trim().is_empty())
    {
        return sub.to_string();
    }
    item.description.clone()
}

#[cfg(test)]
mod tests {
    use super::build_shop_panels;
    use cinder_core::content::loader::load_named_pack;
    use cinder_core::content::types::{
        ActorCapability, ActorDefinition, ActorProfileDefinition, CurrencySettingsDefinition,
        DropSpec, ItemDefinition, ItemKind, ShopListing, StatDefinition,
    };
    use cinder_core::engine::dungeon::{
        ActorProfileBrief, DungeonFloorRequest, GeneratedWorld, build_floor_skeleton,
        fallback_floor_spec, materialize_floor,
    };
    use cinder_core::engine::runtime::CinderRuntime;
    use cinder_core::engine::state::WorldState;
    use cinder_core::engine::test_fixtures::{minimal_test_pack, rebuild_test_pack_indexes};
    use std::collections::BTreeMap;

    #[test]
    fn builds_two_step_buy_and_sell_subpanels_with_affordability_and_sell_all() {
        let mut pack = minimal_test_pack();
        let room_id = pack.opening.start_room_id.clone();
        pack.settings.currency = Some(CurrencySettingsDefinition {
            stat_id: "gold".to_string(),
            label: "Gold".to_string(),
            sell_rate_percent: 50,
        });
        pack.stats.actor.insert(
            "gold".to_string(),
            StatDefinition {
                default: 25,
                min: Some(0),
                max: Some(999_999),
                time_step_minutes: None,
            },
        );
        pack.items.push(ItemDefinition {
            id: "tonic".to_string(),
            label: "Herb Draught".to_string(),
            kind: ItemKind::Potion,
            use_subtitle: Some("Restore 18 HP".to_string()),
            value: Some(15),
            ..Default::default()
        });
        pack.items.push(ItemDefinition {
            id: "expensive_sword".to_string(),
            label: "Runed Gladius".to_string(),
            kind: ItemKind::Weapon,
            value: Some(100),
            ..Default::default()
        });
        pack.items.push(ItemDefinition {
            id: "magic_stone".to_string(),
            label: "Magic Stone".to_string(),
            kind: ItemKind::Misc,
            tags: vec!["trade_good".to_string()],
            value: Some(15),
            ..Default::default()
        });
        let mut player = ActorDefinition {
            id: pack.settings.combat.player_actor_id.clone(),
            name: "Lyra".to_string(),
            room_id: room_id.clone(),
            ..Default::default()
        };
        player.initial_stats.insert("gold".to_string(), 25);
        player
            .initial_inventory
            .insert("magic_stone".to_string(), DropSpec::Always(3));
        player
            .initial_inventory
            .insert("tonic".to_string(), DropSpec::Always(1));
        player
            .initial_inventory
            .insert("expensive_sword".to_string(), DropSpec::Always(1));
        pack.actor_profiles.push(ActorProfileDefinition {
            id: "merchant".to_string(),
            capabilities: vec![ActorCapability::Merchant],
            ..Default::default()
        });
        let mut merchant = ActorDefinition {
            id: "maren".to_string(),
            name: "Maren".to_string(),
            room_id,
            profiles: vec!["merchant".to_string()],
            shop_inventory: vec![
                ShopListing {
                    item_id: "tonic".to_string(),
                    price: None,
                    when: Vec::new(),
                },
                ShopListing {
                    item_id: "expensive_sword".to_string(),
                    price: None,
                    when: Vec::new(),
                },
            ],
            ..Default::default()
        };
        pack.apply_actor_profiles(&mut merchant);
        pack.actors = vec![player, merchant];
        rebuild_test_pack_indexes(&mut pack);

        let state = WorldState::new(&pack);
        let mut panels = BTreeMap::new();
        let top = build_shop_panels(&pack, &state, &mut panels);

        assert_eq!(top.len(), 2);
        assert_eq!(top[0].panel.as_deref(), Some("shop-buy"));
        assert_eq!(top[1].panel.as_deref(), Some("shop-sell"));

        let buy = &panels["shop-buy"];
        assert_eq!(buy.len(), 2);
        assert!(buy.iter().all(|option| !option.title.contains('(')));
        assert_eq!(buy[0].id, "expensive_sword");
        assert_eq!(buy[0].group.as_deref(), Some("equipment"));
        assert!(buy[0].disabled);
        assert_eq!(buy[0].command, None);
        assert_eq!(buy[1].id, "tonic");
        assert_eq!(buy[1].group.as_deref(), Some("consumables"));
        assert!(!buy[1].disabled);
        assert_eq!(buy[1].command.as_deref(), Some("buy tonic"));

        let sell = &panels["shop-sell"];
        assert!(sell.iter().all(|option| !option.title.contains('(')));
        let sell_groups: Vec<Option<&str>> = sell.iter().map(|o| o.group.as_deref()).collect();
        assert_eq!(
            sell_groups,
            vec![
                Some("equipment"),
                Some("consumables"),
                Some("other"),
                Some("other"),
            ]
        );
        assert!(
            sell.iter()
                .any(|o| o.command.as_deref() == Some("sell all magic_stone"))
        );
        assert!(
            sell.iter()
                .any(|o| o.command.as_deref() == Some("sell magic_stone"))
        );
    }

    #[test]
    fn generated_merchant_stock_reaches_trade_panels() {
        let mut pack = load_named_pack("lyra", Some("en")).expect("load Lyra");
        let skeleton = build_floor_skeleton(2, 23);
        let dungeon = pack.settings.dungeon.as_ref().expect("dungeon settings");
        let profiles = pack
            .actor_profiles
            .iter()
            .map(|profile| ActorProfileBrief {
                id: profile.id.clone(),
                description: profile.description.clone(),
                combat_role: profile.combat.as_ref().map(|combat| combat.role),
                capabilities: profile.capabilities.clone(),
            })
            .collect();
        let request = DungeonFloorRequest::from_skeleton(&skeleton, 2, "en", "Lyra", Vec::new())
            .with_fallback_content(
                dungeon.fallback_themes.clone(),
                dungeon.fallback_aid_choice.clone(),
            )
            .with_actor_profiles(profiles);
        let spec = fallback_floor_spec(&request).expect("fallback floor");
        let floor = materialize_floor(&skeleton, &spec, &pack);
        let merchant = floor
            .actors
            .iter()
            .find(|actor| actor.has_capability(ActorCapability::Merchant))
            .expect("generated merchant");
        let merchant_room = merchant.room_id.clone();
        let merchant_name = merchant.name.clone();
        let merchant_id = merchant.id.clone();
        let mut world = GeneratedWorld::default();
        world.floors.insert(2, floor);
        world.apply_to(&mut pack);
        let mut state = WorldState::new(&pack);
        state.current_room_id = merchant_room;
        let shop_action = pack.action("shop").expect("shop action");
        assert!(cinder_core::engine::turn_policies::action_is_available(
            &pack,
            &state,
            shop_action,
            &state.current_room_id,
        ));
        let mut panels = BTreeMap::new();

        let top = build_shop_panels(&pack, &state, &mut panels);

        assert_eq!(top.len(), 2);
        assert_eq!(panels["shop-buy"].len(), 2);
        assert!(
            panels["shop-buy"]
                .iter()
                .all(|option| option.id.starts_with("floor_2_merchant_stock_"))
        );
        let runtime = CinderRuntime::from_state(pack, state, false).expect("runtime");
        let snapshot =
            super::super::super::build_ui_snapshot(&runtime, "test", &[]).expect("snapshot");
        assert!(
            !snapshot
                .action_bar_actions
                .iter()
                .any(|action| action.id == "shop")
        );
        let merchant_target = snapshot.panel_options["interact"]
            .iter()
            .find(|option| option.id == format!("actor:{merchant_id}"))
            .expect("merchant interaction target");
        assert_eq!(merchant_target.title, merchant_name);
        let merchant_panel = merchant_target.panel.as_deref().expect("merchant panel");
        assert!(
            snapshot.panel_options[merchant_panel]
                .iter()
                .any(|option| option.title == "Trade" && option.panel.as_deref() == Some("shop"))
        );
    }
}
