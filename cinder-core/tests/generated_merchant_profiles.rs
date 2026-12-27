//! Test tier: integration
//!
//! Generated economic loot and merchant NPC hydration through native shop systems.

use cinder_core::content::types::{
    ActorCapability, ActorProfileDefinition, ContentPack, CurrencySettingsDefinition,
    StatDefinition,
};
use cinder_core::engine::dungeon::{
    ActorProfileBrief, DungeonFloorRequest, GeneratedWorld, build_floor_skeleton,
    fallback_floor_spec, materialize_floor,
};
use cinder_core::engine::shop::{available_shop_listings, room_merchant};
use cinder_core::engine::state::WorldState;
use cinder_core::engine::test_fixtures::{minimal_dungeon_fallback_theme, minimal_test_pack};

fn generated_merchant_pack() -> ContentPack {
    let mut pack = minimal_test_pack();
    pack.settings.currency = Some(CurrencySettingsDefinition {
        stat_id: "gold".to_string(),
        label: "Gold".to_string(),
        sell_rate_percent: 50,
    });
    pack.stats.actor.insert(
        "gold".to_string(),
        StatDefinition {
            default: 100,
            min: Some(0),
            max: Some(999_999),
            time_step_minutes: None,
        },
    );
    pack.settings.equipment_slots.extend([
        "weapon".to_string(),
        "armor".to_string(),
        "accessory".to_string(),
    ]);
    pack.actor_profiles.push(ActorProfileDefinition {
        id: "merchant".to_string(),
        description: "A generated dungeon merchant.".to_string(),
        capabilities: vec![ActorCapability::Merchant],
        ..Default::default()
    });
    pack
}

#[test]
fn generated_floor_materializes_trade_goods_and_profile_backed_merchant_stock() {
    let pack = generated_merchant_pack();
    let skeleton = build_floor_skeleton(2, 17);
    let request = DungeonFloorRequest::from_skeleton(&skeleton, 2, "en", "Test", Vec::new())
        .with_fallback_themes(vec![minimal_dungeon_fallback_theme()])
        .with_actor_profiles(vec![ActorProfileBrief {
            id: "merchant".to_string(),
            description: "A generated dungeon merchant.".to_string(),
            combat_role: None,
            capabilities: vec![ActorCapability::Merchant],
        }]);
    let mut spec = fallback_floor_spec(&request).expect("fallback floor");
    spec.npc.merchant_stock.clear();
    let floor = materialize_floor(&skeleton, &spec, &pack);

    let merchant = floor
        .actors
        .iter()
        .find(|actor| actor.has_capability(ActorCapability::Merchant))
        .expect("generated merchant");
    assert_eq!(merchant.shop_inventory.len(), 2);
    for listing in &merchant.shop_inventory {
        assert!(floor.items.iter().any(|item| item.id == listing.item_id));
    }

    let monster_trade_goods: Vec<_> = floor
        .items
        .iter()
        .filter(|item| item.tags.iter().any(|tag| tag == "trade_good"))
        .collect();
    assert_eq!(monster_trade_goods.len(), spec.monsters.len());
    assert!(monster_trade_goods.iter().all(|item| item.value.is_some()));

    let merchant_room = merchant.room_id.clone();
    let mut world = GeneratedWorld::default();
    world.floors.insert(2, floor);
    let mut hydrated = pack;
    world.apply_to(&mut hydrated);
    let mut state = WorldState::new(&hydrated);
    state.current_room_id = merchant_room.clone();

    let merchant = room_merchant(&hydrated, &state, &merchant_room).expect("room merchant");
    assert_eq!(
        available_shop_listings(&hydrated, &state, merchant).len(),
        2
    );
}
