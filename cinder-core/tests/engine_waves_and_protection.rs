//! Test tier: integration
//!
//! Synthetic engine integration tests for wave controllers, protection rules,
//! and survivor rewards (`WaveControllerDefinition`, `ProtectionRuleDefinition`,
//! `WorldEffect::ResolveSurvivorRewards`).

use cinder_core::content::types::{
    ActorDefinition, ActorSpawnScheduleDefinition, AdvanceSignal, BeatDefinition, ContentPack,
    ItemDefinition, PackMessage, PartyController, PartyDefinition, ProtectionRuleDefinition,
    RoomDefinition, RoomExitDefinition, SurvivorRewardDefinition, WaveClock,
    WaveControllerDefinition, WaveDefinition, WavesDefinition, WorldEffect,
};
use cinder_core::engine::events::{TimestampedWorldEvent, WorldEvent};
use cinder_core::engine::reducer::apply_events;
use cinder_core::engine::state::{ActorStance, GamePhase, WorldState};
use cinder_core::engine::test_fixtures::{minimal_test_pack, rebuild_test_pack_indexes};
use std::collections::BTreeMap;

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

fn siege_pack() -> ContentPack {
    let mut pack = minimal_test_pack();
    pack.settings.combat.player_actor_id = "player".to_string();
    pack.settings.combat.health_stat_id = "stamina".to_string();
    pack.settings.combat.attack_stat_id = "confidence".to_string();
    pack.settings.combat.defense_stat_id = "hunger".to_string();
    pack.settings.parties = vec![PartyDefinition {
        id: "player".to_string(),
        controller: PartyController::Player,
        leader: Some("player".to_string()),
        ..PartyDefinition::default()
    }];
    pack.rooms = vec![
        room("tower", "Watchtower", &[("yard", "Down")]),
        room("yard", "Courtyard", &[("tower", "Up"), ("ditch", "North")]),
        room("ditch", "Ditch", &[("yard", "South")]),
    ];
    pack.opening.start_room_id = "yard".to_string();
    pack.actors = vec![
        ActorDefinition {
            id: "player".to_string(),
            name: "Player".to_string(),
            room_id: "yard".to_string(),
            initial_stats: BTreeMap::from([("stamina".to_string(), 30)]),
            ..Default::default()
        },
        ActorDefinition {
            id: "raider".to_string(),
            name: "Raider".to_string(),
            room_id: "yard".to_string(),
            tags: vec!["raider".to_string()],
            initial_stats: BTreeMap::from([
                ("stamina".to_string(), 15),
                ("confidence".to_string(), 6),
                ("hunger".to_string(), 0),
            ]),
            attackable: true,
            initial_hostile: true,
            ..Default::default()
        },
        ActorDefinition {
            id: "civ_1".to_string(),
            name: "Civilian One".to_string(),
            room_id: "yard".to_string(),
            initial_stats: BTreeMap::from([("stamina".to_string(), 5)]),
            ..Default::default()
        },
        ActorDefinition {
            id: "civ_2".to_string(),
            name: "Civilian Two".to_string(),
            room_id: "yard".to_string(),
            initial_stats: BTreeMap::from([("stamina".to_string(), 5)]),
            ..Default::default()
        },
        ActorDefinition {
            id: "sprout".to_string(),
            name: "Slime Sprout".to_string(),
            room_id: String::new(),
            tags: vec!["sprout".to_string()],
            initial_stats: BTreeMap::from([
                ("stamina".to_string(), 8),
                ("confidence".to_string(), 3),
            ]),
            attackable: true,
            initial_hostile: true,
            ..Default::default()
        },
    ];
    pack.items.push(ItemDefinition {
        id: "reward-token".to_string(),
        label: "Reward Token".to_string(),
        ..Default::default()
    });
    rebuild_test_pack_indexes(&mut pack);
    pack
}

