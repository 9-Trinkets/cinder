use super::super::common::*;
use cinder_core::content::types::{
    CombatSettingsDefinition, DropSpec, HazardTargets, HazardTriggerMode, ItemDefinition,
    ItemHazardDefinition, ItemStorageTarget, LevelDefinition, PackMessage, RoomDefinition,
    RoomExitDefinition,
};
use cinder_core::engine::events::{TimestampedWorldEvent, WorldEvent};
use cinder_core::engine::reducer::apply_events;
use cinder_core::engine::state::{ActorStance, GamePhase, WorldState};
use std::collections::BTreeMap;

pub(super) fn drain_sigil_hazard() -> ItemHazardDefinition {
    ItemHazardDefinition {
        trigger: HazardTriggerMode::OnTick,
        targets: HazardTargets::HostileLiving,
        damage: 2,
        trigger_message: Some("combat.room_hazard".to_string()),
        depleted_message: Some("combat.room_hazard_spent".to_string()),
        cue_prefix: Some("combat.room_hazard".to_string()),
        ..ItemHazardDefinition::default()
    }
}

pub(super) fn drain_sigil_item(hazard: ItemHazardDefinition) -> ItemDefinition {
    ItemDefinition {
        id: "drain-sigil".to_string(),
        label: "drain sigil".to_string(),
        hazard: Some(hazard),
        ..ItemDefinition::default()
    }
}

pub(super) fn trigger_drain(actor_id: &str) -> TimestampedWorldEvent {
    TimestampedWorldEvent::now(WorldEvent::RoomHazardTriggered {
        actor_id: actor_id.to_string(),
        item_id: "drain-sigil".to_string(),
    })
}

pub(super) fn add_cellar_room(pack: &mut cinder_core::content::types::ContentPack) {
    pack.rooms.push(RoomDefinition {
        items: Default::default(),
        id: "cellar".to_string(),
        title: "Cellar".to_string(),
        summary: String::new(),
        inspect_text: String::new(),
        overlook: false,
        safe: false,
        floor: None,
        features: vec![],
        exits: vec![RoomExitDefinition {
            room_id: KITCHEN_ID.to_string(),
            label: "Kitchen".to_string(),
            aliases: vec![],
            menu_label: None,
            when: Vec::new(),
        }],
        descriptions: vec![],
    });
    pack.rooms[1].exits.push(RoomExitDefinition {
        room_id: "cellar".to_string(),
        label: "Cellar".to_string(),
        aliases: vec![],
        menu_label: None,
        when: Vec::new(),
    });
}

#[test]
fn configured_periodic_damage_affects_only_matching_actors() {
    let mut pack = reducer_test_pack();
    pack.settings.combat = CombatSettingsDefinition {
        player_actor_id: ACTOR_A_ID.to_string(),
        health_stat_id: "stamina".to_string(),
        ..CombatSettingsDefinition::default()
    };
    pack.items.push(drain_sigil_item(drain_sigil_hazard()));
    pack.messages.insert(
        "combat.room_hazard".to_string(),
        PackMessage::Narration("{actor} loses {damage}; {remaining} remains.".to_string()),
    );
    let mut goblin = test_actor("goblin", "goblin", LOUNGE_ID);
    goblin.initial_stats = BTreeMap::from([("stamina".to_string(), 5)]);
    pack.actors.push(goblin);
    let mut quiet = test_actor("quiet", "quiet goblin", KITCHEN_ID);
    quiet.initial_stats = BTreeMap::from([("stamina".to_string(), 5)]);
    pack.actors.push(quiet);
    rebuild_test_pack_indexes(&mut pack);

    let mut state = WorldState::new(&pack);
    state.current_room_id = LOUNGE_ID.to_string();
    state.set_stance("goblin", ActorStance::Hostile);
    state.set_stance("quiet", ActorStance::Hostile);
    state.add_item_to_storage("drain-sigil", ItemStorageTarget::CurrentRoom, LOUNGE_ID);

    let output = apply_events(
        &mut state,
        &pack,
        &[trigger_drain("goblin"), trigger_drain("quiet")],
    );

    assert_eq!(state.actor_stat("goblin", "stamina"), 3);
    assert_eq!(state.actor_stat("quiet", "stamina"), 5);
    assert_eq!(output.lines[0].text, "goblin loses 2; 3 remains.");
}

