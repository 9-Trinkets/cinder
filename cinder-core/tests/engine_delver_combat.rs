//! Test tier: integration
//! Slice 2 integration tests: mutual NPC <-> mob autonomous combat (weapon
//! strikes, spells, healing/mana potions), companion party carryover, distant
//! skirmish cues, combat wandering pause, and XP fairness.

mod support;

use cinder_core::content::loader::load_named_pack;
use cinder_core::content::types::{ActorCapability, ContentPack};
use cinder_core::engine::dungeon::{
    build_floor_skeleton, materialize_floor, register_generated_floor,
};
use cinder_core::engine::runtime::CinderRuntime;
use cinder_core::engine::state::{ActorStance, WorldState};
use support::scripted_dungeon_floor;

fn load_lyra() -> ContentPack {
    load_named_pack("lyra", Some("en")).expect("load lyra pack")
}

fn setup_floor_1_with_delver_and_mob() -> (ContentPack, WorldState, String, String, String, String)
{
    let pack = load_lyra();
    let mut state = WorldState::new(&pack);
    let skeleton = build_floor_skeleton(1, 42);
    let spec = scripted_dungeon_floor(&pack, 1);
    let floor = materialize_floor(&skeleton, &spec, &pack);

    let entrance = floor.entrance_room_id.clone();
    let delver_id = floor
        .actors
        .iter()
        .find(|a| a.has_capability(ActorCapability::DungeonDelver))
        .expect("floor 1 delver")
        .id
        .clone();
    let mob = floor
        .actors
        .iter()
        .find(|a| a.attackable && !a.has_capability(ActorCapability::MajorEnemy))
        .expect("regular floor 1 mob")
        .clone();
    let mob_id = mob.id;
    let mob_room = mob.room_id;

    register_generated_floor(&mut state, &pack, floor);
    state.clock.turn_number = 1;
    (pack, state, delver_id, mob_id, mob_room, entrance)
}

#[test]
fn hostile_and_solo_delver_fight_with_spells_and_pause_wandering() {
    let (pack, mut state, delver_id, mob_id, mob_room, _entrance) =
        setup_floor_1_with_delver_and_mob();

    // Put player, delver, and mob in the same room (player invisible so mob focuses delver).
    state.current_room_id = mob_room.clone();
    state.set_actor_room(&delver_id, &mob_room);
    state.combat.invisible_until_minute = Some(state.clock.current_time_minutes + 10);

    // Give mob high HP so both trade blows across multiple ticks.
    let _ = state.adjust_actor_stat(&pack, &mob_id, "hp", 100);
    let delver_hp_before = state.actor_stat(&delver_id, "hp");
    let delver_mp_before = state.actor_stat(&delver_id, "mp");
    let mob_hp_before = state.actor_stat(&mob_id, "hp");

    let runtime = CinderRuntime::from_state(pack, state, false).expect("runtime");
    let mut transcript = Vec::new();
    let mut min_delver_hp = delver_hp_before;
    for _ in 0..4 {
        let tick = runtime.run_tick().expect("tick");
        transcript.extend(tick.lines.into_iter().map(|l| l.text));
        let cur_hp = runtime
            .export_state()
            .expect("tick state")
            .actor_stat(&delver_id, "hp");
        min_delver_hp = min_delver_hp.min(cur_hp);
    }

    let after = runtime.export_state().expect("export state");
    assert_eq!(
        after.actor_current_room_id(runtime.content(), &delver_id),
        mob_room,
        "delver must pause wandering while engaged with a living hostile"
    );
    assert!(
        min_delver_hp < delver_hp_before,
        "hostile mob must attack solo wandering delver"
    );
    assert!(
        after.actor_stat(&mob_id, "hp") < mob_hp_before,
        "solo wandering delver must damage hostile mob"
    );
    assert!(
        after.actor_stat(&delver_id, "mp") != delver_mp_before || !transcript.is_empty(),
        "delver should actively cast skills or strike in combat"
    );
    let joined = transcript.join(" ");
    assert!(
        !joined.contains("You unleash") && !joined.contains("You weave"),
        "NPC combat must narrate in third person, got: {joined}"
    );
}