#[test]
fn wave_controller_progresses_and_charmed_spawn_survives_rout() {
    let mut pack = siege_pack();
    pack.messages.insert(
        "wave.rout".to_string(),
        PackMessage::Narration("The raiders rout!".to_string()),
    );
    pack.waves = WavesDefinition::List(vec![WaveControllerDefinition {
        id: "siege".to_string(),
        clock: WaveClock::Minutes,
        start_conditions: Vec::new(),
        start_signal: None,
        stop_conditions: Vec::new(),
        stop_story_var: Some("siege_stopped".to_string()),
        rout_on_stop: true,
        rout_message: Some("wave.rout".to_string()),
        initial_delay_seconds: 0,
        wave_cooldown_seconds: 0,
        cooldown_message: None,
        waves: vec![
            WaveDefinition {
                id: "w1".to_string(),
                duration_seconds: 2,
                cooldown_seconds: Some(0),
                on_start_effects: Vec::new(),
                narrative_lines: Vec::new(),
                start_message: None,
                spawns: vec![ActorSpawnScheduleDefinition {
                    id: Some("w1-s".to_string()),
                    template_id: "sprout".to_string(),
                    room_id: "ditch".to_string(),
                    batch_size: 2,
                    interval_seconds: 1,
                    total_count: 2,
                    party_order: Some("deploy yard".to_string()),
                    ..Default::default()
                }],
            },
            WaveDefinition {
                id: "w2".to_string(),
                duration_seconds: 0,
                cooldown_seconds: None,
                on_start_effects: vec![WorldEffect::SetStoryVar {
                    key: "wave2_started".to_string(),
                    value: "true".to_string(),
                    messages: Vec::new(),
                }],
                narrative_lines: Vec::new(),
                start_message: None,
                spawns: Vec::new(),
            },
        ],
        repeating: false,
        cycle_scale: None,
    }]);
    rebuild_test_pack_indexes(&mut pack);

    let mut state = WorldState::new(&pack);
    let tick_at = |s: &mut WorldState, turn: u32| {
        apply_events(
            s,
            &pack,
            &[TimestampedWorldEvent::now(WorldEvent::TurnStarted {
                turn_number: turn,
                raw_input: "tick".to_string(),
                advances_time: true,
            })],
        )
    };
    tick_at(&mut state, 1);
    let spawned: Vec<String> = state.actors.spawned_actors.keys().cloned().collect();
    assert_eq!(spawned.len(), 2);

    // Charm one spawned actor: order switches to follow and it survives rout_on_stop.
    let charmed_id = spawned[0].clone();
    state.set_actor_stance(&pack, &charmed_id, ActorStance::Allied, true);
    assert_eq!(
        state.party_order(&pack, &charmed_id).as_deref(),
        Some("follow")
    );

    // Advance past wave 1 duration -> wave 2 starts.
    tick_at(&mut state, 2);
    tick_at(&mut state, 3);
    assert_eq!(state.story_vars.get("wave2_started"), Some("true"));

    // Stop controller -> hostile sprout routs (with rout message), charmed sprout survives.
    state.story_vars.set_unchecked("siege_stopped", "true");
    let rout_out = tick_at(&mut state, 4);
    assert!(
        rout_out
            .lines
            .0
            .iter()
            .any(|l| l.text.contains("raiders rout")),
        "expected rout message, got: {:?}",
        rout_out.lines.0
    );
    assert!(state.actors.spawned_actors.contains_key(&charmed_id));
    assert!(!state.actors.spawned_actors.contains_key(&spawned[1]));
}

#[test]
fn protection_rule_fails_without_game_end_and_survivor_rewards_grant_living_only() {
    let mut pack = siege_pack();
    pack.beats.initial_stage_ids = vec!["defend".to_string()];
    pack.beats.stages = vec![BeatDefinition {
        id: "defend".to_string(),
        protection_rule: Some(ProtectionRuleDefinition {
            room_id: "yard".to_string(),
            hostile_tag: "raider".to_string(),
            protected_actor_ids: vec!["civ_1".to_string(), "civ_2".to_string()],
            breach_minutes: 1,
            death_count_story_var: "civ_deaths".to_string(),
            failure_death_count: 1,
            failure_story_var: "protection_failed".to_string(),
            ..Default::default()
        }),
        advance_signals: vec![AdvanceSignal::Conditional {
            signal: "story_vars_changed".to_string(),
            conditions: vec![cinder_core::content::types::Condition::StoryVar(
                "settle".to_string(),
            )],
            next_stage_ids: None,
        }],
        completion_effects: vec![WorldEffect::ResolveSurvivorRewards {
            rewards: vec![
                SurvivorRewardDefinition {
                    actor_id: "civ_1".to_string(),
                    unlock_story_var: "civ1_saved".to_string(),
                    item_id: "reward-token".to_string(),
                    message: String::new(),
                },
                SurvivorRewardDefinition {
                    actor_id: "civ_2".to_string(),
                    unlock_story_var: "civ2_saved".to_string(),
                    item_id: "reward-token".to_string(),
                    message: String::new(),
                },
            ],
            survivor_count_story_var: "survivor_count".to_string(),
            all_survived_story_var: "all_saved".to_string(),
            all_survived_message: String::new(),
        }],
        ..Default::default()
    }];
    rebuild_test_pack_indexes(&mut pack);

    let mut state = WorldState::new(&pack);
    state.current_room_id = "tower".to_string();
    state.set_actor_stance(&pack, "civ_1", ActorStance::Allied, false);
    state
        .actors
        .actor_room_overrides
        .insert("civ_2".to_string(), "ditch".to_string());
    apply_events(
        &mut state,
        &pack,
        &[TimestampedWorldEvent::now(WorldEvent::HostileStrike {
            actor_id: "raider".to_string(),
        })],
    );
    assert!(state.actor_is_defeated("civ_1", "stamina"));
    assert_eq!(state.story_vars.get("protection_failed"), Some("true"));
    assert_eq!(state.phase, GamePhase::Active);

    apply_events(
        &mut state,
        &pack,
        &[TimestampedWorldEvent::now(WorldEvent::StoryVarSet {
            key: "settle".to_string(),
            value: "true".to_string(),
        })],
    );
    assert_eq!(state.story_vars.get("survivor_count"), Some("1"));
    assert_eq!(state.story_vars.get("civ1_saved"), None);
    assert_eq!(state.story_vars.get("civ2_saved"), Some("true"));
    assert_eq!(state.item_count("reward-token"), 1);
}
