//! Shared reducer integration-test fixtures.

use cinder_core::content::types::{
    ActionDefinition, ActorDefinition, ActorPromptContext, CommandEffect, CommandInputMode,
    ContentPack, ContentSettingsDefinition, OpeningDefinition, PresentationDefinition,
    RoomDefinition, RoomExitDefinition, RoomFeatureDefinition, StatDefinition, StatsDefinition,
};
pub use cinder_core::engine::test_fixtures::{minimal_test_pack, rebuild_test_pack_indexes};
use serde_json::json;
use std::collections::BTreeMap;

pub const ACTOR_A_ID: &str = "alex";
pub const ACTOR_A_NAME: &str = "Alex";
pub const ACTOR_B_ID: &str = "blair";
pub const ACTOR_B_NAME: &str = "Blair";
pub const ACTOR_C_ID: &str = "casey";
pub const ACTOR_C_NAME: &str = "Casey";
pub const LOUNGE_ID: &str = "lounge";
pub const LOUNGE_TITLE: &str = "Lounge";
pub const KITCHEN_ID: &str = "kitchen";
pub const KITCHEN_TITLE: &str = "Kitchen";
pub const SOFA_ID: &str = "sofa";
pub const SOFA_LABEL: &str = "long sofa";

pub fn reducer_test_pack() -> ContentPack {
    let mut pack = minimal_test_pack();
    pack.settings = ContentSettingsDefinition {
        tick_minutes_per_turn: 1,
        ..ContentSettingsDefinition::default()
    };
    pack.opening = OpeningDefinition {
        id: "reducer-test".to_string(),
        start_room_id: LOUNGE_ID.to_string(),
        ..OpeningDefinition::default()
    };
    pack.beats = Default::default();
    pack.menus.clear();
    pack.movies.clear();
    pack.items.clear();
    pack.presentation = reducer_test_presentation();
    pack.rooms = vec![
        RoomDefinition {
            items: Default::default(),
            id: LOUNGE_ID.to_string(),
            title: LOUNGE_TITLE.to_string(),
            summary: "A comfortable lounge.".to_string(),
            inspect_text: "The lounge feels lived in.".to_string(),
            features: vec![RoomFeatureDefinition {
                id: SOFA_ID.to_string(),
                label: SOFA_LABEL.to_string(),
                aliases: vec!["sofa".to_string()],
                items: Default::default(),
                items_text: String::new(),
                inspect_text: "The sofa looks like the room's best place to rest.".to_string(),
                ..Default::default()
            }],
            exits: vec![RoomExitDefinition {
                room_id: KITCHEN_ID.to_string(),
                label: KITCHEN_TITLE.to_string(),
                aliases: vec!["kitchen".to_string()],
                menu_label: None,
                when: Vec::new(),
            }],
            descriptions: vec![],
            floor: None,
            overlook: false,
            safe: false,
        },
        RoomDefinition {
            items: Default::default(),
            id: KITCHEN_ID.to_string(),
            title: KITCHEN_TITLE.to_string(),
            summary: "A quiet kitchen.".to_string(),
            inspect_text: "The kitchen is tidy and bright.".to_string(),
            features: vec![],
            exits: vec![RoomExitDefinition {
                room_id: LOUNGE_ID.to_string(),
                label: LOUNGE_TITLE.to_string(),
                aliases: vec!["lounge".to_string()],
                menu_label: None,
                when: Vec::new(),
            }],
            descriptions: vec![],
            floor: None,
            overlook: false,
            safe: false,
        },
    ];
    pack.actors = vec![
        test_actor(ACTOR_A_ID, ACTOR_A_NAME, LOUNGE_ID),
        test_actor(ACTOR_B_ID, ACTOR_B_NAME, LOUNGE_ID),
        test_actor(ACTOR_C_ID, ACTOR_C_NAME, KITCHEN_ID),
    ];
    pack.stats = reducer_test_stats();
    pack.actions = vec![
        ActionDefinition {
            id: "act".to_string(),
            command: "act".to_string(),
            input_mode: CommandInputMode::FreeformText,
            effects: vec![CommandEffect::RememberInRoom],
            ..ActionDefinition::default()
        },
        ActionDefinition {
            id: "hug".to_string(),
            command: "hug".to_string(),
            hook_id: "actor.hugged".to_string(),
            event_text: "{actor_name} hugs {target_actor_name}.".to_string(),
            ..ActionDefinition::default()
        },
        ActionDefinition {
            id: "rest".to_string(),
            command: "rest".to_string(),
            hook_id: "actor.rested".to_string(),
            event_text: "{actor_name} takes a quiet moment to rest on the {context_label}."
                .to_string(),
            ..ActionDefinition::default()
        },
        ActionDefinition {
            id: "move".to_string(),
            command: "move".to_string(),
            effects: vec![CommandEffect::MoveActor],
            event_text: "{actor_name} heads to the {target_room_title}.".to_string(),
            ..ActionDefinition::default()
        },
    ];
    pack.hooks = serde_json::from_value(json!({
        "conversation.shared_room_tick": effect_hook(vec![json!({
            "kind": "adjust_pair_stat",
            "participant_a_id": "$input.participant_a_id",
            "participant_b_id": "$input.participant_b_id",
            "stat": "safety",
            "delta": 1
        })]),
        "conversation.speech": effect_hook(vec![
            json!({
                "kind": "adjust_pair_stat",
                "participant_a_id": "$input.participant_a_id",
                "participant_b_id": "$input.participant_b_id",
                "stat": "connection",
                "delta": 1
            }),
            json!({
                "kind": "adjust_actor_stat",
                "actor_id": "$input.actor_id",
                "stat": "confidence",
                "delta": 1
            })
        ]),
        "conversation.broken_reply": effect_hook(vec![json!({
            "kind": "adjust_pair_stat",
            "participant_a_id": "$input.participant_a_id",
            "participant_b_id": "$input.participant_b_id",
            "stat": "safety",
            "delta": -1
        })]),
        "actor.time_advanced": effect_hook(vec![json!({
            "kind": "adjust_actor_stat",
            "actor_id": "$input.actor_id",
            "stat": "hunger",
            "delta": 1
        })]),
        "actor.rested": effect_hook(vec![json!({
            "kind": "adjust_actor_stat",
            "actor_id": "$input.actor_id",
            "stat": "stamina",
            "delta": 1
        })]),
        "actor.hugged": effect_hook(vec![
            json!({
                "kind": "adjust_pair_stat",
                "participant_a_id": "$input.actor_id",
                "participant_b_id": "$input.target_actor_id",
                "stat": "safety",
                "delta": 1
            }),
            json!({
                "kind": "adjust_pair_stat",
                "participant_a_id": "$input.actor_id",
                "participant_b_id": "$input.target_actor_id",
                "stat": "attraction",
                "delta": 1
            })
        ])
    }))
    .expect("build reducer test hooks");
    rebuild_test_pack_indexes(&mut pack);
    pack
}

