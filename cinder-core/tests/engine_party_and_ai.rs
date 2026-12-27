//! Test tier: integration
//!
//! Synthetic engine integration tests for party management & AI squads:
//! - `order <id> dismiss` for spawned allies (frees cap) and rejection for non-spawned
//! - Allied conversion reassigning an AI-party member to the `"player"` party
//! - AI squad assembly before advancing & leader succession on defeat
//! - Imprisoned actors (`unlocked_when`) blocked from following until released
//! - Player `follow` / `unfollow` / `follow none` commands & panel options

use cinder_core::content::types::{
    ActionDefinition, ActionItemCreation, ActionPlayerCommand, ActionPlayerInput, ActorDefinition,
    ActorMovementRulesDefinition, CommandEffect, CommandInputMode, Condition, ContentPack,
    ItemDefinition, ItemStorageTarget, MovementOrderDefinition, PackMessage, PanelDataSource,
    PartyController, PartyDefinition, PlayerCommandTargetMode, RoomDefinition, RoomExitDefinition,
    StatDefinition,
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

fn party_ai_pack() -> ContentPack {
    let mut pack = minimal_test_pack();
    pack.settings.combat.player_actor_id = "player".to_string();
    pack.settings.combat.health_stat_id = "stamina".to_string();
    pack.settings.combat.attack_stat_id = "confidence".to_string();
    pack.settings.combat.defense_stat_id = "hunger".to_string();
    pack.stats.actor.insert(
        "mp".to_string(),
        StatDefinition {
            default: 30,
            min: Some(0),
            max: Some(60),
            time_step_minutes: None,
        },
    );
    pack.rooms = vec![
        room("r1", "Room One", &[("r2", "East")]),
        room("r2", "Room Two", &[("r1", "West"), ("r3", "East")]),
        room("r3", "Room Three", &[("r2", "West"), ("r4", "East")]),
        room("r4", "Room Four", &[("r3", "West")]),
    ];
    pack.opening.start_room_id = "r1".to_string();

    let mut player = ActorDefinition {
        id: "player".to_string(),
        name: "Player".to_string(),
        room_id: "r1".to_string(),
        initial_stats: BTreeMap::from([
            ("stamina".to_string(), 30),
            ("confidence".to_string(), 20),
            ("hunger".to_string(), 5),
        ]),
        ..ActorDefinition::default()
    };
    player.initial_stats.insert("mp".to_string(), 30);

    let blair = ActorDefinition {
        id: "blair".to_string(),
        name: "Blair".to_string(),
        room_id: "r1".to_string(),
        initial_stats: BTreeMap::from([("stamina".to_string(), 15)]),
        ..ActorDefinition::default()
    };
    let captive = ActorDefinition {
        id: "captive".to_string(),
        name: "Captive".to_string(),
        room_id: "r1".to_string(),
        initial_stats: BTreeMap::from([("stamina".to_string(), 15)]),
        unlocked_when: vec![Condition::StoryVar("cage_open".to_string())],
        ..ActorDefinition::default()
    };
    let sprite = ActorDefinition {
        id: "sprite".to_string(),
        name: "Fire Sprite".to_string(),
        room_id: String::new(),
        tags: vec!["sprite".to_string(), "summoned".to_string()],
        initial_stats: BTreeMap::from([("stamina".to_string(), 6)]),
        attackable: true,
        ..ActorDefinition::default()
    };
    let squad_lead = ActorDefinition {
        id: "squad_lead".to_string(),
        name: "Squad Lead".to_string(),
        room_id: "r3".to_string(),
        initial_stats: BTreeMap::from([("stamina".to_string(), 1)]),
        attackable: true,
        initial_hostile: true,
        ..ActorDefinition::default()
    };
    let squad_wing = ActorDefinition {
        id: "squad_wing".to_string(),
        name: "Squad Wing".to_string(),
        room_id: "r4".to_string(),
        initial_stats: BTreeMap::from([("stamina".to_string(), 10)]),
        attackable: true,
        initial_hostile: true,
        ..ActorDefinition::default()
    };
    pack.actors = vec![player, blair, captive, sprite, squad_lead, squad_wing];

    pack.settings.parties = vec![
        PartyDefinition {
            id: "player".to_string(),
            controller: PartyController::Player,
            leader: Some("player".to_string()),
            ..PartyDefinition::default()
        },
        PartyDefinition {
            id: "raiders".to_string(),
            controller: PartyController::Ai,
            leader: Some("squad_lead".to_string()),
            members: vec!["squad_lead".to_string(), "squad_wing".to_string()],
            initial_orders: BTreeMap::from([
                ("squad_lead".to_string(), "advance".to_string()),
                ("squad_wing".to_string(), "follow".to_string()),
            ]),
            ..PartyDefinition::default()
        },
    ];
    pack.movement.actors = BTreeMap::from([
        (
            "squad_lead".to_string(),
            ActorMovementRulesDefinition {
                order: Some(MovementOrderDefinition {
                    token: "advance".to_string(),
                    cadence_ticks: 1,
                    ..Default::default()
                }),
                ..Default::default()
            },
        ),
        (
            "squad_wing".to_string(),
            ActorMovementRulesDefinition {
                order: Some(MovementOrderDefinition {
                    token: "follow".to_string(),
                    cadence_ticks: 1,
                    ..Default::default()
                }),
                ..Default::default()
            },
        ),
    ]);

    pack.items.push(ItemDefinition {
        id: "spawn-sigil".to_string(),
        label: "spawn sigil".to_string(),
        trace_mark: true,
        mp_cost: 5,
        max_active_instances: Some(2),
        spawn_template_id: "sprite".to_string(),
        placement_hook: "item.spawn_sigil_placed".to_string(),
        consumed_on_placement: true,
        ..ItemDefinition::default()
    });
    pack.actions.extend([
        ActionDefinition {
            id: "attack".to_string(),
            command: "ATTACK".to_string(),
            phrases: vec!["attack".to_string()],
            player_enabled: true,
            effects: vec![CommandEffect::AttackTarget],
            player_command: Some(ActionPlayerCommand {
                target_mode: PlayerCommandTargetMode::ActorReference,
                advances_time: true,
                input: Some(ActionPlayerInput {
                    required: true,
                    ..Default::default()
                }),
                ..Default::default()
            }),
            event_text: "{actor_name} strikes {target_actor_name}.".to_string(),
            ..ActionDefinition::default()
        },
        ActionDefinition {
            id: "trace".to_string(),
            command: "TRACE".to_string(),
            phrases: vec!["trace".to_string()],
            player_enabled: true,
            input_mode: CommandInputMode::FreeformText,
            item_creation: Some(ActionItemCreation {
                creates_item: "spawn-sigil".to_string(),
                craftable_items: vec!["spawn-sigil".to_string()],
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
            event_text: "You trace a sigil.".to_string(),
            ..ActionDefinition::default()
        },
    ]);
    pack.messages.extend([
        (
            "sigil.spawned".to_string(),
            PackMessage::Narration("A {actor} appears.".to_string()),
        ),
        (
            "sigil.spawn_limit".to_string(),
            PackMessage::Narration("Max {max} active.".to_string()),
        ),
        (
            "party.order_dismiss_assigned".to_string(),
            PackMessage::Narration("{actor} dissolves into sparks.".to_string()),
        ),
        (
            "party.order_dismiss_refused".to_string(),
            PackMessage::Narration("{actor} is not yours to send away.".to_string()),
        ),
    ]);
    pack.hooks.insert(
        "item.spawn_sigil_placed".to_string(),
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
                    "conditions": [],
                    "payload_template": {
                        "kind": "spawn_actor",
                        "template_id": "sprite",
                        "stance": "allied",
                        "follows_player": true,
                        "max_active_instances": 2,
                        "max_instances_messages": ["sigil.spawn_limit"],
                        "messages": ["sigil.spawned"]
                    }
                }]
            }
        }),
    );
    rebuild_test_pack_indexes(&mut pack);
    pack
}

