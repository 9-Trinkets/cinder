//! Test tier: integration
//! Engine integration tests for generated-world hydration, descent, respawn, and knockout rescue.
mod support;

use cinder_core::content::types::{
    ActorDefinition, ContentPack, DungeonSettingsDefinition, Interaction, MapDefinition,
    MapRoomDefinition, RoomDefinition, RoomFeatureDefinition, StatDefinition, WorldEffect,
};
use cinder_core::engine::dialogue::ScriptedDialogueGenerator;
use cinder_core::engine::dungeon::{
    GeneratedFloor, descend_to_floor, register_generated_floor, respawn_dungeon_floors,
};
use cinder_core::engine::events::{TimestampedWorldEvent, WorldEvent};
use cinder_core::engine::generation::collect;
use cinder_core::engine::reducer::apply_events;
use cinder_core::engine::runtime::CinderRuntime;
use cinder_core::engine::state::{ActorStance, GamePhase, WorldState};
use cinder_core::engine::test_fixtures::{minimal_dungeon_fallback_theme, minimal_test_pack};
use std::sync::Arc;
use support::scripted_dungeon_floor;

fn dungeon_pack() -> ContentPack {
    let mut pack = minimal_test_pack();
    let start_room = pack.opening.start_room_id.clone();
    pack.settings.combat.health_stat_id = "hp".to_string();
    pack.stats.actor.insert(
        "hp".to_string(),
        StatDefinition {
            default: 30,
            min: Some(0),
            max: Some(100),
            time_step_minutes: None,
        },
    );
    pack.stats.actor.insert(
        "mp".to_string(),
        StatDefinition {
            default: 20,
            min: Some(0),
            max: Some(100),
            time_step_minutes: None,
        },
    );
    pack.settings.combat.rescue_room_id = Some("hearth".to_string());
    pack.settings.combat.rescue_message = Some("combat.rescued".to_string());
    pack.messages.insert(
        "combat.rescued".to_string(),
        cinder_core::content::types::PackMessage::styled(
            cinder_core::engine::narrative::NarrativeLineKind::Narration,
            "Guild scouts carry you safely back to the Hearth.",
        ),
    );
    pack.settings.dungeon = Some(DungeonSettingsDefinition {
        hub_room_id: start_room.clone(),
        gate_feature_id: Some("descent_gate".to_string()),
        transition_heading: Some("Descending to Floor {floor}...".to_string()),
        transition_subtitle: Some("The Labyrinth shifts ahead.".to_string()),
        fallback_themes: vec![minimal_dungeon_fallback_theme()],
        ..Default::default()
    });
    pack.rooms[0].features.push(RoomFeatureDefinition {
        id: "descent_gate".to_string(),
        label: "Descent Gate".to_string(),
        interactions: vec![Interaction {
            id: "descend_1".to_string(),
            label: "Descend to Floor 1".to_string(),
            effects: vec![WorldEffect::DescendToFloor {
                floor_number: Some(1),
            }],
            repeatable: true,
            ..Default::default()
        }],
        ..Default::default()
    });
    pack.rooms.push(RoomDefinition {
        id: "hearth".to_string(),
        title: "The Hearth".to_string(),
        summary: "Warm embers glow.".to_string(),
        ..Default::default()
    });
    pack.room_index = pack
        .rooms
        .iter()
        .enumerate()
        .map(|(i, r)| (r.id.clone(), i))
        .collect();
    let mut player = ActorDefinition {
        id: "player".to_string(),
        name: "Lyra".to_string(),
        room_id: start_room,
        ..Default::default()
    };
    player.initial_stats.insert("hp".to_string(), 30);
    player.initial_stats.insert("mp".to_string(), 20);
    pack.actors = vec![player];
    pack.actor_index.insert("player".to_string(), 0);
    pack
}