#[test]
fn periodic_damage_at_zero_uses_normal_defeat_drop_and_xp_path() {
    let mut pack = reducer_test_pack();
    pack.items.push(drain_sigil_item(drain_sigil_hazard()));
    pack.items.push(ItemDefinition {
        id: "herb-salve".to_string(),
        label: "herb salve".to_string(),
        ..ItemDefinition::default()
    });
    pack.settings.combat = CombatSettingsDefinition {
        player_actor_id: ACTOR_A_ID.to_string(),
        health_stat_id: "stamina".to_string(),
        ..CombatSettingsDefinition::default()
    };
    pack.messages.insert(
        "combat.room_hazard".to_string(),
        PackMessage::Narration(String::new()),
    );
    pack.levels.default = vec![LevelDefinition {
        exp_required: 10,
        ..LevelDefinition::default()
    }];
    pack.hooks.insert(
        cinder_core::engine::hook_ids::ACTOR_DEFEATED.to_string(),
        effect_hook(vec![serde_json::json!({
            "kind": "adjust_actor_stat",
            "actor_id": ACTOR_A_ID,
            "stat": "stamina",
            "delta": 1
        })]),
    );
    let mut goblin = test_actor("goblin", "goblin", LOUNGE_ID);
    goblin.initial_stats = BTreeMap::from([("stamina".to_string(), 1)]);
    goblin.drops = BTreeMap::from([("herb-salve".to_string(), DropSpec::Always(2))]);
    goblin.xp_drop = 4;
    pack.actors.push(goblin);
    rebuild_test_pack_indexes(&mut pack);

    let mut state = WorldState::new(&pack);
    state.current_room_id = LOUNGE_ID.to_string();
    state.set_stance("goblin", ActorStance::Hostile);
    state.add_item_to_storage("drain-sigil", ItemStorageTarget::CurrentRoom, LOUNGE_ID);

    apply_events(&mut state, &pack, &[trigger_drain("goblin")]);

    assert!(state.actor_is_defeated("goblin", "stamina"));
    assert_eq!(
        state.loose_room_items(LOUNGE_ID),
        vec![
            ("drain-sigil".to_string(), 1),
            ("herb-salve".to_string(), 2)
        ]
    );
    assert_eq!(state.combat.actor_xp.get(ACTOR_A_ID), Some(&4));
    assert_eq!(
        state.actor_stat(ACTOR_A_ID, "stamina"),
        state.actor_stat_maximum(&pack, ACTOR_A_ID, "stamina")
    );
}

#[test]
fn periodic_damage_uses_player_defeat_path_for_the_player_actor() {
    let mut pack = reducer_test_pack();
    pack.settings.combat.player_actor_id = ACTOR_A_ID.to_string();
    pack.settings.combat.health_stat_id = "stamina".to_string();
    let mut hazard = drain_sigil_hazard();
    hazard.targets = HazardTargets::AnyLiving;
    hazard.damage = 99;
    pack.items.push(drain_sigil_item(hazard));
    rebuild_test_pack_indexes(&mut pack);

    let mut state = WorldState::new(&pack);
    state.add_item_to_storage("drain-sigil", ItemStorageTarget::CurrentRoom, LOUNGE_ID);

    let output = apply_events(&mut state, &pack, &[trigger_drain(ACTOR_A_ID)]);

    assert_eq!(state.phase, GamePhase::GameEnded);
    assert_eq!(output.phase, GamePhase::GameEnded);
}

#[test]
fn drain_damage_bypasses_physical_resistance() {
    let mut pack = reducer_test_pack();
    pack.settings.combat = CombatSettingsDefinition {
        player_actor_id: ACTOR_A_ID.to_string(),
        health_stat_id: "stamina".to_string(),
        ..CombatSettingsDefinition::default()
    };
    pack.items.push(drain_sigil_item(drain_sigil_hazard()));
    pack.messages.insert(
        "combat.room_hazard".to_string(),
        PackMessage::Narration("{actor} loses {damage}; {remaining} remains.".to_string()),
    );
    let mut elemental = test_actor("elemental", "fire elemental", LOUNGE_ID);
    elemental.initial_stats = BTreeMap::from([("stamina".to_string(), 5)]);
    elemental.resistances = BTreeMap::from([("physical".to_string(), 999)]);
    pack.actors.push(elemental);
    rebuild_test_pack_indexes(&mut pack);

    let mut state = WorldState::new(&pack);
    state.current_room_id = LOUNGE_ID.to_string();
    state.set_stance("elemental", ActorStance::Hostile);
    state.add_item_to_storage("drain-sigil", ItemStorageTarget::CurrentRoom, LOUNGE_ID);

    apply_events(&mut state, &pack, &[trigger_drain("elemental")]);

    assert_eq!(
        state.actor_stat("elemental", "stamina"),
        3,
        "drain damage ignores physical resistance"
    );
}