#[test]
fn order_dismiss_frees_spawn_cap_and_rejects_non_spawned_allies() {
    let pack = party_ai_pack();
    let mut state = WorldState::new(&pack);
    state.set_actor_stance(&pack, "blair", ActorStance::Allied, true);
    let runtime = CinderRuntime::with_dialogue_generator(
        pack,
        state,
        Arc::new(ScriptedDialogueGenerator::new()),
    )
    .unwrap();

    runtime.run_turn("trace spawn-sigil").unwrap();
    runtime.run_turn("trace spawn-sigil").unwrap();
    let mut spawned: Vec<String> = runtime
        .export_state()
        .unwrap()
        .actors
        .spawned_actors
        .keys()
        .cloned()
        .collect();
    spawned.sort();
    assert_eq!(spawned.len(), 2);

    // 3rd spawn rejected at cap.
    runtime.run_turn("trace spawn-sigil").unwrap();
    assert_eq!(
        runtime.export_state().unwrap().actors.spawned_actors.len(),
        2
    );

    // Dismissing a spawned ally removes it and frees the cap.
    runtime
        .run_turn(&format!("order {} dismiss", spawned[0]))
        .unwrap();
    assert_eq!(
        runtime.export_state().unwrap().actors.spawned_actors.len(),
        1
    );
    runtime.run_turn("trace spawn-sigil").unwrap();
    assert_eq!(
        runtime.export_state().unwrap().actors.spawned_actors.len(),
        2
    );

    // Dismissing a non-spawned ally is rejected and leaves Blair allied.
    let rej = runtime.run_turn("order blair dismiss").unwrap();
    assert!(
        rej.text().contains("not yours to send away"),
        "{}",
        rej.text()
    );
    let end = runtime.export_state().unwrap();
    assert_eq!(end.stance("blair"), ActorStance::Allied);
    assert!(end.follows_player("blair"));
}