fn synthetic_floor_1() -> GeneratedFloor {
    let mut mob = ActorDefinition {
        id: "f1_goblin".to_string(),
        name: "Cave Goblin".to_string(),
        room_id: "floor_1_hall".to_string(),
        attackable: true,
        initial_hostile: true,
        ..Default::default()
    };
    mob.initial_stats.insert("hp".to_string(), 15);

    let mut boss = ActorDefinition {
        id: "f1_guardian".to_string(),
        name: "Moss Golem".to_string(),
        room_id: "floor_1_boss".to_string(),
        attackable: true,
        initial_hostile: true,
        ..Default::default()
    };
    boss.initial_stats.insert("hp".to_string(), 40);

    GeneratedFloor {
        floor_number: 1,
        title: "Emerald Catacombs".to_string(),
        biome: "mossy ruins".to_string(),
        summary: "Lantern-lit catacombs overgrown with glowing moss.".to_string(),
        entrance_room_id: "floor_1_entrance".to_string(),
        guardian_room_id: "floor_1_boss".to_string(),
        guardian_actor_id: Some("f1_guardian".to_string()),
        respawnable_actor_ids: vec!["f1_goblin".to_string()],
        spring_feature_keys: vec!["floor_1_entrance::healing_spring".to_string()],
        map: MapDefinition {
            id: "floor_1".to_string(),
            label: "Floor 1 — Emerald Catacombs".to_string(),
            floor: Some("F1".to_string()),
            rooms: vec![
                MapRoomDefinition {
                    room_id: "floor_1_entrance".to_string(),
                    x: 0.0,
                    y: 0.0,
                    has_stairs: Some(true),
                },
                MapRoomDefinition {
                    room_id: "floor_1_hall".to_string(),
                    x: 1.0,
                    y: 0.0,
                    has_stairs: None,
                },
                MapRoomDefinition {
                    room_id: "floor_1_boss".to_string(),
                    x: 2.0,
                    y: 0.0,
                    has_stairs: Some(true),
                },
            ],
            ..Default::default()
        },
        rooms: vec![
            RoomDefinition {
                id: "floor_1_entrance".to_string(),
                title: "Mossy Landing".to_string(),
                summary: "Cool air rises from below.".to_string(),
                ..Default::default()
            },
            RoomDefinition {
                id: "floor_1_hall".to_string(),
                title: "Sunken Hall".to_string(),
                summary: "Broken pillars line the path.".to_string(),
                ..Default::default()
            },
            RoomDefinition {
                id: "floor_1_boss".to_string(),
                title: "Guardian Sanctum".to_string(),
                summary: "A stone arch guards the stairs down.".to_string(),
                ..Default::default()
            },
        ],
        actors: vec![mob, boss],
        items: Vec::new(),
        doctrine_name: String::new(),
        tactical_motifs: Vec::new(),
        parties: Vec::new(),
        movement_actors: std::collections::BTreeMap::new(),
        waves: Vec::new(),
        hooks: std::collections::BTreeMap::new(),
    }
}

#[test]
fn static_pack_omits_empty_generated_world_from_json() {
    let pack = minimal_test_pack();
    let state = WorldState::new(&pack);
    let json = serde_json::to_string(&state).expect("serialize");
    assert!(!json.contains("generated_world"));
    assert!(!json.contains("pending_floor_generation"));
}

#[test]
fn descend_queues_uncharted_floor_and_hydrates_across_save_reload() {
    let pack = dungeon_pack();
    let mut state = WorldState::new(&pack);

    // Uncharted Floor 1 sets pending_floor_generation
    descend_to_floor(&mut state, &pack, Some(1), None);
    assert_eq!(state.pending_floor_generation, Some(1));

    // Register Floor 1, enter it, serialize & reload into a fresh ContentPack
    register_generated_floor(&mut state, &pack, synthetic_floor_1());
    let mut hydrated = pack.clone();
    state.generated_world.apply_to(&mut hydrated);
    descend_to_floor(&mut state, &hydrated, Some(1), None);
    assert_eq!(state.pending_floor_generation, None);
    assert_eq!(state.current_room_id, "floor_1_entrance");
    assert_eq!(state.story_vars.get("floor_1_discovered"), Some("true"));
    assert_eq!(state.story_vars.get("deepest_floor"), Some("1"));

    let saved = serde_json::to_string(&state).expect("serialize");
    let reloaded_state = WorldState::from_saved_json(&saved).expect("deserialize");
    let runtime = CinderRuntime::with_dialogue_generator(
        pack,
        reloaded_state,
        Arc::new(ScriptedDialogueGenerator::default()),
    )
    .expect("reloaded runtime");

    assert_eq!(runtime.current_room_id().unwrap(), "floor_1_entrance");
    assert!(runtime.content().room("floor_1_boss").is_some());
    assert!(runtime.content().actor("f1_goblin").is_some());
    assert!(runtime.content().maps.iter().any(|m| m.id == "floor_1"));
}

#[test]
fn respawn_revives_regular_monsters_and_springs_but_keeps_bosses_and_chests_cleared() {
    let mut pack = dungeon_pack();
    let mut state = WorldState::new(&pack);
    register_generated_floor(&mut state, &pack, synthetic_floor_1());
    state.generated_world.apply_to(&mut pack);

    // Simulate defeating goblin, defeating guardian, draining spring, opening chest
    state
        .adjust_actor_stat(&pack, "f1_goblin", "hp", -15)
        .unwrap();
    state
        .adjust_actor_stat(&pack, "f1_guardian", "hp", -40)
        .unwrap();
    state.feature_states.insert(
        "floor_1_entrance::healing_spring".to_string(),
        "spent".to_string(),
    );
    state.feature_states.insert(
        "floor_1_hall::vault_chest".to_string(),
        "opened".to_string(),
    );

    respawn_dungeon_floors(&mut state, &pack);

    assert_eq!(state.actor_stat("f1_goblin", "hp"), 15);
    assert_eq!(state.stance("f1_goblin"), ActorStance::Hostile);
    assert_eq!(state.actor_stat("f1_guardian", "hp"), 0);
    assert_eq!(
        state
            .feature_states
            .get("floor_1_entrance::healing_spring")
            .map(String::as_str),
        Some("full")
    );
    assert_eq!(
        state
            .feature_states
            .get("floor_1_hall::vault_chest")
            .map(String::as_str),
        Some("opened")
    );
}

