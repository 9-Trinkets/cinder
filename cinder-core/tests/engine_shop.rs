//! Test tier: integration
//!
//! Engine integration tests for content-driven merchant shops (`BuyItem` / `SellItem`).

use cinder_core::content::types::{
    ActionDefinition, ActionPlayerCommand, ActionPlayerInput, ActorCapability, ActorDefinition,
    ActorProfileDefinition, CommandEffect, Condition, ContentPack, CurrencySettingsDefinition,
    ItemDefinition, ItemKind, ShopListing, StatDefinition,
};
use cinder_core::engine::dialogue::ScriptedDialogueGenerator;
use cinder_core::engine::runtime::CinderRuntime;
use cinder_core::engine::state::WorldState;
use cinder_core::engine::test_fixtures::{minimal_test_pack, rebuild_test_pack_indexes};
use std::sync::Arc;

fn shop_pack() -> ContentPack {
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
            default: 50,
            min: Some(0),
            max: Some(999_999),
            time_step_minutes: None,
        },
    );
    pack.settings.equipment_slots.insert("weapon".to_string());

    pack.items.push(ItemDefinition {
        id: "tonic".to_string(),
        label: "Healing Tonic".to_string(),
        kind: ItemKind::Potion,
        value: Some(20),
        ..Default::default()
    });
    pack.items.push(ItemDefinition {
        id: "steel_blade".to_string(),
        label: "Steel Blade".to_string(),
        kind: ItemKind::Weapon,
        equip_slots: vec!["weapon".to_string()],
        value: Some(80),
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
    pack.items.push(ItemDefinition {
        id: "vault_key".to_string(),
        label: "Vault Key".to_string(),
        kind: ItemKind::Key,
        value: None,
        ..Default::default()
    });

    let mut player = ActorDefinition {
        id: pack.settings.combat.player_actor_id.clone(),
        name: "Lyra".to_string(),
        room_id: room_id.clone(),
        ..Default::default()
    };
    player.initial_stats.insert("gold".to_string(), 50);
    player.initial_inventory.insert(
        "magic_stone".to_string(),
        cinder_core::content::types::DropSpec::Always(3),
    );
    player.initial_inventory.insert(
        "vault_key".to_string(),
        cinder_core::content::types::DropSpec::Always(1),
    );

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
                item_id: "steel_blade".to_string(),
                price: Some(70),
                when: vec![Condition::StoryVar("floor_2_discovered".to_string())],
            },
        ],
        ..Default::default()
    };
    pack.apply_actor_profiles(&mut merchant);

    pack.actors = vec![player, merchant];
    for (id, phrase, effect) in [
        ("buy", "buy", CommandEffect::BuyItem),
        ("sell", "sell", CommandEffect::SellItem),
    ] {
        pack.actions.push(ActionDefinition {
            id: id.to_string(),
            command: id.to_string(),
            label: id.to_string(),
            phrases: vec![phrase.to_string()],
            player_enabled: true,
            effects: vec![effect],
            player_command: Some(ActionPlayerCommand {
                advances_time: false,
                input: Some(ActionPlayerInput { required: false }),
                ..Default::default()
            }),
            ..Default::default()
        });
    }
    rebuild_test_pack_indexes(&mut pack);
    pack
}

#[test]
fn buy_and_sell_enforce_currency_gates_trade_good_rates_and_unsellable_keys() {
    let pack = shop_pack();
    let state = WorldState::new(&pack);
    let runtime = CinderRuntime::with_dialogue_generator(
        pack,
        state,
        Arc::new(ScriptedDialogueGenerator::default()),
    )
    .expect("runtime");

    // 1. Buy tonic (20 Gold) -> 30 Gold left, tonic in inventory.
    runtime.run_turn("buy tonic").expect("buy tonic");
    let st = runtime.export_state().unwrap();
    assert_eq!(st.actor_stat("player", "gold"), 30);
    assert!(st.has_item("tonic"));

    // 2. Floor-gated steel_blade is not yet available.
    let gated = runtime.run_turn("buy steel_blade").expect("gated buy");
    assert!(gated.lines.iter().any(|l| l.text.contains("does not sell")));
    assert_eq!(
        runtime.export_state().unwrap().actor_stat("player", "gold"),
        30
    );

    // 3. Sell 1 tonic at 50% rate (+10 Gold -> 40 Gold).
    runtime.run_turn("sell tonic").expect("sell tonic");
    let st = runtime.export_state().unwrap();
    assert_eq!(st.actor_stat("player", "gold"), 40);
    assert!(!st.has_item("tonic"));

    // 4. Sell all 3 Magic Stones (trade_good -> 100% value: 3 * 15 = +45 Gold -> 85 Gold).
    runtime
        .run_turn("sell all magic_stone")
        .expect("sell all stones");
    let st = runtime.export_state().unwrap();
    assert_eq!(st.actor_stat("player", "gold"), 85);
    assert!(!st.has_item("magic_stone"));

    // 5. Vault Key has no value -> cannot be sold.
    let rejected = runtime.run_turn("sell vault_key").expect("sell key");
    assert!(rejected.lines.iter().any(|l| l.text.contains("won't buy")));
    assert!(runtime.export_state().unwrap().has_item("vault_key"));

    // 6. Once floor_2_discovered holds, steel_blade unlocks for 70 Gold (85 -> 15 Gold).
    let mut st = runtime.export_state().unwrap();
    st.story_vars.set_unchecked("floor_2_discovered", "true");
    let runtime = CinderRuntime::with_dialogue_generator(
        runtime.content().clone(),
        st,
        Arc::new(ScriptedDialogueGenerator::default()),
    )
    .expect("runtime 2");
    runtime.run_turn("buy steel_blade").expect("buy blade");
    let after_blade = runtime.export_state().unwrap();
    assert_eq!(after_blade.actor_stat("player", "gold"), 15);
    assert!(after_blade.has_item("steel_blade"));

    // 7. Buying another steel_blade with 15 Gold is rejected.
    let poor = runtime.run_turn("buy steel_blade").expect("insufficient");
    assert!(poor.lines.iter().any(|l| l.text.contains("need 70 Gold")));
    assert_eq!(
        runtime.export_state().unwrap().actor_stat("player", "gold"),
        15
    );
}