pub fn reducer_test_presentation() -> PresentationDefinition {
    let mut presentation = PresentationDefinition::default();
    presentation.presentation_text.actor_speech = "{actor_name}: {text}".to_string();
    presentation.presentation_text.actor_targeted_speech =
        "{actor_name} (to {target_name}): {text}".to_string();
    presentation.presentation_text.actor_arrived =
        "{actor_name} comes in from the {room_title}.".to_string();
    presentation.presentation_text.actor_departed =
        "{actor_name} heads toward the {room_title}.".to_string();
    presentation.presentation_text.act_ended = "Session ended.".to_string();
    presentation.error_text.room_missing = "missing room".to_string();
    presentation.error_text.actor_unknown = "unknown actor".to_string();
    presentation.error_text.feature_unknown = "unknown feature".to_string();
    presentation.error_text.unknown_input = "unknown input".to_string();
    presentation
}

pub fn reducer_test_stats() -> StatsDefinition {
    StatsDefinition {
        actor: BTreeMap::from([
            (
                "hunger".to_string(),
                StatDefinition {
                    time_step_minutes: Some(1),
                    ..StatDefinition::default()
                },
            ),
            (
                "stamina".to_string(),
                StatDefinition {
                    default: 5,
                    ..StatDefinition::default()
                },
            ),
            ("confidence".to_string(), StatDefinition::default()),
        ]),
        pair: BTreeMap::from([
            ("safety".to_string(), StatDefinition::default()),
            ("attraction".to_string(), StatDefinition::default()),
            ("connection".to_string(), StatDefinition::default()),
        ]),
    }
}