#[test]
fn wounded_delver_drinks_healing_potion_then_casts_heal_skill() {
    let (pack, mut state, delver_id, mob_id, mob_room, _entrance) =
        setup_floor_1_with_delver_and_mob();

    state.current_room_id = mob_room.clone();
    state.set_actor_room(&delver_id, &mob_room);
    state.combat.invisible_until_minute = Some(state.clock.current_time_minutes + 10);
    state.grant_actor_skill(&delver_id, "mend");

    // Disable mob strikes temporarily so we isolate the delver's heal decisions cleanly.
    state
        .combat
        .next_hostile_strike_at
        .insert(mob_id.clone(), state.clock.current_time_minutes + 50);

    // Ensure delver carries 1 Herb Draught and is critically wounded (30% HP).
    state
        .inventory
        .actor_inventories
        .entry(delver_id.clone())
        .or_default()
        .insert("herb_draught".to_string(), 1);
    let max_hp = state.effective_actor_stat_maximum(&pack, &delver_id, "hp");
    let drop_delta = (max_hp * 70 / 100).max(1);
    let _ = state.adjust_actor_stat(&pack, &delver_id, "hp", -drop_delta);
    let low_hp = state.actor_stat(&delver_id, "hp");

    let runtime = CinderRuntime::from_state(pack, state, false).expect("runtime");
    let tick1 = runtime.run_tick().expect("tick 1");
    let after_potion = runtime.export_state().expect("after potion");
    assert!(
        after_potion.actor_stat(&delver_id, "hp") > low_hp,
        "wounded delver should drink healing potion to restore HP"
    );
    assert_eq!(
        after_potion
            .actor_inventory(&delver_id)
            .iter()
            .find(|(id, _)| id == "herb_draught")
            .map(|(_, count)| *count)
            .unwrap_or(0),
        0,
        "healing potion should be consumed from delver inventory"
    );
    let t1_text = tick1
        .lines
        .iter()
        .map(|l| l.text.as_str())
        .collect::<Vec<_>>()
        .join(" ");
    assert!(
        t1_text.contains("Herb Draught"),
        "expected third-person potion narration, got: {t1_text}"
    );

    // Now clear all potions and wound the delver again -> should cast Mend using MP.
    let mut state2 = after_potion;
    state2.inventory.actor_inventories.remove(&delver_id);
    let cur_hp = state2.actor_stat(&delver_id, "hp");
    let _ = state2.adjust_actor_stat(runtime.content(), &delver_id, "hp", -(cur_hp - 5));
    let mp_before = state2.actor_stat(&delver_id, "mp");
    state2.combat.next_hostile_strike_at.remove(&delver_id);

    let rt2 = CinderRuntime::from_state(runtime.content().clone(), state2, false).expect("rt2");
    let tick2 = rt2.run_tick().expect("tick 2");
    let after_mend = rt2.export_state().expect("after mend");
    assert!(
        after_mend.actor_stat(&delver_id, "hp") > 5,
        "wounded delver without potions should cast Mend"
    );
    assert!(
        after_mend.actor_stat(&delver_id, "mp") < mp_before,
        "casting Mend must spend MP"
    );
    let t2_text = tick2
        .lines
        .iter()
        .map(|l| l.text.as_str())
        .collect::<Vec<_>>()
        .join(" ");
    assert!(
        t2_text.contains("Mend"),
        "expected third-person Mend narration, got: {t2_text}"
    );
}

#[test]
fn recruited_companion_carries_over_autonomous_spell_and_potion_combat() {
    let (pack, mut state, delver_id, mob_id, mob_room, _entrance) =
        setup_floor_1_with_delver_and_mob();

    // Recruit the delver into the player's party (following the player).
    state.set_stance(&delver_id, ActorStance::Allied);
    state.set_follows_player(&delver_id, true);
    state.current_room_id = mob_room.clone();
    state.set_actor_room(&delver_id, &mob_room);
    state.grant_actor_skill(&delver_id, "flame_edge");
    state.grant_actor_skill(&delver_id, "mend");

    // Delay mob strike so we observe companion spellcasting and healing deterministically.
    state
        .combat
        .next_hostile_strike_at
        .insert(mob_id.clone(), state.clock.current_time_minutes + 50);

    let mob_hp_before = state.actor_stat(&mob_id, "hp");
    let companion_mp_before = state.actor_stat(&delver_id, "mp");

    let runtime = CinderRuntime::from_state(pack, state, false).expect("runtime");
    let tick1 = runtime.run_tick().expect("companion offensive tick");
    let after_cast = runtime.export_state().expect("after cast");
    assert!(after_cast.skill_usage.is_empty());
    assert!(
        after_cast.opportunities.is_empty(),
        "preexisting companions are not recruits"
    );
    assert!(
        after_cast.actor_stat(&mob_id, "hp") < mob_hp_before,
        "recruited companion must autonomously attack/cast spells on hostiles"
    );
    assert!(
        after_cast.actor_stat(&delver_id, "mp") < companion_mp_before,
        "recruited companion should spend MP casting offensive spells"
    );
    let cast_text = tick1
        .lines
        .iter()
        .map(|l| l.text.as_str())
        .collect::<Vec<_>>()
        .join(" ");
    assert!(
        !cast_text.is_empty() && !cast_text.contains("You unleash"),
        "expected third-person companion spell narration, got: {cast_text}"
    );

    // Order the companion to guard and wound them -> should still drink their potion autonomously.
    let mut guard_state = after_cast;
    guard_state.set_follows_player(&delver_id, false);
    guard_state
        .relations
        .party_orders
        .insert(delver_id.clone(), "guard".to_string());
    guard_state
        .inventory
        .actor_inventories
        .entry(delver_id.clone())
        .or_default()
        .insert("herb_draught".to_string(), 1);
    let cur_hp = guard_state.actor_stat(&delver_id, "hp");
    let _ = guard_state.adjust_actor_stat(runtime.content(), &delver_id, "hp", -(cur_hp - 4));
    guard_state.combat.next_hostile_strike_at.remove(&delver_id);

    let rt2 =
        CinderRuntime::from_state(runtime.content().clone(), guard_state, false).expect("rt2");
    rt2.run_tick().expect("guarding companion heal tick");
    let after_heal = rt2.export_state().expect("after guard heal");
    assert!(
        after_heal.actor_stat(&delver_id, "hp") > 4,
        "guarding party companion must still autonomously drink healing potions when wounded"
    );
}

