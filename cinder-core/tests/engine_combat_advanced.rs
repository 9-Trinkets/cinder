//! Test tier: integration
//!
//! Synthetic engine integration tests for advanced combat & field mechanics:
//! - Invisibility potion countdown, hostile avoidance, and attack-breaks-cloak
//! - Offscreen comms dispatches, single-reporter priority, area-cleared cleanup,
//!   and `DialogueGenerator` comms voice upgrade + stage-direction sanitization
//! - Ranged attack (`RangedActorReference`) + per-action turn cooldown
//! - Step-on armed mine (`HazardTriggerMode::OnEnter`), `take all` bulk pickup,
//!   and feature integrity + batch recycler interaction

use cinder_core::content::types::{
    ActionAvailability, ActionDefinition, ActionPlayerCommand, ActionPlayerInput, ActorDefinition,
    ActorSkillAssignment, BulkTakeGroupDefinition, CommandEffect, ContentPack,
    FeatureRecyclerDefinition, HazardTargets, HazardTriggerMode, Interaction, ItemDefinition,
    ItemHazardDefinition, ItemKind, ItemStorageTarget, PackMessage, PanelDataSource,
    PartyController, PartyDefinition, PlayerCommandTargetMode, RoomDefinition, RoomExitDefinition,
    RoomFeatureDefinition, SkillCapability, SkillDefinition, SkillKind, WorldEffect,
};
use cinder_core::engine::dialogue::ScriptedDialogueGenerator;
use cinder_core::engine::events::{TimestampedWorldEvent, WorldEvent};
use cinder_core::engine::narrative::{NarrativeLineKind, NarrativeLines};
use cinder_core::engine::reducer::apply_events;
use cinder_core::engine::reducer::combat::evaluate_offscreen_combat_dispatches;
use cinder_core::engine::reducer::combat::offscreen_comms::actor_can_use_comms;
use cinder_core::engine::runtime::CinderRuntime;
use cinder_core::engine::state::{ActorStance, OffscreenCombatState, WorldState};
use cinder_core::engine::test_fixtures::{minimal_test_pack, rebuild_test_pack_indexes};
use std::collections::BTreeMap;
use std::sync::Arc;

