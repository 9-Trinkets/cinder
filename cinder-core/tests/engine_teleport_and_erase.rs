//! Test tier: integration
//!
//! Synthetic engine integration tests for teleportation (temporary chalk
//! anchors, FIFO eviction, permanent platforms, solo vs party-carrying transit),
//! `erase`, Trace MP discount scaling, and dual-discipline SP awards.

use cinder_core::content::types::{
    ActionAvailability, ActionDefinition, ActionItemCreation, ActionPlayerCommand,
    ActionPlayerInput, ActorDefinition, CommandInputMode, Condition, ContentPack, ItemDefinition,
    ItemStorageTarget, PackMessage, PanelDataSource, RoomDefinition, RoomExitDefinition,
    SkillDefinition, SkillParameterScaling, SkillScalingDefinition, StatDefinition,
    TeleportAnchorDefinition, TeleportNetworkDefinition,
};
use cinder_core::engine::dialogue::ScriptedDialogueGenerator;
use cinder_core::engine::runtime::CinderRuntime;
use cinder_core::engine::state::{ActorStance, WorldState};
use cinder_core::engine::test_fixtures::{minimal_test_pack, rebuild_test_pack_indexes};
use serde_json::json;
use std::collections::BTreeMap;
use std::sync::Arc;

fn room(id: &str, title: &str, exits: &[(&str, &str)]) -> RoomDefinition {
    RoomDefinition {
        id: id.to_string(),
        title: title.to_string(),
        summary: format!("In {title}."),
        inspect_text: format!("You see {title}."),
        exits: exits
            .iter()
            .map(|(to, label)| RoomExitDefinition {
                room_id: (*to).to_string(),
                label: (*label).to_string(),
                aliases: vec![(*label).to_ascii_lowercase()],
                menu_label: None,
                when: Vec::new(),
            })
            .collect(),
        ..RoomDefinition::default()
    }
}