pub fn test_actor(id: &str, name: &str, room_id: &str) -> ActorDefinition {
    ActorDefinition {
        interactions: Vec::new(),
        id: id.to_string(),
        name: name.to_string(),
        title: None,
        room_id: room_id.to_string(),
        level: 1,
        initial_stats: BTreeMap::new(),
        initial_pair_stats: BTreeMap::new(),
        aliases: vec![],
        tags: vec![],
        profiles: vec![],
        capabilities: vec![],
        appearance: None,
        memory_id: None,
        inspect_text: format!("{name} looks thoughtful."),
        attackable: false,
        drops: BTreeMap::new(),
        xp_drop: 0,
        attack_interval_minutes: None,
        initial_hostile: false,
        starts_away: false,
        initial_relationship: None,
        attack_kind: String::new(),
        resistances: BTreeMap::new(),
        prompt_context: ActorPromptContext {
            character_notes: vec![],
            subtext_notes: vec![],
            response_notes: vec![],
            behavior_examples: vec![],
        },
        transformations: vec![],
        initial_equipment: BTreeMap::new(),
        initial_inventory: BTreeMap::new(),
        game_data: BTreeMap::new(),
        skills: vec![],
        unlocked_when: Vec::new(),
        shop_inventory: Vec::new(),
    }
}

pub fn effect_hook(effects: Vec<serde_json::Value>) -> serde_json::Value {
    json!({
        "rule": "effect_table",
        "rule_config": {
            "cases_path": "rules",
            "next_on_match": "complete",
            "next_on_default": "complete",
            "default_payload_template": {
                "effects": []
            }
        },
        "input_overlay": {
            "rules": effects.into_iter().map(|effect| json!({
                "conditions": [],
                "payload_template": effect
            })).collect::<Vec<_>>()
        }
    })
}

pub fn equipment_test_pack() -> ContentPack {
    let mut pack = reducer_test_pack();
    pack.settings.combat = cinder_core::content::types::CombatSettingsDefinition {
        player_actor_id: ACTOR_A_ID.to_string(),
        health_stat_id: "stamina".to_string(),
        attack_stat_id: "confidence".to_string(),
        defense_stat_id: "hunger".to_string(),
        ..cinder_core::content::types::CombatSettingsDefinition::default()
    };
    pack.settings.equipment_slots = ["weapon".to_string()].into_iter().collect();
    pack.items
        .push(cinder_core::content::types::ItemDefinition {
            id: "iron-chisel".to_string(),
            label: "iron chisel".to_string(),
            description: "A chisel with a worn grip.".to_string(),
            kind: cinder_core::content::types::ItemKind::Weapon,
            equip_slots: vec!["weapon".to_string()],
            stat_bonuses: BTreeMap::from([("confidence".to_string(), 2)]),
            ..cinder_core::content::types::ItemDefinition::default()
        });
    pack.items
        .push(cinder_core::content::types::ItemDefinition {
            id: "steel-chisel".to_string(),
            label: "steel chisel".to_string(),
            description: "A finer chisel.".to_string(),
            kind: cinder_core::content::types::ItemKind::Weapon,
            equip_slots: vec!["weapon".to_string()],
            stat_bonuses: BTreeMap::from([("confidence".to_string(), 4)]),
            ..cinder_core::content::types::ItemDefinition::default()
        });
    pack.items
        .push(cinder_core::content::types::ItemDefinition {
            id: "herb-salve".to_string(),
            label: "herb salve".to_string(),
            description: "A fragrant paste.".to_string(),
            kind: cinder_core::content::types::ItemKind::Potion,
            use_hook: "item.salve_used".to_string(),
            ..cinder_core::content::types::ItemDefinition::default()
        });
    pack.hooks.insert(
        "item.salve_used".to_string(),
        effect_hook(vec![json!({
            "kind": "adjust_actor_stat",
            "actor_id": "$input.actor_id",
            "stat": "stamina",
            "delta": 2
        })]),
    );
    for id in ["equip-chisel", "unequip-chisel", "use-salve"] {
        let (effects, item) = match id {
            "equip-chisel" => (vec![CommandEffect::EquipItem], "iron-chisel"),
            "unequip-chisel" => (vec![CommandEffect::UnequipItem], "iron-chisel"),
            _ => (vec![CommandEffect::UseItem], "herb-salve"),
        };
        pack.actions.push(ActionDefinition {
            id: id.to_string(),
            command: id.to_string(),
            effects,
            item_id: item.to_string(),
            event_text: format!("{{actor_name}} uses the {item}."),
            ..ActionDefinition::default()
        });
    }
    rebuild_test_pack_indexes(&mut pack);
    pack
}