#[test]
fn drain_sigil_has_fixed_activations_and_fades_when_spent() {
    let mut pack = reducer_test_pack();
    pack.settings.combat = CombatSettingsDefinition {
        player_actor_id: ACTOR_A_ID.to_string(),
        health_stat_id: "stamina".to_string(),
        ..CombatSettingsDefinition::default()
    };
    let mut hazard = drain_sigil_hazard();
    hazard.charges = Some(5);
    pack.items.push(drain_sigil_item(hazard));
    pack.messages.insert(
        "combat.room_hazard".to_string(),
        PackMessage::Narration("{actor} loses {damage}; {remaining} remains.".to_string()),
    );
    pack.messages.insert(
        "combat.room_hazard_spent".to_string(),
        PackMessage::Narration("The spiral gutters out.".to_string()),
    );
    let mut goblin = test_actor("goblin", "goblin", LOUNGE_ID);
    goblin.initial_stats = BTreeMap::from([("stamina".to_string(), 15)]);
    pack.actors.push(goblin);
    rebuild_test_pack_indexes(&mut pack);

    let mut state = WorldState::new(&pack);
    state.current_room_id = LOUNGE_ID.to_string();
    state.set_stance("goblin", ActorStance::Hostile);
    state.add_item_to_storage("drain-sigil", ItemStorageTarget::CurrentRoom, LOUNGE_ID);

    for _ in 0..4 {
        apply_events(&mut state, &pack, &[trigger_drain("goblin")]);
    }
    assert_eq!(state.actor_stat("goblin", "stamina"), 7);
    assert!(state.has_item_in_storage("drain-sigil", ItemStorageTarget::CurrentRoom, LOUNGE_ID));

    // The fifth application spends the sigil and narrates its fading.
    let spent = apply_events(&mut state, &pack, &[trigger_drain("goblin")]);
    assert_eq!(state.actor_stat("goblin", "stamina"), 5);
    assert!(!state.has_item_in_storage("drain-sigil", ItemStorageTarget::CurrentRoom, LOUNGE_ID));
    assert!(
        spent
            .lines
            .0
            .iter()
            .any(|line| line.text.contains("gutters out")),
        "expected the deplete line, got: {:?}",
        spent.lines.0
    );

    // With no sigil left the effect cannot fire again.
    apply_events(&mut state, &pack, &[trigger_drain("goblin")]);
    assert_eq!(state.actor_stat("goblin", "stamina"), 5);
}

#[test]
fn drain_sigil_without_a_charge_limit_never_fades() {
    let mut pack = reducer_test_pack();
    pack.settings.combat = CombatSettingsDefinition {
        player_actor_id: ACTOR_A_ID.to_string(),
        health_stat_id: "stamina".to_string(),
        ..CombatSettingsDefinition::default()
    };
    pack.items.push(drain_sigil_item(drain_sigil_hazard()));
    pack.messages.insert(
        "combat.room_hazard".to_string(),
        PackMessage::Narration("{actor} loses {damage}; {remaining} remains.".to_string()),
    );
    let mut goblin = test_actor("goblin", "goblin", LOUNGE_ID);
    goblin.initial_stats = BTreeMap::from([("stamina".to_string(), 15)]);
    pack.actors.push(goblin);
    rebuild_test_pack_indexes(&mut pack);

    let mut state = WorldState::new(&pack);
    state.current_room_id = LOUNGE_ID.to_string();
    state.set_stance("goblin", ActorStance::Hostile);
    state.add_item_to_storage("drain-sigil", ItemStorageTarget::CurrentRoom, LOUNGE_ID);

    for _ in 0..10 {
        apply_events(&mut state, &pack, &[trigger_drain("goblin")]);
    }
    assert!(state.has_item_in_storage("drain-sigil", ItemStorageTarget::CurrentRoom, LOUNGE_ID));
}