#[test]
fn knockout_rescue_restores_vitals_moves_to_rescue_room_and_respawns_monsters() {
    let mut pack = dungeon_pack();
    let mut state = WorldState::new(&pack);
    register_generated_floor(&mut state, &pack, synthetic_floor_1());
    state.generated_world.apply_to(&mut pack);
    state.current_room_id = "floor_1_hall".to_string();
    state
        .adjust_actor_stat(&pack, "f1_goblin", "hp", -15)
        .unwrap();
    state.adjust_actor_stat(&pack, "player", "mp", -15).unwrap();

    // Lethal damage to player triggers rescue instead of GameEnded
    let out = apply_events(
        &mut state,
        &pack,
        &[TimestampedWorldEvent::now(WorldEvent::ActorStatAdjusted {
            actor_id: "player".to_string(),
            stat: "hp".to_string(),
            delta: -30,
        })],
    );

    assert_eq!(out.phase, GamePhase::Active);
    assert_eq!(state.phase, GamePhase::Active);
    assert_eq!(state.current_room_id, "hearth");
    assert_eq!(state.actor_stat("player", "hp"), 30);
    assert_eq!(state.actor_stat("player", "mp"), 20);
    assert_eq!(state.actor_stat("f1_goblin", "hp"), 15);
    assert!(
        out.lines
            .iter()
            .any(|l| l.text.contains("Guild scouts carry you safely back"))
    );
}

#[test]
fn altar_revival_charges_fee_and_ends_game_when_unaffordable() {
    let mut pack = dungeon_pack();
    pack.stats.actor.insert(
        "gold".to_string(),
        StatDefinition {
            default: 25,
            min: Some(0),
            max: Some(9999),
            time_step_minutes: None,
        },
    );
    pack.settings.currency = Some(cinder_core::content::types::CurrencySettingsDefinition {
        stat_id: "gold".to_string(),
        label: "Gold".to_string(),
        sell_rate_percent: 50,
    });
    pack.settings.combat.rescue_fee = Some(20);
    pack.settings.combat.death_experience_message = Some("combat.death_exp".to_string());
    pack.settings.combat.rescue_unaffordable_message = Some("combat.no_gold".to_string());
    pack.messages.insert(
        "combat.death_exp".to_string(),
        cinder_core::content::types::PackMessage::styled(
            cinder_core::engine::narrative::NarrativeLineKind::Narration,
            "You drift across a starless river of pale ash.",
        ),
    );
    pack.messages.insert(
        "combat.no_gold".to_string(),
        cinder_core::content::types::PackMessage::styled(
            cinder_core::engine::narrative::NarrativeLineKind::Narration,
            "Only {balance} {currency} remain—short of the {fee} {currency} toll.",
        ),
    );

    let mut state = WorldState::new(&pack);
    register_generated_floor(&mut state, &pack, synthetic_floor_1());
    state.generated_world.apply_to(&mut pack);
    state.current_room_id = "floor_1_hall".to_string();
    let lethal = [TimestampedWorldEvent::now(WorldEvent::ActorStatAdjusted {
        actor_id: "player".to_string(),
        stat: "hp".to_string(),
        delta: -30,
    })];

    // First death with 25 Gold: revived with 5 Gold left and paced reveal enabled.
    let first = apply_events(&mut state, &pack, &lethal);
    assert_eq!(first.phase, GamePhase::Active);
    assert!(state.pending_paced_reveal);
    state.pending_paced_reveal = false;
    assert_eq!(state.actor_stat("player", "gold"), 5);
    assert!(
        first
            .lines
            .iter()
            .any(|l| l.text.contains("river of pale ash"))
    );

    // Second death with only 5 Gold (< 20): Game Over with paced reveal enabled!
    state.current_room_id = "floor_1_hall".to_string();
    let second = apply_events(&mut state, &pack, &lethal);
    assert_eq!(second.phase, GamePhase::GameEnded);
    assert_eq!(state.phase, GamePhase::GameEnded);
    assert!(state.pending_paced_reveal);
    assert!(
        second
            .lines
            .iter()
            .any(|l| l.text.contains("short of the 20 Gold toll"))
    );
}

