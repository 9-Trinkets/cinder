use super::super::common::*;
use super::{
    DEFAULT_REFUSAL, REFUSAL, add_surround_target, surround_test_pack,
    surround_test_pack_with_refusal, trace_marker,
};
use cinder_core::content::types::ItemStorageTarget;
use cinder_core::engine::state::{ActorStance, WorldState};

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
    add_surround_target(&mut pack, "elf-pawn", 3, 3);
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

    let _ = drive_actor_command(
        &mut state,
        &pack,
        "equip-ring",
        ActorCommandInput {
            actor_id: ACTOR_A_ID,
            actor_name: ACTOR_A_NAME,
            room_id: KITCHEN_ID,
            ..ActorCommandInput::default()
        },
    );
    assert_eq!(state.equipped_item("ring"), Some("focus-ring"));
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
    assert!(!state.has_item_in_storage("marker", ItemStorageTarget::CurrentRoom, KITCHEN_ID));
}

#[test]
fn charm_bonus_enables_converting_targets_with_higher_resistance() {
    let mut pack = surround_test_pack();
    // Strong mob: int 5, level 1 -> resistance 5 + 2*1 = 7.
    add_surround_target(&mut pack, "strong-mob", 5, 1);

    let mut state = WorldState::new(&pack);
    state.current_room_id = KITCHEN_ID.to_string();

    // Charm skill at level 3 (+2 bonus): 5 + 1 + 2 = 8 >= 7.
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

    for id in ["mob-1", "mob-2", "mob-3"] {
        assert_eq!(state.stance(id), ActorStance::Allied);
    }
    assert!(!output.lines.iter().any(|l| l.text.contains(REFUSAL)));
    assert_eq!(state.actor_skill_sp(ACTOR_A_ID, "charm"), initial_sp + 30);
}