#[test]
fn allied_conversion_reassigns_ai_party_member_to_player_party() {
    let pack = party_ai_pack();
    let mut state = WorldState::new(&pack);
    assert_eq!(
        state.party_of_actor("squad_wing").map(|p| p.id.as_str()),
        Some("raiders")
    );
    state.set_actor_stance(&pack, "squad_wing", ActorStance::Allied, false);
    assert_eq!(
        state.party_of_actor("squad_wing").map(|p| p.id.as_str()),
        Some("player")
    );
}

#[test]
fn ai_squad_assembles_before_advancing_and_promotes_successor_on_leader_defeat() {
    let pack = party_ai_pack();
    let mut state = WorldState::new(&pack);
    state.clock.turn_number = 1;
    let runtime = CinderRuntime::with_dialogue_generator(
        pack.clone(),
        state,
        Arc::new(ScriptedDialogueGenerator::new()),
    )
    .unwrap();

    // Tick 1: squad_lead is in r3, squad_wing is in r4. Lead must wait for assembly in r3.
    runtime.run_tick().unwrap();
    let s1 = runtime.export_state().unwrap();
    assert_eq!(s1.actor_current_room_id(&pack, "squad_lead"), "r3");
    assert_eq!(s1.actor_current_room_id(&pack, "squad_wing"), "r3");

    // Tick 2: now assembled, lead advances toward player (r1) into r2 and brings wing along.
    runtime.run_tick().unwrap();
    let s2 = runtime.export_state().unwrap();
    assert_eq!(s2.actor_current_room_id(&pack, "squad_lead"), "r2");
    assert_eq!(s2.actor_current_room_id(&pack, "squad_wing"), "r2");

    // Move player to r2 and defeat squad_lead -> squad_wing becomes leader with `advance`.
    runtime.run_turn("go east").unwrap();
    runtime.run_turn("attack squad lead").unwrap();
    let s3 = runtime.export_state().unwrap();
    assert!(s3.actor_is_defeated("squad_lead", "stamina"));
    let party = s3.party_of_actor("squad_wing").expect("raiders party");
    assert_eq!(party.leader.as_deref(), Some("squad_wing"));
    assert_eq!(
        s3.party_order(&pack, "squad_wing").as_deref(),
        Some("advance")
    );
}

#[test]
fn imprisoned_actor_cannot_follow_player_until_released() {
    let pack = party_ai_pack();
    let mut state = WorldState::new(&pack);
    state.set_actor_stance(&pack, "captive", ActorStance::Allied, true);
    assert!(state.actor_is_imprisoned(&pack, "captive"));

    let runtime = CinderRuntime::from_state(pack.clone(), state, false).unwrap();
    runtime.run_turn("go east").unwrap();
    assert_eq!(runtime.current_room_id().unwrap(), "r2");
    assert_eq!(
        runtime
            .export_state()
            .unwrap()
            .actor_current_room_id(&pack, "captive"),
        "r1",
        "imprisoned actor must remain behind"
    );

    // Return to r1, open the cage, then move east: captive now follows.
    runtime.run_turn("go west").unwrap();
    let mut s = runtime.export_state().unwrap();
    s.story_vars.set_unchecked("cage_open", "true");
    assert!(!s.actor_is_imprisoned(&pack, "captive"));
    let runtime = CinderRuntime::from_state(pack.clone(), s, false).unwrap();
    runtime.run_turn("go east").unwrap();
    assert_eq!(
        runtime
            .export_state()
            .unwrap()
            .actor_current_room_id(&pack, "captive"),
        "r2"
    );
}

#[test]
fn player_follow_and_unfollow_npc_commands() {
    let pack = party_ai_pack();
    let runtime = CinderRuntime::new(pack, false).unwrap();

    let opts = runtime
        .panel_options(&PanelDataSource::FollowActors)
        .unwrap();
    assert!(opts.iter().any(|o| o.id == "blair"));

    runtime.run_turn("follow blair").unwrap();
    assert_eq!(
        runtime
            .export_state()
            .unwrap()
            .relations
            .followed_actor_id
            .as_deref(),
        Some("blair")
    );

    runtime.run_turn("unfollow").unwrap();
    assert_eq!(
        runtime.export_state().unwrap().relations.followed_actor_id,
        None
    );
}