fn teleport_test_pack() -> ContentPack {
    let mut pack = minimal_test_pack();
    pack.settings.combat.player_actor_id = "player".to_string();
    pack.settings.combat.health_stat_id = "stamina".to_string();
    pack.teleports = TeleportNetworkDefinition {
        max_chalk_anchors: Some(3),
        mp_cost: None,
        cost_skills: vec!["trace".to_string()],
        permanent_anchors: vec![
            TeleportAnchorDefinition {
                room_id: "plat_a".to_string(),
                when: vec![Condition::StoryVar("plat_a_armed".to_string())],
                title: "Platform Alpha".to_string(),
                aliases: vec!["alpha".to_string()],
                ..Default::default()
            },
            TeleportAnchorDefinition {
                room_id: "plat_b".to_string(),
                when: vec![Condition::StoryVar("plat_b_armed".to_string())],
                title: "Platform Beta".to_string(),
                aliases: vec!["beta".to_string()],
                ..Default::default()
            },
        ],
    };
    pack.stats.actor.insert(
        "mp".to_string(),
        StatDefinition {
            default: 40,
            min: Some(0),
            max: Some(60),
            time_step_minutes: None,
        },
    );
    pack.skills.skills.extend([
        SkillDefinition {
            id: "trace".to_string(),
            label: "Trace".to_string(),
            scaling: Some(SkillScalingDefinition {
                parameters: BTreeMap::from([(
                    "mp_discount".to_string(),
                    SkillParameterScaling {
                        table: vec![0, 0, 1, 1, 2],
                        ..Default::default()
                    },
                )]),
                ..Default::default()
            }),
            ..Default::default()
        },
        SkillDefinition {
            id: "charm".to_string(),
            label: "Charm".to_string(),
            ..Default::default()
        },
        SkillDefinition {
            id: "teleport".to_string(),
            label: "Teleport".to_string(),
            scaling: Some(SkillScalingDefinition {
                parameters: BTreeMap::from([(
                    "anchor_capacity".to_string(),
                    SkillParameterScaling {
                        table: vec![1, 1, 2, 2, 3],
                        ..Default::default()
                    },
                )]),
                ..Default::default()
            }),
            ..Default::default()
        },
    ]);
    pack.rooms = vec![
        room("r1", "Hall One", &[("r2", "East")]),
        room("r2", "Hall Two", &[("r1", "West"), ("r3", "East")]),
        room("r3", "Hall Three", &[("r2", "West"), ("r4", "East")]),
        room("r4", "Hall Four", &[("r3", "West"), ("plat_a", "North")]),
        room("plat_a", "Platform Alpha", &[("r4", "South")]),
        room("plat_b", "Platform Beta", &[]),
    ];
    pack.opening.start_room_id = "r1".to_string();
    pack.actors = vec![
        ActorDefinition {
            id: "player".to_string(),
            name: "Player".to_string(),
            room_id: "r1".to_string(),
            initial_stats: BTreeMap::from([("stamina".to_string(), 20), ("mp".to_string(), 40)]),
            ..Default::default()
        },
        ActorDefinition {
            id: "blair".to_string(),
            name: "Blair".to_string(),
            room_id: "r2".to_string(),
            initial_stats: BTreeMap::from([("stamina".to_string(), 15)]),
            ..Default::default()
        },
        ActorDefinition {
            id: "casey".to_string(),
            name: "Casey".to_string(),
            room_id: "plat_a".to_string(),
            initial_stats: BTreeMap::from([("stamina".to_string(), 15)]),
            ..Default::default()
        },
    ];
    pack.items.extend([
        ItemDefinition {
            id: "teleport-sigil".to_string(),
            label: "teleport sigil".to_string(),
            trace_mark: true,
            teleport_anchor: true,
            mp_cost: 4,
            placement_skills: vec!["trace".to_string(), "teleport".to_string()],
            placement_hook: "item.teleport_sigil_placed".to_string(),
            ..ItemDefinition::default()
        },
        ItemDefinition {
            id: "charm-sigil".to_string(),
            label: "charm sigil".to_string(),
            trace_mark: true,
            mp_cost: 2,
            placement_skills: vec!["trace".to_string(), "charm".to_string()],
            ..ItemDefinition::default()
        },
    ]);
    pack.actions.extend([
        ActionDefinition {
            id: "trace".to_string(),
            command: "TRACE".to_string(),
            phrases: vec!["trace".to_string()],
            player_enabled: true,
            input_mode: CommandInputMode::FreeformText,
            item_creation: Some(ActionItemCreation {
                creates_item: "charm-sigil".to_string(),
                craftable_items: vec!["charm-sigil".to_string(), "teleport-sigil".to_string()],
                storage: ItemStorageTarget::CurrentRoom,
                ..ActionItemCreation::default()
            }),
            player_command: Some(ActionPlayerCommand {
                advances_time: true,
                input: Some(ActionPlayerInput {
                    required: false,
                    ..Default::default()
                }),
                ..Default::default()
            }),
            event_text: "You draw a sigil.".to_string(),
            ..ActionDefinition::default()
        },
        ActionDefinition {
            id: "teleport".to_string(),
            command: "TELEPORT".to_string(),
            phrases: vec!["teleport".to_string()],
            player_enabled: true,
            available: ActionAvailability {
                when: vec![Condition::StoryVar("knows_teleport".to_string())],
                ..Default::default()
            },
            player_command: Some(ActionPlayerCommand {
                advances_time: true,
                kind: "teleport".to_string(),
                input: Some(ActionPlayerInput {
                    required: true,
                    ..Default::default()
                }),
                ..Default::default()
            }),
            ..ActionDefinition::default()
        },
        ActionDefinition {
            id: "erase".to_string(),
            command: "ERASE".to_string(),
            phrases: vec!["erase".to_string()],
            player_enabled: true,
            player_command: Some(ActionPlayerCommand {
                advances_time: true,
                kind: "erase".to_string(),
                input: Some(ActionPlayerInput {
                    required: false,
                    ..Default::default()
                }),
                ..Default::default()
            }),
            ..ActionDefinition::default()
        },
    ]);
    pack.messages.extend([
        (
            "teleport.platform_armed".to_string(),
            PackMessage::Narration("The platform hums to life.".to_string()),
        ),
        (
            "teleport.chalk_placed".to_string(),
            PackMessage::Narration("Chalk anchors {room}.".to_string()),
        ),
        (
            "teleport.chalk_evicted".to_string(),
            PackMessage::Narration("Old chalk in {room} fades away.".to_string()),
        ),
        (
            "teleport.chalk_arrived".to_string(),
            PackMessage::Narration("Chalk flashes at {room}.".to_string()),
        ),
        (
            "teleport.platform_arrived".to_string(),
            PackMessage::Narration("Platform steps into {room}.".to_string()),
        ),
    ]);
    pack.hooks.insert(
        "item.teleport_sigil_placed".to_string(),
        json!({
            "rule": "effect_table",
            "rule_config": {
                "cases_path": "rules",
                "next_on_match": "complete",
                "next_on_default": "complete",
                "default_payload_template": { "effects": [] }
            },
            "input_overlay": {
                "rules": [{
                    "conditions": [{
                        "path": "room_id",
                        "operator": "equal",
                        "value": "plat_a"
                    }],
                    "payload_template": {
                        "kind": "set_story_var",
                        "key": "plat_a_armed",
                        "value": "true",
                        "messages": ["teleport.platform_armed"]
                    }
                }]
            }
        }),
    );
    rebuild_test_pack_indexes(&mut pack);
    pack
}

