//! Test tier: integration
//! Integration tests for companion class differentiation (Slice 1):
//! - Per-profile level tables (`levels.profiles`) give each class its own stat
//!   growth and skill unlocks instead of sharing Spellblade's table.
//! - Vanguard (Tank) intercepts blows aimed at Lyra and fights with Tank skills.
//! - Cleric (Healer) casts ally-targeted healing on wounded Lyra and smites foes
//!   with Radiant Bolt when the party is healthy.

mod support;

use cinder_core::content::loader::load_named_pack;
use cinder_core::content::types::ContentPack;
use cinder_core::engine::dungeon::{
    build_floor_skeleton, materialize_floor, register_generated_floor,
};
use cinder_core::engine::narrative::NarrativeLines;
use cinder_core::engine::reducer::combat::apply_actor_xp_award;
use cinder_core::engine::runtime::CinderRuntime;
use cinder_core::engine::state::{ActorStance, WorldState};
use support::scripted_dungeon_floor;

fn load_lyra() -> ContentPack {
    load_named_pack("lyra", Some("en")).expect("load lyra pack")
}

fn spawn_floor_with_class(profile_id: &str) -> (ContentPack, WorldState, String, String, String) {
    let pack = load_lyra();
    let mut state = WorldState::new(&pack);
    let skeleton = build_floor_skeleton(1, 42);
    let mut spec = scripted_dungeon_floor(&pack, 1);
    spec.npc.profiles = vec![profile_id.to_string()];
    let floor = materialize_floor(&skeleton, &spec, &pack);

    let delver_id = floor
        .actors
        .iter()
        .find(|a| !a.attackable)
        .expect("floor delver")
        .id
        .clone();
    let mob = floor
        .actors
        .iter()
        .find(|a| {
            a.attackable
                && !a.has_capability(cinder_core::content::types::ActorCapability::MajorEnemy)
        })
        .expect("regular mob")
        .clone();

    register_generated_floor(&mut state, &pack, floor);
    state.clock.turn_number = 1;
    let runtime = CinderRuntime::from_state(pack, state, false).expect("hydrate runtime");
    let hydrated = runtime.content().clone();
    let st = runtime.export_state().expect("export state");
    (hydrated, st, delver_id, mob.id, mob.room_id)
}

#[test]
fn vanguard_and_cleric_follow_exclusive_per_profile_level_tables() {
    let (pack_v, mut state_v, vanguard_id, _, _) = spawn_floor_with_class("delver_vanguard");
    let (pack_c, mut state_c, cleric_id, _, _) = spawn_floor_with_class("delver_cleric");

    // Vanguard level 1 -> 2 unlocks iron_vow (not Spellblade's mend) and gains +11 HP / +2 DEF.
    let v_hp_before = state_v.actor_stat(&vanguard_id, "hp");
    let v_def_before = state_v.actor_stat(&vanguard_id, "defense");
    let mut v_lines = NarrativeLines::default();
    apply_actor_xp_award(
        &mut state_v,
        &pack_v,
        &vanguard_id,
        40,
        "player",
        &mut v_lines,
    );
    assert_eq!(state_v.actor_level(&vanguard_id), 2);
    assert!(
        state_v.actor_has_skill(&vanguard_id, "iron_vow"),
        "Vanguard should unlock iron_vow at level 2"
    );
    assert!(
        !state_v.actor_has_skill(&vanguard_id, "mend"),
        "Vanguard must not unlock Spellblade's mend"
    );
    assert_eq!(state_v.actor_stat(&vanguard_id, "hp"), v_hp_before + 11);
    assert_eq!(
        state_v.actor_stat(&vanguard_id, "defense"),
        v_def_before + 2
    );

    // Cleric level 1 -> 2 unlocks renewal_prayer (not Spellblade's mend) and gains +6 MP / +3 INT.
    let c_mp_before = state_c.actor_stat(&cleric_id, "mp");
    let c_int_before = state_c.actor_stat(&cleric_id, "intelligence");
    let mut c_lines = NarrativeLines::default();
    apply_actor_xp_award(
        &mut state_c,
        &pack_c,
        &cleric_id,
        40,
        "player",
        &mut c_lines,
    );
    assert_eq!(state_c.actor_level(&cleric_id), 2);
    assert!(
        state_c.actor_has_skill(&cleric_id, "renewal_prayer"),
        "Cleric should unlock renewal_prayer at level 2"
    );
    assert!(
        !state_c.actor_has_skill(&cleric_id, "mend"),
        "Cleric must not unlock Spellblade's mend"
    );
    assert_eq!(state_c.actor_stat(&cleric_id, "mp"), c_mp_before + 6);
    assert_eq!(
        state_c.actor_stat(&cleric_id, "intelligence"),
        c_int_before + 3
    );

    // Player (Lyra) still follows the default Spellblade table and unlocks mend.
    let mut p_lines = NarrativeLines::default();
    apply_actor_xp_award(&mut state_v, &pack_v, "player", 40, "player", &mut p_lines);
    assert_eq!(state_v.actor_level("player"), 2);
    assert!(state_v.actor_has_skill("player", "mend"));
}

