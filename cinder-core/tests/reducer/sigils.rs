use super::common::*;
use cinder_core::content::types::{
    ActionDefinition, ActionItemCreation, ActorSkillAssignment, ContentPack, ItemDefinition,
    ItemStorageTarget, PackMessage, StatDefinition,
};
use cinder_core::engine::events::{TimestampedWorldEvent, WorldEvent};
use cinder_core::engine::reducer::{ReducerOutput, apply_events};
use cinder_core::engine::state::{ActorStance, WorldState};
use serde_json::json;
use std::collections::BTreeMap;

fn spawn_sigil_pack(default_mp: i32) -> ContentPack {
    let mut pack = reducer_test_pack();
    pack.settings.combat.player_actor_id = ACTOR_A_ID.to_string();
    pack.settings.combat.health_stat_id = "stamina".to_string();
    pack.stats.actor.insert(
        "mp".to_string(),
        StatDefinition {
            default: default_mp,
            min: Some(0),
            max: Some(20),
            time_step_minutes: Some(2),
        },
    );
    pack.stats.actor.insert(
        "intelligence".to_string(),
        StatDefinition {
            default: 6,
            min: Some(0),
            max: Some(20),
            time_step_minutes: None,
        },
    );
    pack.items.push(ItemDefinition {
        id: "spawn-sigil".to_string(),
        label: "spawn sigil".to_string(),
        description: "An amber sigil.".to_string(),
        trace_mark: true,
        mp_cost: 5,
        max_active_instances: Some(2),
        spawn_template_id: "summoned-fire-sprite".to_string(),
        placement_hook: "item.spawn_sigil_placed".to_string(),
        consumed_on_placement: true,
        ..ItemDefinition::default()
    });
    pack.actions.push(ActionDefinition {
        id: "trace".to_string(),
        command: "trace".to_string(),
        item_creation: Some(ActionItemCreation {
            creates_item: "spawn-sigil".to_string(),
            craftable_items: vec!["spawn-sigil".to_string()],
            storage: ItemStorageTarget::CurrentRoom,
            ..ActionItemCreation::default()
        }),
        event_text: "{actor_name} traces a sigil.".to_string(),
        ..ActionDefinition::default()
    });
    let mut sprite = test_actor("summoned-fire-sprite", "fire sprite", "");
    sprite.tags = vec!["sprite".to_string(), "summoned".to_string()];
    sprite.initial_stats = BTreeMap::from([
        ("stamina".to_string(), 4),
        ("strength".to_string(), 2),
        ("intelligence".to_string(), 2),
    ]);
    sprite.attackable = true;
    sprite.skills = vec![ActorSkillAssignment::Id("strike".to_string())];
    pack.actors.push(sprite);
    pack.messages.insert(
        "sigil.spawned".to_string(),
        PackMessage::Narration(
            "A {actor} rises! HP {hp}, STR {strength}, INT {intelligence}.".to_string(),
        ),
    );
    pack.messages.insert(
        "sigil.spawn_limit".to_string(),
        PackMessage::Narration("Limit of {max} sprites reached.".to_string()),
    );
    pack.messages.insert(
        "magic.insufficient_mp".to_string(),
        PackMessage::Narration(
            "Not enough MP to trace {item}: need {mp_cost}, have {mp}.".to_string(),
        ),
    );
    pack.hooks.insert(
        "item.spawn_sigil_placed".to_string(),
        effect_hook(vec![json!({
            "kind": "spawn_actor",
            "template_id": "summoned-fire-sprite",
            "stance": "allied",
            "follows_player": true,
            "scale_with_actor_id": ACTOR_A_ID,
            "scale_stat": "intelligence",
            "max_active_instances": 2,
            "max_instances_messages": ["sigil.spawn_limit"],
            "messages": ["sigil.spawned"],
        })]),
    );
    rebuild_test_pack_indexes(&mut pack);
    pack
}