fn new_runtime(
    pack: ContentPack,
    setup: impl FnOnce(&ContentPack, &mut WorldState),
) -> CinderRuntime {
    let mut state = WorldState::new(&pack);
    state.story_vars.set_unchecked("knows_teleport", "true");
    state.grant_actor_skill("player", "trace");
    state.grant_actor_skill("player", "charm");
    state.grant_actor_skill("player", "teleport");
    state.set_actor_skill_level("player", "teleport", 5);
    setup(&pack, &mut state);
    CinderRuntime::with_dialogue_generator(pack, state, Arc::new(ScriptedDialogueGenerator::new()))
        .expect("runtime creates")
}

#[test]
fn chalk_anchors_fifo_max_three_eviction_and_panel_options() {
    let runtime = new_runtime(teleport_test_pack(), |_, _| {});
    assert!(
        runtime
            .panel_options(&PanelDataSource::TeleportAnchors)
            .unwrap()
            .is_empty()
    );

    runtime.run_turn("trace teleport-sigil").unwrap();
    runtime.run_turn("go east").unwrap();
    runtime.run_turn("trace teleport-sigil").unwrap();
    runtime.run_turn("go east").unwrap();
    runtime.run_turn("trace teleport-sigil").unwrap();

    let s3 = runtime.export_state().unwrap();
    assert_eq!(s3.chalk_anchors, vec!["r1", "r2", "r3"]);
    assert_eq!(s3.actor_stat("player", "mp"), 40 - 12);

    let opts = runtime
        .panel_options(&PanelDataSource::TeleportAnchors)
        .unwrap();
    assert!(opts.iter().any(|o| o.id == "r1"));
    assert!(opts.iter().any(|o| o.id == "r2"));

    // 4th chalk anchor in r4 evicts oldest (r1) and removes its room item.
    runtime.run_turn("go east").unwrap();
    let out4 = runtime.run_turn("trace teleport-sigil").unwrap();
    assert!(out4.text().contains("Hall One"), "{}", out4.text());

    let s4 = runtime.export_state().unwrap();
    assert_eq!(s4.chalk_anchors, vec!["r2", "r3", "r4"]);
    assert!(!s4.has_chalk_anchor("r1"));
    assert!(!s4.has_item_in_storage("teleport-sigil", ItemStorageTarget::CurrentRoom, "r1"));
}

#[test]
fn chalk_anchor_is_single_use_and_solo_while_permanent_platform_carries_living_party() {
    let runtime = new_runtime(teleport_test_pack(), |pack, state| {
        state.story_vars.set_unchecked("plat_a_armed", "true");
        state.story_vars.set_unchecked("plat_b_armed", "true");
        state.add_chalk_anchor("r1", 3);
        // Start in r3 (non-adjacent to r1, non-platform) so teleporting to r1 is not a physical exit.
        state.current_room_id = "r3".to_string();
        state.set_actor_stance(pack, "blair", ActorStance::Allied, true);
        state
            .actors
            .actor_room_overrides
            .insert("blair".to_string(), "r3".to_string());
        state.set_actor_stance(pack, "casey", ActorStance::Allied, true);
        state
            .combat
            .actor_stats
            .entry("casey".to_string())
            .or_default()
            .insert("stamina".to_string(), 0);
    });

    // Solo chalk teleport from non-platform r3 -> r1 consumes chalk anchor and leaves Blair behind.
    runtime.run_turn("teleport r1").unwrap();
    assert_eq!(runtime.current_room_id().unwrap(), "r1");
    let s1 = runtime.export_state().unwrap();
    assert!(!s1.has_chalk_anchor("r1"));
    assert_eq!(s1.actor_room_id("blair", "r3"), "r3");

    // Move Blair and player onto permanent platform plat_a; teleporting to plat_b carries living Blair
    // and skips fallen Casey, and keeps both permanent anchors armed.
    let mut s2 = s1;
    s2.current_room_id = "plat_a".to_string();
    s2.actors
        .actor_room_overrides
        .insert("blair".to_string(), "plat_a".to_string());
    let runtime = CinderRuntime::with_dialogue_generator(
        runtime.content().clone(),
        s2,
        Arc::new(ScriptedDialogueGenerator::new()),
    )
    .unwrap();

    let same = runtime.run_turn("teleport alpha").unwrap();
    assert!(same.text().contains("already standing"), "{}", same.text());
    let unknown = runtime.run_turn("teleport nowhere").unwrap();
    assert!(
        unknown.text().contains("Unknown anchor"),
        "{}",
        unknown.text()
    );

    runtime.run_turn("teleport beta").unwrap();
    assert_eq!(runtime.current_room_id().unwrap(), "plat_b");
    let s3 = runtime.export_state().unwrap();
    assert_eq!(s3.actor_room_id("blair", ""), "plat_b");
    assert_eq!(s3.actor_room_id("casey", "plat_a"), "plat_a");
    assert_eq!(s3.story_vars.get("plat_b_armed"), Some("true"));

    // Infinite reuse back to alpha.
    runtime.run_turn("teleport alpha").unwrap();
    assert_eq!(runtime.current_room_id().unwrap(), "plat_a");
}