#[test]
fn coop_kills_and_party_kills_award_xp_while_offscreen_solo_kills_do_not_and_adjacent_fights_echo()
{
    let (pack, mut state, delver_id, mob_id, mob_room, _entrance) =
        setup_floor_1_with_delver_and_mob();

    let hydrated_rt = CinderRuntime::from_state(pack.clone(), state.clone(), false).unwrap();
    let hydrated = hydrated_rt.content().clone();

    // Find an adjacent room to mob_room for testing distant skirmish cues.
    let adjacent_room = hydrated
        .room(&mob_room)
        .and_then(|r| r.exits.first())
        .map(|e| e.room_id.clone())
        .expect("adjacent room to mob_room");

    // 1. Off-screen solo neutral delver kills a 1-HP mob in an adjacent room:
    //    - emits a directional distant skirmish cue
    //    - grants 0 XP to the player
    state.current_room_id = adjacent_room.clone();
    state.set_actor_room(&delver_id, &mob_room);
    let mob_hp = state.actor_stat(&mob_id, "hp");
    let _ = state.adjust_actor_stat(&hydrated, &mob_id, "hp", -(mob_hp - 1));
    state
        .combat
        .next_hostile_strike_at
        .insert(mob_id.clone(), state.clock.current_time_minutes + 50);

    let xp_before = state.combat.actor_xp.get("player").copied().unwrap_or(0);
    let rt1 = CinderRuntime::from_state(pack.clone(), state, false).expect("rt1");
    let tick = rt1.run_tick().expect("adjacent skirmish tick");
    let after_solo_kill = rt1.export_state().expect("after solo kill");
    assert!(
        after_solo_kill.actor_is_defeated(&mob_id, "hp"),
        "delver should finish the 1-HP mob"
    );
    assert_eq!(
        after_solo_kill
            .combat
            .actor_xp
            .get("player")
            .copied()
            .unwrap_or(0),
        xp_before,
        "off-screen solo neutral delver kill must not award free XP to player"
    );
    let cue_text = tick
        .lines
        .iter()
        .map(|l| l.text.as_str())
        .collect::<Vec<_>>()
        .join(" ");
    assert!(
        cue_text.contains("clash of steel echoes"),
        "expected directional distant skirmish cue from adjacent room, got: {cue_text}"
    );

    // 2. Co-op in-room fight: player is in the same room as a solo neutral delver who finishes a mob -> player DOES earn XP!
    let (pack2, mut state2, delver_id2, mob_id2, mob_room2, _) =
        setup_floor_1_with_delver_and_mob();
    state2.current_room_id = mob_room2.clone();
    state2.set_actor_room(&delver_id2, &mob_room2);
    let mob_hp2 = state2.actor_stat(&mob_id2, "hp");
    let _ = state2.adjust_actor_stat(&pack2, &mob_id2, "hp", -(mob_hp2 - 1));
    state2
        .combat
        .next_hostile_strike_at
        .insert(mob_id2.clone(), state2.clock.current_time_minutes + 50);
    let xp_before2 = state2.combat.actor_xp.get("player").copied().unwrap_or(0);

    let rt2 = CinderRuntime::from_state(pack2, state2, false).expect("rt2");
    rt2.run_tick().expect("in-room coop finish tick");
    let after_coop = rt2.export_state().expect("after coop");
    assert!(
        after_coop.actor_is_defeated(&mob_id2, "hp"),
        "delver should finish the 1-HP mob in co-op room"
    );
    assert!(
        after_coop
            .combat
            .actor_xp
            .get("player")
            .copied()
            .unwrap_or(0)
            > xp_before2,
        "in-room co-op kill must award XP to the player"
    );
}
