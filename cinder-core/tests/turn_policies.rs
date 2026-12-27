//! Test tier: integration
//!
//! Integration tests for `engine::turn_policies`, driven through the public
//! API (`action_is_available`).

use cinder_core::content::types::{
    ActionAvailability, ActionDefinition, ActionItemCreation, ActionSurface, ActionUi,
    CommandEffect, Condition, ContentPack, ItemDefinition, ItemKind, ItemStorageTarget,
    PanelConfig, PanelDataSource,
};
use cinder_core::engine::state::{ActorStance, WorldState};
use cinder_core::engine::test_fixtures::{minimal_test_pack, rebuild_test_pack_indexes};
use cinder_core::engine::turn_policies::action_is_available;
use std::collections::BTreeMap;

fn equipment_pack() -> ContentPack {
    let mut pack = minimal_test_pack();
    pack.settings.equipment_slots = ["weapon".to_string()].into_iter().collect();
    pack.items.push(ItemDefinition {
        id: "chisel".to_string(),
        label: "chisel".to_string(),
        description: "A chisel.".to_string(),
        kind: ItemKind::Weapon,
        equip_slots: vec!["weapon".to_string()],
        ..ItemDefinition::default()
    });
    pack.actions.push(ActionDefinition {
        id: "equip".to_string(),
        command: "equip".to_string(),
        effects: vec![CommandEffect::EquipItem],
        item_id: "chisel".to_string(),
        available: ActionAvailability::default(),
        ..ActionDefinition::default()
    });
    pack.actions.push(ActionDefinition {
        id: "unequip".to_string(),
        command: "unequip".to_string(),
        effects: vec![CommandEffect::UnequipItem],
        item_id: "chisel".to_string(),
        available: ActionAvailability::default(),
        ..ActionDefinition::default()
    });
    rebuild_test_pack_indexes(&mut pack);
    pack
}

/// A pack with one target-selection action per panel data source: `attack`
/// (actors in room, filters allies/followers), `speak` (actors in room),
/// `trace` (craftable items), plus informational `look` (features) and
/// `move` (exits).
fn target_pack() -> ContentPack {
    let mut pack = minimal_test_pack();
    pack.settings.combat.health_stat_id = "stamina".to_string();
    for actor in &mut pack.actors {
        actor.attackable = true;
    }
    pack.items.extend([
        ItemDefinition {
            id: "charm-sigil".to_string(),
            label: "charm sigil".to_string(),
            description: "A chalk ring.".to_string(),
            trace_mark: true,
            ..ItemDefinition::default()
        },
        ItemDefinition {
            id: "drain-sigil".to_string(),
            label: "drain sigil".to_string(),
            description: "A chalk spiral.".to_string(),
            trace_mark: true,
            ..ItemDefinition::default()
        },
    ]);
    let panel_ui = |panel: &str, data_source: PanelDataSource| ActionUi {
        surfaces: vec![ActionSurface::Bar],
        panel: Some(panel.to_string()),
        panel_config: Some(PanelConfig {
            data_source,
            ..PanelConfig::default()
        }),
        ..ActionUi::default()
    };
    pack.actions.extend([
        ActionDefinition {
            id: "attack".to_string(),
            command: "attack".to_string(),
            effects: vec![CommandEffect::AttackTarget],
            ui: panel_ui("attack", PanelDataSource::ActorsInRoom),
            ..ActionDefinition::default()
        },
        ActionDefinition {
            id: "speak".to_string(),
            command: "speak".to_string(),
            ui: panel_ui("talk", PanelDataSource::ActorsInRoom),
            ..ActionDefinition::default()
        },
        ActionDefinition {
            id: "trace".to_string(),
            command: "trace".to_string(),
            item_creation: Some(ActionItemCreation {
                creates_item: "charm-sigil".to_string(),
                craftable_items: vec!["charm-sigil".to_string(), "drain-sigil".to_string()],
                craftable_item_gates: BTreeMap::from([(
                    "drain-sigil".to_string(),
                    vec![Condition::StoryVar("knows_drain".to_string())],
                )]),
                ..ActionItemCreation::default()
            }),
            ui: panel_ui("trace", PanelDataSource::CraftableItems),
            ..ActionDefinition::default()
        },
        ActionDefinition {
            id: "look".to_string(),
            command: "look".to_string(),
            ui: panel_ui("look", PanelDataSource::Features),
            ..ActionDefinition::default()
        },
        ActionDefinition {
            id: "move".to_string(),
            command: "move".to_string(),
            ui: panel_ui("move", PanelDataSource::Exits),
            ..ActionDefinition::default()
        },
    ]);
    rebuild_test_pack_indexes(&mut pack);
    pack
}