#[test]
fn runtime_generates_floor_1_via_scripted_gm_and_descends_to_floor_2() {
    let mut pack = dungeon_pack();
    pack.settings.equipment_slots.insert("weapon".to_string());
    pack.settings.equipment_slots.insert("armor".to_string());
    pack.settings
        .equipment_slots
        .insert("accessory".to_string());
    pack.stats.actor.insert(
        "strength".to_string(),
        StatDefinition {
            default: 8,
            min: Some(0),
            max: Some(99),
            time_step_minutes: None,
        },
    );
    pack.stats.actor.insert(
        "defense".to_string(),
        StatDefinition {
            default: 4,
            min: Some(0),
            max: Some(99),
            time_step_minutes: None,
        },
    );
    pack.stats.actor.insert(
        "intelligence".to_string(),
        StatDefinition {
            default: 8,
            min: Some(0),
            max: Some(99),
            time_step_minutes: None,
        },
    );

    let mut custom_spec = scripted_dungeon_floor(&pack, 1);
    custom_spec.title = "Amber Glass Spire".to_string();
    custom_spec.biome = "honey-lit crystal tower".to_string();

    let state = WorldState::new(&pack);
    let dialogue =
        Arc::new(ScriptedDialogueGenerator::default().with_dungeon_floor(1, custom_spec));
    let mut runtime =
        CinderRuntime::with_dialogue_generator(pack, state, dialogue).expect("runtime");

    // 1. Trigger descent to uncharted Floor 1
    runtime
        .run_turn("do descent_gate:descend_1")
        .expect("descend");
    let pending = runtime.pending_transition_info().expect("pending info");
    assert_eq!(pending.as_ref().map(|p| p.floor_number), Some(1));

    // 2. Generate Floor 1 via scripted AI GM
    let (outcome, attempts) = collect(|| runtime.generate_pending_floor());
    let outcome = outcome.expect("gen floor 1");
    assert_eq!(attempts.len(), 1);
    assert_eq!(attempts[0].operation.code(), "floor");
    assert!(attempts[0].failure.is_none());
    assert!(!outcome.lines.is_empty());
    assert_eq!(runtime.current_room_id().unwrap(), "floor_1_entrance");
    assert!(runtime.pending_transition_info().unwrap().is_none());

    let after_f1 = runtime.export_state().unwrap();
    let f1 = after_f1.generated_world.floors.get(&1).expect("floor 1");
    assert_eq!(f1.title, "Amber Glass Spire");
    assert_eq!(f1.rooms.len(), 7);
    assert!(!f1.respawnable_actor_ids.is_empty());
    assert_eq!(f1.spring_feature_keys.len(), 1);

    // 3. Idempotent no-op when nothing is pending
    let (noop, attempts) = collect(|| runtime.generate_pending_floor());
    assert!(noop.expect("noop").lines.is_empty());
    assert!(attempts.is_empty());

    // 4. Simulate defeating Floor 1 Guardian and descending to Floor 2
    let guardian_id = f1.guardian_actor_id.clone().expect("guardian id");
    let guardian_room = f1.guardian_room_id.clone();
    let mut st = runtime.export_state().unwrap();
    let hydrated_pack = runtime.content().clone();
    st.current_room_id = guardian_room;
    st.adjust_actor_stat(&hydrated_pack, &guardian_id, "hp", -999)
        .unwrap();
    let floor2_spec = scripted_dungeon_floor(&hydrated_pack, 2);
    let mut runtime = CinderRuntime::with_dialogue_generator(
        hydrated_pack,
        st,
        Arc::new(ScriptedDialogueGenerator::default().with_dungeon_floor(2, floor2_spec)),
    )
    .expect("runtime 2");

    runtime
        .run_turn("do stairs_down:descend_floor_2")
        .expect("descend to 2");
    assert_eq!(
        runtime
            .pending_transition_info()
            .unwrap()
            .map(|p| p.floor_number),
        Some(2)
    );

    runtime.generate_pending_floor().expect("gen floor 2");
    assert_eq!(runtime.current_room_id().unwrap(), "floor_2_entrance");
    let after_f2 = runtime.export_state().unwrap();
    assert_eq!(after_f2.generated_world.floors.len(), 2);
    assert_eq!(after_f2.story_vars.get("deepest_floor"), Some("2"));

    // Discovered floors are hydrated into the generic teleport anchor network (deepest first)
    let anchors = &runtime.content().teleports.permanent_anchors;
    assert_eq!(anchors.len(), 2);
    assert_eq!(anchors[0].floor_number, Some(2));
    assert_eq!(anchors[0].room_id, "floor_2_entrance");
    assert_eq!(anchors[0].title, "Floor 2");
    assert_eq!(anchors[1].floor_number, Some(1));
    assert_eq!(anchors[1].room_id, "floor_1_entrance");
    assert_eq!(anchors[1].title, "Floor 1");
}