#[test]
fn vanguard_companion_intercepts_blows_for_lyra_and_uses_shield_bash() {
    let (pack, mut state, vanguard_id, mob_id, mob_room) =
        spawn_floor_with_class("delver_vanguard");

    // Recruit Vanguard on follow order and wound Lyra to 60% HP so intercept triggers.
    state.set_actor_stance(&pack, &vanguard_id, ActorStance::Allied, true);
    let _ = state.assign_party_order(&pack, &vanguard_id, "follow".to_string());
    state.current_room_id = mob_room.clone();
    state.set_actor_room(&vanguard_id, &mob_room);

    let player_max_hp = state.effective_actor_stat_maximum(&pack, "player", "hp");
    let _ = state.adjust_actor_stat(&pack, "player", "hp", -(player_max_hp * 40 / 100));
    let player_hp_before = state.actor_stat("player", "hp");

    // Set clock so after run_tick advances time by +1, mob targets player (index 0).
    let hash = mob_id.bytes().fold(0usize, |acc, b| {
        acc.wrapping_mul(31).wrapping_add(b as usize)
    });
    if !(state.clock.current_time_minutes as usize + 1 + hash).is_multiple_of(2) {
        state.clock.current_time_minutes += 1;
    }
    let vanguard_hp_before = state.actor_stat(&vanguard_id, "hp");
    let mob_hp_before = state.actor_stat(&mob_id, "hp");

    let runtime = CinderRuntime::from_state(pack, state, false).expect("runtime");
    let tick = runtime.run_tick().expect("vanguard combat tick");
    let after = runtime.export_state().expect("after tick");
    let text = tick
        .lines
        .iter()
        .map(|l| l.text.as_str())
        .collect::<Vec<_>>()
        .join(" ");

    assert_eq!(
        after.actor_stat("player", "hp"),
        player_hp_before,
        "Vanguard intercept must prevent direct damage to Lyra; transcript: {text}"
    );
    assert!(
        after.actor_stat(&vanguard_id, "hp") < vanguard_hp_before,
        "Vanguard must absorb the intercepted blow; transcript: {text}"
    );
    assert!(
        text.contains("steps in front of") && text.contains("for you"),
        "expected player-party Vanguard intercept narration, got: {text}"
    );
    assert!(
        after.actor_stat(&mob_id, "hp") < mob_hp_before,
        "Vanguard should counter-strike the hostile with Shield Bash or steel"
    );
}

#[test]
fn cleric_companion_heals_wounded_lyra_and_smites_when_party_is_healthy() {
    let (pack, mut state, cleric_id, mob_id, mob_room) = spawn_floor_with_class("delver_cleric");

    state.set_actor_stance(&pack, &cleric_id, ActorStance::Allied, true);
    let _ = state.assign_party_order(&pack, &cleric_id, "follow".to_string());
    state.current_room_id = mob_room.clone();
    state.set_actor_room(&cleric_id, &mob_room);

    // Delay mob so we cleanly verify Cleric's ally-heal decision first.
    state
        .combat
        .next_hostile_strike_at
        .insert(mob_id.clone(), state.clock.current_time_minutes + 50);

    // 1. Wound Lyra to 40% HP -> Cleric casts Sanctuary Mend on Lyra!
    let player_max_hp = state.effective_actor_stat_maximum(&pack, "player", "hp");
    let _ = state.adjust_actor_stat(&pack, "player", "hp", -(player_max_hp * 60 / 100));
    let player_hp_low = state.actor_stat("player", "hp");
    let cleric_mp_before = state.actor_stat(&cleric_id, "mp");

    let rt1 = CinderRuntime::from_state(pack, state, false).expect("rt1");
    let heal_tick = rt1.run_tick().expect("cleric heal tick");
    let after_heal = rt1.export_state().expect("after heal");
    let heal_text = heal_tick
        .lines
        .iter()
        .map(|l| l.text.as_str())
        .collect::<Vec<_>>()
        .join(" ");

    assert!(
        after_heal.actor_stat("player", "hp") > player_hp_low,
        "Cleric must cast Sanctuary Mend to restore wounded Lyra's HP; got: {heal_text}"
    );
    assert!(
        after_heal.actor_stat(&cleric_id, "mp") < cleric_mp_before,
        "Cleric must spend MP casting Sanctuary Mend"
    );
    assert!(
        heal_text.contains("Sanctuary Mend") && heal_text.contains("over you"),
        "expected third-person ally-heal narration directed at player, got: {heal_text}"
    );

    // 2. Top Lyra off to full HP -> Cleric switches to Radiant Bolt against the hostile!
    let mut state2 = after_heal;
    let _ = state2.adjust_actor_stat(rt1.content(), "player", "hp", player_max_hp);
    state2.combat.next_hostile_strike_at.remove(&cleric_id);
    let mob_hp_before = state2.actor_stat(&mob_id, "hp");

    let rt2 = CinderRuntime::from_state(rt1.content().clone(), state2, false).expect("rt2");
    let smite_tick = rt2.run_tick().expect("cleric smite tick");
    let after_smite = rt2.export_state().expect("after smite");
    let smite_text = smite_tick
        .lines
        .iter()
        .map(|l| l.text.as_str())
        .collect::<Vec<_>>()
        .join(" ");

    assert!(
        after_smite.actor_stat(&mob_id, "hp") < mob_hp_before,
        "healthy-party Cleric should smite the hostile; got: {smite_text}"
    );
    assert!(
        smite_text.contains("Radiant Bolt"),
        "expected Cleric to cast Radiant Bolt when party is healthy, got: {smite_text}"
    );
}