fn live_in_lounge(pack: &ContentPack) -> WorldState {
    let mut state = WorldState::new(pack);
    state.current_room_id = "lounge".to_string();
    for actor_id in ["blair", "casey"] {
        state
            .adjust_actor_stat(pack, actor_id, &pack.settings.combat.health_stat_id, 50)
            .expect("set actor hp");
    }
    state
}

fn defeat(pack: &ContentPack, state: &mut WorldState, actor_id: &str) {
    state
        .adjust_actor_stat(pack, actor_id, &pack.settings.combat.health_stat_id, -1000)
        .expect("defeat actor");
}

fn is_avail(pack: &ContentPack, state: &WorldState, action_id: &str) -> bool {
    let action = pack.action(action_id).expect("action exists");
    action_is_available(pack, state, action, &state.current_room_id)
}

#[test]
fn equip_and_unequip_are_mutually_exclusive_in_the_bar() {
    let pack = equipment_pack();

    // Holding the chisel (not equipped): only equip is available.
    let mut state = WorldState::new(&pack);
    state.current_room_id = "lounge".to_string();
    state.add_item("chisel");
    assert!(is_avail(&pack, &state, "equip"));
    assert!(!is_avail(&pack, &state, "unequip"));

    // After equipping, only unequip is available.
    state.remove_item("chisel");
    state
        .inventory
        .equipment
        .insert("weapon".to_string(), "chisel".to_string());
    assert!(!is_avail(&pack, &state, "equip"));
    assert!(is_avail(&pack, &state, "unequip"));
}

#[test]
fn attack_hides_with_no_attackable_target() {
    let pack = target_pack();

    // A living neutral actor is a valid target.
    let state = live_in_lounge(&pack);
    assert!(is_avail(&pack, &state, "attack"));

    // Only defeated actors present -> hidden.
    let mut state = live_in_lounge(&pack);
    defeat(&pack, &mut state, "casey");
    defeat(&pack, &mut state, "blair");
    assert!(!is_avail(&pack, &state, "attack"));

    // Only an ally present -> hidden.
    let mut state = live_in_lounge(&pack);
    state.set_stance("blair", ActorStance::Allied);
    defeat(&pack, &mut state, "casey");
    assert!(!is_avail(&pack, &state, "attack"));

    // Only a follower (not Allied stance) present -> hidden.
    let mut state = live_in_lounge(&pack);
    state.set_follows_player("blair", true);
    defeat(&pack, &mut state, "casey");
    assert!(!is_avail(&pack, &state, "attack"));

    // Only non-attackable NPCs present -> attack hidden, speak still available.
    let mut npc_pack = target_pack();
    for actor in &mut npc_pack.actors {
        actor.attackable = false;
    }
    let state = live_in_lounge(&npc_pack);
    assert!(!is_avail(&npc_pack, &state, "attack"));
    assert!(is_avail(&npc_pack, &state, "speak"));
}

#[test]
fn speak_accepts_allies_as_talk_targets() {
    let pack = target_pack();
    let mut state = live_in_lounge(&pack);
    state.set_stance("casey", ActorStance::Allied);
    defeat(&pack, &mut state, "blair");
    assert!(is_avail(&pack, &state, "speak"));
}

#[test]
fn speak_hides_with_no_living_actor() {
    let pack = target_pack();
    let mut state = live_in_lounge(&pack);
    defeat(&pack, &mut state, "blair");
    defeat(&pack, &mut state, "casey");
    assert!(!is_avail(&pack, &state, "speak"));
}

