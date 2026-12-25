//! Surround-conversion reducer tests: ring mechanics and resistance scaling.

mod mechanics;
mod resistance;

use super::common::*;
use cinder_core::content::types::{
    ActionDefinition, ActionItemCreation, CombatSettingsDefinition, CommandEffect, ContentPack,
    ItemDefinition, ItemKind, ItemStorageTarget, PackMessage, SkillDefinition,
    SkillParameterScaling, SkillScalingDefinition, StatDefinition, SurroundRule,
};
use cinder_core::engine::reducer::ReducerOutput;
use cinder_core::engine::state::WorldState;
use serde_json::json;
use std::collections::BTreeMap;

pub(super) const REFUSAL: &str = "THE RING DOES NOT HOLD.";
pub(super) const DEFAULT_REFUSAL: &str = "The pattern holds, and the circle does not close.";

/// Pack with a `Resistance` surround rule against the `intelligence` stat
/// (player int 5) and a trace action that drops a marker into the current room.
pub(super) fn surround_test_pack() -> ContentPack {
    surround_test_pack_with_refusal(Some(REFUSAL))
}

/// [`surround_test_pack`] without an authored `surround.refused`, so the
/// refusal falls back to the engine's bundled default.
pub(super) fn surround_test_pack_with_refusal(refusal: Option<&str>) -> ContentPack {
    let mut pack = reducer_test_pack();
    pack.settings.combat = CombatSettingsDefinition {
        player_actor_id: ACTOR_A_ID.to_string(),
        health_stat_id: "stamina".to_string(),
        attack_stat_id: "confidence".to_string(),
        defense_stat_id: "hunger".to_string(),
        ..CombatSettingsDefinition::default()
    };
    pack.settings.surround_rule = SurroundRule::Resistance {
        stat: "intelligence".to_string(),
        skill_id: Some("charm".to_string()),
        bonus_param: Some("charm_bonus".to_string()),
        sp_reward: 10,
    };
    pack.skills.skills.push(SkillDefinition {
        id: "charm".to_string(),
        label: "Charm".to_string(),
        scaling: Some(SkillScalingDefinition {
            parameters: BTreeMap::from([(
                "charm_bonus".to_string(),
                SkillParameterScaling {
                    table: vec![1, 1, 2, 2, 3, 3, 4, 4, 5, 6],
                    ..Default::default()
                },
            )]),
            ..Default::default()
        }),
        ..Default::default()
    });
    pack.settings.equipment_slots = ["ring".to_string()].into_iter().collect();
    pack.stats.actor.insert(
        "intelligence".to_string(),
        StatDefinition {
            default: 3,
            ..StatDefinition::default()
        },
    );
    let alex = pack
        .actors
        .iter_mut()
        .find(|actor| actor.id == ACTOR_A_ID)
        .expect("player actor present");
    alex.initial_stats.insert("intelligence".to_string(), 5);
    pack.actions.push(ActionDefinition {
        id: "trace".to_string(),
        command: "trace".to_string(),
        item_creation: Some(ActionItemCreation {
            creates_item: "marker".to_string(),
            storage: ItemStorageTarget::CurrentRoom,
            ..ActionItemCreation::default()
        }),
        event_text: "{actor_name} draws chalk across the floor.".to_string(),
        ..ActionDefinition::default()
    });
    pack.items.push(ItemDefinition {
        id: "focus-ring".to_string(),
        label: "ring of the open mind".to_string(),
        description: "A warm ring of dark bone.".to_string(),
        kind: ItemKind::Trinket,
        equip_slots: vec!["ring".to_string()],
        stat_bonuses: BTreeMap::from([("intelligence".to_string(), 4)]),
        ..ItemDefinition::default()
    });
    pack.actions.push(ActionDefinition {
        id: "equip-ring".to_string(),
        command: "equip-ring".to_string(),
        effects: vec![CommandEffect::EquipItem],
        item_id: "focus-ring".to_string(),
        event_text: "{actor_name} slips the ring on.".to_string(),
        ..ActionDefinition::default()
    });
    pack.messages.insert(
        "conversion.encircled".to_string(),
        PackMessage::Narration("The {actor} turns toward you, no longer hostile.".to_string()),
    );
    if let Some(refusal) = refusal {
        pack.messages.insert(
            "surround.refused".to_string(),
            PackMessage::Narration(refusal.to_string()),
        );
    }
    pack.hooks.insert(
        "actor.surrounded".to_string(),
        effect_hook(vec![json!({
            "kind": "convert_actor_to_ally",
            "actor_id": "$input.actor_id",
            "follows_player": true,
            "messages": ["conversion.encircled"],
        })]),
    );
    rebuild_test_pack_indexes(&mut pack);
    pack
}

pub(super) fn add_surround_target(pack: &mut ContentPack, id: &str, intelligence: i32, level: u32) {
    let mut target = test_actor(id, id, LOUNGE_ID);
    target
        .initial_stats
        .insert("intelligence".to_string(), intelligence);
    target.level = level;
    pack.actors.push(target);
    rebuild_test_pack_indexes(pack);
}

pub(super) fn trace_marker(state: &mut WorldState, pack: &ContentPack) -> ReducerOutput {
    drive_actor_command(
        state,
        pack,
        "trace",
        ActorCommandInput {
            actor_id: ACTOR_A_ID,
            actor_name: ACTOR_A_NAME,
            room_id: KITCHEN_ID,
            ..ActorCommandInput::default()
        },
    )
}