fn room(id: &str, title: &str, overlook: bool, exits: &[(&str, &str)]) -> RoomDefinition {
    RoomDefinition {
        id: id.to_string(),
        title: title.to_string(),
        summary: format!("In {title}."),
        inspect_text: format!("You see {title}."),
        overlook,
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

fn actor(id: &str, name: &str, room_id: &str, stamina: i32) -> ActorDefinition {
    ActorDefinition {
        id: id.to_string(),
        name: name.to_string(),
        room_id: room_id.to_string(),
        initial_stats: BTreeMap::from([("stamina".to_string(), stamina)]),
        ..ActorDefinition::default()
    }
}

fn combat_pack() -> ContentPack {
    let mut pack = minimal_test_pack();
    pack.settings.combat.player_actor_id = "player".to_string();
    pack.settings.combat.health_stat_id = "stamina".to_string();
    pack.settings.combat.attack_stat_id = "confidence".to_string();
    pack.settings.combat.defense_stat_id = "hunger".to_string();
    pack.settings.bulk_take_groups = vec![BulkTakeGroupDefinition {
        id: "husks".to_string(),
        label: "Take All Husks".to_string(),
        plural_noun: "husks".to_string(),
        command: "take all husks".to_string(),
        phrases: vec!["all husks".to_string(), "husks".to_string()],
        tags: vec!["husk".to_string()],
    }];
    pack.settings.parties = vec![PartyDefinition {
        id: "player".to_string(),
        controller: PartyController::Player,
        leader: Some("player".to_string()),
        ..PartyDefinition::default()
    }];
    pack.rooms = vec![
        room("tower", "Watchtower", true, &[("yard", "Down")]),
        room(
            "yard",
            "Courtyard",
            false,
            &[("tower", "Up"), ("ditch", "North")],
        ),
        room("ditch", "Ditch", false, &[("yard", "South")]),
    ];
    pack.rooms[1].features.push(RoomFeatureDefinition {
        id: "gate".to_string(),
        label: "Iron Gate".to_string(),
        integrity: Some(40),
        max_integrity: Some(100),
        interactions: vec![
            Interaction {
                id: "weld".to_string(),
                label: "Weld gate".to_string(),
                effects: vec![WorldEffect::AdjustFeatureIntegrity {
                    feature: "yard/gate".to_string(),
                    delta: 60,
                }],
                lines: vec![PackMessage::Narration("Gate welded.".to_string())],
                ..Interaction::default()
            },
            Interaction {
                id: "recycle_all".to_string(),
                label: "Recycle all husks".to_string(),
                repeatable: true,
                ..Interaction::default()
            },
        ],
        recycler: Some(FeatureRecyclerDefinition {
            verb: "Recycle".to_string(),
            batch_label: Some("Recycle all husks".to_string()),
            item_label_template: Some("Recycle {item}".to_string()),
            accepted_tags: vec!["husk".to_string()],
            batch_interaction_id: "recycle_all".to_string(),
            batch_narration_key: Some("recycler.batch".to_string()),
            reward_speech_key: None,
            reward_speaker: None,
            empty_narration_key: None,
            completion_signals: Vec::new(),
        }),
        ..RoomFeatureDefinition::default()
    });
    pack.opening.start_room_id = "yard".to_string();
    pack.skills.skills.push(SkillDefinition {
        id: "field_radio".to_string(),
        kind: Some(SkillKind::Support),
        capabilities: vec![SkillCapability::RemoteCommunication],
        ..SkillDefinition::default()
    });
    let mut player = actor("player", "Player", "yard", 30);
    player.initial_stats.insert("confidence".to_string(), 10);
    let mut commander = actor("commander", "Commander", "ditch", 30);
    commander
        .skills
        .push(ActorSkillAssignment::Id("field_radio".to_string()));
    let mut scout = actor("scout", "Scout", "ditch", 20);
    scout
        .skills
        .push(ActorSkillAssignment::Id("field_radio".to_string()));
    let mut raider = actor("raider", "Raider", "yard", 15);
    raider.initial_stats.insert("confidence".to_string(), 6);
    raider.tags = vec!["raider".to_string()];
    raider.attackable = true;
    raider.initial_hostile = true;
    raider.attack_interval_minutes = Some(1);
    raider
        .skills
        .push(ActorSkillAssignment::Id("strike".to_string()));
    let civ_1 = actor("civ_1", "Civilian One", "yard", 5);
    pack.actors = vec![player, commander, scout, raider, civ_1];
    pack.items.extend([
        ItemDefinition {
            id: "invis-potion".to_string(),
            label: "invisibility potion".to_string(),
            kind: ItemKind::Potion,
            use_hook: "item.noop".to_string(),
            hides_player_minutes: 3,
            ..ItemDefinition::default()
        },
        ItemDefinition {
            id: "mine".to_string(),
            label: "spark mine".to_string(),
            use_hook: "item.noop".to_string(),
            hazard: Some(ItemHazardDefinition {
                trigger: HazardTriggerMode::OnEnter,
                targets: HazardTargets::HostileLiving,
                damage: 10,
                charges: Some(1),
                verb: Some("arm".to_string()),
                trigger_message: Some("combat.mine_boom".to_string()),
                ..ItemHazardDefinition::default()
            }),
            ..ItemDefinition::default()
        },
        ItemDefinition {
            id: "husk".to_string(),
            label: "Mite Husk".to_string(),
            tags: vec!["husk".to_string()],
            ..ItemDefinition::default()
        },
    ]);
    pack.skills.skills.push(
        serde_json::from_value(serde_json::json!({
            "id": "strike",
            "label": "Strike",
            "kind": "attack",
            "target": "single_enemy",
            "autonomous": [{
                "id": "hostile-strike",
                "priority": 20,
                "action": "strike",
                "target": "player",
                "rule": {
                    "rule": "effect_table",
                    "rule_config": {
                        "cases_path": "rules",
                        "next_on_match": "complete",
                        "next_on_default": "complete",
                        "default_payload_template": { "effects": [] }
                    },
                    "input_overlay": {
                        "rules": [{
                            "conditions": [
                                { "path": "actor.stance", "operator": "equal", "value": "hostile" },
                                { "path": "actor.alive", "operator": "equal", "value": true },
                                { "path": "world.cooldown_elapsed", "operator": "equal", "value": true },
                                { "path": "world.opposing_party_actor_in_room", "operator": "equal", "value": true }
                            ],
                            "payload_template": { "kind": "strike" }
                        }]
                    }
                }
            }]
        }))
        .expect("strike skill"),
    );
    if let Some(use_act) = pack.actions.iter_mut().find(|a| a.id == "use") {
        use_act
            .phrases
            .extend(["drink".to_string(), "arm".to_string()]);
    }
    let combat_act = |id: &str, mode: PlayerCommandTargetMode, cooldown: u32| ActionDefinition {
        id: id.to_string(),
        command: id.to_ascii_uppercase(),
        phrases: vec![id.to_string()],
        player_enabled: true,
        effects: vec![CommandEffect::AttackTarget],
        available: ActionAvailability {
            cooldown_turns: cooldown,
            ..Default::default()
        },
        player_command: Some(ActionPlayerCommand {
            target_mode: mode,
            advances_time: true,
            input: Some(ActionPlayerInput {
                required: true,
                ..Default::default()
            }),
            ..Default::default()
        }),
        event_text: format!("{{actor_name}} {id}s {{target_actor_name}}."),
        ..ActionDefinition::default()
    };
    pack.actions.extend([
        combat_act("attack", PlayerCommandTargetMode::ActorReference, 0),
        combat_act("snipe", PlayerCommandTargetMode::RangedActorReference, 2),
    ]);
    for (k, v) in [
        ("combat.mine_boom", "Mine blasts {actor} for {damage}!"),
        ("recycler.batch", "Recycled all {count} husks."),
        (
            "error.action_on_cooldown",
            "Still recharging ({turns} turns).",
        ),
        ("comms.contact.commander", "Commander holding {room_name}."),
        ("comms.area_cleared.commander", "{room_name} is clear."),
    ] {
        pack.messages
            .insert(k.to_string(), PackMessage::Narration(v.to_string()));
    }
    rebuild_test_pack_indexes(&mut pack);
    pack
}

#[test]
fn invisibility_counts_down_evades_hostile_and_breaks_on_attack() {
    let pack = combat_pack();
    let mut state = WorldState::new(&pack);
    state.add_item("invis-potion");
    state
        .combat
        .next_hostile_strike_at
        .insert("raider".to_string(), 0);
    let runtime = CinderRuntime::from_state(pack, state, false).unwrap();

    runtime.run_turn("drink invisibility potion").unwrap();
    assert!(runtime.export_state().unwrap().is_player_invisible());
    assert_eq!(
        runtime
            .export_state()
            .unwrap()
            .player_invisibility_remaining_minutes(),
        3
    );

    // Hostile skips invisible player on tick.
    let hp_before = runtime
        .export_state()
        .unwrap()
        .actor_stat("player", "stamina");
    runtime.run_tick().unwrap();
    assert_eq!(
        runtime
            .export_state()
            .unwrap()
            .actor_stat("player", "stamina"),
        hp_before
    );

    // Attacking breaks invisibility early.
    let atk = runtime.run_turn("attack raider").unwrap();
    assert!(
        atk.text().to_ascii_lowercase().contains("invisibility"),
        "{}",
        atk.text()
    );
    assert!(!runtime.export_state().unwrap().is_player_invisible());

    // Drinking again and moving 3 times wears it off naturally.
    let mut s = runtime.export_state().unwrap();
    s.add_item("invis-potion");
    let runtime = CinderRuntime::from_state(runtime.content().clone(), s, false).unwrap();
    runtime.run_turn("drink invisibility potion").unwrap();
    runtime.run_turn("go up").unwrap();
    runtime.run_turn("go down").unwrap();
    let worn = runtime.run_turn("go up").unwrap();
    assert!(!runtime.export_state().unwrap().is_player_invisible());
    assert!(
        worn.text().to_ascii_lowercase().contains("wears off"),
        "{}",
        worn.text()
    );
}

#[test]
fn offscreen_comms_priority_sanitization_and_area_cleared_cleanup() {
    let pack = combat_pack();
    let mut state = WorldState::new(&pack);
    state.current_room_id = "tower".to_string();
    state.clock.turn_number = 1;
    assert!(actor_can_use_comms(&state, &pack, "commander"));
    assert!(!actor_can_use_comms(&state, &pack, "civ_1"));

    for ally in ["commander", "scout"] {
        state.set_actor_stance(&pack, ally, ActorStance::Allied, false);
        state
            .assign_party_order(&pack, ally, "guard".to_string())
            .unwrap();
    }
    state
        .actors
        .actor_room_overrides
        .insert("raider".to_string(), "ditch".to_string());
    state
        .combat
        .next_hostile_strike_at
        .insert("raider".to_string(), 0);

    // Custom dialogue voice with stage directions gets sanitized; only commander reports.
    let dialogue = Arc::new(ScriptedDialogueGenerator::new().with_comms_dispatch(
        "commander",
        "Commander: *static crackle*—Contact in Ditch! Holding fast.",
    ));
    let runtime = CinderRuntime::with_dialogue_generator(pack.clone(), state, dialogue).unwrap();
    let tick = runtime.run_tick().unwrap();
    let dispatches: Vec<_> = tick
        .lines
        .iter()
        .filter(|l| l.kind == NarrativeLineKind::Channel)
        .collect();
    assert_eq!(dispatches.len(), 1, "{dispatches:?}");
    assert_eq!(dispatches[0].speaker.as_deref(), Some("Commander"));
    assert!(!dispatches[0].text.contains("static crackle"));
    assert!(dispatches[0].text.contains("Contact in Ditch!"));

    // Area cleared milestone cleans up offscreen_combat_states.
    let mut s = runtime.export_state().unwrap();
    s.offscreen_combat_states.insert(
        "ditch".to_string(),
        OffscreenCombatState {
            engaged_at_turn: 1,
            last_dispatch_turn: 1,
            contact_dispatched: true,
            low_health_dispatched: false,
            reported_fallen_allies: Default::default(),
            newly_fallen_allies: Default::default(),
        },
    );
    s.actors
        .actor_room_overrides
        .insert("raider".to_string(), "yard".to_string());
    s.clock.turn_number = 2;
    let mut lines = NarrativeLines::default();
    evaluate_offscreen_combat_dispatches(&mut s, &pack, &mut lines);
    assert!(lines.0.iter().any(|l| l.text.contains("Ditch is clear")));
    assert!(!s.offscreen_combat_states.contains_key("ditch"));
}

#[test]
fn ranged_snipe_hits_adjacent_room_and_enforces_cooldown() {
    let pack = combat_pack();
    let mut state = WorldState::new(&pack);
    state.current_room_id = "tower".to_string();
    let runtime = CinderRuntime::from_state(pack, state, false).unwrap();

    let hp_before = runtime
        .export_state()
        .unwrap()
        .actor_stat("raider", "stamina");
    let snipe = runtime.run_turn("snipe raider").unwrap();
    assert!(
        runtime
            .export_state()
            .unwrap()
            .actor_stat("raider", "stamina")
            < hp_before,
        "expected snipe damage, got: {}",
        snipe.text()
    );

    // Immediate second snipe is blocked by cooldown.
    let cd = runtime.run_turn("snipe raider").unwrap();
    assert!(cd.text().contains("recharging"), "{}", cd.text());
}

#[test]
fn step_on_mine_take_all_feature_integrity_and_batch_recycler() {
    let pack = combat_pack();
    let mut state = WorldState::new(&pack);
    state.add_item("mine");
    state.add_item_to_storage("husk", ItemStorageTarget::CurrentRoom, "yard");
    state.add_item_to_storage("husk", ItemStorageTarget::CurrentRoom, "yard");
    state
        .actors
        .actor_room_overrides
        .insert("raider".to_string(), "ditch".to_string());
    let runtime = CinderRuntime::from_state(pack.clone(), state, false).unwrap();

    // Feature integrity + take all + batch recycler panel deduplication & execution.
    runtime.run_turn("do gate:weld").unwrap();
    assert_eq!(
        runtime
            .export_state()
            .unwrap()
            .feature_integrity(&pack, "yard", "gate"),
        100
    );
    runtime.run_turn("take all husks").unwrap();
    assert_eq!(runtime.export_state().unwrap().item_count("husk"), 2);

    let opts = runtime
        .panel_options(&PanelDataSource::FeatureInteractions)
        .unwrap();
    let recycler_opts: Vec<_> = opts
        .iter()
        .filter(|o| o.id.starts_with("gate:recycle"))
        .collect();
    assert_eq!(
        recycler_opts.len(),
        2,
        "1 batch + 1 single: {recycler_opts:?}"
    );

    let recycled = runtime.run_turn(&recycler_opts[0].command).unwrap();
    assert!(
        recycled.text().contains("Recycled all 2 husks"),
        "cmd={} out={}",
        recycler_opts[0].command,
        recycled.text()
    );
    assert_eq!(runtime.export_state().unwrap().item_count("husk"), 0);

    // Arm mine in yard; hostile entering yard triggers OnEnter hazard and spends mine.
    runtime.run_turn("arm mine").unwrap();
    let mut s2 = runtime.export_state().unwrap();
    let hp_before = s2.actor_stat("raider", "stamina");
    let out = apply_events(
        &mut s2,
        &pack,
        &[TimestampedWorldEvent::now(WorldEvent::ActorMoved {
            actor_id: "raider".to_string(),
            from_room_id: "ditch".to_string(),
            to_room_id: "yard".to_string(),
        })],
    );
    assert_eq!(s2.actor_stat("raider", "stamina"), hp_before - 10);
    assert!(!s2.has_item_in_storage("mine", ItemStorageTarget::CurrentRoom, "yard"));
    assert!(out.lines.0.iter().any(|l| l.text.contains("Mine blasts")));
}
