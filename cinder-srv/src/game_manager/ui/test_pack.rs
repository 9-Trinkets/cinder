use super::{InventoryItem, PartyMember, UiContext};
use cinder_core::content::types::{BulkTakeGroupDefinition, ContentPack, ItemDefinition};
use cinder_core::engine::runtime::CinderRuntime;
use cinder_core::engine::state::WorldState;
use cinder_core::engine::test_fixtures::{minimal_test_pack, rebuild_test_pack_indexes};

pub(crate) fn ctx_of<'a>(
    runtime: &'a CinderRuntime,
    content: &'a ContentPack,
    state: &'a WorldState,
) -> UiContext<'a> {
    UiContext {
        runtime,
        content,
        state,
    }
}

pub(crate) fn test_party_member(id: &str, label: &str) -> PartyMember {
    PartyMember {
        id: id.to_string(),
        label: label.to_string(),
        title: None,
        order: String::new(),
        level: 1,
        hp: 10,
        hp_max: 10,
        order_panel: format!("party-order:{id}"),
        equipped_items: vec![],
        inventory: vec![],
        skills: vec![],
        in_room: true,
    }
}

pub(crate) fn test_inventory_item(id: &str, label: &str, count: u32) -> InventoryItem {
    InventoryItem {
        id: Some(id.to_string()),
        label: label.to_string(),
        count,
        ..Default::default()
    }
}

/// Synthetic pack with variant items sharing labels + a bulk-take group.
pub(crate) fn variant_items_pack() -> ContentPack {
    let mut pack = minimal_test_pack();
    pack.settings
        .bulk_take_groups
        .push(BulkTakeGroupDefinition {
            id: "husks".to_string(),
            label: "Take All Husks".to_string(),
            plural_noun: "husks".to_string(),
            command: "take all".to_string(),
            phrases: vec!["all husks".to_string(), "husks".to_string()],
            tags: vec!["husk".to_string()],
        });
    pack.items.extend([
        ItemDefinition {
            id: "mite_husk_a".to_string(),
            label: "Slime Mite Husk".to_string(),
            tags: vec!["husk".to_string()],
            ..ItemDefinition::default()
        },
        ItemDefinition {
            id: "mite_husk_b".to_string(),
            label: "Slime Mite Husk".to_string(),
            tags: vec!["husk".to_string()],
            ..ItemDefinition::default()
        },
        ItemDefinition {
            id: "stalker_husk_a".to_string(),
            label: "Slime Stalker Husk".to_string(),
            tags: vec!["husk".to_string()],
            ..ItemDefinition::default()
        },
    ]);
    rebuild_test_pack_indexes(&mut pack);
    pack
}
