use super::common::*;
use cinder_core::content::types::{
    ActionDefinition, ActionItemCreation, ActionItemStorageTarget, ActorDefinition,
    CombatSettingsDefinition, CommandEffect, CommandTargetMode, ContentPack, ItemDefinition,
    ItemKind, ItemStorageTarget, PackMessage, StatDefinition, SurroundRule,
};
use cinder_core::engine::events::{TimestampedWorldEvent, WorldEvent};
use cinder_core::engine::reducer::{ReducerOutput, apply_events};
use cinder_core::engine::state::{ActorStance, WorldState};
use serde_json::json;
use std::collections::BTreeMap;

const REFUSAL: &str = "THE RING DOES NOT HOLD.";
const DEFAULT_REFUSAL: &str = "The pattern holds, and the circle does not close.";

/// Pack with a `Resistance` surround rule against the `intelligence` stat
/// (player int 5) and a trace action that drops a marker into the current room.
fn surround_test_pack() -> ContentPack {
    surround_test_pack_with_refusal(Some(REFUSAL))
}

/// [`surround_test_pack`] without an authored `surround.refused`, so the
/// refusal falls back to the engine's bundled default.
fn surround_test_pack_with_refusal(refusal: Option<&str>) -> ContentPack {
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
    pack.skills
        .skills
        .push(cinder_core::content::types::SkillDefinition {
            id: "charm".to_string(),
            label: "Charm".to_string(),
            scaling: Some(cinder_core::content::types::SkillScalingDefinition {
                parameters: BTreeMap::from([(
                    "charm_bonus".to_string(),
                    cinder_core::content::types::SkillParameterScaling {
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
        target_mode: CommandTargetMode::None,
        item_creation: Some(ActionItemCreation {
            creates_item: "marker".to_string(),
            storage: ActionItemStorageTarget::CurrentRoom,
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
        target_mode: CommandTargetMode::None,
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

fn add_surround_target(pack: &mut ContentPack, id: &str, intelligence: i32, level: u32) {
    let mut target = test_actor(id, id, LOUNGE_ID);
    target
        .initial_stats
        .insert("intelligence".to_string(), intelligence);
    target.level = level;
    pack.actors.push(target);
    rebuild_test_pack_indexes(pack);
}

fn trace_marker(state: &mut WorldState, pack: &ContentPack) -> ReducerOutput {
    drive_actor_command(
        state,
        pack,
        "trace",
        ActorCommandInput {
            actor_id: ACTOR_A_ID,
            actor_name: ACTOR_A_NAME,
            room_id: KITCHEN_ID,
            target_room_id: None,
            target_actor_id: None,
            target_actor_name: None,
            context_label: None,
            feature_id: None,
            consumable_id: None,
            freeform_text: None,
        },
    )
}

#[test]
fn conversion_narration_follows_the_flag_placement() {
    let mut pack = reducer_test_pack();
    pack.actions.push(ActionDefinition {
        id: "place-flag".to_string(),
        command: "place-flag".to_string(),
        target_mode: CommandTargetMode::None,
        effects: vec![CommandEffect::DropItem],
        item_id: "stone-marker".to_string(),
        event_text: "{actor_name} drives a stone marker into the ground.".to_string(),
        ..ActionDefinition::default()
    });
    pack.messages.insert(
        "conversion.encircled".to_string(),
        PackMessage::Narration("The {actor} turns toward you, no longer hostile.".to_string()),
    );
    pack.messages.insert(
        "conversion.encircled_follows".to_string(),
        PackMessage::Narration("The {actor} falls in behind you.".to_string()),
    );
    // An actor in the lounge converts via the `actor.surrounded` hook once its
    // only neighbor (the kitchen) holds a stone marker.
    pack.actors.push(ActorDefinition {
        interactions: Vec::new(),
        id: "golem".to_string(),
        name: "dark golem".to_string(),
        room_id: LOUNGE_ID.to_string(),
        ..test_actor("golem", "dark golem", LOUNGE_ID)
    });
    pack.hooks.insert(
        "actor.surrounded".to_string(),
        effect_hook(vec![json!({
            "kind": "convert_actor_to_ally",
            "actor_id": "$input.actor_id",
            "follows_player": true,
            "messages": ["conversion.encircled", "conversion.encircled_follows"],
        })]),
    );
    rebuild_test_pack_indexes(&mut pack);

    let mut state = WorldState::new(&pack);
    state.current_room_id = LOUNGE_ID.to_string();
    state.add_item("stone-marker");
    state.add_item_to_storage("stone-marker", ItemStorageTarget::CurrentRoom, KITCHEN_ID);

    let lines = drive_actor_command(
        &mut state,
        &pack,
        "place-flag",
        ActorCommandInput {
            actor_id: ACTOR_A_ID,
            actor_name: ACTOR_A_NAME,
            room_id: LOUNGE_ID,
            target_room_id: None,
            target_actor_id: None,
            target_actor_name: None,
            context_label: None,
            feature_id: None,
            consumable_id: None,
            freeform_text: None,
        },
    )
    .lines;

    let placed_at = lines
        .iter()
        .position(|line| line.text.contains("drives a stone marker"))
        .expect("flag placement narration present");
    let conversion_at = lines
        .iter()
        .position(|line| line.text.contains("turns toward you"))
        .expect("conversion narration present");
    assert!(
        placed_at < conversion_at,
        "flag placement must precede the conversion, got {lines:?}"
    );
}

#[test]
fn creating_an_item_in_a_room_can_complete_a_surround() {
    let mut pack = reducer_test_pack();
    pack.actions.push(ActionDefinition {
        id: "trace".to_string(),
        command: "trace".to_string(),
        target_mode: CommandTargetMode::None,
        item_creation: Some(ActionItemCreation {
            creates_item: "marker".to_string(),
            storage: ActionItemStorageTarget::CurrentRoom,
            ..ActionItemCreation::default()
        }),
        event_text: "{actor_name} draws chalk across the floor.".to_string(),
        ..ActionDefinition::default()
    });
    pack.messages.insert(
        "conversion.encircled".to_string(),
        PackMessage::Narration("The {actor} turns toward you, no longer hostile.".to_string()),
    );
    // An actor in the lounge is encircled once its only neighbor (the kitchen)
    // holds a chalk marking created by the trace action.
    pack.actors.push(ActorDefinition {
        interactions: Vec::new(),
        id: "golem".to_string(),
        name: "dark golem".to_string(),
        room_id: LOUNGE_ID.to_string(),
        ..test_actor("golem", "dark golem", LOUNGE_ID)
    });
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

    let mut state = WorldState::new(&pack);
    state.current_room_id = KITCHEN_ID.to_string();

    let lines = drive_actor_command(
        &mut state,
        &pack,
        "trace",
        ActorCommandInput {
            actor_id: ACTOR_A_ID,
            actor_name: ACTOR_A_NAME,
            room_id: KITCHEN_ID,
            target_room_id: None,
            target_actor_id: None,
            target_actor_name: None,
            context_label: None,
            feature_id: None,
            consumable_id: None,
            freeform_text: None,
        },
    )
    .lines;

    assert!(state.has_item_in_storage("marker", ItemStorageTarget::CurrentRoom, KITCHEN_ID));
    assert_eq!(state.stance("golem"), ActorStance::Allied);
    assert!(
        state.actor_is_in_room(&pack, "golem", KITCHEN_ID),
        "a converted golem must be drawn into the room the ring was drawn in"
    );
    assert!(
        lines
            .iter()
            .any(|line| line.text.contains("turns toward you")),
        "got: {lines:?}"
    );
}

#[test]
fn resistance_rule_converts_a_weak_target_at_start() {
    let mut pack = surround_test_pack();
    add_surround_target(&mut pack, "golem-child", 1, 1);
    let mut state = WorldState::new(&pack);
    state.current_room_id = KITCHEN_ID.to_string();

    let output = trace_marker(&mut state, &pack);

    assert_eq!(state.stance("golem-child"), ActorStance::Allied);
    assert!(
        state.actor_is_in_room(&pack, "golem-child", KITCHEN_ID),
        "a converted mob joins the party room the ring was drawn in"
    );
    assert!(
        output
            .lines
            .iter()
            .any(|line| line.text.contains("turns toward you")),
        "expected conversion narration, got {:?}",
        output.lines
    );
    assert!(
        !output.lines.iter().any(|line| line.text.contains(REFUSAL)),
        "a level-1 int-1 target must convert without a refusal, got {:?}",
        output.lines
    );
}

#[test]
fn resistance_rule_refuses_a_strong_target_at_start() {
    let mut pack = surround_test_pack();
    // Resistance 9 > player score (int 5 + level 1).
    add_surround_target(&mut pack, "elf-pawn", 3, 3);
    let mut state = WorldState::new(&pack);
    state.current_room_id = KITCHEN_ID.to_string();

    let output = trace_marker(&mut state, &pack);

    assert_ne!(state.stance("elf-pawn"), ActorStance::Allied);
    assert!(
        output.lines.iter().any(|line| line.text.contains(REFUSAL)),
        "expected a cold refusal line, got {:?}",
        output.lines
    );
    assert!(
        !state.has_item_in_storage("marker", ItemStorageTarget::CurrentRoom, KITCHEN_ID),
        "a refused conversion must spend the encircling markers"
    );
}

#[test]
fn resistant_target_is_not_convertible_without_a_hard_gate() {
    let mut pack = surround_test_pack();
    // Resistance 18, permanently above the player's ceiling. Immunity is
    // numeric: no hook condition excludes it.
    let mut shaman = test_actor("goblin-shaman", "goblin shaman", LOUNGE_ID);
    shaman.initial_stats.insert("intelligence".to_string(), 6);
    shaman.level = 6;
    pack.actors.push(shaman);
    rebuild_test_pack_indexes(&mut pack);
    let mut state = WorldState::new(&pack);
    state.current_room_id = KITCHEN_ID.to_string();

    let output = trace_marker(&mut state, &pack);

    assert_ne!(state.stance("goblin-shaman"), ActorStance::Allied);
    assert!(
        output.lines.iter().any(|line| line.text.contains(REFUSAL)),
        "expected a cold refusal line, got {:?}",
        output.lines
    );
    assert!(
        !state.has_item_in_storage("marker", ItemStorageTarget::CurrentRoom, KITCHEN_ID),
        "a refused conversion must spend the encircling markers"
    );
}

#[test]
fn player_level_three_plus_int_grants_unlock_previously_strong_targets() {
    let mut pack = surround_test_pack();
    add_surround_target(&mut pack, "elf-pawn", 3, 3);
    add_surround_target(&mut pack, "elf-knight", 4, 4);
    let mut state = WorldState::new(&pack);
    state.current_room_id = KITCHEN_ID.to_string();
    // Level 3, int 7 (base 5 + two level-ups): score 10.
    state.combat.actor_level.insert(ACTOR_A_ID.to_string(), 3);
    state
        .combat
        .actor_stats
        .entry(ACTOR_A_ID.to_string())
        .or_default()
        .insert("intelligence".to_string(), 7);

    let output = trace_marker(&mut state, &pack);

    // Pawn (resistance 9) converts; knight (resistance 12) still holds.
    assert_eq!(state.stance("elf-pawn"), ActorStance::Allied);
    assert_ne!(state.stance("elf-knight"), ActorStance::Allied);
    let refused = output
        .lines
        .iter()
        .filter(|line| line.text.contains(REFUSAL))
        .count();
    assert_eq!(
        refused, 1,
        "exactly the knight is refused, got {:?}",
        output.lines
    );
}

#[test]
fn equipping_a_focus_ring_widens_resistance_range() {
    let mut pack = surround_test_pack();
    // Pawn: resistance 9. Player score at start (int 5 + level 1) is 6 -> not
    // enough; with the ring (int 9 + level 1) it is 10 -> converts.
    let mut pawn = test_actor("elf-pawn", "elf pawn", LOUNGE_ID);
    pawn.initial_stats.insert("intelligence".to_string(), 3);
    pawn.level = 3;
    pack.actors.push(pawn);
    rebuild_test_pack_indexes(&mut pack);
    let mut state = WorldState::new(&pack);
    state.current_room_id = KITCHEN_ID.to_string();
    state.add_item("focus-ring");

    let refused = trace_marker(&mut state, &pack);
    assert_ne!(state.stance("elf-pawn"), ActorStance::Allied);
    assert!(
        refused.lines.iter().any(|line| line.text.contains(REFUSAL)),
        "expected refusal before the ring, got {:?}",
        refused.lines
    );

    let equipped = drive_actor_command(
        &mut state,
        &pack,
        "equip-ring",
        ActorCommandInput {
            actor_id: ACTOR_A_ID,
            actor_name: ACTOR_A_NAME,
            room_id: KITCHEN_ID,
            target_room_id: None,
            target_actor_id: None,
            target_actor_name: None,
            context_label: None,
            feature_id: None,
            consumable_id: None,
            freeform_text: None,
        },
    );
    assert_eq!(state.equipped_item("ring"), Some("focus-ring"));
    // The refused conversion spent the kitchen marker, so the pawn is
    // un-encircled; draw again across the ring to attempt the conversion.
    let _ = equipped;
    state.add_item_to_storage("marker", ItemStorageTarget::CurrentRoom, LOUNGE_ID);
    let converted = trace_marker(&mut state, &pack);

    assert_eq!(state.stance("elf-pawn"), ActorStance::Allied);
    assert!(
        converted
            .lines
            .iter()
            .any(|line| line.text.contains("turns toward you")),
        "expected conversion with the ring equipped, got {:?}",
        converted.lines
    );
}

#[test]
fn refused_conversion_falls_back_to_the_neutral_default() {
    let mut pack = surround_test_pack_with_refusal(None);
    add_surround_target(&mut pack, "elf-pawn", 3, 3);
    let mut state = WorldState::new(&pack);
    state.current_room_id = KITCHEN_ID.to_string();

    let output = trace_marker(&mut state, &pack);

    assert!(
        output
            .lines
            .iter()
            .any(|line| line.text.contains(DEFAULT_REFUSAL)),
        "expected the bundled default refusal, got {:?}",
        output.lines
    );
    assert!(
        !state.has_item_in_storage("marker", ItemStorageTarget::CurrentRoom, KITCHEN_ID),
        "a refused conversion must spend the encircling markers"
    );
}

#[test]
fn surrounding_with_unmatched_item_does_not_refuse_or_consume_items() {
    let mut pack = surround_test_pack();
    // A target that would fail resistance if the rule evaluated.
    add_surround_target(&mut pack, "elf-pawn", 3, 3);
    // Replace the default hook with one requiring a specific item ("specific-marker").
    pack.hooks.insert(
        "actor.surrounded".to_string(),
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
                "rules": [
                    {
                        "conditions": [
                            {
                                "path": "item_id",
                                "operator": "equal",
                                "value": "specific-marker"
                            }
                        ],
                        "payload_template": {
                            "kind": "convert_actor_to_ally",
                            "actor_id": "$input.actor_id",
                            "follows_player": true,
                            "messages": ["conversion.encircled"]
                        }
                    }
                ]
            }
        }),
    );
    let mut state = WorldState::new(&pack);
    state.current_room_id = KITCHEN_ID.to_string();

    let output = trace_marker(&mut state, &pack);

    // Because trace drops "marker" (not "specific-marker"), the hook produces no effects,
    // so no conversion happens, no refusal is output, and the markers are not consumed.
    assert_ne!(state.stance("elf-pawn"), ActorStance::Allied);
    assert!(
        !output.lines.iter().any(|line| line.text.contains(REFUSAL)),
        "unmatched item must not trigger surround refusal"
    );
    assert!(
        state.has_item_in_storage("marker", ItemStorageTarget::CurrentRoom, KITCHEN_ID),
        "unmatched item must remain in storage and not be consumed"
    );
}

#[test]
fn surround_removes_all_surrounding_sigils_on_success() {
    use cinder_core::content::types::RoomDefinition;
    use cinder_core::content::types::RoomExitDefinition;

    let mut pack = surround_test_pack();
    pack.items.push(ItemDefinition {
        id: "charm-sigil".to_string(),
        label: "charm sigil".to_string(),
        description: "A chalk ring.".to_string(),
        trace_mark: true,
        consumed_on_surround_conversion: true,
        ..ItemDefinition::default()
    });
    pack.actions.push(ActionDefinition {
        id: "trace-charm".to_string(),
        command: "trace-charm".to_string(),
        target_mode: CommandTargetMode::None,
        item_creation: Some(ActionItemCreation {
            creates_item: "charm-sigil".to_string(),
            storage: ActionItemStorageTarget::CurrentRoom,
            ..ActionItemCreation::default()
        }),
        event_text: "{actor_name} draws chalk across the floor.".to_string(),
        ..ActionDefinition::default()
    });
    pack.rooms.push(RoomDefinition {
        items: Default::default(),
        id: "center".to_string(),
        title: "Center".to_string(),
        summary: "".to_string(),
        inspect_text: "".to_string(),
        allow_rest: false,
        features: vec![],
        exits: vec![
            RoomExitDefinition {
                room_id: "north".to_string(),
                label: "North".to_string(),
                aliases: vec![],
                menu_label: None,
                when: Vec::new(),
            },
            RoomExitDefinition {
                room_id: "south".to_string(),
                label: "South".to_string(),
                aliases: vec![],
                menu_label: None,
                when: Vec::new(),
            },
            RoomExitDefinition {
                room_id: "east".to_string(),
                label: "East".to_string(),
                aliases: vec![],
                menu_label: None,
                when: Vec::new(),
            },
        ],
        descriptions: vec![],
        floor: None,
        overlook: false,
    });
    for r in ["north", "south", "east"] {
        pack.rooms.push(RoomDefinition {
            items: Default::default(),
            id: r.to_string(),
            title: r.to_string(),
            summary: "".to_string(),
            inspect_text: "".to_string(),
            allow_rest: false,
            features: vec![],
            exits: vec![RoomExitDefinition {
                room_id: "center".to_string(),
                label: "Center".to_string(),
                aliases: vec![],
                menu_label: None,
                when: Vec::new(),
            }],
            descriptions: vec![],
            floor: None,
            overlook: false,
        });
    }

    let mut mob = test_actor("mob", "mob", "center");
    mob.initial_stats.insert("intelligence".to_string(), 1);
    mob.level = 1;
    pack.actors.push(mob);
    rebuild_test_pack_indexes(&mut pack);

    let mut state = WorldState::new(&pack);
    state.current_room_id = "east".to_string();
    state.add_item_to_storage("charm-sigil", ItemStorageTarget::CurrentRoom, "north");
    state.add_item_to_storage("charm-sigil", ItemStorageTarget::CurrentRoom, "south");

    let output = drive_actor_command(
        &mut state,
        &pack,
        "trace-charm",
        ActorCommandInput {
            actor_id: ACTOR_A_ID,
            actor_name: ACTOR_A_NAME,
            room_id: "east",
            target_room_id: None,
            target_actor_id: None,
            target_actor_name: None,
            context_label: None,
            feature_id: None,
            consumable_id: None,
            freeform_text: None,
        },
    );

    assert_eq!(state.stance("mob"), ActorStance::Allied);
    assert!(
        output
            .lines
            .iter()
            .any(|l| l.text.contains("turns toward you"))
    );
    // All 3 surrounding rooms must have charm-sigil removed!
    assert!(!state.has_item_in_storage("charm-sigil", ItemStorageTarget::CurrentRoom, "north"));
    assert!(!state.has_item_in_storage("charm-sigil", ItemStorageTarget::CurrentRoom, "south"));
    assert!(!state.has_item_in_storage("charm-sigil", ItemStorageTarget::CurrentRoom, "east"));
}

#[test]
fn surround_converts_all_mobs_in_the_surrounded_room() {
    let mut pack = surround_test_pack();
    add_surround_target(&mut pack, "mob-1", 1, 1);
    add_surround_target(&mut pack, "mob-2", 1, 1);
    add_surround_target(&mut pack, "mob-3", 2, 1);
    let mut state = WorldState::new(&pack);
    state.current_room_id = KITCHEN_ID.to_string();

    let output = trace_marker(&mut state, &pack);

    assert_eq!(state.stance("mob-1"), ActorStance::Allied);
    assert_eq!(state.stance("mob-2"), ActorStance::Allied);
    assert_eq!(state.stance("mob-3"), ActorStance::Allied);
    assert!(state.actor_is_in_room(&pack, "mob-1", KITCHEN_ID));
    assert!(state.actor_is_in_room(&pack, "mob-2", KITCHEN_ID));
    assert!(state.actor_is_in_room(&pack, "mob-3", KITCHEN_ID));
    assert!(!output.lines.iter().any(|l| l.text.contains(REFUSAL)));
}

#[test]
fn surround_evaluates_mobs_individually_in_mixed_room() {
    let mut pack = surround_test_pack();
    // Player intelligence is 5, level 1 -> score 6.
    // Weak mob: int 1, level 1 -> resistance 3 <= 6 (converts)
    add_surround_target(&mut pack, "weak-mob", 1, 1);
    // Strong mob: int 5, level 2 -> resistance 9 > 6 (refuses)
    add_surround_target(&mut pack, "strong-mob", 5, 2);
    let mut state = WorldState::new(&pack);
    state.current_room_id = KITCHEN_ID.to_string();

    let output = trace_marker(&mut state, &pack);

    assert_eq!(state.stance("weak-mob"), ActorStance::Allied);
    assert_ne!(state.stance("strong-mob"), ActorStance::Allied);
    assert!(state.actor_is_in_room(&pack, "weak-mob", KITCHEN_ID));
    assert!(!state.actor_is_in_room(&pack, "strong-mob", KITCHEN_ID));
    assert!(
        output
            .lines
            .iter()
            .any(|l| l.text.contains("turns toward you"))
    );
    assert!(output.lines.iter().any(|l| l.text.contains(REFUSAL)));
    // Because refusal occurred, the ring is spent
    assert!(!state.has_item_in_storage("marker", ItemStorageTarget::CurrentRoom, KITCHEN_ID));
}

#[test]
fn charm_bonus_enables_converting_targets_with_higher_resistance() {
    let mut pack = surround_test_pack();
    // Strong mob: int 5, level 1 -> resistance 5 + 2*1 = 7.
    add_surround_target(&mut pack, "strong-mob", 5, 1);

    let mut state = WorldState::new(&pack);
    state.current_room_id = KITCHEN_ID.to_string();

    // Give player charm skill at level 3 (+2 bonus).
    // Player intelligence 5, level 1 + charm bonus 2 = 8 >= 7.
    state
        .combat
        .actor_skills
        .entry(ACTOR_A_ID.to_string())
        .or_default()
        .insert("charm".to_string());
    state.set_actor_skill_level(ACTOR_A_ID, "charm", 3);

    let output = trace_marker(&mut state, &pack);

    assert_eq!(state.stance("strong-mob"), ActorStance::Allied);
    assert!(state.actor_is_in_room(&pack, "strong-mob", KITCHEN_ID));
    assert!(
        output
            .lines
            .iter()
            .any(|l| l.text.contains("turns toward you"))
    );
    assert!(!output.lines.iter().any(|l| l.text.contains(REFUSAL)));
}

#[test]
fn multiple_followers_do_not_block_subsequent_surrounds() {
    let mut pack = surround_test_pack();
    add_surround_target(&mut pack, "mob-1", 1, 1);
    add_surround_target(&mut pack, "mob-2", 1, 1);
    add_surround_target(&mut pack, "mob-3", 1, 1);

    let mut state = WorldState::new(&pack);
    state.current_room_id = KITCHEN_ID.to_string();
    // Blair is already an allied follower
    state.set_actor_stance(&pack, ACTOR_B_ID, ActorStance::Allied, true);

    state
        .combat
        .actor_skills
        .entry(ACTOR_A_ID.to_string())
        .or_default()
        .insert("charm".to_string());
    state.set_actor_skill_level(ACTOR_A_ID, "charm", 1);

    let initial_sp = state.actor_skill_sp(ACTOR_A_ID, "charm");

    let output = trace_marker(&mut state, &pack);

    // All 3 mobs convert without any follower cap refusal
    assert_eq!(state.stance("mob-1"), ActorStance::Allied);
    assert_eq!(state.stance("mob-2"), ActorStance::Allied);
    assert_eq!(state.stance("mob-3"), ActorStance::Allied);
    assert!(!output.lines.iter().any(|l| l.text.contains(REFUSAL)));
    assert_eq!(state.actor_skill_sp(ACTOR_A_ID, "charm"), initial_sp + 30);
}

#[test]
fn enemy_walking_into_a_completed_ring_is_converted() {
    let mut pack = surround_test_pack();
    // The golem waits in the kitchen; the lounge's only neighbor already holds
    // a marker, so the ring around the lounge is complete before it enters.
    let mut golem = test_actor("golem", "dark golem", KITCHEN_ID);
    golem.initial_stats.insert("intelligence".to_string(), 1);
    pack.actors.push(golem);
    rebuild_test_pack_indexes(&mut pack);

    let mut state = WorldState::new(&pack);
    state.current_room_id = KITCHEN_ID.to_string();
    state.add_item_to_storage("marker", ItemStorageTarget::CurrentRoom, KITCHEN_ID);

    // A completed ring alone converts nobody; the trap springs on entry.
    assert_ne!(state.stance("golem"), ActorStance::Allied);

    let output = apply_events(
        &mut state,
        &pack,
        &[TimestampedWorldEvent::now(WorldEvent::ActorMoved {
            actor_id: "golem".to_string(),
            from_room_id: KITCHEN_ID.to_string(),
            to_room_id: LOUNGE_ID.to_string(),
        })],
    );

    assert_eq!(state.stance("golem"), ActorStance::Allied);
    assert!(
        output
            .lines
            .iter()
            .any(|line| line.text.contains("turns toward you")),
        "conversion narration missing, got: {:?}",
        output.lines
    );
}