#[test]
fn trace_hides_when_no_craftable_unlocked() {
    let pack = target_pack();
    let mut state = live_in_lounge(&pack);
    state.story_vars.set_unchecked("knows_drain", "false");
    // charm-sigil has no gate -> always unlocked -> trace stays visible.
    assert!(is_avail(&pack, &state, "trace"));
    let room_id = state.current_room_id.clone();
    state.add_item_to_storage("charm-sigil", ItemStorageTarget::CurrentRoom, &room_id);
    assert!(!is_avail(&pack, &state, "trace"));

    // Unlocking a different mark makes trace available again in the same room.
    state.story_vars.set_unchecked("knows_drain", "true");
    assert!(is_avail(&pack, &state, "trace"));
    state.add_item_to_storage("drain-sigil", ItemStorageTarget::CurrentRoom, &room_id);
    assert!(!is_avail(&pack, &state, "trace"));

    // Gate every craftable behind a falsy story var.
    let mut pack = target_pack();
    let trace = pack.actions.iter_mut().find(|a| a.id == "trace").unwrap();
    if let Some(ic) = &mut trace.item_creation {
        ic.craftable_item_gates.insert(
            "charm-sigil".to_string(),
            vec![Condition::StoryVar("locked".to_string())],
        );
    }
    rebuild_test_pack_indexes(&mut pack);
    let mut state = live_in_lounge(&pack);
    assert!(!is_avail(&pack, &state, "trace"));

    // Unlock one -> available again.
    state.story_vars.set_unchecked("locked", "true");
    assert!(is_avail(&pack, &state, "trace"));
}

#[test]
fn informational_panels_are_never_hidden_for_emptiness() {
    let pack = target_pack();
    let move_ = pack.action("move").unwrap();
    let state = live_in_lounge(&pack);
    // The lounge has no features and only kitchen as an exit, but look/move
    // are informational and must remain available.
    assert!(is_avail(&pack, &state, "look"));
    assert!(is_avail(&pack, &state, "move"));
    assert!(action_is_available(&pack, &state, move_, "kitchen"));
}

#[test]
fn action_requiring_item_hides_when_item_not_in_inventory() {
    let mut pack = target_pack();
    let trace = pack.actions.iter_mut().find(|a| a.id == "trace").unwrap();
    trace.available.when = vec![Condition::Carries("magic-chalk".to_string())];
    rebuild_test_pack_indexes(&mut pack);
    let mut state = live_in_lounge(&pack);

    assert!(!is_avail(&pack, &state, "trace"));

    state.add_item("magic-chalk");
    assert!(is_avail(&pack, &state, "trace"));

    state.remove_item("magic-chalk");
    assert!(!is_avail(&pack, &state, "trace"));
}

#[test]
fn action_requiring_room_trace_mark_hides_when_no_sigils_in_room() {
    let mut pack = minimal_test_pack();
    pack.items.extend([
        ItemDefinition {
            id: "charm-sigil".to_string(),
            label: "Charm Sigil".to_string(),
            trace_mark: true,
            ..ItemDefinition::default()
        },
        ItemDefinition {
            id: "rock".to_string(),
            label: "Rock".to_string(),
            trace_mark: false,
            ..ItemDefinition::default()
        },
    ]);
    pack.actions.push(ActionDefinition {
        id: "erase".to_string(),
        command: "erase".to_string(),
        available: ActionAvailability {
            when: vec![Condition::TraceMarkHere],
            ..ActionAvailability::default()
        },
        ..ActionDefinition::default()
    });
    rebuild_test_pack_indexes(&mut pack);
    let mut state = WorldState::new(&pack);
    let room_id = state.current_room_id.clone();

    assert!(!is_avail(&pack, &state, "erase"));

    state.add_item_to_storage("rock", ItemStorageTarget::CurrentRoom, &room_id);
    assert!(!is_avail(&pack, &state, "erase"));

    state.add_item_to_storage("charm-sigil", ItemStorageTarget::CurrentRoom, &room_id);
    assert!(is_avail(&pack, &state, "erase"));
}