#[test]
fn arcanist_uses_pure_elemental_kit_and_all_four_classes_wear_distinct_gear() {
    let pack = load_lyra();
    let expected = [
        (
            "delver_vanguard",
            ("vanguard_broadsword", "kite_hauberk"),
            ("steel_greatsword", "bastion_plate"),
            ("paladin_claymore", "aegis_cuirass"),
        ),
        (
            "delver_cleric",
            ("ashwood_crozier", "acolyte_vestments"),
            ("sanctified_staff", "chaplain_mantle"),
            ("seraphic_rod", "high_priest_raiment"),
        ),
        (
            "delver_arcanist",
            ("quartz_staff", "scholar_robe"),
            ("runed_staff", "starweave_robe"),
            ("astral_scepter", "archmage_mantle"),
        ),
        (
            "delver_spellblade",
            ("apprentice_spellblade", "guild_tunic"),
            ("iron_spellblade", "reinforced_coat"),
            ("runed_gladius", "warden_brigandine"),
        ),
    ];

    for (profile_id, t1, t2, t3) in expected {
        for (floor_num, (weapon, armor)) in [(1u32, t1), (3, t2), (5, t3)] {
            let mut state = WorldState::new(&pack);
            let skeleton = build_floor_skeleton(floor_num, floor_num as u64 * 13);
            let mut spec = scripted_dungeon_floor(&pack, floor_num);
            spec.npc.profiles = vec![profile_id.to_string()];
            let floor = materialize_floor(&skeleton, &spec, &pack);
            let npc_id = floor
                .actors
                .iter()
                .find(|a| !a.attackable)
                .expect("delver")
                .id
                .clone();
            register_generated_floor(&mut state, &pack, floor);
            let gear = state.actor_equipment(&npc_id);
            assert_eq!(
                gear.get("weapon").map(String::as_str),
                Some(weapon),
                "{profile_id} floor {floor_num} weapon mismatch"
            );
            assert_eq!(
                gear.get("armor").map(String::as_str),
                Some(armor),
                "{profile_id} floor {floor_num} armor mismatch"
            );
        }
    }

    // Arcanist starts with Pyre Bolt + Frost Crescent (no Mend) and unlocks Arcane Lance at Lv 2.
    let (pack_a, mut state_a, arcanist_id, mob_id, mob_room) =
        spawn_floor_with_class("delver_arcanist");
    assert!(state_a.actor_has_skill(&arcanist_id, "pyre_bolt"));
    assert!(state_a.actor_has_skill(&arcanist_id, "frost_crescent"));
    assert!(!state_a.actor_has_skill(&arcanist_id, "mend"));

    let mut lines = NarrativeLines::default();
    apply_actor_xp_award(
        &mut state_a,
        &pack_a,
        &arcanist_id,
        40,
        "player",
        &mut lines,
    );
    assert_eq!(state_a.actor_level(&arcanist_id), 2);
    assert!(
        state_a.actor_has_skill(&arcanist_id, "arcane_lance"),
        "Arcanist should unlock arcane_lance at level 2"
    );
    assert!(
        !state_a.actor_has_skill(&arcanist_id, "mend"),
        "Arcanist must not unlock Spellblade's mend"
    );

    // Against a fire-weak mob, Arcanist selects Pyre Bolt.
    state_a.current_room_id = mob_room.clone();
    state_a.set_actor_room(&arcanist_id, &mob_room);
    state_a
        .combat
        .actor_resistance_overrides
        .insert(mob_id.clone(), [("fire".to_string(), -4)].into());
    state_a
        .combat
        .next_hostile_strike_at
        .insert(mob_id, state_a.clock.current_time_minutes + 50);

    let rt = CinderRuntime::from_state(pack_a, state_a, false).expect("arcanist rt");
    let tick = rt.run_tick().expect("arcanist tick");
    let text = tick
        .lines
        .iter()
        .map(|l| l.text.as_str())
        .collect::<Vec<_>>()
        .join(" ");
    assert!(
        text.contains("Pyre Bolt"),
        "expected Arcanist to exploit fire weakness with Pyre Bolt, got: {text}"
    );
}