fn trace_spawn_sigil(state: &mut WorldState, pack: &ContentPack) -> ReducerOutput {
    drive_actor_command(
        state,
        pack,
        "trace",
        ActorCommandInput {
            actor_id: ACTOR_A_ID,
            actor_name: ACTOR_A_NAME,
            room_id: LOUNGE_ID,
            freeform_text: Some("spawn-sigil"),
            ..ActorCommandInput::default()
        },
    )
}

#[test]
fn spawn_sigil_scales_with_intelligence_and_spawns_allied_follower() {
    let pack = spawn_sigil_pack(10);
    let mut state = WorldState::new(&pack);
    state.current_room_id = LOUNGE_ID.to_string();
    state
        .adjust_actor_stat(&pack, ACTOR_A_ID, "intelligence", 3)
        .unwrap(); // 6 + 3 = 9 INT
    assert_eq!(state.actor_stat(ACTOR_A_ID, "mp"), 10);

    let output = trace_spawn_sigil(&mut state, &pack);

    // 1. MP deducted: 10 - 5 = 5 MP
    assert_eq!(state.actor_stat(ACTOR_A_ID, "mp"), 5);
    // 2. Sigil consumed on placement
    assert!(!state.has_item_in_storage("spawn-sigil", ItemStorageTarget::CurrentRoom, LOUNGE_ID));
    // 3. Spawned actor exists with scaled stats: HP 4+9=13, STR 2+9/3=5, INT 2+9/2=6
    let instance_id = state
        .actors
        .spawned_actors
        .keys()
        .find(|k| {
            state.actors.spawned_actors.get(*k).is_some_and(|a| {
                a.tags
                    .iter()
                    .any(|t| t == "summoned-fire-sprite" || t == "template:summoned-fire-sprite")
            })
        })
        .expect("spawned sprite");
    assert_eq!(state.stance(instance_id), ActorStance::Allied);
    assert!(state.relationship(instance_id).follows_player);
    assert_eq!(state.actor_stat(instance_id, "stamina"), 13);
    assert_eq!(state.actor_stat(instance_id, "strength"), 5);
    assert_eq!(state.actor_stat(instance_id, "intelligence"), 6);
    assert!(state.actor_has_skill(instance_id, "strike"));
    // 4. Narration matches
    assert!(
        output
            .lines
            .0
            .iter()
            .any(|l| l.text.contains("HP 13, STR 5, INT 6")),
        "got: {:?}",
        output.lines.0
    );
}

#[test]
fn spawn_sigil_enforces_limit_of_two_and_rejects_without_spending_mp() {
    let pack = spawn_sigil_pack(15);
    let mut state = WorldState::new(&pack);
    state.current_room_id = LOUNGE_ID.to_string();

    let out1 = trace_spawn_sigil(&mut state, &pack);
    assert!(
        out1.lines
            .0
            .iter()
            .any(|l| l.text.contains("A fire sprite rises!"))
    );
    assert_eq!(state.actor_stat(ACTOR_A_ID, "mp"), 10);
    assert_eq!(
        state.active_spawned_actor_count(&pack, "summoned-fire-sprite"),
        1
    );

    let out2 = trace_spawn_sigil(&mut state, &pack);
    assert!(
        out2.lines
            .0
            .iter()
            .any(|l| l.text.contains("A fire sprite rises!"))
    );
    assert_eq!(state.actor_stat(ACTOR_A_ID, "mp"), 5);
    assert_eq!(
        state.active_spawned_actor_count(&pack, "summoned-fire-sprite"),
        2
    );

    // Spawn 3 -> rejected without spending MP.
    let out3 = trace_spawn_sigil(&mut state, &pack);
    assert_eq!(state.actor_stat(ACTOR_A_ID, "mp"), 5);
    assert_eq!(
        state.active_spawned_actor_count(&pack, "summoned-fire-sprite"),
        2
    );
    assert!(!state.has_item_in_storage("spawn-sigil", ItemStorageTarget::CurrentRoom, LOUNGE_ID));
    assert!(
        out3.lines
            .0
            .iter()
            .any(|l| l.text.contains("Limit of 2 sprites reached")),
        "got: {:?}",
        out3.lines.0
    );
}