#[test]
fn platform_activation_overrides_chalk_and_erase_clears_marks_and_anchors() {
    let runtime = new_runtime(teleport_test_pack(), |_, state| {
        state.current_room_id = "plat_a".to_string();
    });

    // Tracing teleport-sigil on plat_a runs the hook override and leaves no chalk anchor.
    let armed = runtime.run_turn("trace teleport-sigil").unwrap();
    assert!(armed.text().contains("hums to life"), "{}", armed.text());
    let s1 = runtime.export_state().unwrap();
    assert_eq!(s1.story_vars.get("plat_a_armed"), Some("true"));
    assert!(!s1.has_chalk_anchor("plat_a"));
    assert!(!s1.has_item_in_storage("teleport-sigil", ItemStorageTarget::CurrentRoom, "plat_a"));

    // Move to r4, trace a teleport anchor, erase it, and verify empty-room rejection.
    runtime.run_turn("go south").unwrap();
    runtime.run_turn("trace teleport-sigil").unwrap();
    assert!(runtime.export_state().unwrap().has_chalk_anchor("r4"));

    runtime.run_turn("erase").unwrap();
    let s2 = runtime.export_state().unwrap();
    assert!(!s2.has_chalk_anchor("r4"));
    assert!(!s2.has_item_in_storage("teleport-sigil", ItemStorageTarget::CurrentRoom, "r4"));

    let empty = runtime.run_turn("erase").unwrap();
    assert!(
        empty.text().to_ascii_lowercase().contains("no")
            || empty.text().to_ascii_lowercase().contains("erase"),
        "{}",
        empty.text()
    );
}

#[test]
fn trace_skill_mp_discount_and_dual_discipline_sp_awards() {
    let runtime = new_runtime(teleport_test_pack(), |_, state| {
        // Level 5 Trace gives mp_discount = 2.
        state.set_actor_skill_level("player", "trace", 5);
    });

    let trace_sp_before = runtime
        .export_state()
        .unwrap()
        .actor_skill_sp("player", "trace");
    let charm_sp_before = runtime
        .export_state()
        .unwrap()
        .actor_skill_sp("player", "charm");
    runtime.run_turn("trace charm-sigil").unwrap();
    let s1 = runtime.export_state().unwrap();
    assert_eq!(s1.actor_skill_sp("player", "trace"), trace_sp_before + 1);
    assert_eq!(s1.actor_skill_sp("player", "charm"), charm_sp_before + 1);

    // Tracing teleport-sigil (base 4 MP) with discount 2 costs 2 MP.
    let mp_before_tp_sigil = s1.actor_stat("player", "mp");
    runtime.run_turn("trace teleport-sigil").unwrap();
    let s2 = runtime.export_state().unwrap();
    assert_eq!(s2.actor_stat("player", "mp"), mp_before_tp_sigil - 2);

    // Teleporting (base 6 MP) with discount 2 costs 4 MP.
    runtime.run_turn("go east").unwrap();
    let mp_before_tp = runtime.export_state().unwrap().actor_stat("player", "mp");
    runtime.run_turn("teleport r1").unwrap();
    let mp_after_tp = runtime.export_state().unwrap().actor_stat("player", "mp");
    assert_eq!(mp_after_tp, mp_before_tp - 4);
}