#[test]
fn tracing_sigil_rejects_when_mp_is_insufficient() {
    let pack = spawn_sigil_pack(3);
    let mut state = WorldState::new(&pack);
    state.current_room_id = LOUNGE_ID.to_string();

    let output = trace_spawn_sigil(&mut state, &pack);

    assert_eq!(state.actor_stat(ACTOR_A_ID, "mp"), 3);
    assert!(!state.has_item_in_storage("spawn-sigil", ItemStorageTarget::CurrentRoom, LOUNGE_ID));
    assert!(
        output
            .lines
            .0
            .iter()
            .any(|l| l.text.contains("need 5, have 3")),
        "got: {:?}",
        output.lines.0
    );
}

#[test]
fn mp_regenerates_on_tick_interval_and_clamps_at_max() {
    let mut pack = reducer_test_pack();
    pack.settings.combat.player_actor_id = ACTOR_A_ID.to_string();
    if let Some(hunger) = pack.stats.actor.get_mut("hunger") {
        hunger.time_step_minutes = None;
    }
    pack.stats.actor.insert(
        "mp".to_string(),
        StatDefinition {
            default: 10,
            min: Some(0),
            max: Some(20),
            time_step_minutes: Some(2),
        },
    );
    pack.hooks.insert(
        "actor.time_advanced".to_string(),
        effect_hook(vec![json!({
            "kind": "adjust_actor_stat",
            "actor_id": "$input.actor_id",
            "stat": "mp",
            "delta": 1,
        })]),
    );
    rebuild_test_pack_indexes(&mut pack);

    let mut state = WorldState::new(&pack);
    state.clock.current_time_minutes = 0;
    state
        .adjust_actor_stat(&pack, ACTOR_A_ID, "mp", -3)
        .unwrap(); // 10 - 3 = 7 MP
    assert_eq!(state.actor_stat(ACTOR_A_ID, "mp"), 7);

    let tick = |state: &mut WorldState, turn_number: u32| {
        apply_events(
            state,
            &pack,
            &[TimestampedWorldEvent::now(WorldEvent::TurnStarted {
                turn_number,
                raw_input: "tick".to_string(),
                advances_time: true,
            })],
        );
    };

    tick(&mut state, 1);
    assert_eq!(state.actor_stat(ACTOR_A_ID, "mp"), 7);
    tick(&mut state, 2);
    assert_eq!(state.actor_stat(ACTOR_A_ID, "mp"), 8);
    for t in 3..=4 {
        tick(&mut state, t);
    }
    assert_eq!(state.actor_stat(ACTOR_A_ID, "mp"), 9);
    for t in 5..=6 {
        tick(&mut state, t);
    }
    assert_eq!(state.actor_stat(ACTOR_A_ID, "mp"), 10);
    for t in 7..=12 {
        tick(&mut state, t);
    }
    assert_eq!(state.actor_stat(ACTOR_A_ID, "mp"), 10);
}

#[test]
fn tracing_trace_mark_awards_trace_sp() {
    let mut pack = reducer_test_pack();
    pack.items.push(ItemDefinition {
        id: "charm-sigil".to_string(),
        trace_mark: true,
        placement_skills: vec!["trace".to_string(), "charm".to_string()],
        ..ItemDefinition::default()
    });
    rebuild_test_pack_indexes(&mut pack);

    let mut state = WorldState::new(&pack);
    state.grant_actor_skill(&pack.settings.combat.player_actor_id, "trace");
    assert_eq!(
        state.actor_skill_sp(&pack.settings.combat.player_actor_id, "trace"),
        0
    );

    apply_events(
        &mut state,
        &pack,
        &[TimestampedWorldEvent::now(WorldEvent::ItemAcquired {
            item_id: "charm-sigil".to_string(),
            storage: ItemStorageTarget::CurrentRoom,
        })],
    );

    assert_eq!(
        state.actor_skill_sp(&pack.settings.combat.player_actor_id, "trace"),
        1
    );
}
